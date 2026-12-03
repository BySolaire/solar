use crate::settings::SettingsView;
use crate::{
    popover::{Align, Anchor, AnchorSlot, Menu, MenuAction, MenuEvent, menu_popover},
    settings::{SettingsEvent, management::Target},
    theme::*,
};
use gpui::{AnyElement, Context, Entity, SharedString, Subscription, Window, div, prelude::*, px};

/// A Mono row's "···" menu: Reset lives there, not as an icon that reads
/// like a spinner on every row (lot E, F08).
pub(in crate::settings) struct MonoMenu {
    id: String,
    menu: Entity<Menu>,
    anchor: AnchorSlot,
    _events: Subscription,
}
impl SettingsView {
    pub(super) fn monos_page(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let p = self.prefs.clone();
        let mut rows=vec![
            self.row(Some("monos-enabled"),true,"Show Monos",Some("Agents of your own on the project rail. Each works on the projects you give it, remembers what matters and picks up habits it runs on its own. Turn this off to hide them.".into()),vec![self.toggle("monos-enabled","Show Monos",p.monos,false,cx,|this,on,cx|this.update(cx,|p|p.monos=on))]),
            self.row(Some("rail-monos-pinned"),false,"Pin Monos to the icon rail",Some("When the project rail is collapsed to icons, show each Mono at the top of the rail, above a divider, instead of inside the project picker.".into()),vec![self.toggle("rail-monos-pinned","Pin Monos to the icon rail",p.rail_monos_pinned,!p.monos,cx,|this,on,cx|this.update(cx,|p|p.rail_monos_pinned=on))])];
        if cfg!(target_os = "macos") {
            rows.push(self.row(Some("mono-menu-bar-icon"),false,"Menu bar icon",Some("Chat with a Mono or open the quick composer from the macOS menu bar. Turn this off to hide the icon.".into()),vec![self.toggle("mono-menu-bar-icon","Menu bar icon",p.mono_menu_bar_icon,false,cx,|this,on,cx|this.update(cx,|p|p.mono_menu_bar_icon=on))]));
        }
        let mut roster = Vec::new();
        for (ix, mono) in self.ctx.monos.clone().into_iter().enumerate() {
            let show_id = mono.id.clone();
            let show = mono.show;
            let folders = mono.folders;
            let description = match mono.projects.split_last() {
                None => "No projects yet".to_owned(),
                Some((last, [])) => format!("Works on {last}"),
                Some((last, others)) => format!("Works on {} and {last}", others.join(", ")),
            };
            let label = div()
                .min_w_0()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .debug_selector(|| "settings-mono-mascot".into())
                        .size(px(16.))
                        .flex_shrink_0()
                        .child(crate::monos::avatar::avatar(
                            &mono.mascot,
                            mono.color,
                            "idle",
                            16.,
                            true,
                        )),
                )
                .child(
                    div()
                        .debug_selector(|| "settings-mono-name".into())
                        .min_w_0()
                        .truncate()
                        .child(mono.name.clone()),
                );
            let reset = mono.clone();
            let anchor = self
                .mono_anchors
                .borrow_mut()
                .entry(mono.id.clone())
                .or_default()
                .clone();
            let open = self.mono_menu.as_ref().is_some_and(|m| m.id == mono.id);
            // The switch on the section's switch column; "···" before it.
            let controls = vec![
                icon_button_enabled("mono-more", "More actions", "more-horizontal", true)
                    .id(SharedString::from(format!("mono-more-{}", mono.id)))
                    .aria_label(format!("More actions for {}", mono.name))
                    .aria_expanded(open)
                    .debug_selector(|| "settings-mono-more".into())
                    .tooltip(|_, cx| cx.new(|_| TextTip("More actions".into())).into())
                    .relative()
                    .child(anchor.probe())
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.toggle_mono_menu(reset.clone(), window, cx)
                    }))
                    .into_any_element(),
                div()
                    .debug_selector(|| "settings-mono-sidebar-switch".into())
                    .flex_shrink_0()
                    .child(self.toggle(
                        "mono-sidebar-show",
                        format!("Show sessions started by {} in sidebar", mono.name),
                        show,
                        false,
                        cx,
                        move |_, on, cx| {
                            cx.emit(SettingsEvent::MonoSidebar(show_id.clone(), on, folders))
                        },
                    ))
                    .into_any_element(),
            ];
            roster.push(
                div()
                    .id(SharedString::from(format!("settings-mono-{}", mono.id)))
                    .child(self.row(None, ix == 0, label, Some(description.into()), controls))
                    .into_any_element(),
            );
        }
        if roster.is_empty() {
            roster.push(super::super::widgets::note("No Monos yet."));
        } else {
            // The switches' column title, once (F08).
            roster.insert(
                0,
                div()
                    .debug_selector(|| "settings-mono-column-title".into())
                    .flex()
                    .justify_end()
                    .px_4()
                    .pt(px(10.))
                    .pb(px(2.))
                    .text_size(px(12.))
                    .line_height(px(16.))
                    .text_color(content(0.5))
                    .child("Sessions in sidebar")
                    .into_any_element(),
            );
        }
        vec![self.group(None,true,"Monos",None,None,rows),self.group(Some("mono-list"),false,"Your Monos",Some("Show or hide sessions started by each Mono. Hidden sessions remain available from the Mono's chat.".into()),None,roster)]
    }
    fn toggle_mono_menu(
        &mut self,
        mono: crate::settings::MonoSetting,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.mono_menu.take().is_some_and(|m| m.id == mono.id) {
            cx.notify();
            return;
        }
        let Some(anchor) = self.mono_anchors.borrow().get(&mono.id).cloned() else {
            return;
        };
        let items = vec![MenuAction::new("reset", "Reset to defaults…").into()];
        let label = format!("More actions for {}", mono.name);
        let menu = cx.new(|cx| Menu::new(label, items, window, cx));
        let id = mono.id.clone();
        let events = cx.subscribe_in(
            &menu,
            window,
            move |this, _, event: &MenuEvent, window, cx| {
                this.mono_menu = None;
                if let MenuEvent::Picked(action, _) = event
                    && action.as_ref() == "reset"
                {
                    this.open_management(Target::ResetMono(mono.clone()), window, cx);
                }
                cx.notify();
            },
        );
        self.mono_menu = Some(MonoMenu {
            id,
            menu,
            anchor,
            _events: events,
        });
        cx.notify();
    }
    pub(in crate::settings) fn mono_menu_overlay(
        &self,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let open = self.mono_menu.as_ref()?;
        Some(
            menu_popover(&open.menu, Anchor::Slot(open.anchor.clone()), cx)
                .align(Align::End)
                .gap(4.)
                .into_any_element(),
        )
    }
}
