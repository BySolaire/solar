//! The Focused layout's folded sidebar as a column of icons (Solar, client
//! request and Direction créative's validated mock-up, 2026-11-28,
//! `04-maquettes/barre-laterale-icones/`): folding the sidebar keeps its
//! shortcuts instead of hiding everything.
//!
//! The rail is the open sidebar without its words. It keeps the sidebar's
//! rows and their heights (the 39 pt project header, the navigation's 32 pt
//! rows, the Monos section, the 30 pt project bar at the foot), so every icon
//! stays where it was and only the labels go. Sessions are not shown: they
//! all wear their model's icon and could not be told apart.
//!
//! "Collapse to icons" in Sidebar options turns it off, which brings
//! back MonoCode's sidebar that hides entirely.
use super::*;
use crate::monos::icon_rail::{RAIL_TIP_DELAY, rail_tip};
use crate::workspace::AppView;
use gpui::{Div, FocusHandle, Stateful};

/// The rail's width (Direction créative: 56 pt).
pub(super) const FOCUSED_RAIL_WIDTH: f32 = 56.;
/// The rail's buttons: 32 pt squares with 8 pt corners.
const BUTTON: f32 = geometry::RAIL_TILE;
const BUTTON_RADIUS: f32 = geometry::RADIUS_ROW;

/// A rail button: the open row's icon and state, in a 32 pt square. Its
/// hover is a discreet fill, its selection the open row's.
fn rail_button(
    id: &'static str,
    label: impl Into<SharedString>,
    selected: bool,
    focus: &FocusHandle,
) -> Stateful<Div> {
    div()
        .id(id)
        // A tab stop in the open sidebar's order; Enter and Space click it.
        .track_focus(focus)
        .tab_stop(true)
        .debug_selector(move || id.into())
        .role(Role::Button)
        .aria_label(label.into())
        .aria_selected(selected)
        .group("focused-rail-button")
        .cursor_pointer()
        .size(px(BUTTON))
        .flex_shrink_0()
        .relative()
        .rounded(px(BUTTON_RADIUS))
        .flex()
        .items_center()
        .justify_center()
        .when(selected, |d| d.bg(content(0.1)))
        .when(!selected, |d| d.hover(|s| s.bg(content(0.08))))
        .border_1()
        .border_color(gpui::transparent_black())
        .focus_visible(|s| s.border_color(content(0.55)))
}

/// The open row's 16 pt icon, at its weight.
fn rail_icon(glyph: &'static str, selected: bool) -> impl IntoElement {
    icon(glyph, 16.)
        .text_color(content(if selected { 0.7 } else { 0.35 }))
        .group_hover("focused-rail-button", |s| s.text_color(content(1.)))
}

impl Shell {
    /// The rail button `id`'s focus, kept across frames.
    fn rail_focus(&mut self, id: &'static str, cx: &mut Context<Self>) -> FocusHandle {
        self.rail_focus
            .entry(id)
            .or_insert_with(|| cx.focus_handle().tab_stop(true))
            .clone()
    }

