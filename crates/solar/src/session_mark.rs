//! A session's provider mark, working spinner, circled done check and amber
//! attention mark, for sidebar rows and title tabs.
use crate::pulse::{self, Rate};
use crate::theme::*;
use gpui::{
    AnyElement, Bounds, Context, ElementId, PathBuilder, Render, Role, Window, canvas, div, fill,
    point, prelude::*, px, rgb, size,
};
use std::f32::consts::TAU;
use std::time::Duration;

/// One turn of the working arc.
pub(crate) const SPINNER_PERIOD: Duration = Duration::from_millis(1_200);
/// The arc's box, stroke and sweep, from the visual language board: a 12pt
/// neutral arc with round ends, a quarter left open.
pub(crate) const SPINNER_SIDE: f32 = 12.;
pub(crate) const SPINNER_STROKE: f32 = 1.5;
pub(crate) const SPINNER_SWEEP: f32 = 0.75 * TAU;

/// The working spinner turning on the shared clock at `rate`. Under reduced
/// motion the clock gives phase 0, so the arc rests, still labelled Working
/// by its callers.
pub(crate) fn spinner(id: impl Into<ElementId>, rate: Rate) -> pulse::Looping {
    pulse::looping(id, SPINNER_PERIOD, rate, spinner_at)
}

/// Where the arc starts, in radians clockwise from three o'clock, at
/// `fraction` of its period. At rest it opens toward the top right, as on
/// the board.
pub(crate) fn spinner_start(fraction: f32) -> f32 {
    -std::f32::consts::FRAC_PI_2 + fraction.rem_euclid(1.) * TAU
}

