//! What the Team screen knows about each Mono (`04-maquettes/ecran-equipe/`,
//! cadrage §6): a state that includes Failed and Ready to review, when the
//! Mono entered it, and the facts recorded while the user was away. Nothing
//! here is written by a model: every fact is something the app saw happen.
use super::*;

/// A Mono's state on the Team screen, in its order of urgency.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, PartialOrd, Ord)]
pub(crate) enum TeamState {
    NeedsYou,
    Failed,
    Review,
    Working,
    Idle,
}
impl TeamState {
    pub(crate) const ALL: [TeamState; 5] = [
        TeamState::NeedsYou,
        TeamState::Failed,
        TeamState::Review,
        TeamState::Working,
        TeamState::Idle,
    ];
    /// The state as the row says it.
    pub(crate) fn label(self) -> &'static str {
        match self {
            TeamState::NeedsYou => "Waiting for your input",
            TeamState::Failed => "Failed",
            TeamState::Review => "Ready to review",
            TeamState::Working => "Working",
            TeamState::Idle => "Idle",
        }
    }
    /// The group heading.
    pub(crate) fn group(self) -> &'static str {
        match self {
            TeamState::NeedsYou => "Needs you",
            TeamState::Failed => "Failed",
            TeamState::Review => "Ready to review",
            TeamState::Working => "Working",
            TeamState::Idle => "Idle",
        }
    }
    /// Counted on the Team entry: what needs the user.
    pub(crate) fn urgent(self) -> bool {
        matches!(self, TeamState::NeedsYou | TeamState::Failed)
    }
}

/// One Mono as the Team screen shows it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct TeamEntry {
    pub(crate) id: String,
    pub(crate) state: TeamState,
    /// The question, the error's first line, or the session's title.
    pub(crate) subject: String,
    /// Files changed and not yet kept or undone (Ready to review).
    pub(crate) files: usize,
    /// The Mono's other sessions at work, besides the one shown: its
    /// habits running in the background (cadrage: « +1 working »).
    pub(crate) others: usize,
    /// When the Mono entered `state`, in ms since the epoch, when known.
    pub(crate) since: Option<u64>,
}

/// Something that happened to a Mono, for the summary on return.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum FactKind {
    Decision,
    Failed,
    Done,
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Fact {
    pub(crate) mono: String,
    pub(crate) kind: FactKind,
    pub(crate) text: String,
    pub(crate) files: usize,
    pub(crate) at: u64,
}

/// The summary waiting on the Team screen after an absence.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Away {
    pub(crate) since: u64,
    pub(crate) until: u64,
    pub(crate) facts: Vec<Fact>,
    /// Not seen yet: the Team entry shows its dot.
    pub(crate) new: bool,
}

/// Facts kept, at most: enough for any absence, small in memory.
const FACTS_KEPT: usize = 200;

#[derive(Default)]
pub(crate) struct TeamLog {
    /// Each Mono's last state and when it entered it.
    since: HashMap<String, (TeamState, u64)>,
    facts: Vec<Fact>,
    pub(crate) away: Option<Away>,
    /// When each Mono's session last changed, from the store: how long a
    /// Mono at rest has been so before Solar watched it.
    rested: HashMap<String, u64>,
}

