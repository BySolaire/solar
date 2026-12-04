//! The Monos in the Focused layout's folded sidebar (Solar, see
//! `shell::focused_rail`): the open sidebar's Monos section without its
//! words. A rule takes the "Monos" heading's 28 pt, and each Mono keeps its
//! 32 pt row, so every avatar stays where it was with the sidebar open.
use super::*;

/// How long the pointer rests on a rail button before its name shows.
pub(crate) const RAIL_TIP_DELAY: std::time::Duration = std::time::Duration::from_millis(400);
/// From the hovered 32 pt button's edge to the tip: to the rail's 56 pt
/// edge (12 pt), then 6 pt beyond its rule, so the tip never covers another
/// icon (Direction créative, 2026-11-29).
pub(crate) const RAIL_TIP_GAP: f32 = 18.;

/// A rail button's name, right of the rail, centred on the button.
pub(crate) fn rail_tip(id: &'static str, anchor: &AnchorSlot, label: SharedString) -> AnyElement {
    popover(id, Anchor::Slot(anchor.clone()))
        .side(crate::popover::Side::Right)
        .align(crate::popover::Align::Center)
        .gap(RAIL_TIP_GAP)
        .without_animation()
        .allow_outside_press()
        .child(
            div()
                .id(id)
                .debug_selector(move || id.into())
                .role(Role::Tooltip)
                .px_2()
                .py_1()
                .rounded_control()
                .bg(pane_fill())
                .border_1()
                .border_color(content(0.15))
                .whitespace_nowrap()
                .text_size(px(12.))
                .text_color(content(1.))
                .child(label),
        )
        .into_any_element()
}

impl Monos {
    /// The Monos working on `project`, as the folded sidebar shows them;
    /// nothing when there are none or Monos are off.
    pub(crate) fn icon_rail(
        &mut self,
        project: &str,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !self.prefs.monos {
            return None;
        }
        // As for the navigation's buttons: after a key, the focused Mono is
        // named at once; after the pointer moves, the one it rests on.
        let tip = if window.last_input_was_keyboard() {
            let focused = self
                .icon_rail_focus
                .iter()
                .find(|(_, focus)| focus.is_focused(window))
                .map(|(id, _)| id.clone());
            if focused != self.icon_rail_tip_dismissed {
                self.icon_rail_tip_dismissed = None;
            }
            focused.filter(|id| self.icon_rail_tip_dismissed.as_ref() != Some(id))
        } else {
            self.icon_rail_tip.clone()
        };
        let roster: Vec<_> = self
            .roster
            .monos
            .iter()
            .filter(|m| m.works_on(project))
            .cloned()
            .collect();
        if roster.is_empty() {
            return None;
        }
        Some(
            div()
                // The open section's `px-2 pb-3`, heading and rows.
                .w_full()
                .pb_3()
                .flex()
                .flex_col()
                .items_center()
                // Esc closes the tip without moving focus (WCAG 1.4.13).
                // (Esc is the workspace's DismissMenu: an open tip goes first.)
                .on_action({
                    let shown = tip.clone();
                    cx.listener(move |this, _: &crate::shell::DismissMenu, _, cx| {
                        if let Some(id) = shown.clone() {
                            this.icon_rail_tip_dismissed = Some(id);
                            this.icon_rail_tip = None;
                            cx.notify();
                        } else {
                            cx.propagate();
                        }
                    })
                })
                .child(
                    div()
                        .h(px(28.))
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .child(div().w(px(24.)).h(px(1.)).bg(content(0.08))),
                )
                .children(roster.into_iter().map(|mono| {
                    let active = self.active.as_deref() == Some(&mono.id);
                    let state = self
                        .chats
                        .get(&mono.id)
                        .map(|v| v.read(cx).mono_status())
                        .unwrap_or("idle");
                    let name: SharedString = mono.label().into();
                    let waiting = state == "needs-you";
                    let id = mono.id.clone();
                    let context = mono.id.clone();
                    let tile_group: SharedString = format!("rail-tile-{id}").into();
                    let focus = self
                        .icon_rail_focus
                        .entry(mono.id.clone())
                        .or_insert_with(|| cx.focus_handle().tab_stop(true))
                        .clone();
                    div()
                        .id(SharedString::from(format!("focused-rail-mono-{id}")))
                        .debug_selector({
                            let id = id.clone();
                            move || format!("focused-rail-mono-{id}")
                        })
                        // A tab stop after the navigation, as in the open
                        // sidebar; Enter and Space open the Mono.
                        .track_focus(&focus)
                        .tab_stop(true)
                        .role(Role::Button)
                        .aria_label(format!("{name}, {}", spoken_status(state)))
                        .aria_selected(active)
                        .when(tip.as_deref() == Some(id.as_str()), |d| {
                            d.child(self.icon_rail_anchor.probe())
                        })
                        .on_hover({
                            let id = id.clone();
                            cx.listener(move |this, hovered: &bool, _, cx| {
                                this.hover_icon_rail(&id, *hovered, cx)
                            })
                        })
                        .cursor_pointer()
                        .group(tile_group.clone())
                        // One tile for every Mono; waiting adds a badge on the
                        // avatar's corner, as in the open sidebar (lot E, N1).
                        .size(px(geometry::RAIL_TILE))
                        .flex_shrink_0()
                        .rounded_row()
                        .flex()
                        .items_center()
                        .justify_center()
                        .when(active, |d| d.bg(content(0.1)))
                        .when(!active, |d| d.hover(|s| s.bg(content(0.08))))
                        .border_1()
                        .border_color(gpui::transparent_black())
                        .focus_visible(|s| s.border_color(content(0.55)))
                        .child(
                            div()
                                .size(px(16.))
                                .relative()
                                .child(self.list_avatar(&mono, state, 16.))
                                .when(waiting, |d| {
                                    d.child(
                                        avatar::waiting_badge(avatar::BadgeCutout {
                                            base: crate::theme::sidebar_backdrop(),
                                            tint: active.then(|| content(0.1)),
                                            hover: (!active)
                                                .then(|| (tile_group.clone(), content(0.08))),
                                        })
                                        .debug_selector(|| "rail-waiting-badge".into()),
                                    )
                                }),
                        )
                        .on_click(
                            cx.listener(move |this, _, w, cx| this.open_to_request(&id, w, cx)),
                        )
                        .on_mouse_down(
                            MouseButton::Right,
                            cx.listener(move |this, event: &gpui::MouseDownEvent, w, cx| {
                                this.open_options(&context, Some(event.position), w, cx)
                            }),
                        )
                }))
                .children(tip.as_ref().and_then(|id| {
                    let waiting = self
                        .chats
                        .get(id)
                        .is_some_and(|chat| chat.read(cx).mono_status() == "needs-you");
                    // The name stays: two waiting Monos must not read the
                    // same (QA n2, DC D3).
                    let label = self.roster.get(id)?.label();
                    let name = if waiting { waiting_tip(&label) } else { label };
                    Some(rail_tip(
                        "focused-rail-mono-tip",
                        &self.icon_rail_anchor,
                        name.into(),
                    ))
                }))
                // The open section owns the Monos menu and dialog; folded,
                // the rail paints them (the Mono view does while it is open).
                .when(self.current().is_none(), |d| {
                    d.children(self.options_surface(cx))
                        .children(self.background_modal())
                })
                .into_any_element(),
        )
    }