    /// Names `button` right of the rail once the pointer rests on it, or at
    /// once when the keyboard brings focus to it.
    fn rail_tipped(
        &self,
        button: Stateful<Div>,
        id: &'static str,
        label: impl Into<SharedString>,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let label = label.into();
        let shown = self.rail_shown == Some(id);
        if shown && self.rail_tip.as_ref().is_none_or(|(tip, _)| *tip != id) {
            self.rail_key_label.set(Some(label.clone()));
        }
        button
            .when(shown, |d| d.child(self.rail_tip_anchor.probe()))
            .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                this.hover_rail(id, label.clone(), *hovered, cx)
            }))
    }

    fn hover_rail(
        &mut self,
        id: &'static str,
        label: SharedString,
        hovered: bool,
        cx: &mut Context<Self>,
    ) {
        if !hovered {
            if self.rail_hover == Some(id) {
                self.rail_hover = None;
                if self.rail_tip.take().is_some() {
                    cx.notify();
                }
            }
            return;
        }
        self.rail_hover = Some(id);
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(RAIL_TIP_DELAY).await;
            let _ = this.update(cx, |this, cx| {
                if this.rail_hover == Some(id) {
                    this.rail_tip = Some((id, label));
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// The Focused layout keeps a rail when its sidebar folds (not in
    /// settings, whose navigation stands in for the sidebar).
    pub(super) fn focused_rail_available(&self) -> bool {
        !self.workspace.classic_layout
            && self.workspace.sidebar_icon_rail
            && self.settings.is_none()
    }

    /// The rail's drawn width: all of it with the sidebar folded, none with
    /// it open, and in between while the sidebar slides, so the two widths
    /// hand over to each other without a jump.
    pub(super) fn focused_rail_width(&self) -> f32 {
        if self.focused_rail_available() {
            FOCUSED_RAIL_WIDTH * (1. - self.sidebar_fraction)
        } else {
            0.
        }
    }

    /// The rail, `width` wide. Folded, it holds the column on its own; while
    /// the sidebar slides (`over_sidebar`) it lies over the sidebar's left
    /// edge, which stays still beneath it, and the two cross-fade. `boxy`:
    /// the rail runs up under the traffic lights, as the boxy sidebar does.
    pub(super) fn focused_rail(
        &mut self,
        width: f32,
        boxy: bool,
        over_sidebar: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        // After a key, the focused button is named (Tab onto it shows its
        // tip at once); after the pointer moves, the one it rests on.
        let keyboard = window.last_input_was_keyboard();
        self.rail_shown = if keyboard {
            let focused = self
                .rail_focus
                .iter()
                .find(|(_, focus)| focus.is_focused(window))
                .map(|(id, _)| *id);
            if focused != self.rail_tip_dismissed {
                self.rail_tip_dismissed = None;
            }
            focused.filter(|id| self.rail_tip_dismissed != Some(*id))
        } else {
            self.rail_tip.as_ref().map(|(id, _)| *id)
        };
        self.rail_key_label.set(None);
        div()
            .id("focused-rail-frame")
            .debug_selector(|| "focused-rail-frame".into())
            .when(over_sidebar, |d| {
                d.absolute().left_0().top_0().w(px(FOCUSED_RAIL_WIDTH))
            })
            .when(!over_sidebar, |d| {
                d.w(px(width)).when(boxy, |d| {
                    d.border_r_1().border_color(crate::right_panel::stroke())
                })
            })
            .h_full()
            .flex_shrink_0()
            .overflow_hidden()
            .when(!boxy, |d| d.bg(inset_chrome_wash()))
            .opacity(1. - self.sidebar_fraction)
            .child(
                div()
                    .id("focused-rail")
                    .debug_selector(|| "focused-rail".into())
                    .role(Role::Navigation)
                    .aria_label("Sidebar")
                    // Esc closes the tip without moving focus (WCAG 1.4.13).
                    // Esc is the workspace's DismissMenu: an open tip goes
                    // first.
                    .on_action(cx.listener(|this, _: &DismissMenu, _, cx| {
                        if let Some(id) = this.rail_shown {
                            this.rail_tip_dismissed = Some(id);
                            this.rail_tip = None;
                            cx.notify();
                        } else {
                            cx.propagate();
                        }
                    }))
                    .w(px(FOCUSED_RAIL_WIDTH))
                    .h_full()
                    .flex()
                    .flex_col()
                    .items_center()
                    .when(boxy, |d| {
                        d.child(
                            titlebar_drag_area()
                                .w_full()
                                .h(px(TITLE_BAR_HEIGHT))
                                .flex_shrink_0(),
                        )
                    })
                    .child(self.focused_rail_header(cx))
                    .child(self.focused_rail_navigation(cx))
                    .children(self.focused_rail_monos(window, cx))
                    .child(div().flex_1().min_h(px(8.)))
                    .child(self.focused_rail_footer(cx))
                    .children(
                        self.rail_key_label
                            .take()
                            .or_else(|| {
                                self.rail_tip
                                    .clone()
                                    .filter(|(id, _)| self.rail_shown == Some(*id))
                                    .map(|(_, label)| label)
                            })
                            .map(|label| {
                                rail_tip("focused-rail-tip", &self.rail_tip_anchor, label)
                            }),
                    ),
            )
            .into_any_element()
    }

    /// The project, where the sidebar's 39 pt header shows it.
    fn focused_rail_header(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let project = self.project_label(&self.workspace.project);
        let open = self.menu_open(&MenuTarget::CompactProjectPicker);
        let focus = self.rail_focus("focused-rail-project", cx);
        div()
            .h(px(39.))
            .pb_px()
            .w_full()
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_center()
            .child(
                rail_button(
                    "focused-rail-project",
                    format!("Switch project, {project}"),
                    open,
                    &focus,
                )
                .aria_expanded(open)
                .map(|d| self.rail_tipped(d, "focused-rail-project", project.clone(), cx))
                .child(crate::project_settings::header_project_icon(
                    &self.appearance(&self.workspace.project),
                    &self.workspace.project,
                ))
                .on_click(cx.listener(|this, e: &gpui::ClickEvent, w, cx| {
                    this.toggle_rail_project_picker(e.position(), w, cx)
                })),
            )
            .into_any()
    }

    fn toggle_rail_project_picker(
        &mut self,
        at: gpui::Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.menu_open(&MenuTarget::CompactProjectPicker) {
            self.close_menu(cx);
        } else {
            self.open_menu(
                MenuTarget::CompactProjectPicker,
                Anchor::Point(at),
                window,
                cx,
            )
        }
    }

    /// New, Inbox, Notes and Automations, on the open navigation's rows
    /// (`pt-1 pb-3`, 32 pt rows 1 pt apart), shown as the sidebar shows them.
    fn focused_rail_navigation(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let blank_session = self.active_session_is_blank(cx);
        let inbox_unread = self
            .inbox
            .as_ref()
            .is_some_and(|v| v.read(cx).unread_count() > 0);
        let notes = self.note_count.filter(|count| *count > 0);
        let new_focus = self.rail_focus("focused-rail-new", cx);
        let focus = [
            self.rail_focus("focused-rail-inbox", cx),
            self.rail_focus("focused-rail-notes", cx),
            self.rail_focus("focused-rail-automations", cx),
            self.rail_focus("focused-rail-team", cx),
        ];
        let (team_count, team_new) = self.team_badge(cx);
        let views = [
            (AppView::Inbox, self.workspace.sidebar_inbox_visible),
            (AppView::Team, self.team_available()),
            (
                AppView::Notes,
                self.workspace.preferences.notes && self.workspace.sidebar_notes_visible,
            ),
            (
                AppView::Automations,
                self.workspace.sidebar_automations_visible,
            ),
        ];
        div()
            .w_full()
            .pt(px(4.))
            .pb(px(12.))
            .flex_shrink_0()
            .flex()
            .flex_col()
            .items_center()
            .gap_px()
            .child(
                rail_button("focused-rail-new", "New", blank_session, &new_focus)
                    .map(|d| self.rail_tipped(d, "focused-rail-new", format!("New  {MOD}T"), cx))
                    .child(rail_icon("square-plus", blank_session))
                    .on_click(cx.listener(|this, _, _, cx| this.new_chat(cx))),
            )
            .children(
                views
                    .into_iter()
                    .filter(|(_, shown)| *shown)
                    .map(|(view, _)| {
                        let selected = self.app_view_label() == Some(view.label());
                        let unread = view == AppView::Inbox && inbox_unread;
                        let (id, glyph, focus) = match view {
                            AppView::Inbox => ("focused-rail-inbox", "inbox", &focus[0]),
                            AppView::Notes => ("focused-rail-notes", "note", &focus[1]),
                            AppView::Automations => ("focused-rail-automations", "zap", &focus[2]),
                            AppView::Team => ("focused-rail-team", "team", &focus[3]),
                        };
                        let label = match (view, notes) {
                            (AppView::Inbox, _) if unread => "Inbox, new items".to_string(),
                            (AppView::Notes, Some(count)) => format!("Notes, {count}"),
                            (AppView::Team, _) => team_label(team_count, team_new),
                            _ => view.label().to_string(),
                        };
                        let tip = if view == AppView::Team {
                            format!("Team ({})", team_shortcut())
                        } else {
                            view.label().to_string()
                        };
                        rail_button(id, label, selected, focus)
                            .when(view == AppView::Team, |d| {
                                d.aria_keyshortcuts(team_keyshortcuts())
                            })
                            .map(|d| self.rail_tipped(d, id, tip, cx))
                            .child(rail_icon(glyph, selected))
                            .when(unread, |d| {
                                d.child(
                                    div()
                                        .absolute()
                                        .right(px(6.))
                                        .top(px(6.))
                                        .size(px(6.))
                                        .rounded_full()
                                        .bg(primary_or_accent()),
                                )
                            })
                            .when(view == AppView::Team, |d| {
                                d.children((team_count > 0).then(|| {
                                    div()
                                        .absolute()
                                        .right(px(2.))
                                        .top(px(2.))
                                        .text_size(px(9.))
                                        .line_height(px(10.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(content(0.55))
                                        .child(team_count.to_string())
                                }))
                                .when(team_new, |d| {
                                    d.child(
                                        div()
                                            .absolute()
                                            .left(px(4.))
                                            .top(px(5.))
                                            .size(px(5.))
                                            .rounded_full()
                                            .bg(content(1.)),
                                    )
                                })
                            })
                            .when_some(notes.filter(|_| view == AppView::Notes), |d, count| {
                                d.child(
                                    div()
                                        .absolute()
                                        .right(px(2.))
                                        .top(px(2.))
                                        .text_size(px(9.))
                                        .line_height(px(10.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(content(0.55))
                                        .child(count.to_string()),
                                )
                            })
                            .on_click(cx.listener(move |this, _, w, cx| {
                                if this.app_view_label() == Some(view.label()) {
                                    this.close_app_view(w, cx);
                                } else {
                                    match view {
                                        AppView::Inbox => this.open_inbox(w, cx),
                                        AppView::Notes => this.open_notes(w, cx),
                                        AppView::Automations => this.open_automations(w, cx),
                                        AppView::Team => this.open_team(w, cx),
                                    }
                                }
                            }))
                    }),
            )
            .into_any()
    }

    /// The rail's buttons in keyboard order, for tests.
    #[cfg(test)]
    pub(super) fn rail_focus_handle(&self, id: &'static str) -> Option<FocusHandle> {
        self.rail_focus.get(id).cloned()
    }

    /// The project's Monos, on their open rows.
    fn focused_rail_monos(
        &mut self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let project = self.workspace.project.clone();
        self.monos
            .clone()
            .and_then(|m| m.update(cx, |m, cx| m.icon_rail(&project, window, cx)))
    }

    /// The current project's avatar, where the sidebar's project bar
    /// (30 pt, `pb-0.5`) shows it, selected as it is there.
    fn focused_rail_footer(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let project = self.project_label(&self.workspace.project);
        let focus = self.rail_focus("focused-rail-space", cx);
        div()
            .h(px(30.))
            .pb_0p5()
            .w_full()
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_center()
            .child(
                rail_button(
                    "focused-rail-space",
                    format!("Project {project}"),
                    true,
                    &focus,
                )
                .map(|d| self.rail_tipped(d, "focused-rail-space", project.clone(), cx))
                .child(self.project_mark(&self.workspace.project, 16.))
                .on_click(cx.listener(|this, e: &gpui::ClickEvent, w, cx| {
                    this.toggle_rail_project_picker(e.position(), w, cx)
                })),
            )
            .into_any()
    }
}

/// The Team entry's spoken name: "Team, 3 need you", and the summary.
pub(super) fn team_label(count: usize, new: bool) -> String {
    let mut label = "Team".to_string();
    if count > 0 {
        label.push_str(&format!(
            ", {count} {}",
            if count == 1 { "needs you" } else { "need you" }
        ));
    }
    if new {
        label.push_str(", new summary");
    }
    label
}

/// ⇧⌘M on macOS, Ctrl+Shift+M elsewhere.
pub(super) fn team_shortcut() -> &'static str {
    if cfg!(target_os = "macos") {
        "⇧⌘M"
    } else {
        "Ctrl+Shift+M"
    }
}

/// ⇧⌘M as VoiceOver is told it (ARIA keyshortcuts syntax; QA grid).
pub(super) fn team_keyshortcuts() -> &'static str {
    if cfg!(target_os = "macos") {
        "Shift+Meta+M"
    } else {
        "Control+Shift+M"
    }
}

impl Shell {
    /// Team is there when Monos are on.
    pub(super) fn team_available(&self) -> bool {
        self.workspace.preferences.monos && self.monos.is_some()
    }
    /// The Team entry's count (Monos waiting or failed) and its new dot.
    pub(super) fn team_badge(&self, cx: &App) -> (usize, bool) {
        self.monos
            .as_ref()
            .filter(|_| self.workspace.preferences.monos)
            .map(|m| {
                let m = m.read(cx);
                (m.team_urgent(cx), m.team_new())
            })
            .unwrap_or_default()
    }
}