impl TeamLog {
    /// Records `state` for `mono` at `now`: its time in the state starts over
    /// when it changes, and a change worth telling becomes a fact. The first
    /// state seen is a baseline, not a fact. Whether the state changed.
    pub(crate) fn observe(
        &mut self,
        mono: &str,
        state: TeamState,
        text: impl FnOnce() -> (String, usize),
        now: u64,
    ) -> bool {
        let previous = self.since.get(mono).map(|(s, _)| *s);
        if previous == Some(state) {
            return false;
        }
        let Some(previous) = previous else {
            // A Mono at rest has been so since its session last changed.
            let at = match state {
                TeamState::Review | TeamState::Idle => {
                    self.rested.get(mono).copied().filter(|at| *at <= now)
                }
                _ => None,
            };
            self.since
                .insert(mono.to_string(), (state, at.unwrap_or(now)));
            return true;
        };
        self.since.insert(mono.to_string(), (state, now));
        let kind = match state {
            TeamState::NeedsYou => FactKind::Decision,
            TeamState::Failed => FactKind::Failed,
            TeamState::Review | TeamState::Idle if previous == TeamState::Working => FactKind::Done,
            _ => return true,
        };
        let (text, files) = text();
        self.facts.push(Fact {
            mono: mono.to_string(),
            kind,
            text,
            files,
            at: now,
        });
        if self.facts.len() > FACTS_KEPT {
            self.facts.drain(..self.facts.len() - FACTS_KEPT);
        }
        true
    }
    pub(crate) fn since(&self, mono: &str) -> Option<u64> {
        self.since
            .get(mono)
            .map(|(_, at)| *at)
            .or_else(|| self.rested.get(mono).copied())
    }
    /// The session of `mono` last changed at `at` (see `rested`).
    pub(crate) fn rested(&mut self, mono: &str, at: u64) {
        self.rested.insert(mono.to_string(), at);
    }
    /// The user is back after being away from `since` to `until`: what
    /// happened meanwhile becomes the summary, if anything did. A later fact
    /// about the same Mono and kind replaces an earlier one.
    pub(crate) fn returned(&mut self, since: u64, until: u64, seen_now: bool) {
        // A summary not cleared yet grows with the new absence.
        let previous = self.away.take();
        let since = previous.as_ref().map_or(since, |p| p.since.min(since));
        let mut facts: Vec<Fact> = previous.map(|p| p.facts).unwrap_or_default();
        let fresh: Vec<Fact> = self
            .facts
            .iter()
            .filter(|f| f.at >= since && f.at <= until && !facts.contains(f))
            .cloned()
            .collect();
        for fact in fresh {
            facts.retain(|f| !(f.mono == fact.mono && f.kind == fact.kind));
            facts.push(fact);
        }
        if facts.is_empty() {
            return;
        }
        self.away = Some(Away {
            since,
            until,
            facts,
            new: !seen_now,
        });
    }
    /// A fact opened from the summary leaves it; the last one closes it.
    pub(crate) fn open_fact(&mut self, mono: &str) {
        if let Some(away) = &mut self.away {
            away.facts.retain(|f| f.mono != mono);
            if away.facts.is_empty() {
                self.away = None;
            }
        }
    }
    pub(crate) fn mark_seen(&mut self) {
        self.away = None;
    }
    pub(crate) fn banner_seen(&mut self) {
        if let Some(away) = &mut self.away {
            away.new = false;
        }
    }
}

/// The first line of `text`, for a one-line subject.
pub(crate) fn first_line(text: &str) -> String {
    text.lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or("")
        .to_string()
}

