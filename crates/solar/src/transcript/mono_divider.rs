//! Text replies in a combined Mono turn get a small break: a fixed, rounded
//! wave in the avatars' round style (visual language board, 2026-11-29).
use super::*;
use gpui::{PathBuilder, point};

/// The wave's box and stroke, inside the divider's 144 × 18 slot.
pub(super) const WAVE_WIDTH: f32 = 72.;
pub(super) const WAVE_HEIGHT: f32 = 8.;
pub(super) const WAVE_STROKE: f32 = 1.5;
/// Two full swells across the wave.
const WAVE_PERIODS: f32 = 2.;

/// The wave's centre line at `x` in `0..=WAVE_WIDTH`, relative to its box:
/// a sine starting and ending on the midline, so both ends sit level.
pub(super) fn wave_y(x: f32) -> f32 {
    let amplitude = (WAVE_HEIGHT - WAVE_STROKE) / 2.;
    WAVE_HEIGHT / 2. - amplitude * (x / WAVE_WIDTH * WAVE_PERIODS * std::f32::consts::TAU).sin()
}

pub(super) fn insert(rows: &mut Vec<UiRow>, messages: &[Message], from: usize) {
    let tail = rows.split_off(from);
    for row in tail {
        let prose = |row: &UiRow| matches!(&row.body, Body::Markdown(md) if !matches!(md.part, Part::Visual { .. }));
        if row.key.1 == 16
            && prose(&row)
            && let Some(previous) = rows.last().filter(|previous| prose(previous))
            && previous.message != row.message
            && let (Some(before), Some(after)) =
                (messages.get(previous.message), messages.get(row.message))
            && before.role == "assistant"
            && after.role == "assistant"
            && before.turn == after.turn
        {
            rows.push(UiRow {
                key: (row.key.0, 8),
                body: Body::MonoDivider,
                message: row.message,
                first: false,
                last: false,
                work: false,
                work_tail: false,
                thought_phase: None,
            });
        }
        rows.push(row);
    }
}

pub(super) fn render() -> gpui::AnyElement {
    div()
        .debug_selector(|| "mono-response-divider".into())
        .flex()
        .child(
            canvas(
                |_, _, _| {},
                |bounds, _, window, _| {
                    let color = content(0.4);
                    let origin =
                        bounds.origin + point(px(0.), (bounds.size.height - px(WAVE_HEIGHT)) / 2.);
                    let at = |x: f32| origin + point(px(x), px(wave_y(x)));
                    let steps = 72;
                    let mut path = PathBuilder::stroke(px(WAVE_STROKE));
                    for step in 0..=steps {
                        let p = at(WAVE_WIDTH * step as f32 / steps as f32);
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
                    let half = WAVE_STROKE / 2.;
                    for x in [0., WAVE_WIDTH] {
                        window.paint_quad(
                            gpui::fill(
                                Bounds::new(
                                    at(x) - point(px(half), px(half)),
                                    size(px(WAVE_STROKE), px(WAVE_STROKE)),
                                ),
                                color,
                            )
                            .corner_radii(px(half)),
                        );
                    }
                },
            )
            .w(px(144.))
            .h(px(18.))
            // Previous prose supplies 8px below; the next supplies 12px above.
            .mt_1(),
        )
        .into_any_element()
}
