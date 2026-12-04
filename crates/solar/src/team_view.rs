//! The Team screen (`04-maquettes/ecran-equipe/`, cadrage validated
//! 2026-11-29): every Mono on one list, most urgent first, with the summary
//! of what happened while the user was away. Opened like Inbox, from the
//! sidebar, the icon rail, ⇧⌘M, the command palette and the menu bar's S.
use crate::{
    empty_state::{empty_button, empty_state},
    monos::{
        Monos, avatar,
        team::{FactKind, TeamEntry, TeamState},
    },
    theme::*,
};
use gpui::{
    AnyElement, App, Context, Entity, EventEmitter, FocusHandle, Focusable, FontWeight, Role,
    SharedString, Subscription, Task, Window, canvas, div, prelude::*, px, rgb,
};
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::Rc,
};

/// The list's rows (cadrage: at most 44 pt, so ten Monos and the summary fit
/// in 1512 × 982 pt).
const ROW: f32 = 44.;
/// The avatar on a row.
const AVATAR: f32 = 28.;
/// A summary list shows this many facts, then "+n more".
const SUMMARY_SHOWN: usize = 5;
/// The failure red, with its icon: never colour alone.
const FAILED: u32 = 0xf87171;
/// Under this list width the rows take the minimum window's columns
/// (maquette `.narrow`: tighter name and state, no file count).
const NARROW: f32 = 720.;

/// From the summary band's outer edge to its rows, hairline included: its
/// rows are concentric with it (R12 band, R8 rows).
const SUMMARY_INSET: f32 = 4.;
/// How far a row's hover reaches past the list's text, on each side. The
/// summary band reaches as far, so both share their edges and columns.
const ROW_BLEED: f32 = 10.;
/// One chevron size on the screen (lot E: command glyphs at 16).
const CHEVRON: f32 = geometry::ICON;
/// Between a row's columns.
fn column_gap(narrow: bool) -> f32 {
    if narrow { 6. } else { 12. }
}

/// The full subject of a row (cadrage: « Le texte complet apparaît dans
/// l'info-bulle »), on hover and on the keyboard's focus (QA D4).
fn subject_tip(text: SharedString) -> gpui::Div {
    div()
        .max_w(px(420.))
        .px(px(8.))
        .py(px(4.))
        .rounded_control()
        .bg(pane_fill())
        .border_1()
        .border_color(content(0.15))
        .text_size(px(12.))
        .text_color(content(1.))
        .child(text)
}
struct SubjectTip(SharedString);
impl Render for SubjectTip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        subject_tip(self.0.clone())
    }
}

pub(crate) enum Event {
    /// "New Mono" from the empty state.
    NewMono,
}
impl EventEmitter<Event> for TeamView {}

pub(crate) struct TeamView {
    monos: Entity<Monos>,
    focus: FocusHandle,
    rows: HashMap<String, FocusHandle>,
    /// What the list shows: each Mono, in order, with the group it sits in.
    /// Both hold still while the pointer is on the list or the keyboard on a
    /// row, so a row never moves under them (cadrage C7); only the rows'
    /// content follows the Monos then.
    layout: Vec<(String, TeamState)>,
    list_hovered: bool,
    /// The list's width at the last paint: under `NARROW`, rows take the
    /// minimum window's columns so the subject keeps its place (DC D8).
    width: Rc<Cell<f32>>,
    /// Summary lists unfolded past their first five facts.
    unfolded: Vec<FactKind>,
    /// The row whose keyboard tip Esc closed, until focus leaves it.
    tip_dismissed: Option<String>,
    /// Each row's bounds at the last paint: where its menu opens from the
    /// keyboard.
    row_bounds: Rc<RefCell<HashMap<String, gpui::Bounds<gpui::Pixels>>>>,
    /// Rows whose subject is cut by « … », measured as they paint: only
    /// those open the subject's tip on the keyboard (m3).
    cut_subjects: Rc<RefCell<std::collections::HashSet<String>>>,
    _monos: Subscription,
    /// Durations move on every minute.
    _clock: Task<()>,
}