impl Monos {
    /// `id`'s state for the Team screen, with what it is about.
    pub(crate) fn team_entry(&self, id: &str, cx: &App) -> Option<TeamEntry> {
        let mono = self.roster.get(id)?;
        let failed_message = mono
            .outbox
            .iter()
            .find_map(|m| m.error.as_deref().map(first_line));
        let (state, subject, files) = match self.chats.get(id).map(|c| c.read(cx)) {
            Some(chat) if chat.mono_status() == "needs-you" => (
                TeamState::NeedsYou,
                chat.mono_request_text(cx)
                    .map(|t| first_line(&t))
                    .unwrap_or_default(),
                0,
            ),
            _ if failed_message.is_some() => {
                (TeamState::Failed, failed_message.unwrap_or_default(), 0)
            }
            Some(chat) if chat.responding() => (
                TeamState::Working,
                chat.mono_last_ask(cx)
                    .unwrap_or_else(|| chat.display_title()),
                0,
            ),
            Some(chat) if chat.turn_failure.is_some() => (
                TeamState::Failed,
                first_line(chat.turn_failure.as_deref().unwrap_or("")),
                0,
            ),
            Some(chat) => match chat.review.read(cx).totals() {
                Some((files, _, _)) if files > 0 => {
                    (TeamState::Review, chat.display_title(), files)
                }
                _ => (TeamState::Idle, "No active session".to_string(), 0),
            },
            None if mono.unavailable_session.is_some() => {
                (TeamState::Failed, "Unavailable".to_string(), 0)
            }
            None => (TeamState::Idle, "No active session".to_string(), 0),
        };
        let mut others = self
            .running
            .values()
            .filter(|run| run.mono == id && run.view.read(cx).responding())
            .count();
        // A Mono at rest whose habit works shows that work, not "+1".
        let (state, subject) = match state {
            TeamState::Idle if others > 0 => {
                others -= 1;
                let run = self
                    .running
                    .values()
                    .find(|run| run.mono == id && run.view.read(cx).responding());
                (
                    TeamState::Working,
                    run.map(|r| r.view.read(cx).display_title())
                        .unwrap_or(subject),
                )
            }
            _ => (state, subject),
        };
        Some(TeamEntry {
            id: id.to_string(),
            state,
            subject,
            files,
            others,
            since: self.team.since(id),
        })
    }
    /// Every Mono, most urgent first; within a group, the longest waiting or
    /// working first, and for Idle the most recent first.
    pub(crate) fn team_entries(&self, cx: &App) -> Vec<TeamEntry> {
        let mut entries: Vec<_> = self
            .roster
            .monos
            .iter()
            .filter_map(|m| self.team_entry(&m.id, cx))
            .collect();
        entries.sort_by(|a, b| {
            a.state.cmp(&b.state).then_with(|| match a.state {
                TeamState::Idle => b.since.cmp(&a.since),
                _ => a
                    .since
                    .unwrap_or(u64::MAX)
                    .cmp(&b.since.unwrap_or(u64::MAX)),
            })
        });
        entries
    }
    /// What the Team entry counts: Monos that wait on the user or failed.
    pub(crate) fn team_urgent(&self, cx: &App) -> usize {
        self.roster
            .monos
            .iter()
            .filter_map(|m| self.team_entry(&m.id, cx))
            .filter(|e| e.state.urgent())
            .count()
    }
    /// Whether the summary on return waits to be seen.
    pub(crate) fn team_new(&self) -> bool {
        self.team.away.as_ref().is_some_and(|a| a.new)
    }
    /// Keeps `id`'s Team state and its facts current.
    /// A Mono's avatar in the sidebar's list: blinking at rest, but still
    /// while the Team screen shows them all (only work moves then).
    pub(crate) fn list_avatar(
        &self,
        mono: &solar_core::mono::Mono,
        state: &str,
        side: f32,
    ) -> AnyElement {
        if self.team_shown && state != "working" {
            avatar::still_avatar(&mono.mascot, mono.color, state, side)
        } else {
            avatar::avatar(&mono.mascot, mono.color, state, side, true)
        }
    }
    /// How long each Mono has been at rest, from its session's last change,
    /// so the Team screen shows a duration before the chat loads.
    pub(super) fn seed_team_times(&mut self) {
        let sessions: Vec<(String, i64)> = self
            .roster
            .monos
            .iter()
            .filter_map(|m| Some((m.id.clone(), m.session_id?)))
            .collect();
        let ids: Vec<i64> = sessions.iter().map(|(_, s)| *s).collect();
        let Ok(times) = locked(&self.store).and_then(|db| db.updated_times(&ids)) else {
            return;
        };
        for (mono, session) in sessions {
            if let Some(at) = times.get(&session) {
                self.team.rested(&mono, *at);
            }
        }
    }
    pub(super) fn track_team(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(entry) = self.team_entry(id, cx) else {
            return;
        };
        let chat = self.chats.get(id).cloned();
        let now = solar_core::time::now_ms();
        let changed = self.team.observe(
            id,
            entry.state,
            || match entry.state {
                // What was done reads as what was asked.
                TeamState::Review | TeamState::Idle => (
                    chat.and_then(|c| {
                        let chat = c.read(cx);
                        chat.mono_last_ask(cx).or_else(|| chat.mono_last_reply(cx))
                    })
                    .unwrap_or_else(|| entry.subject.clone()),
                    entry.files,
                ),
                _ => (entry.subject.clone(), entry.files),
            },
            now,
        );
        if changed {
            // The menu bar's S shows Team's count; the Team screen and the
            // sidebar's entry follow.
            self.sync_status(cx);
            cx.notify();
        }
    }
    /// The user came back after `since`..`until` away (Shell's presence).
    pub(crate) fn team_returned(
        &mut self,
        since: u64,
        until: u64,
        team_open: bool,
        cx: &mut Context<Self>,
    ) {
        self.team.returned(since, until, team_open);
        cx.notify();
    }
    pub(crate) fn team_banner_seen(&mut self, cx: &mut Context<Self>) {
        if self.team_new() {
            self.team.banner_seen();
            cx.notify();
        }
    }
    pub(crate) fn team_mark_seen(&mut self, cx: &mut Context<Self>) {
        self.team.mark_seen();
        cx.notify();
    }
    /// A Team row's menu (right click, the menu key, ⇧F10): the Mono's
    /// menu, as in the sidebar (QA r4), painted by the Team screen.
    pub(crate) fn team_options(
        &mut self,
        id: &str,
        at: gpui::Point<gpui::Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_options(id, Some(at), window, cx);
        self.menu_from_team = true;
    }
    /// The menu `team_options` opened, while it is open.
    pub(crate) fn team_options_surface(&self, cx: &App) -> Option<AnyElement> {
        self.menu_from_team.then(|| self.menu_surface(cx)).flatten()
    }
    /// Opens where `id`'s Team row leads: its question or permission
    /// request, its changes, or its conversation (with the error).
    pub(crate) fn open_from_team(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.team.open_fact(id);
        let review = self
            .team_entry(id, cx)
            .filter(|e| e.state == TeamState::Review)
            .and_then(|_| self.chats.get(id))
            .map(|chat| chat.read(cx).review.clone());
        self.open_to_request(id, window, cx);
        if let Some(review) = review {
            window.defer(cx, move |_, cx| {
                review.update(cx, |_, cx| {
                    cx.emit(crate::session_review::SessionReviewEvent::Open { path: None })
                });
            });
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIN: u64 = 60_000;

    #[test]
    fn states_sort_by_urgency_and_only_needs_you_and_failed_count() {
        let mut sorted = TeamState::ALL.to_vec();
        sorted.reverse();
        sorted.sort();
        assert_eq!(sorted, TeamState::ALL);
        let urgent: Vec<_> = TeamState::ALL.iter().filter(|s| s.urgent()).collect();
        assert_eq!(urgent, [&TeamState::NeedsYou, &TeamState::Failed]);
    }

    #[test]
    fn a_mono_at_rest_counts_from_its_sessions_last_change() {
        let mut log = TeamLog::default();
        let text = || (String::new(), 0);
        log.rested("a", 10 * MIN);
        log.rested("b", 10 * MIN);
        // Before its chat loads, the session's time shows.
        assert_eq!(log.since("a"), Some(10 * MIN));
        log.observe("a", TeamState::Idle, text, 90 * MIN);
        assert_eq!(log.since("a"), Some(10 * MIN));
        // A Mono that waits or works counts from when Solar saw it.
        log.observe("b", TeamState::NeedsYou, text, 90 * MIN);
        assert_eq!(log.since("b"), Some(90 * MIN));
        log.observe("a", TeamState::Working, text, 95 * MIN);
        assert_eq!(log.since("a"), Some(95 * MIN));
    }

    #[test]
    fn the_log_keeps_entry_times_and_turns_changes_into_facts() {
        let mut log = TeamLog::default();
        let text = || ("Audit the atlas".to_string(), 3);
        // The first state seen is a baseline.
        log.observe("a", TeamState::Idle, text, 0);
        assert_eq!(log.since("a"), Some(0));
        assert!(log.facts.is_empty());
        // The same state keeps its time.
        log.observe("a", TeamState::Idle, text, MIN);
        assert_eq!(log.since("a"), Some(0));
        // Starting work is not a fact; finishing it is.
        log.observe("a", TeamState::Working, text, 2 * MIN);
        assert_eq!(log.since("a"), Some(2 * MIN));
        assert!(log.facts.is_empty());
        log.observe("a", TeamState::Review, text, 5 * MIN);
        log.observe("b", TeamState::Working, text, 0);
        log.observe(
            "b",
            TeamState::NeedsYou,
            || ("Which folder?".into(), 0),
            6 * MIN,
        );
        log.observe("c", TeamState::Idle, text, 0);
        log.observe(
            "c",
            TeamState::Failed,
            || ("Build failed".into(), 0),
            7 * MIN,
        );
        let kinds: Vec<_> = log
            .facts
            .iter()
            .map(|f| (f.mono.as_str(), f.kind))
            .collect();
        assert_eq!(
            kinds,
            [
                ("a", FactKind::Done),
                ("b", FactKind::Decision),
                ("c", FactKind::Failed)
            ]
        );
        assert_eq!(log.facts[0].files, 3);
    }

    #[test]
    fn the_summary_holds_only_what_happened_while_away_and_never_comes_back() {
        let mut log = TeamLog::default();
        log.observe("a", TeamState::Working, || (String::new(), 0), 0);
        log.observe("a", TeamState::Idle, || ("Done early".into(), 0), MIN);
        log.observe("b", TeamState::Idle, || (String::new(), 0), 0);
        log.observe("b", TeamState::Failed, || ("Error".into(), 0), 30 * MIN);
        log.observe("c", TeamState::Idle, || (String::new(), 0), 0);
        log.observe("c", TeamState::NeedsYou, || ("Q1".into(), 0), 40 * MIN);
        log.observe("c", TeamState::Idle, || (String::new(), 0), 41 * MIN);
        log.observe("c", TeamState::NeedsYou, || ("Q2".into(), 0), 50 * MIN);
        // Nothing happened during a short absence.
        log.returned(2 * MIN, 5 * MIN, false);
        assert!(log.away.is_none());
        log.returned(10 * MIN, 70 * MIN, false);
        let away = log.away.clone().unwrap();
        assert!(away.new);
        // The fact before the absence stays out; c's later question wins.
        let facts: Vec<_> = away
            .facts
            .iter()
            .map(|f| (f.mono.as_str(), f.text.as_str()))
            .collect();
        assert_eq!(facts, [("b", "Error"), ("c", "Q2")]);
        log.banner_seen();
        assert!(!log.away.as_ref().unwrap().new);
        log.open_fact("b");
        assert_eq!(log.away.as_ref().unwrap().facts.len(), 1);
        log.open_fact("c");
        assert!(
            log.away.is_none(),
            "the last fact opened closes the summary"
        );
        log.returned(10 * MIN, 70 * MIN, true);
        assert!(
            !log.away.as_ref().unwrap().new,
            "seen at once when Team is open"
        );
        log.mark_seen();
        assert!(log.away.is_none());
    }
}
