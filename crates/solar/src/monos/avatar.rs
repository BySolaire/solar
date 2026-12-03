//! A Mono's avatar: its mascot as an animated open-bot-avatar, in its colour
//! (see [`crate::avatars`] and DIRECTION.md §3 for what moves where).
use crate::avatars::{Avatar, FOLLOW_FROM, Look, Motion, mono_motion, soften};
use gpui::{AnyElement, prelude::*};

/// A Mono's avatar `side` points wide for its status (`idle`, `working` or
/// `needs-you`). Under 28 pt an idle Mono blinks, a working one works without
/// ribbons and one that needs you waits still; from 28 pt a working or
/// waiting Mono is animated and an idle one blinks until the pointer wakes
/// it, and from 44 pt its eyes follow the pointer over it. `calm` keeps an idle
/// Mono to blinking at any size, for decorative line-ups. Decorative: the
/// call sites show the Mono's name beside it or label their control.
#[track_caller]
pub(crate) fn avatar(name: &str, color: u32, status: &str, side: f32, calm: bool) -> AnyElement {
    let look = Look::of_status(status);
    let motion = mono_motion(look, side, calm);
    Avatar::new(name, soften(color), side)
        .look(look)
        .motion(motion)
        .follow_pointer(
            matches!(motion, Motion::Live | Motion::BlinkLiveOnHover) && side >= FOLLOW_FROM,
        )
        .into_any_element()
}

/// A Mono's avatar held still in its status's look, for long lists such as
/// the Team screen: ten moving mascots cost more than the performance budget
/// allows, so there only the working arc beside them moves.
#[track_caller]
pub(crate) fn still_avatar(name: &str, color: u32, status: &str, side: f32) -> AnyElement {
    Avatar::new(name, soften(color), side)
        .look(Look::of_status(status))
        .motion(Motion::Still)
        .into_any_element()
}

/// A mascot to choose in a Mono's look settings: still, idle and animated
/// while the pointer is over its option. It takes the option's whole box,
/// centred, so hovering anywhere over the option wakes it.
#[track_caller]
pub(crate) fn picker_avatar(name: &str, color: u32, side: f32) -> AnyElement {
    Avatar::new(name, soften(color), side)
        .look(Look::Idle)
        .motion(Motion::LiveOnHover)
        .fill_parent()
        .into_any_element()
}

/// The fixed "waiting for your input" marker (Identité & Design System,
/// `02-identite/design-system/icons/waiting-for-input.svg`; validated mock-up
/// `04-maquettes/signal-attente/`): a 14 pt light disc with a dark question
/// mark in a 16 pt frame. It stands beside a Mono that waits for an answer,
/// still and colourless, so it reads without motion or colour.
/// [`waiting_marker`] as a badge on the bottom-right corner of a 16 pt
/// avatar, so the name after it keeps its axis (lot E, F09). The disc's dark
/// rule separates it from the avatar beneath.
pub(crate) fn waiting_badge() -> gpui::Div {
    use gpui::{Styled, px};
    waiting_marker()
        .absolute()
        .right(px(-WAITING_BADGE_OUTSET))
        .bottom(px(-WAITING_BADGE_OUTSET))
}
/// How far the badge's frame passes the avatar's edges: 5 pt of disc, 3 pt
/// short of the name 8 pt after the avatar.
pub(crate) const WAITING_BADGE_OUTSET: f32 = 6.;
pub(crate) fn waiting_marker() -> gpui::Div {
    use gpui::{div, px, rgb, svg};
    div()
        .debug_selector(|| "waiting-marker".into())
        .size(px(16.))
        .flex_shrink_0()
        .relative()
        .flex()
        .items_center()
        .justify_center()
        .child(
            div()
                .size(px(14.))
                .rounded_full()
                .bg(rgb(0xE0E0E0))
                .border_1()
                .border_color(rgb(0x171717)),
        )
        .child(
            svg()
                .path("waiting-for-input")
                .absolute()
                .top_0()
                .left_0()
                .size(px(16.))
                .text_color(rgb(0x171717)),
        )
}