impl TeamView {
    pub(crate) fn new(monos: Entity<Monos>, cx: &mut Context<Self>) -> Self {
        let observe = cx.observe(&monos, |_, _, cx| cx.notify());
        let clock = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(std::time::Duration::from_secs(60))
                    .await;
                if this.update(cx, |_, cx| cx.notify()).is_err() {
                    break;
                }
            }
        });
        Self {
            monos,
            focus: cx.focus_handle(),
            rows: HashMap::new(),
            layout: Vec::new(),
            list_hovered: false,
            width: Rc::new(Cell::new(f32::MAX)),
            unfolded: Vec::new(),
            tip_dismissed: None,
            row_bounds: Rc::default(),
            cut_subjects: Rc::default(),
            _monos: observe,
            _clock: clock,
        }
    }

    fn row_focus(&mut self, id: &str, cx: &mut Context<Self>) -> FocusHandle {
        self.rows
            .entry(id.to_string())
            .or_insert_with(|| cx.focus_handle().tab_stop(true))
            .clone()
    }

    /// Puts the keyboard on the oldest request, or the first row: what
    /// ⇧⌘M then Return answers (cadrage C2).
    pub(crate) fn focus_first(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let entries = self.monos.read(cx).team_entries(cx);
        let Some(first) = entries.first().map(|e| e.id.clone()) else {
            window.focus(&self.focus, cx);
            return;
        };
        let focus = self.row_focus(&first, cx);
        window.focus(&focus, cx);
    }

    /// The entries to show, each with the group it sits in. Order and groups
    /// change only when neither the pointer (on the list) nor the keyboard
    /// (focus ring on a row) holds it, or when a Mono comes or goes.
    fn ordered(&mut self, window: &Window, cx: &mut Context<Self>) -> Vec<(TeamEntry, TeamState)> {
        let entries = self.monos.read(cx).team_entries(cx);
        // The keyboard holds the list while it shows its focus ring on a row;
        // once the mouse moves, only the pointer does.
        let keyboard = window.last_input_was_keyboard()
            && self.rows.values().any(|focus| focus.is_focused(window));
        let held = self.list_hovered || keyboard;
        let same_monos = {
            let mut a: Vec<&str> = entries.iter().map(|e| e.id.as_str()).collect();
            let mut b: Vec<&str> = self.layout.iter().map(|(id, _)| id.as_str()).collect();
            a.sort_unstable();
            b.sort_unstable();
            a == b
        };
        if !held || !same_monos {
            self.layout = entries.iter().map(|e| (e.id.clone(), e.state)).collect();
            return entries
                .into_iter()
                .map(|e| {
                    let group = e.state;
                    (e, group)
                })
                .collect();
        }
        let mut by_id: HashMap<String, TeamEntry> =
            entries.into_iter().map(|e| (e.id.clone(), e)).collect();
        self.layout
            .iter()
            .filter_map(|(id, group)| by_id.remove(id).map(|e| (e, *group)))
            .collect()
    }

    #[cfg(test)]
    pub(crate) fn row_focused(&self, id: &str, window: &Window) -> bool {
        self.rows
            .get(id)
            .is_some_and(|focus| focus.is_focused(window))
    }

    fn open(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let id = id.to_string();
        self.monos
            .update(cx, |monos, cx| monos.open_from_team(&id, window, cx));
    }
}

impl Focusable for TeamView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

/// "18 min", "1 h 05", "2 h", "Yesterday", "3 days": how long in the state.
/// Whether the Monos work in more than one project: only then does each row
/// name its project (DC arbitrage: restraint).
fn several_projects<'a>(projects: impl Iterator<Item = &'a String>) -> bool {
    let mut projects: Vec<&String> = projects.collect();
    projects.sort_unstable();
    projects.dedup();
    projects.len() > 1
}

pub(crate) fn duration(since: Option<u64>, now: u64) -> String {
    let Some(since) = since else {
        return String::new();
    };
    let minutes = now.saturating_sub(since) / 60_000;
    match minutes {
        0 => "now".into(),
        1..=59 => format!("{minutes} min"),
        60..=599 if minutes % 60 != 0 => format!("{} h {:02}", minutes / 60, minutes % 60),
        60..=1439 => format!("{} h", minutes / 60),
        1440..=2879 => "Yesterday".into(),
        _ => format!("{} days", minutes / 1440),
    }
}

