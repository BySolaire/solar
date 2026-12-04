//! Pending approval/question cards and request-level announcement bookkeeping.
use crate::theme::*;
use gpui::{Context, EventEmitter, Role, div, prelude::*, px};
use solar_core::agent::Decision;
use std::{
    collections::{HashMap, HashSet},
    time::SystemTime,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum InputKind {
    Approval,
    Question,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PendingInput {
    pub request_id: String,
    pub kind: InputKind,
    pub label: String,
}

#[derive(Clone, PartialEq, Eq)]
pub(crate) struct SessionInputs {
    pub session_id: String,
    pub title: String,
    /// Provider key accepted by `theme::provider_icon`.
    pub provider: String,
    pub harness: String,
    /// Approvals in transcript order, followed by the pending question(s).
    pub pending: Vec<PendingInput>,
    pub inbox_ask: bool,
    pub orchestration_worker: bool,
    /// Active tab, focused pane, and focused composer must all match.
    pub conversation_focused: bool,
    /// The request is already on screen (its session or Mono page, or the
    /// Team screen for a Mono): no card repeats it (lot E, F01).
    pub on_screen: bool,
    /// The Mono behind the session, `(mascot, color)`: the card shows its
    /// avatar, not the provider's logo (F01).
    pub mono: Option<(String, u32)>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct InputKey {
    pub session_id: String,
    pub kind: InputKind,
    pub request_id: String,
}
impl SessionInputs {
    fn key(&self, input: &PendingInput) -> InputKey {
        InputKey {
            session_id: self.session_id.clone(),
            kind: input.kind,
            request_id: input.request_id.clone(),
        }
    }
    fn notice(&self) -> Option<&PendingInput> {
        self.pending
            .iter()
            .find(|p| p.kind == InputKind::Question)
            .or_else(|| {
                self.pending
                    .iter()
                    .rev()
                    .find(|p| p.kind == InputKind::Approval)
            })
    }
}

pub(crate) enum Action {
    OpenSession {
        session_id: String,
    },
    Decide {
        session_id: String,
        request_id: String,
        decision: Decision,
    },
}

/// Mirrors useInputNotifications: coalesce each update per session, retain
/// unannounced requests, and forget resolved keys. Mark before policy checks.
#[derive(Default)]
pub(crate) struct InputAnnouncements {
    notified: HashSet<InputKey>,
}
impl InputAnnouncements {
    pub(crate) fn reconcile(
        &mut self,
        sessions: &[SessionInputs],
    ) -> Vec<(SessionInputs, PendingInput)> {
        let pending: HashSet<_> = sessions
            .iter()
            .filter(|s| !s.inbox_ask)
            .flat_map(|s| s.pending.iter().map(|p| s.key(p)))
            .collect();
        self.notified.retain(|key| pending.contains(key));
        let mut announcements = Vec::new();
        for session in sessions.iter().filter(|s| !s.inbox_ask) {
            if let Some(input) = session
                .pending
                .iter()
                .find(|p| !self.notified.contains(&session.key(p)))
            {
                self.notified.insert(session.key(input));
                announcements.push((session.clone(), input.clone()));
            }
        }
        announcements
    }
}

/// A reminder's row: a sidebar row's height (`control.compact`).
const ROW: f32 = geometry::RAIL_TILE;
/// The open glyph's 24 pt box ends a menu padding from the card's edge.
const ROW_PAD_RIGHT: f32 = geometry::MENU_PADDING;

#[derive(Default)]
pub(crate) struct ApprovalNotices {
    notices: Vec<(SessionInputs, PendingInput)>,
    occurred: HashMap<InputKey, SystemTime>,
}
impl EventEmitter<Action> for ApprovalNotices {}
impl ApprovalNotices {
    /// Observe pending requests from session events even while the window is
    /// occluded. Policy must retain this first observation until resolution.
    pub(crate) fn track_pending(&mut self, sessions: &[SessionInputs]) {
        let now = SystemTime::now();
        let pending: HashSet<_> = sessions
            .iter()
            .flat_map(|session| session.pending.iter().map(|input| session.key(input)))
            .collect();
        self.occurred.retain(|key, _| pending.contains(key));
        for key in pending {
            self.occurred.entry(key).or_insert(now);
        }
    }
    /// `allows` must apply known-project + agentInput project policy using the
    /// original occurrence timestamp, so resuming cannot revive muted requests.
    pub(crate) fn sync(
        &mut self,
        sessions: &[SessionInputs],
        mut allows: impl FnMut(&SessionInputs, SystemTime) -> bool,
        cx: &mut Context<Self>,
    ) {
        self.track_pending(sessions);
        let previous = std::mem::take(&mut self.notices);
        for session in sessions {
            if session.inbox_ask
                || session.orchestration_worker
                || session.conversation_focused
                || session.on_screen
            {
                continue;
            }
            let Some(input) = session.notice() else {
                continue;
            };
            let key = session.key(input);
            let occurred = *self.occurred.entry(key).or_insert_with(SystemTime::now);
            if allows(session, occurred) {
                self.notices.push((session.clone(), input.clone()));
            }
        }
        // Shell syncs on every render; notifying unchanged notices would
        // dirty the shell again and redraw the window every frame.
        if self.notices != previous {
            cx.notify();
        }
    }
    pub(crate) fn is_empty(&self) -> bool {
        self.notices.is_empty()
    }
}
impl Render for ApprovalNotices {
    fn render(&mut self, _: &mut gpui::Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_2()
            .w_full()
            .children(
                self.notices
                    .iter()
                    .enumerate()
                    .map(|(ix, (session, input))| {
                        let open_id = session.session_id.clone();
                        let allow_session = session.session_id.clone();
                        let deny_session = session.session_id.clone();
                        let allow_request = input.request_id.clone();
                        let deny_request = input.request_id.clone();
                        let question = input.kind == InputKind::Question;
                        let kind = if question { "Question" } else { "Approval" };
                        // One row, as in the sidebar: avatar · name · kind ·
                        // open (lot E). An approval keeps what it asks under
                        // the row: it is decided here, never blind.
                        super::surface::row_frame()
                            .id(("approval-toast", ix))
                            .debug_selector(move || format!("approval-toast-{ix}"))
                            .role(Role::Status)
                            .child(
                                div()
                                    .id(("approval-toast-open", ix))
                                    .debug_selector(move || format!("approval-toast-open-{ix}"))
                                    .role(Role::Button)
                                    .aria_label(format!("{}: {kind}. Open", session.title))
                                    .cursor_pointer()
                                    .h(px(ROW))
                                    .pl(px(geometry::ROW_PADDING_X))
                                    .pr(px(ROW_PAD_RIGHT))
                                    .flex()
                                    .items_center()
                                    .gap(px(geometry::ROW_PADDING_X))
                                    .hover(|s| s.bg(content(0.05)))
                                    .on_click(cx.listener(move |_, _, _, cx| {
                                        cx.emit(Action::OpenSession {
                                            session_id: open_id.clone(),
                                        })
                                    }))
                                    .child(match &session.mono {
                                        Some((mascot, color)) => crate::monos::avatar::avatar(
                                            mascot,
                                            *color,
                                            "needs-you",
                                            16.,
                                            true,
                                        ),
                                        None => {
                                            provider_icon(&session.provider, 16.).into_any_element()
                                        }
                                    })
                                    .child(
                                        div()
                                            .min_w_0()
                                            .flex_1()
                                            .truncate()
                                            .text_size(px(13.))
                                            .font_weight(gpui::FontWeight::MEDIUM)
                                            .child(session.title.clone()),
                                    )
                                    .child(
                                        div()
                                            .flex_shrink_0()
                                            .flex()
                                            .items_center()
                                            .gap_1()
                                            .text_size(px(11.))
                                            .text_color(crate::theme::legible(gpui::rgb(0xffb900)))
                                            .child(icon("circle-alert", 14.).text_color(
                                                crate::theme::legible(gpui::rgb(0xffb900)),
                                            ))
                                            .child(kind),
                                    )
                                    .child(
                                        div()
                                            .size(px(geometry::ICON_BUTTON))
                                            .flex_shrink_0()
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .text_color(content(0.5))
                                            .child(icon("chevron-right", geometry::ICON)),
                                    ),
                            )
                            .when(!question, |card| {
                                card.child(
                                    div()
                                        .px(px(geometry::ROW_PADDING_X))
                                        .pb(px(geometry::ROW_PADDING_X))
                                        .text_size(px(12.))
                                        .line_height(px(19.5))
                                        .line_clamp(3)
                                        .text_color(content(0.7))
                                        .child(input.label.clone()),
                                )
                            })
                            .when(!question, |card| {
                                card.child(
                                    div()
                                        .flex()
                                        .gap_2()
                                        .border_t_1()
                                        .border_color(content(0.1))
                                        .px(px(geometry::ROW_PADDING_X))
                                        .py(px(geometry::ROW_PADDING_X))
                                        .child(
                                            keyboard_control(
                                                div().id(("approval-toast-allow", ix)),
                                            )
                                            .role(Role::Button)
                                            .aria_label("Allow")
                                            .cursor_pointer()
                                            .flex_1()
                                            .rounded_control()
                                            .px(px(10.))
                                            .py_1()
                                            .text_center()
                                            .text_size(px(11.))
                                            .bg(content(1.))
                                            .text_color({
                                                let mut color = pane_fill();
                                                color.a = 1.;
                                                color
                                            })
                                            .hover(|s| s.bg(content(0.8)))
                                            .child("Allow")
                                            .on_click(
                                                cx.listener(move |_, _, _, cx| {
                                                    cx.emit(Action::Decide {
                                                        session_id: allow_session.clone(),
                                                        request_id: allow_request.clone(),
                                                        decision: Decision::Allow,
                                                    })
                                                }),
                                            ),
                                        )
                                        .child(
                                            keyboard_control(div().id(("approval-toast-deny", ix)))
                                                .role(Role::Button)
                                                .aria_label("Deny")
                                                .cursor_pointer()
                                                .flex_1()
                                                .rounded_control()
                                                .px(px(10.))
                                                .py_1()
                                                .text_center()
                                                .text_size(px(11.))
                                                .bg(content(0.1))
                                                .text_color(content(0.7))
                                                .hover(|s| s.bg(content(0.2)))
                                                .child("Deny")
                                                .on_click(cx.listener(move |_, _, _, cx| {
                                                    cx.emit(Action::Decide {
                                                        session_id: deny_session.clone(),
                                                        request_id: deny_request.clone(),
                                                        decision: Decision::Deny,
                                                    })
                                                })),
                                        ),
                                )
                            })
                    }),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn waiting(kind: InputKind, label: &str) -> SessionInputs {
        SessionInputs {
            session_id: "1".into(),
            title: "Audit".into(),
            provider: "claude".into(),
            harness: "Claude Code".into(),
            pending: vec![PendingInput {
                request_id: "r".into(),
                kind,
                label: label.into(),
            }],
            inbox_ask: false,
            orchestration_worker: false,
            conversation_focused: false,
            on_screen: false,
            mono: None,
        }
    }

    #[gpui::test]
    fn a_question_reminder_is_one_row(cx: &mut gpui::TestAppContext) {
        let (notices, cx) = cx.add_window_view(|_, _| ApprovalNotices::default());
        let question = waiting(InputKind::Question, "The agent has a question");
        notices.update(cx, |n, cx| n.sync(&[question], |_, _| true, cx));
        cx.run_until_parked();
        let card = cx.debug_bounds("approval-toast-0").unwrap();
        let row = cx.debug_bounds("approval-toast-open-0").unwrap();
        assert_eq!(row.size.height, px(ROW));
        // Avatar · name · « Question » · open, and nothing under it.
        assert_eq!(card.size.height, px(ROW + 2. * geometry::HAIRLINE));
        // An approval keeps what it asks and its buttons under the row.
        let approval = waiting(InputKind::Approval, "Run a command?");
        notices.update(cx, |n, cx| n.sync(&[approval], |_, _| true, cx));
        cx.run_until_parked();
        let card = cx.debug_bounds("approval-toast-0").unwrap();
        assert!(card.size.height > px(ROW + 2. * geometry::HAIRLINE));
    }
}