    /// Shows a Mono's name once the pointer has rested on its rail button.
    fn hover_icon_rail(&mut self, id: &str, hovered: bool, cx: &mut Context<Self>) {
        if !hovered {
            if self.icon_rail_hover.as_deref() == Some(id) {
                self.icon_rail_hover = None;
                if self.icon_rail_tip.take().is_some() {
                    cx.notify();
                }
            }
            return;
        }
        self.icon_rail_hover = Some(id.to_string());
        let id = id.to_string();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(RAIL_TIP_DELAY).await;
            let _ = this.update(cx, |this, cx| {
                if this.icon_rail_hover.as_deref() == Some(id.as_str()) {
                    this.icon_rail_tip = Some(id);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Tells the screen reader when a Mono starts working, finishes or
    /// waits for an answer (QA audit B1): once per change, without moving
    /// focus, never per streamed word. A Mono first seen is not announced.
    pub(super) fn announce_status(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(chat) = self.chats.get(id) else {
            return;
        };
        let status = status_key(chat.read(cx).mono_status());
        let Some(previous) = self.announced.insert(id.to_string(), status) else {
            return;
        };
        if previous == status {
            return;
        }
        let Some(name) = self.roster.get(id).map(|mono| mono.label()) else {
            return;
        };
        if previous == "needs-you" {
            crate::a11y::stop_waiting(&name, cx);
        }
        let text = match status {
            // Several Monos waiting together are heard once.
            "needs-you" => return crate::a11y::announce_waiting(name, true, cx),
            "working" if previous == "idle" => format!("{name} is working"),
            "idle" if previous == "working" => {
                let files = chat
                    .read(cx)
                    .review
                    .read(cx)
                    .totals()
                    .map_or(0, |(files, _, _)| files);
                crate::a11y::finished_text(&name, files)
            }
            _ => return,
        };
        crate::a11y::announce(&text);
    }
}

/// A Mono's status as `announce_status` keeps it.
pub(super) fn status_key(status: &str) -> &'static str {
    match status {
        "needs-you" => "needs-you",
        "working" => "working",
        _ => "idle",
    }
}

/// A Mono's status as VoiceOver says it.
pub(crate) fn spoken_status(status: &str) -> &'static str {
    match status {
        "needs-you" => "waiting for your input",
        "working" => "working",
        _ => "idle",
    }
}

impl Monos {
    /// Opens the Mono and, when it waits for an answer, puts the keyboard
    /// on its question or permission request (the waiting signal's click or
    /// Return).
    pub(crate) fn open_to_request(
        &mut self,
        id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open(id, window, cx);
        let waiting = self
            .chats
            .get(id)
            .filter(|chat| chat.read(cx).mono_status() == "needs-you")
            .cloned();
        if let Some(chat) = waiting {
            window.defer(cx, move |window, cx| {
                chat.update(cx, |chat, cx| chat.focus_pending_request(window, cx));
            });
        }
    }
}

/// A waiting Mono's tip in the folded sidebar: "MonoGhost — Waiting for your
/// input".
pub(crate) fn waiting_tip(name: &str) -> String {
    format!("{name} — Waiting for your input")
}