/// "1 h 40" for the summary's heading.
fn away_for(since: u64, until: u64) -> String {
    let minutes = until.saturating_sub(since) / 60_000;
    if minutes < 60 {
        format!("{minutes} min")
    } else {
        format!("{} h {:02}", minutes / 60, minutes % 60)
    }
}

/// The summary as VoiceOver reads it, with each list's count (QA grid):
/// "While you were away, 1 h 40: 2 need your decision, 1 failed, 3 done".
fn summary_label(away: &crate::monos::team::Away) -> String {
    let count = |kind| away.facts.iter().filter(|f| f.kind == kind).count();
    let lists: Vec<String> = [
        (
            FactKind::Decision,
            "need your decision",
            "needs your decision",
        ),
        (FactKind::Failed, "failed", "failed"),
        (FactKind::Done, "done", "done"),
    ]
    .into_iter()
    .filter_map(|(kind, many, one)| match count(kind) {
        0 => None,
        1 => Some(format!("1 {one}")),
        n => Some(format!("{n} {many}")),
    })
    .collect();
    format!(
        "While you were away, {}: {}",
        away_for(away.since, away.until),
        lists.join(", ")
    )
}

/// A Team row as VoiceOver reads it: "{Mono}, {state}, {what}, {duration}".
pub(crate) fn spoken_row(name: &str, entry: &TeamEntry, time: &str) -> String {
    let mut parts = vec![name.to_string(), entry.state.label().to_lowercase()];
    if !entry.subject.is_empty() {
        parts.push(entry.subject.clone());
    }
    if entry.files > 0 {
        parts.push(files_label(entry.files));
    }
    if entry.others > 0 {
        parts.push(format!("{} more working", entry.others));
    }
    if !time.is_empty() {
        parts.push(time.to_string());
    }
    parts.join(", ")
}

fn files_label(files: usize) -> String {
    format!(
        "{files} {} changed",
        if files == 1 { "file" } else { "files" }
    )
}

/// A project path's last part, as rows show it.
fn project_name(path: &str) -> String {
    std::path::Path::new(path)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.to_string())
}

fn state_mark(state: TeamState) -> AnyElement {
    match state {
        TeamState::Working => {
            crate::session_mark::spinner("team-arc", crate::pulse::Rate::Smooth).into_any_element()
        }
        TeamState::NeedsYou => avatar::waiting_marker().into_any_element(),
        TeamState::Failed => icon("alert-circle", 13.)
            .text_color(crate::theme::legible(rgb(FAILED)))
            .into_any_element(),
        TeamState::Review => icon("file-diff", 13.)
            .text_color(content(0.55))
            .into_any_element(),
        TeamState::Idle => icon("circle-dashed-hi", 13.)
            .text_color(content(0.45))
            .into_any_element(),
    }
}

