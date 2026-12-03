//! Permission requests use the queued-message shelf and its upward reveal.
use super::*;
use gpui::{App, FocusHandle};
use std::cell::RefCell;

#[derive(Default)]
pub(super) struct State {
    current: RefCell<Option<String>>,
    motion: composer_shelf::Motion,
    /// The card, which takes the keyboard when a request arrives (QA audit
    /// B2), as a question card does.
    focus: RefCell<Option<FocusHandle>>,
}

impl State {
    /// Whether `id` is a request not shown before.
    fn sync(&self, id: Option<&str>, animate: bool) -> bool {
        let mut current = self.current.borrow_mut();
        let mut arrived = false;
        if current.as_deref() != id {
            *current = id.map(str::to_owned);
            if let Some(id) = id {
                self.motion.insert(id, true, animate);
                arrived = true;
            }
        }
        self.motion.retain(id.into_iter(), animate);
        arrived
    }
    fn focus(&self, cx: &mut App) -> FocusHandle {
        self.focus
            .borrow_mut()
            .get_or_insert_with(|| cx.focus_handle())
            .clone()
    }
}

/// How long after a keystroke the user counts as typing.
const TYPING: std::time::Duration = std::time::Duration::from_secs(2);
use crate::typing::{ANSWER_KEYS, ANSWER_KEYSHORTCUTS, ANSWER_LABEL};
#[cfg(target_os = "macos")]
const ALLOW_KEYS: &str = "Command-Return";
#[cfg(not(target_os = "macos"))]
const ALLOW_KEYS: &str = "Control-Return";

impl Conversation {
    /// Whether the user is writing in the composer: it has the keyboard and
    /// a draft, or a keystroke changed it in the last `TYPING`.
    fn typing(&self, window: &Window, cx: &App) -> bool {
        self.input.focus_handle(cx).is_focused(window)
            && (self.draft_has_value || self.typed_at.is_some_and(|at| at.elapsed() < TYPING))
    }

    /// Puts the keyboard on what the agent asks, a question or a permission
    /// request, when the user comes to it from the waiting signal. Whether
    /// there was one.
    pub(crate) fn focus_pending_request(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if let Some((card, _)) = self.questions.front() {
            let focus = card.focus_handle(cx);
            window.focus(&focus, cx);
            return true;
        }
        if !self.approvals.is_empty() {
            let focus = self.approval_ui.focus(cx);
            window.focus(&focus, cx);
            return true;
        }
        false
    }

