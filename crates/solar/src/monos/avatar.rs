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

/// What lies behind a [`waiting_badge`], for its cutout: the surface's
/// opaque fill, the row's tint when it has one (selected), and the tint it
/// takes under the pointer (`group`'s hover).
pub(crate) struct BadgeCutout {
    pub(crate) base: gpui::Hsla,
    pub(crate) tint: Option<gpui::Hsla>,
    pub(crate) hover: Option<(gpui::SharedString, gpui::Hsla)>,
}
/// `status.waiting.badge.size`: the one waiting mark, a 10 pt solid disc,
/// in every view (Identité & Design System, DC after the final check).
pub(crate) const WAITING_BADGE: f32 = 10.;
/// `status.waiting.badge.cutout`: the ring cut around it, in the row's own
/// colour (a 13 pt crown).
pub(crate) const WAITING_BADGE_CUTOUT: f32 = 1.5;
/// `status.waiting.badge.outset`: the disc passes the avatar's right and
/// bottom edges by 2 pt; a name 8 pt after a 16 pt avatar keeps 6 pt.
pub(crate) const WAITING_BADGE_OUTSET: f32 = 2.;
/// The badge's disc and sign: #E0E0E0 with #171717 in dark, mirrored in
/// light so the disc never melts into a light row (13.6:1 both ways).
pub(crate) fn waiting_badge_colors() -> (u32, u32) {
    if crate::theme::is_light() {
        (0x171717, 0xE0E0E0)
    } else {
        (0xE0E0E0, 0x171717)
    }
}
/// The disc and its "?" (`icons/waiting-for-input.svg`, drawn 1:1): opaque,
/// even on a dimmed row, so it reads without motion or colour.
fn waiting_disc(scope: &'static str) -> gpui::Div {
    use gpui::{div, px, rgb, svg};
    let (disc, sign) = waiting_badge_colors();
    div()
        .debug_selector(move || format!("{scope}-waiting-disc"))
        .relative()
        .flex_shrink_0()
        .size(px(WAITING_BADGE))
        .rounded_full()
        .bg(rgb(disc))
        .child(
            svg()
                .path("waiting-for-input")
                .absolute()
                .top_0()
                .left_0()
                .size(px(WAITING_BADGE))
                .text_color(rgb(sign)),
        )
}
/// "Waiting for your input" as a badge on the bottom-right corner of an
/// avatar, in the open and folded sidebars, Team and the floating window:
/// the name keeps its axis, the avatar stays visible, and a 1.5 pt cutout
/// in the row's colour separates the disc from it. The avatar's box must be
/// `relative`. `scope` names the view, for the badge's debug selectors
/// (`{scope}-waiting-badge`, `{scope}-waiting-disc`).
pub(crate) fn waiting_badge(scope: &'static str, cutout: BadgeCutout) -> gpui::Div {
    use gpui::{div, px};
    let ring = WAITING_BADGE + 2. * WAITING_BADGE_CUTOUT;
    let edge = -(WAITING_BADGE_OUTSET + WAITING_BADGE_CUTOUT);
    let tint = div().absolute().size_full().rounded_full();
    let tint = match cutout.tint {
        Some(tint_color) => tint.bg(tint_color),
        None => tint,
    };
    let tint = match cutout.hover {
        Some((group, hover)) => tint.group_hover(group, move |s| s.bg(hover)),
        None => tint,
    };
    div()
        .debug_selector(move || format!("{scope}-waiting-badge"))
        .absolute()
        .right(px(edge))
        .bottom(px(edge))
        .size(px(ring))
        .rounded_full()
        .bg(cutout.base)
        .child(tint)
        .child(
            div()
                .absolute()
                .left(px(WAITING_BADGE_CUTOUT))
                .top(px(WAITING_BADGE_CUTOUT))
                .child(waiting_disc(scope)),
        )
}
/// The same disc on its own, where a state is read without an avatar (the
/// Team screen's state column).
pub(crate) fn waiting_marker() -> gpui::Div {
    waiting_disc("team-state").debug_selector(|| "waiting-marker".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::monos::dashboard::contrast;
    use crate::theme::{content, sidebar_backdrop};
    use gpui::{Hsla, rgb};

    #[test]
    fn the_waiting_badge_reads_in_both_themes_on_any_row() {
        for theme in ["dark", "light"] {
            let preferences = crate::settings::Preferences {
                theme: theme.into(),
                ..Default::default()
            };
            crate::theme::configure(&preferences, false);
            assert_eq!(crate::theme::is_light(), theme == "light");
            let (disc, sign) = waiting_badge_colors();
            let (disc, sign): (Hsla, Hsla) = (rgb(disc).into(), rgb(sign).into());
            assert!(contrast(disc, sign) >= 13., "{theme}: the sign on its disc");
            // At rest, under the pointer and selected.
            for tint in [0., 0.08, 0.1] {
                let row = sidebar_backdrop().blend(content(tint));
                assert!(
                    contrast(disc, row) >= 3.,
                    "{theme} {tint}: the disc on its row"
                );
            }
        }
        crate::theme::configure(&crate::settings::Preferences::default(), false);
    }
}