impl Render for TeamView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let now = solar_core::time::now_ms();
        let entries = self.ordered(window, cx);
        let count = entries.len();
        let single = count == 1;
        let calm = count > 0
            && !entries.iter().any(|(_, group)| {
                matches!(
                    group,
                    TeamState::NeedsYou | TeamState::Failed | TeamState::Review
                )
            });
        let away = self.monos.read(cx).team.away.clone();
        let narrow = self.width.get() < NARROW;
        let header = div()
            .flex()
            .items_baseline()
            .justify_between()
            .pb(px(14.))
            .child(
                div()
                    .id("team-title")
                    .role(Role::Heading)
                    .aria_label("Team")
                    .text_size(px(20.))
                    .line_height(px(26.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(content(1.))
                    .child("Team"),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(content(0.55))
                    .child(format!(
                        "{count} {}",
                        if count == 1 { "Mono" } else { "Monos" }
                    )),
            );
        let banner = away.map(|away| self.summary(away, narrow, cx));
        // « project » under each Mono only when they work in more than one
        // (DC arbitrage: restraint).
        let show_project = {
            let monos = self.monos.read(cx);
            several_projects(
                entries
                    .iter()
                    .filter_map(|(e, _)| monos.roster.get(&e.id)?.projects.first()),
            )
        };
        let mut list = div()
            .id("team-list")
            .debug_selector(|| "team-list".into())
            .flex()
            .flex_col()
            .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                this.list_hovered = *hovered;
                if !*hovered {
                    cx.notify();
                }
            }));
        if calm {
            list = list.child(
                div()
                    .id("team-calm")
                    .role(Role::Status)
                    .aria_label("Nothing needs you.")
                    .h(px(32.))
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .text_size(px(13.))
                    .text_color(content(0.7))
                    .child(icon("check-circle", 13.).text_color(content(0.55)))
                    .child("Nothing needs you."),
            );
        }
        for state in TeamState::ALL {
            let group: Vec<&TeamEntry> = entries
                .iter()
                .filter(|(_, group)| *group == state)
                .map(|(entry, _)| entry)
                .collect();
            if group.is_empty() {
                continue;
            }
            if !single {
                list = list.child(
                    div()
                        .id(SharedString::from(format!("team-group-{}", state.group())))
                        .debug_selector(move || format!("team-group-{}", state.group()))
                        .role(Role::Heading)
                        .aria_label(format!("{}, {}", state.group(), group.len()))
                        .h(px(24.))
                        .mt(px(6.))
                        .flex()
                        .items_end()
                        .pb(px(4.))
                        .text_size(px(12.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(content(0.7))
                        .child(format!("{} · {}", state.group(), group.len())),
                );
            }
            for entry in group {
                list = list.child(self.row(entry, show_project, narrow, now, window, cx));
            }
        }
        let body = if count == 0 {
            // Centred in the area, under the Team icon (maquette, DC D8).
            div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .pb(px(48.))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(px(8.))
                        .child(icon("team", 24.).text_color(content(0.55)))
                        .child(
                            empty_state(
                                "team-empty",
                                "No Monos yet.",
                                "Monos work on your projects in parallel.\nEach one shows up here.",
                                empty_button("team-new-mono", "New Mono")
                                    .on_click(cx.listener(|_, _, _, cx| cx.emit(Event::NewMono))),
                            )
                            .items_center()
                            .text_center(),
                        ),
                )
                .into_any_element()
        } else {
            div().children(banner).child(list).into_any_element()
        };
        div()
            .id("team-view")
            .debug_selector(|| "team-view".into())
            .track_focus(&self.focus)
            .key_context("Team")
            .role(Role::Main)
            .aria_label("Team")
            .children(self.monos.read(cx).team_options_surface(cx))
            .size_full()
            .overflow_y_scroll()
            .flex()
            .justify_center()
            .child(
                div()
                    .relative()
                    .w_full()
                    .max_w(px(880.))
                    .when(count == 0, |d| d.min_h_full())
                    .px(px(28.))
                    .py(px(22.))
                    .flex()
                    .flex_col()
                    .child(header)
                    .child(body)
                    .child({
                        // The list's width, for the next frame's columns.
                        let width = self.width.clone();
                        let view = cx.entity_id();
                        canvas(
                            move |bounds, _, cx| {
                                let w = f32::from(bounds.size.width);
                                if (w < NARROW) != (width.get() < NARROW) {
                                    cx.notify(view);
                                }
                                width.set(w);
                            },
                            |_, _, _, _| {},
                        )
                        .absolute()
                        .top_0()
                        .left(px(28.))
                        .right(px(28.))
                        .h(px(1.))
                    }),
            )
    }
}