/// The working arc at `fraction` of its turn: `status.running` grey, never
/// blue-grey (client rule, 2026-11-24).
pub(crate) fn spinner_at(fraction: f32) -> gpui::Div {
    let start = spinner_start(fraction);
    div().size(px(SPINNER_SIDE)).flex_shrink_0().child(
        canvas(
            |_, _, _| {},
            move |bounds, _, window, _| {
                let color = status_running();
                let center = bounds.center();
                let radius = (SPINNER_SIDE - SPINNER_STROKE) / 2. - 0.75;
                let at =
                    |angle: f32| center + point(px(radius * angle.cos()), px(radius * angle.sin()));
                let steps = 48;
                let mut path = PathBuilder::stroke(px(SPINNER_STROKE));
                for step in 0..=steps {
                    let p = at(start + SPINNER_SWEEP * step as f32 / steps as f32);
                    if step == 0 {
                        path.move_to(p);
                    } else {
                        path.line_to(p);
                    }
                }
                if let Ok(path) = path.build() {
                    window.paint_path(path, color);
                }
                // Round ends.
                let half = SPINNER_STROKE / 2.;
                for angle in [start, start + SPINNER_SWEEP] {
                    let p = at(angle);
                    window.paint_quad(
                        fill(
                            Bounds::new(
                                p - point(px(half), px(half)),
                                size(px(SPINNER_STROKE), px(SPINNER_STROKE)),
                            ),
                            color,
                        )
                        .corner_radii(px(half)),
                    );
                }
            },
        )
        .size_full(),
    )
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum State {
    Idle,
    Working,
    Done,
    /// Waiting on an approval or a question.
    Attention,
}

/// A small cached view so animation leaves the conversation untouched.
pub(crate) struct SessionMark {
    side: f32,
    provider: String,
    state: State,
}
impl SessionMark {
    pub(crate) fn new(provider: String) -> Self {
        Self {
            side: 16.,
            provider,
            state: State::Idle,
        }
    }
    /// A title tab's mark. Tabs paint inside their own cached frame, so they
    /// can't share the sidebar's entity: a notify only repaints the cached
    /// views along the one path the entity was last drawn in.
    pub(crate) fn tab(provider: String) -> Self {
        Self {
            side: 14.,
            ..Self::new(provider)
        }
    }
    #[cfg(test)]
    pub(crate) fn state(&self) -> State {
        self.state
    }
    pub(crate) fn set_size(&mut self, side: f32, cx: &mut Context<Self>) {
        if self.side != side {
            self.side = side;
            cx.notify();
        }
    }
    pub(crate) fn set(&mut self, provider: &str, state: State, cx: &mut Context<Self>) {
        if self.state == state && self.provider == provider {
            return;
        }
        self.provider = provider.to_owned();
        self.state = state;
        cx.notify();
    }
}
impl Render for SessionMark {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let side = self.side;
        let mark: AnyElement = match self.state {
            State::Idle => provider_icon(&self.provider, side).into_any_element(),
            // Its own small view, so the clock repaints only the mark.
            State::Working => div()
                .id("session-working")
                .child(spinner("session-working-spinner", Rate::Smooth))
                .role(Role::Image)
                .aria_label("Working")
                .into_any_element(),
            // Tailwind teal-400 and amber-400, as TitleBar.tsx.
            State::Done => div()
                .id("session-done")
                .role(Role::Image)
                .aria_label("Done")
                .child(icon("check-circle-2", 14.).text_color(crate::theme::legible(rgb(0x2dd4bf))))
                .into_any_element(),
            State::Attention => div()
                .id("session-attention")
                .role(Role::Image)
                .aria_label("Needs approval")
                .child(icon("alert-circle", 14.).text_color(crate::theme::legible(rgb(0xfbbf24))))
                .into_any_element(),
        };
        div()
            .debug_selector(|| "session-provider-mark".into())
            .size(px(side))
            .flex()
            .items_center()
            .justify_center()
            .child(mark)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{Hsla, TestAppContext};
    #[gpui::test]
    fn working_mark_spins_on_the_shared_clock_and_stops_after_completion(cx: &mut TestAppContext) {
        cx.update(|cx| cx.set_reduce_motion(false));
        let (mark, cx) = cx.add_window_view(|_, _| SessionMark::new("codex".into()));
        mark.update(cx, |mark, cx| mark.set("codex", State::Working, cx));
        cx.run_until_parked();
        cx.update(|_, cx| assert!(pulse::running(cx)));
        mark.update(cx, |mark, cx| mark.set("codex", State::Done, cx));
        cx.run_until_parked();
        // Two background-paced strides: one notifies, the next finds no loop.
        cx.executor().advance_clock(Duration::from_secs(2));
        cx.run_until_parked();
        cx.update(|_, cx| assert!(!pulse::running(cx)));
    }

    #[test]
    fn working_arc_is_neutral_grey_never_blue_grey() {
        for hex in [STATUS_RUNNING_DARK, STATUS_RUNNING_LIGHT] {
            let (r, g, b) = (hex >> 16, (hex >> 8) & 0xff, hex & 0xff);
            assert!(r == g && g == b, "#{hex:06x} must be a neutral grey");
        }
        assert_eq!(
            STATUS_RUNNING_DARK, 0x9f9f9f,
            "status.running, design tokens"
        );
        assert!((SPINNER_SWEEP - 0.75 * TAU).abs() < 1e-6);
        assert_eq!(SPINNER_SIDE, 12.);
    }

    #[test]
    fn working_arc_rests_at_the_top_and_turns_once_per_period() {
        let rest = spinner_start(0.);
        assert!((rest + std::f32::consts::FRAC_PI_2).abs() < 1e-6);
        assert!((spinner_start(1.) - rest).abs() < 1e-5);
        assert!((spinner_start(0.25) - rest - TAU / 4.).abs() < 1e-5);
    }

    #[gpui::test]
    fn reduced_motion_paints_a_still_arc_with_two_round_ends(cx: &mut TestAppContext) {
        cx.update(|cx| cx.set_reduce_motion(true));
        let (mark, cx) = cx.add_window_view(|_, _| SessionMark::new("codex".into()));
        mark.update(cx, |mark, cx| mark.set("codex", State::Working, cx));
        cx.run_until_parked();
        cx.update(|_, cx| assert!(!pulse::running(cx), "no clock under reduced motion"));
        cx.update(|window, _| {
            let scale = window.scale_factor();
            let quads = window.painted_quads();
            let caps: Vec<_> = quads
                .iter()
                .filter(|q| (q.bounds.size.width.0 / scale - SPINNER_STROKE).abs() < 0.01)
                .collect();
            assert_eq!(caps.len(), 2, "the arc's two round ends");
            assert!(caps.iter().all(|q| q.corner_radii.top_left.0 > 0.));
            let grey: Hsla = rgb(STATUS_RUNNING_DARK).into();
            assert!(caps.iter().all(|q| q.background == grey.into()));
            assert!(
                quads
                    .iter()
                    .all(|q| (q.bounds.size.width.0 / scale - 2.5 * 0.89).abs() > 0.05),
                "the old dot grid is gone"
            );
        });
    }
}