    pub(super) fn approval_shelf(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let width = self.composer_anchor.get().map(|bounds| bounds.size.width);
        let focus = self.approval_ui.focus(cx);
        let had_focus = focus.contains_focused(window, cx);
        let arrived = self.approval_ui.sync(
            self.approvals.front().map(|approval| approval.id.as_str()),
            !cx.reduce_motion() && width.is_some(),
        );
        let Some(approval) = self.approvals.front() else {
            // Answered: the keyboard goes back to the composer.
            if had_focus {
                let composer = self.input.focus_handle(cx);
                window.defer(cx, move |window, cx| window.focus(&composer, cx));
            }
            return div().into_any_element();
        };
        if arrived {
            if self.typing(window, cx) || crate::typing::busy(window, cx) {
                // Typing, here or anywhere in the window (another session,
                // the terminal, a note, a search): the keyboard stays where
                // it is, so no keystroke is lost and no Esc denies unread
                // (QA N1, D1). It is said, with the way to it.
                crate::a11y::announce(&format!(
                    "{} Press {ANSWER_KEYS} to answer.",
                    approval.title
                ));
                crate::typing::waits(cx.weak_entity(), cx);
            } else {
                // The request takes the keyboard: Tab between its answers,
                // Esc denies, Cmd-Return (Ctrl-Return) allows once.
                let focus = focus.clone();
                window.defer(cx, move |window, cx| window.focus(&focus, cx));
            }
        }
        let mut ink = shell_fill();
        ink.a = 1.;
        let deny_id = approval.id.clone();
        let session_id = approval.id.clone();
        let allow_id = approval.id.clone();
        let actions = div()
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap(px(6.))
            .child(
                approval_button("approval-deny", "Deny")
                    .text_color(content(0.5))
                    .hover(|s| s.bg(content(0.08)).text_color(content(0.9)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.decide_notification_request(&deny_id, Decision::Deny, cx);
                    })),
            )
            .when(approval.can_remember, |d| {
                d.child(
                    approval_button("approval-session", "Allow for this session")
                        .bg(content(0.06))
                        .hover(|s| s.bg(content(0.1)))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.decide_notification_request(&session_id, Decision::Session, cx);
                        })),
                )
            })
            .child(
                approval_button("approval-allow", "Allow once")
                    .bg(content(1.))
                    .text_color(ink)
                    .font_weight(gpui::FontWeight::MEDIUM)
                    .hover(move |s| s.bg(content(0.85)).text_color(ink))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.decide_notification_request(&allow_id, Decision::Allow, cx);
                    })),
            );
        // The question and its answers share one row; any detail follows below.
        let keys_id = approval.id.clone();
        let card = composer_shelf::card("approval-request", self.classic_layout)
            .track_focus(&focus)
            .role(Role::Group)
            .aria_label(approval.title.clone())
            .aria_keyshortcuts(ANSWER_KEYSHORTCUTS)
            .aria_description(format!(
                "Esc denies. {ALLOW_KEYS} allows once. {ANSWER_KEYS} comes here."
            ))
            .on_key_down(cx.listener(move |this, event: &gpui::KeyDownEvent, _, cx| {
                let stroke = &event.keystroke;
                let command = stroke.modifiers.platform || stroke.modifiers.control;
                let decision = match stroke.key.as_str() {
                    "escape" if !stroke.modifiers.modified() => Decision::Deny,
                    "enter" if command => Decision::Allow,
                    _ => return,
                };
                cx.stop_propagation();
                this.decide_notification_request(&keys_id, decision, cx);
            }))
            .child(
                div()
                    .debug_selector(|| "approval-header".into())
                    .min_h(px(32.))
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .child(
                        icon("square-lock", 14.)
                            .text_color(crate::theme::legible(gpui::rgb(0xfbbf24))),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .flex_1()
                            .py_1()
                            .text_color(content(0.75))
                            .child(approval.title.clone()),
                    )
                    // The way to it, shown while the keyboard is elsewhere
                    // (QA D2): VoiceOver already says it.
                    .when(!had_focus, |d| {
                        d.child(
                            div()
                                .debug_selector(|| "approval-keys".into())
                                .flex_shrink_0()
                                .text_size(px(11.))
                                .text_color(content(0.5))
                                .child(ANSWER_LABEL),
                        )
                    })
                    .child(actions),
            )
            .when(!approval.detail.is_empty(), |card| {
                card.child(
                    div()
                        .id("approval-detail")
                        .role(Role::Label)
                        .aria_label(approval.detail.clone())
                        .border_t_1()
                        .border_color(content(0.05))
                        .py_1()
                        .max_h(px(180.))
                        .overflow_y_scroll()
                        .font_family(crate::fonts::mono())
                        .text_size(px(12.))
                        .line_height(px(18.))
                        .text_color(content(0.75))
                        .child(approval.detail.clone()),
                )
            });
        let card_width = (width.unwrap_or_default() - px(16.)).max(px(0.));
        composer_shelf::shelf("approval-shelf")
            .debug_selector(|| "approval-shelf".into())
            .child(self.approval_ui.motion.card(card, card_width, window))
            .into_any_element()
    }
}