impl TeamView {
    fn row(
        &mut self,
        entry: &TeamEntry,
        show_project: bool,
        narrow: bool,
        now: u64,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let monos = self.monos.read(cx);
        let Some(mono) = monos.roster.get(&entry.id) else {
            return div().into_any_element();
        };
        let name = mono.label();
        let project = mono
            .projects
            .first()
            .map(|p| project_name(p))
            .unwrap_or_default();
        let (mascot, color) = (mono.mascot.clone(), mono.color);
        let status = match entry.state {
            TeamState::NeedsYou => "needs-you",
            TeamState::Working => "working",
            _ => "idle",
        };
        let time = duration(entry.since, now);
        let spoken = spoken_row(&name, entry, &time);
        let id = entry.id.clone();
        let focus = self.row_focus(&id, cx);
        let selector = format!("team-row-{id}");
        let open_id = id.clone();
        let review_id = id.clone();
        let menu_id = id.clone();
        let key_menu_id = id.clone();
        let dismiss_id = id.clone();
        let state = entry.state;
        let focused = focus.is_focused(window);
        if !focused && self.tip_dismissed.as_deref() == Some(id.as_str()) {
            self.tip_dismissed = None;
        }
        // The subject's tip also opens on the keyboard's focus (QA D4), when
        // « … » cuts it (m3); Esc closes it (WCAG 1.4.13).
        let keyboard_tip = focused
            && window.last_input_was_keyboard()
            && self.tip_dismissed.as_deref() != Some(id.as_str())
            && !entry.subject.is_empty()
            && self.cut_subjects.borrow().contains(&id);
        let bounds = self.row_bounds.clone();
        let bounds_id = id.clone();
        div()
            .id(SharedString::from(selector.clone()))
            .debug_selector(move || selector.clone())
            .track_focus(&focus)
            .tab_stop(true)
            .role(Role::Button)
            .aria_label(spoken)
            .group("team-row")
            .relative()
            .h(px(ROW))
            .flex_shrink_0()
            .px(px(ROW_BLEED))
            .mx(px(-ROW_BLEED))
            .rounded_row()
            .flex()
            .items_center()
            .gap(px(column_gap(narrow)))
            .cursor_pointer()
            // No resting outline, even alone: it read as a selection (QA).
            .border_1()
            .border_color(gpui::transparent_black())
            .hover(|s| s.bg(content(0.05)))
            // The one focus grey (QA D3): #7E7E7E in light.
            .focus_visible(|s| s.border_color(focus_ring()))
            .on_click(cx.listener(move |this, _, window, cx| this.open(&open_id, window, cx)))
            // The Mono's menu, as in the sidebar (QA r4).
            .on_mouse_down(
                gpui::MouseButton::Right,
                cx.listener(move |this, event: &gpui::MouseDownEvent, window, cx| {
                    let id = menu_id.clone();
                    this.monos
                        .update(cx, |m, cx| m.team_options(&id, event.position, window, cx));
                }),
            )
            .on_key_down(
                cx.listener(move |this, event: &gpui::KeyDownEvent, window, cx| {
                    let stroke = &event.keystroke;
                    let menu_key = stroke.key == "menu" && !stroke.modifiers.modified()
                        || stroke.key == "f10"
                            && stroke.modifiers.shift
                            && !stroke.modifiers.platform
                            && !stroke.modifiers.control
                            && !stroke.modifiers.alt;
                    if !menu_key {
                        return;
                    }
                    cx.stop_propagation();
                    let at = this
                        .row_bounds
                        .borrow()
                        .get(&key_menu_id)
                        .map(|b| gpui::point(b.left() + px(ROW_BLEED + AVATAR), b.bottom()))
                        .unwrap_or_default();
                    let id = key_menu_id.clone();
                    this.monos
                        .update(cx, |m, cx| m.team_options(&id, at, window, cx));
                }),
            )
            .when(keyboard_tip, |d| {
                // Esc is the workspace's DismissMenu.
                d.on_action(
                    cx.listener(move |this, _: &crate::shell::DismissMenu, _, cx| {
                        this.tip_dismissed = Some(dismiss_id.clone());
                        cx.notify();
                    }),
                )
            })
            .child(
                canvas(
                    move |b, _, _| {
                        bounds.borrow_mut().insert(bounds_id.clone(), b);
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full(),
            )
            .child(
                // The avatar, its waiting badge on the corner as in the
                // sidebars (one mark, `status.waiting.badge`); the column
                // keeps its width so the names stay on their axis.
                div()
                    .w(px(AVATAR + 21.))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .child(
                        div()
                            .size(px(AVATAR))
                            .relative()
                            .flex_shrink_0()
                            .child(avatar::still_avatar(&mascot, color, status, AVATAR))
                            .when(state == TeamState::NeedsYou, |d| {
                                d.child(avatar::waiting_badge(
                                    "team",
                                    avatar::BadgeCutout {
                                        base: pane_backdrop(),
                                        tint: None,
                                        hover: Some(("team-row".into(), content(0.05))),
                                    },
                                ))
                            }),
                    ),
            )
            .child(
                div()
                    .w(px(if narrow { 112. } else { 150. }))
                    .flex_shrink_0()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .truncate()
                            .text_size(px(13.))
                            .line_height(px(17.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(content(1.))
                            .child(name),
                    )
                    .when(show_project, |d| {
                        d.child(
                            div()
                                .truncate()
                                .text_size(px(11.))
                                .line_height(px(14.))
                                .text_color(content(0.55))
                                .child(project),
                        )
                    }),
            )
            .child(
                div()
                    .w(px(if narrow { 136. } else { 170. }))
                    .flex_shrink_0()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .text_size(px(12.))
                    .text_color(match state {
                        TeamState::Failed => crate::theme::legible(rgb(FAILED)),
                        TeamState::NeedsYou => content(1.),
                        _ => content(0.6),
                    })
                    .when(state != TeamState::NeedsYou, |d| d.child(state_mark(state)))
                    .child(div().min_w_0().truncate().child(state.label())),
            )
            .child({
                // One line cut by « … », never gone: the minimum window
                // keeps it (DC D8); the full text shows on hover.
                let subject: SharedString = entry.subject.clone().into();
                let shown = subject.clone();
                div()
                    .id(SharedString::from(format!("team-subject-{id}")))
                    .debug_selector({
                        let id = id.clone();
                        move || format!("team-subject-{id}")
                    })
                    .relative()
                    .flex_1()
                    .min_w(px(48.))
                    .text_size(px(13.))
                    .text_color(content(0.85))
                    .child(div().w_full().truncate().child(subject.clone()))
                    .child({
                        // Whether the subject fits; a change re-renders the
                        // row so the keyboard tip follows it.
                        let cut = self.cut_subjects.clone();
                        let text = subject.clone();
                        let key = id.clone();
                        let view = cx.entity().downgrade();
                        canvas(
                            move |bounds, window, cx| {
                                let style = window.text_style();
                                let size = style.font_size.to_pixels(window.rem_size());
                                let run = style.to_run(text.len());
                                let width = window
                                    .text_system()
                                    .shape_line(text.clone(), size, &[run], None)
                                    .width();
                                let changed = if width > bounds.size.width {
                                    cut.borrow_mut().insert(key.clone())
                                } else {
                                    cut.borrow_mut().remove(&key)
                                };
                                if changed {
                                    view.update(cx, |_, cx| cx.notify()).ok();
                                }
                            },
                            |_, _, _, _| {},
                        )
                        .absolute()
                        .top_0()
                        .left_0()
                        .size_full()
                    })
                    .when(!subject.is_empty(), |d| {
                        d.tooltip(move |_, cx| cx.new(|_| SubjectTip(subject.clone())).into())
                    })
                    .when(keyboard_tip, |d| {
                        let selector = format!("team-subject-tip-{id}");
                        d.child(
                            div().absolute().top_full().left_0().mt(px(6.)).child(
                                gpui::deferred(gpui::anchored().child(
                                    subject_tip(shown).debug_selector(move || selector.clone()),
                                ))
                                .with_priority(1),
                            ),
                        )
                    })
            })
            .when(entry.others > 0 && !narrow, |d| {
                // The Mono's other sessions at work (cadrage, priority 4).
                d.child(
                    div()
                        .flex_shrink_0()
                        .text_size(px(11.))
                        .text_color(content(0.55))
                        .child(format!("+{} working", entry.others)),
                )
            })
            .when(entry.files > 0 && !narrow, |d| {
                d.child(
                    div()
                        .flex_shrink_0()
                        .text_size(px(11.))
                        .text_color(content(0.55))
                        .child(files_label(entry.files)),
                )
            })
            .when(state == TeamState::Review, |d| {
                d.child(
                    keyboard_control(
                        div().id(SharedString::from(format!("team-review-{review_id}"))),
                    )
                    .role(Role::Button)
                    .aria_label("Review")
                    .flex_shrink_0()
                    .h(px(22.))
                    .px(px(8.))
                    .rounded_control()
                    .flex()
                    .items_center()
                    .text_size(px(11.))
                    .text_color(content(0.85))
                    .border_color(content(0.15))
                    .hover(|s| s.bg(content(0.08)))
                    .child("Review")
                    .on_click(cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.open(&review_id, window, cx)
                    })),
                )
            })
            .child(
                div()
                    .w(px(if narrow { 52. } else { 64. }))
                    .flex_shrink_0()
                    .text_right()
                    // Inter, as the sidebar's "now", with tabular figures so
                    // the column still lines up (lot E, F14).
                    .font_features(crate::right_panel::tabular())
                    .text_size(px(11.))
                    .text_color(content(0.55))
                    .debug_selector({
                        let selector = format!("team-time-{id}");
                        move || selector.clone()
                    })
                    .child(time),
            )
            .child({
                let selector = format!("team-chevron-{id}");
                div()
                    .debug_selector(move || selector.clone())
                    .flex_shrink_0()
                    .child(icon("chevron-right", CHEVRON).text_color(content(0.4)))
            })
            .into_any_element()
    }

    /// "While you were away · 1 h 40": what happened, three lists.
    fn summary(
        &mut self,
        away: crate::monos::team::Away,
        narrow: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        // The band reaches as far as the rows' hover, and its rows' text
        // starts and ends where the list's does: chevrons on one x, « Question »
        // and « Error » ending where the durations end (DC, QA finition).
        // Both the list's rows and the band's carry a hairline (the focus
        // outline); the band's own hairline sits in SUMMARY_INSET. The
        // header has none, so it takes one more.
        let row_x = ROW_BLEED - SUMMARY_INSET;
        let header_x = row_x + geometry::HAIRLINE;
        let gap = column_gap(narrow);
        let mut lists = div().flex().flex_col();
        for (kind, label, tail) in [
            (FactKind::Decision, "Needs your decision", "Question"),
            (FactKind::Failed, "Failed", "Error"),
            (FactKind::Done, "Done", ""),
        ] {
            let facts: Vec<_> = away.facts.iter().filter(|f| f.kind == kind).collect();
            if facts.is_empty() {
                continue;
            }
            let unfolded = self.unfolded.contains(&kind);
            let shown = if unfolded {
                facts.len()
            } else {
                facts.len().min(SUMMARY_SHOWN)
            };
            for (ix, fact) in facts.iter().take(shown).enumerate() {
                let name = self
                    .monos
                    .read(cx)
                    .roster
                    .get(&fact.mono)
                    .map(|m| m.label())
                    .unwrap_or_default();
                let right = if kind == FactKind::Done {
                    if fact.files > 0 {
                        files_label(fact.files)
                    } else {
                        String::new()
                    }
                } else {
                    tail.to_string()
                };
                let id = fact.mono.clone();
                let selector = format!("team-fact-{label}-{ix}");
                lists = lists.child(
                    keyboard_control(div().id(SharedString::from(selector.clone())))
                        .debug_selector(move || selector.clone())
                        .role(Role::Button)
                        .aria_label(format!("{label}: {name}, {}", fact.text))
                        .h(px(32.))
                        .px(px(row_x))
                        .flex()
                        .items_center()
                        .gap(px(gap))
                        .cursor_pointer()
                        .rounded_inside(geometry::RADIUS_POPOVER, SUMMARY_INSET)
                        .hover(|s| s.bg(content(0.05)))
                        .child(
                            div()
                                .w(px(140.))
                                .flex_shrink_0()
                                .text_size(px(12.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(if kind == FactKind::Failed {
                                    crate::theme::legible(rgb(FAILED))
                                } else {
                                    content(0.85)
                                })
                                .when(ix == 0, |d| d.child(label)),
                        )
                        .child(
                            div()
                                .flex_shrink_0()
                                .text_size(px(12.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(content(1.))
                                .child(name),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_size(px(12.))
                                .text_color(content(0.6))
                                .child(fact.text.clone()),
                        )
                        .child({
                            let selector = format!("team-fact-tail-{label}-{ix}");
                            div()
                                .debug_selector(move || selector.clone())
                                .flex_shrink_0()
                                .text_size(px(11.))
                                .text_color(content(0.55))
                                .child(right)
                        })
                        .child({
                            let selector = format!("team-fact-chevron-{label}-{ix}");
                            div()
                                .debug_selector(move || selector.clone())
                                .flex_shrink_0()
                                .child(icon("chevron-right", CHEVRON).text_color(content(0.4)))
                        })
                        .on_click(
                            cx.listener(move |this, _, window, cx| this.open(&id, window, cx)),
                        ),
                );
            }
            if facts.len() > shown {
                let more = facts.len() - shown;
                let selector = format!("team-more-{label}");
                lists = lists.child(
                    keyboard_control(div().id(SharedString::from(selector)))
                        .role(Role::Button)
                        .aria_label(format!("{more} more {label}"))
                        .h(px(24.))
                        .px(px(row_x))
                        .ml(px(140. + gap))
                        .flex()
                        .items_center()
                        .cursor_pointer()
                        .text_size(px(11.))
                        .text_color(content(0.6))
                        .hover(|s| s.text_color(content(1.)))
                        .child(format!("+{more} more"))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.unfolded.push(kind);
                            cx.notify();
                        })),
                );
            }
        }
        let monos = self.monos.clone();
        div()
            .id("team-summary")
            .debug_selector(|| "team-summary".into())
            .role(Role::Region)
            .aria_label(summary_label(&away))
            .mb(px(14.))
            .mx(px(-ROW_BLEED))
            .p(px(SUMMARY_INSET - geometry::HAIRLINE))
            .rounded_popover()
            .bg(content(0.045))
            .border_1()
            .border_color(content(0.08))
            .flex()
            .flex_col()
            .child(
                div()
                    .h(px(34.))
                    .px(px(header_x))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .gap(px(6.))
                            .text_size(px(13.))
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(content(1.))
                                    .child("While you were away"),
                            )
                            .child(
                                div()
                                    .text_color(content(0.55))
                                    .child(format!("· {}", away_for(away.since, away.until))),
                            ),
                    )
                    .child(
                        keyboard_reach(crate::settings::widgets::secondary_button(
                            "team-mark-seen",
                            "Mark all as seen",
                            false,
                            false,
                        ))
                        .child("Mark all as seen")
                        .on_click(move |_, _, cx| {
                            monos.update(cx, |monos, cx| monos.team_mark_seen(cx))
                        }),
                    ),
            )
            .child(lists)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_project_shows_only_when_the_monos_work_in_several() {
        let (a, b) = ("/p/solar".to_string(), "/p/site".to_string());
        assert!(!several_projects([&a, &a, &a].into_iter()));
        assert!(!several_projects(std::iter::empty()));
        assert!(several_projects([&a, &b, &a].into_iter()));
    }

    #[test]
    fn durations_read_as_on_the_board() {
        let min = 60_000;
        assert_eq!(duration(None, 0), "");
        assert_eq!(duration(Some(0), 30_000), "now");
        assert_eq!(duration(Some(0), 18 * min), "18 min");
        assert_eq!(duration(Some(0), 65 * min), "1 h 05");
        assert_eq!(duration(Some(0), 120 * min), "2 h");
        assert_eq!(duration(Some(0), 30 * 60 * min), "Yesterday");
        assert_eq!(duration(Some(0), 3 * 1440 * min), "3 days");
        assert_eq!(away_for(0, 100 * min), "1 h 40");
        let fact = |kind| crate::monos::team::Fact {
            mono: "a".into(),
            kind,
            text: String::new(),
            files: 0,
            at: 0,
        };
        let away = crate::monos::team::Away {
            since: 0,
            until: 100 * min,
            facts: vec![
                fact(FactKind::Decision),
                fact(FactKind::Decision),
                fact(FactKind::Done),
            ],
            new: true,
        };
        assert_eq!(
            summary_label(&away),
            "While you were away, 1 h 40: 2 need your decision, 1 done"
        );
    }

    #[test]
    fn a_row_reads_as_mono_state_subject_and_time() {
        let entry = TeamEntry {
            id: "a".into(),
            state: TeamState::NeedsYou,
            subject: "Which folder should I audit first?".into(),
            files: 0,
            others: 0,
            since: None,
        };
        assert_eq!(
            spoken_row("MonoInvader", &entry, "18 min"),
            "MonoInvader, waiting for your input, Which folder should I audit first?, 18 min"
        );
        let review = TeamEntry {
            state: TeamState::Review,
            files: 3,
            ..entry
        };
        assert_eq!(
            spoken_row("MonoCat", &review, ""),
            "MonoCat, ready to review, Which folder should I audit first?, 3 files changed"
        );
        let busy = TeamEntry {
            state: TeamState::Working,
            files: 0,
            others: 1,
            ..review
        };
        assert_eq!(
            spoken_row("MonoCat", &busy, "4 min"),
            "MonoCat, working, Which folder should I audit first?, 1 more working, 4 min"
        );
    }
}