#[cfg(test)]
impl Conversation {
    /// Makes the agent wait on a permission request, for tests elsewhere.
    pub(crate) fn wait_on_test_approval(&mut self, cx: &mut Context<Self>) {
        self.approvals.push_back(Approval {
            id: "test-approval".into(),
            title: "Run a command?".into(),
            detail: String::new(),
            can_remember: false,
        });
        cx.notify();
    }
    /// Whether the permission request has the keyboard, for tests elsewhere.
    pub(crate) fn approval_has_focus(&self, window: &Window, cx: &App) -> bool {
        self.approval_ui
            .focus
            .borrow()
            .as_ref()
            .is_some_and(|focus| focus.contains_focused(window, cx))
    }
}

fn approval_button(id: &'static str, label: &'static str) -> gpui::Stateful<gpui::Div> {
    keyboard_control(div().id(id))
        .debug_selector(move || id.into())
        .role(Role::Button)
        .aria_label(label)
        .cursor_pointer()
        .flex_shrink_0()
        .h(px(26.))
        .px(px(10.))
        .rounded_control()
        .flex()
        .items_center()
        .text_size(px(12.))
        .child(label)
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{TestAppContext, VisualTestContext, WindowHandle};
    use solar_core::store::Store;
    use std::{sync::Mutex, time::Duration};

    fn conversation(cx: &mut TestAppContext) -> WindowHandle<Conversation> {
        let store = Store::open(Path::new(":memory:")).unwrap();
        let summary = store.create("codex", "/tmp").unwrap();
        cx.update(|cx| {
            input::bind(cx);
            cx.set_global(crate::settings::Preferences {
                composer_mascot: false,
                follow_up: "queue".into(),
                ..Default::default()
            });
            cx.open_window(Default::default(), |_, cx| {
                cx.new(|cx| {
                    let mut view = Conversation::new(summary, Arc::new(Mutex::new(store)), cx);
                    view.loaded = true;
                    view.summary.has_messages = true;
                    view.busy = true;
                    view.follow_ups.state.paused = true;
                    view
                })
            })
            .unwrap()
        })
    }

    fn request(id: &str, can_remember: bool) -> Approval {
        Approval {
            id: id.into(),
            title: "Run a command?".into(),
            detail: "git status --short".into(),
            can_remember,
        }
    }

    #[gpui::test]
    fn a_permission_request_takes_the_keyboard_and_answers_esc_and_command_return(
        cx: &mut TestAppContext,
    ) {
        let window = conversation(cx);
        let visual = &mut VisualTestContext::from_window(window.into(), cx);
        visual.refresh().unwrap();
        window
            .update(visual, |view, _, cx| {
                view.approvals.push_back(request("r1", true));
                cx.notify();
            })
            .unwrap();
        visual.refresh().unwrap();
        visual.run_until_parked();
        window
            .update(visual, |view, w, cx| {
                assert!(
                    view.approval_ui.focus(cx).is_focused(w),
                    "the card has the keyboard"
                );
            })
            .unwrap();
        // Esc denies and Cmd-Return allows once: the provider hears which
        // (QA n4).
        let (send, receive) = std::sync::mpsc::channel();
        window
            .update(visual, |view, _, cx| {
                view.controls = Some(send);
                view.approvals.push_back(request("r2", true));
                cx.notify();
            })
            .unwrap();
        for (keys, id) in [("escape", "r1"), ("secondary-enter", "r2")] {
            visual.simulate_keystrokes(keys);
            visual.refresh().unwrap();
            visual.run_until_parked();
            let control = receive.try_recv().expect(keys);
            assert_eq!(control.id, id, "{keys}");
            assert!(
                matches!(
                    (keys, control.decision),
                    ("escape", Decision::Deny) | ("secondary-enter", Decision::Allow)
                ),
                "{keys}"
            );
            assert!(receive.try_recv().is_err());
            // The next request takes the keyboard in turn.
            if id == "r1" {
                window
                    .update(visual, |view, w, cx| {
                        assert!(view.approval_ui.focus(cx).is_focused(w))
                    })
                    .unwrap();
            }
        }
        // Answered, the keyboard goes back to the composer.
        window
            .update(visual, |view, _, cx| {
                view.approvals.clear();
                cx.notify();
            })
            .unwrap();
        visual.refresh().unwrap();
        visual.run_until_parked();
        window
            .update(visual, |view, w, cx| {
                assert!(
                    view.input.focus_handle(cx).is_focused(w),
                    "back to the composer"
                );
            })
            .unwrap();
    }

    /// Two sessions side by side in one window.
    struct Pair {
        left: Entity<Conversation>,
        right: Entity<Conversation>,
    }
    impl Render for Pair {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .size_full()
                .flex()
                .child(div().flex_1().h_full().child(self.left.clone()))
                .child(div().flex_1().h_full().child(self.right.clone()))
        }
    }

    #[gpui::test]
    fn a_request_never_takes_the_keyboard_from_typing_elsewhere_in_the_window(
        cx: &mut TestAppContext,
    ) {
        // QA D1: typing in the session beside it (or the terminal, a note, a
        // search) keeps the keyboard; so does a key pressed less than 2 s ago.
        let store = Arc::new(Mutex::new(Store::open(Path::new(":memory:")).unwrap()));
        let window = cx.update(|cx| {
            input::bind(cx);
            crate::typing::init(cx);
            cx.set_global(crate::settings::Preferences {
                composer_mascot: false,
                follow_up: "queue".into(),
                ..Default::default()
            });
            cx.open_window(Default::default(), |_, cx| {
                let mut side = || {
                    let summary = store.lock().unwrap().create("codex", "/tmp").unwrap();
                    cx.new(|cx| {
                        let mut view = Conversation::new(summary, store.clone(), cx);
                        view.loaded = true;
                        view.summary.has_messages = true;
                        view.busy = true;
                        view.follow_ups.state.paused = true;
                        view
                    })
                };
                let (left, right) = (side(), side());
                cx.new(|_| Pair { left, right })
            })
            .unwrap()
        });
        let (left, right) = window
            .update(cx, |pair, _, _| (pair.left.clone(), pair.right.clone()))
            .unwrap();
        let visual = &mut VisualTestContext::from_window(window.into(), cx);
        visual.refresh().unwrap();
        window
            .update(visual, |_, w, cx| {
                w.focus(&left.read(cx).input.focus_handle(cx), cx)
            })
            .unwrap();
        visual.simulate_input("Fix the");
        visual.run_until_parked();
        crate::a11y::take_spoken();
        let (send, receive) = std::sync::mpsc::channel();
        right.update(visual, |view, cx| {
            view.controls = Some(send);
            view.approvals.push_back(request("r1", true));
            cx.notify();
        });
        visual.refresh().unwrap();
        visual.run_until_parked();
        window
            .update(visual, |_, w, cx| {
                assert!(
                    left.read(cx).input.focus_handle(cx).is_focused(w),
                    "the session beside keeps the keyboard"
                );
                assert!(!right.read(cx).approval_has_focus(w, cx));
            })
            .unwrap();
        assert_eq!(
            crate::a11y::take_spoken(),
            [format!("Run a command? Press {ANSWER_KEYS} to answer.")]
        );
        assert!(
            visual.debug_bounds("approval-keys").is_some(),
            "the card shows its keys while the keyboard is elsewhere"
        );
        visual.simulate_input(" bug");
        visual.simulate_keystrokes("escape");
        visual.run_until_parked();
        assert!(receive.try_recv().is_err(), "Esc beside it denies nothing");
        left.update(visual, |view, cx| {
            assert!(view.input.read(cx).content.contains("Fix the bug"));
        });
        // ⇧⌘E from the other session goes to the request; there Esc denies.
        window
            .update(visual, |_, w, cx| {
                assert!(crate::typing::answer_newest(w, cx));
            })
            .unwrap();
        visual.run_until_parked();
        window
            .update(visual, |_, w, cx| {
                assert!(right.read(cx).approval_has_focus(w, cx));
            })
            .unwrap();
        visual.simulate_keystrokes("escape");
        visual.run_until_parked();
        assert!(matches!(
            receive.try_recv().unwrap().decision,
            Decision::Deny
        ));
        // No field has the keyboard, but a key was just pressed: the next
        // request waits too.
        window.update(visual, |_, w, cx| w.blur(cx)).unwrap();
        visual.simulate_keystrokes("x");
        left.update(visual, |view, cx| {
            view.approvals.push_back(request("r2", true));
            cx.notify();
        });
        visual.refresh().unwrap();
        visual.run_until_parked();
        window
            .update(visual, |_, w, cx| {
                assert!(
                    !left.read(cx).approval_has_focus(w, cx),
                    "a key was just pressed"
                );
                assert!(w.focused(cx).is_none());
            })
            .unwrap();
    }

    #[gpui::test]
    fn a_request_arriving_while_the_user_types_is_said_and_reached_with_its_keys(
        cx: &mut TestAppContext,
    ) {
        // QA N1 (DC D1): no keystroke lost, no Esc that denies unread.
        let window = conversation(cx);
        cx.update(|cx| {
            cx.bind_keys([gpui::KeyBinding::new(
                "secondary-shift-e",
                crate::shell::AnswerRequest,
                None,
            )])
        });
        let visual = &mut VisualTestContext::from_window(window.into(), cx);
        visual.refresh().unwrap();
        window
            .update(visual, |view, w, cx| {
                w.focus(&view.input.focus_handle(cx), cx)
            })
            .unwrap();
        visual.simulate_input("Fix the");
        visual.run_until_parked();
        crate::a11y::take_spoken();
        let (send, receive) = std::sync::mpsc::channel();
        window
            .update(visual, |view, _, cx| {
                view.controls = Some(send);
                view.approvals.push_back(request("r1", true));
                cx.notify();
            })
            .unwrap();
        visual.refresh().unwrap();
        visual.run_until_parked();
        window
            .update(visual, |view, w, cx| {
                assert!(view.input.focus_handle(cx).is_focused(w), "still typing");
                assert!(!view.approval_ui.focus(cx).is_focused(w));
            })
            .unwrap();
        assert_eq!(
            crate::a11y::take_spoken(),
            [format!("Run a command? Press {ANSWER_KEYS} to answer.")]
        );
        visual.simulate_input(" bug");
        visual.simulate_keystrokes("escape");
        visual.run_until_parked();
        assert!(
            receive.try_recv().is_err(),
            "Esc in the composer denies nothing"
        );
        window
            .update(visual, |view, _, cx| {
                assert_eq!(view.approvals.len(), 1);
                assert!(view.input.read(cx).content.contains("Fix the bug"));
            })
            .unwrap();
        // ⇧⌘E goes to it; there Esc denies.
        visual.simulate_keystrokes("secondary-shift-e");
        visual.run_until_parked();
        window
            .update(visual, |view, w, cx| {
                assert!(view.approval_ui.focus(cx).is_focused(w))
            })
            .unwrap();
        visual.simulate_keystrokes("escape");
        visual.run_until_parked();
        assert!(matches!(
            receive.try_recv().unwrap().decision,
            Decision::Deny
        ));
    }

    #[gpui::test]
    fn approval_shelf_slides_up_without_moving_the_composer_or_replaying_on_redraw(
        cx: &mut TestAppContext,
    ) {
        let window = conversation(cx);
        let visual = &mut VisualTestContext::from_window(window.into(), cx);
        visual.refresh().unwrap();
        let input = visual.debug_bounds("composer-box").unwrap();
        for queued in [false, true] {
            window
                .update(visual, |view, _, cx| {
                    view.approvals.clear();
                    if queued {
                        view.enqueue_follow_up("A queued follow-up".into(), None, cx);
                        view.follow_ups.motion.elapsed(Duration::from_secs(1));
                    }
                    cx.notify();
                })
                .unwrap();
            visual.refresh().unwrap();
            window
                .update(visual, |view, _, cx| {
                    view.approvals
                        .push_back(request(if queued { "second" } else { "first" }, true));
                    cx.notify();
                })
                .unwrap();
            visual.refresh().unwrap();
            // The slide's clock is frozen: a loaded runner (macOS CI) once
            // let a real frame pass between these renders.
            window
                .update(visual, |view, _, cx| {
                    view.approval_ui.motion.freeze_elapsed(Duration::ZERO);
                    cx.notify();
                })
                .unwrap();
            visual.refresh().unwrap();
            let start = visual.debug_bounds("approval-shelf").unwrap();
            assert!((start.top() - input.top()).abs() < px(1.));
            assert_eq!(visual.debug_bounds("composer-box").unwrap(), input);

            window
                .update(visual, |view, _, cx| {
                    view.approval_ui
                        .motion
                        .freeze_elapsed(Duration::from_millis(40));
                    cx.notify();
                })
                .unwrap();
            visual.refresh().unwrap();
            let middle = visual.debug_bounds("approval-shelf").unwrap();
            assert!(middle.top() < start.top() - px(5.));
            assert_eq!(visual.debug_bounds("composer-box").unwrap(), input);

            window
                .update(visual, |view, _, cx| {
                    view.approval_ui.motion.elapsed(Duration::from_secs(1));
                    cx.notify();
                })
                .unwrap();
            visual.refresh().unwrap();
            let settled = visual.debug_bounds("approval-shelf").unwrap();
            assert!(settled.top() < middle.top() - px(5.));
            assert_eq!(settled.bottom(), input.top());
            assert_eq!(visual.debug_bounds("composer-box").unwrap(), input);
            window.update(visual, |_, _, cx| cx.notify()).unwrap();
            visual.refresh().unwrap();
            assert_eq!(visual.debug_bounds("approval-shelf").unwrap(), settled);
        }
        visual.update(|_, cx| cx.set_reduce_motion(true));
        window
            .update(visual, |view, _, cx| {
                view.approvals.clear();
                view.approvals.push_back(request("reduced-motion", true));
                cx.notify();
            })
            .unwrap();
        visual.refresh().unwrap();
        assert!(visual.debug_bounds("approval-shelf").unwrap().size.height > px(60.));
        assert_eq!(visual.debug_bounds("composer-box").unwrap(), input);
    }

    #[gpui::test]
    fn approval_shelf_buttons_resolve_each_request_with_the_selected_decision(
        cx: &mut TestAppContext,
    ) {
        let window = conversation(cx);
        cx.update(|cx| cx.set_reduce_motion(true));
        let (send, receive) = std::sync::mpsc::channel();
        window
            .update(cx, |view, _, cx| {
                view.controls = Some(send);
                view.approvals.extend([
                    request("once", true),
                    request("session", true),
                    request("denied", false),
                ]);
                cx.notify();
            })
            .unwrap();
        let visual = &mut VisualTestContext::from_window(window.into(), cx);
        visual.refresh().unwrap();
        let header = visual.debug_bounds("approval-header").unwrap();
        for button in ["approval-deny", "approval-session", "approval-allow"] {
            let bounds = visual.debug_bounds(button).unwrap();
            assert!(
                bounds.top() >= header.top() && bounds.bottom() <= header.bottom(),
                "{button} shares the title row"
            );
        }
        for (button, id) in [
            ("approval-allow", "once"),
            ("approval-session", "session"),
            ("approval-deny", "denied"),
        ] {
            if id == "denied" {
                assert!(visual.debug_bounds("approval-session").is_none());
            }
            let bounds = visual.debug_bounds(button).unwrap();
            visual.simulate_click(bounds.center(), Default::default());
            visual.refresh().unwrap();
            let control = receive.try_recv().unwrap();
            assert_eq!(control.id, id);
            assert!(matches!(
                (id, control.decision),
                ("once", Decision::Allow)
                    | ("session", Decision::Session)
                    | ("denied", Decision::Deny)
            ));
            assert!(receive.try_recv().is_err());
        }
        assert!(visual.debug_bounds("approval-shelf").is_none());
        window
            .read_with(visual, |view, _| assert!(view.approvals.is_empty()))
            .unwrap();
    }
}
