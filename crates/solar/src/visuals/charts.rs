//! Charts in Solar's round visual language: flat bars with rounded ends,
//! continuous lines and areas, solid arcs and rounded cells. Bar, area,
//! line, stat, gauge, donut, heatmap and progress.
use super::{
    color,
    dither::{
        Align, Curve, Label, Motion, Scale, compact, crosshair, empty_cell_edge, glow,
        glowing_line, hoverable, marker, pointer, readout, swatch,
    },
};
use crate::theme::content;
use gpui::{
    AnyElement, App, Bounds, Corners, FontWeight, Hsla, IntoElement, PathBuilder, Pixels, Point,
    SharedString, Window, canvas, div, fill, linear_color_stop, linear_gradient, point, prelude::*,
    px, size, transparent_black,
};
use solar_core::visual::{ChartKind, Series, Slice, ThemeColor};
use std::f32::consts::TAU;

/// Axis type: the shared mono caption.
fn axis() -> Label {
    Label::mono(10., content(0.45))
}

fn faint(color: Hsla, alpha: f32) -> Hsla {
    let mut c = color;
    c.a = alpha;
    c
}

/// Bars are flat fills; the hovered group comes up to full strength.
const BAR_ALPHA: f32 = 0.78;
const MAX_BAR: f32 = 36.;
/// Gap between bars of one group.
const BAR_GAP: f32 = 3.;
/// Rounded end of a bar, at most half its width.
const BAR_RADIUS: f32 = crate::geometry::RADIUS_CONTROL;
/// Areas fade continuously from under their line to the axis.
const AREA_TOP: f32 = 0.42;
const AREA_BOTTOM: f32 = 0.04;
/// Heatmap and calendar cells: 12pt rounded squares on a 15pt pitch.
pub(crate) const CELL_SIDE: f32 = 12.;
pub(crate) const CELL_PITCH: f32 = 15.;
pub(crate) const CELL_RADIUS: f32 = crate::geometry::RADIUS_CONTROL;
/// An empty cell's outline, thick enough to survive antialiasing.
pub(crate) const CELL_EDGE: f32 = 1.5;

/// A value for a readout: compact, to two decimals at most.
fn reading(value: f64) -> String {
    compact(value, 0.01)
}

/// Clips a curve's points to those left of `x`, ending exactly there.
fn drawn_to(points: &[[f32; 2]], curve: &Curve, x: f32) -> Vec<[f32; 2]> {
    let mut out: Vec<[f32; 2]> = points.iter().copied().filter(|p| p[0] <= x).collect();
    if x > curve.first_x() && x < curve.last_x() {
        out.push([x, curve.at(x)]);
    }
    out
}

pub(super) fn chart(
    kind: ChartKind,
    series: Vec<Series>,
    labels: Vec<String>,
    height: f32,
    motion: Motion,
    id: SharedString,
) -> AnyElement {
    let legend = (series.len() > 1).then(|| {
        div()
            .flex()
            .flex_wrap()
            .gap_x_4()
            .gap_y_1()
            .children(series.iter().map(|s| {
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .text_size(px(11.))
                    .font_family(crate::fonts::mono())
                    .text_color(content(0.6))
                    .child(swatch(color(&s.color)))
                    .child(s.label.clone())
            }))
    });
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap_3()
        .child(
            hoverable(id).w_full().h(px(height)).child(
                canvas(
                    |_, _, _| {},
                    move |bounds, _, window, cx| {
                        window.with_content_mask(Some(gpui::ContentMask { bounds }), |window| {
                            cartesian(kind, &series, &labels, bounds, motion, window, cx)
                        })
                    },
                )
                .size_full(),
            ),
        )
        .children(legend)
        .into_any_element()
}

fn cartesian(
    kind: ChartKind,
    series: &[Series],
    labels: &[String],
    bounds: Bounds<Pixels>,
    motion: Motion,
    window: &mut Window,
    cx: &mut App,
) {
    let bars = matches!(kind, ChartKind::Bar);
    let count = series
        .iter()
        .map(|s| s.values.len())
        .max()
        .unwrap_or(0)
        .max(labels.len());
    if count == 0 {
        return;
    }
    let values = series.iter().flat_map(|s| s.values.iter().copied());
    let scale = Scale::nice(values, !matches!(kind, ChartKind::Line));
    let ticks = scale.ticks();
    let tick_labels: Vec<String> = ticks.iter().map(|t| scale.label(*t)).collect();
    let longest = tick_labels.iter().map(|l| l.len()).max().unwrap_or(1) as f32;
    let width = bounds.size.width.as_f32();
    let height = bounds.size.height.as_f32();
    let left = (longest * 6.1).ceil() + 10.;
    // Room above the plot for the highlighted bar's value.
    let top = if bars { 16. } else { 8. };
    let right = width - if bars { 0. } else { 6. };
    let origin = point(
        px((bounds.origin.x.as_f32() + left).round()),
        px((bounds.origin.y.as_f32() + top).round()),
    );
    let plot_w = (right - left).max(0.).floor();
    let plot_h = (height - top - 22.).max(0.).floor();
    let y_of = |v: f64| scale.depth(v) * plot_h;
    let band = plot_w / count as f32;
    let x_of = |i: usize| {
        if bars {
            band * (i as f32 + 0.5)
        } else if count <= 1 {
            plot_w / 2.
        } else {
            i as f32 * plot_w / (count - 1) as f32
        }
    };

    // Grid lines and ticks.
    for (tick, label) in ticks.iter().zip(&tick_labels) {
        let y = y_of(*tick).round();
        window.paint_quad(gpui::fill(
            Bounds::new(
                origin + point(px(0.), px(y)),
                gpui::size(px(plot_w), px(1.)),
            ),
            content(0.07),
        ));
        axis().paint(
            label,
            origin + point(px(-10.), px(y)),
            Align::Right,
            window,
            cx,
        );
    }
    let stride = (count as f32 / (plot_w / 72.).floor().max(1.))
        .ceil()
        .max(1.) as usize;
    for (i, label) in labels.iter().enumerate().step_by(stride) {
        let align = if bars {
            Align::Center
        } else if i == 0 {
            Align::Left
        } else if i + 1 == count {
            Align::Right
        } else {
            Align::Center
        };
        let label = if label.chars().count() > 12 {
            format!("{}…", label.chars().take(11).collect::<String>())
        } else {
            label.clone()
        };
        axis().paint(
            &label,
            origin + point(px(x_of(i)), px(plot_h + 13.)),
            align,
            window,
            cx,
        );
    }

    let hover = pointer(bounds, window)
        .map(|(x, y)| (x - (origin.x - bounds.origin.x).as_f32(), y))
        .filter(|(x, _)| (0. ..=plot_w).contains(x));
    let title = |i: usize| {
        labels
            .get(i)
            .cloned()
            .unwrap_or_else(|| format!("#{}", i + 1))
    };
    let rows = |i: usize| -> Vec<(Hsla, String, String)> {
        series
            .iter()
            .filter_map(|s| {
                let v = s.values.get(i)?;
                Some((color(&s.color), s.label.clone(), reading(*v)))
            })
            .collect()
    };
    if bars {
        let hovered = hover.map(|(x, _)| ((x / band) as usize).min(count - 1));
        if let Some(i) = hovered {
            // A soft column behind the hovered category.
            window.paint_quad(gpui::fill(
                Bounds::new(
                    origin + point(px(band * i as f32), px(0.)),
                    gpui::size(px(band), px(plot_h)),
                ),
                content(0.04),
            ));
        }
        bar_marks(
            series, count, &scale, origin, plot_h, band, hovered, motion, window, cx,
        );
        if let Some(i) = hovered {
            let peak = series
                .iter()
                .filter_map(|s| s.values.get(i))
                .copied()
                .fold(f64::MIN, f64::max);
            readout(
                &title(i),
                &rows(i),
                origin
                    + point(
                        px(band * (i as f32 + 0.5)),
                        px(y_of(peak).min(plot_h - 20.)),
                    ),
                bounds,
                window,
                cx,
            );
        }
        return;
    }
    let points: Vec<Vec<[f32; 2]>> = series
        .iter()
        .map(|s| {
            s.values
                .iter()
                .enumerate()
                .map(|(i, v)| [x_of(i), y_of(*v)])
                .collect()
        })
        .collect();
    let curves: Vec<Curve> = points.iter().map(|p| Curve::new(p)).collect();
    // Lines draw in from the left; areas fill in behind them.
    let reach = motion.at(0., 900., window, cx) * plot_w;
    if matches!(kind, ChartKind::Area) {
        let baseline = y_of(scale.min.max(0.));
        let colors: Vec<Hsla> = series.iter().map(|s| color(&s.color)).collect();
        // Each area is one continuous fill, strongest under its line and
        // fading to the axis. Later series sit in front, as stacked paper
        // would.
        for (curve, color) in curves.iter().zip(&colors) {
            let line = drawn_to(&curve.samples(2.), curve, reach);
            if let Some(area) = area_outline(&line, baseline) {
                paint_shape(&area, origin, area_fill(*color), window);
            }
        }
    }
    let hovered = hover.map(|(x, _)| {
        if count <= 1 {
            0
        } else {
            ((x / plot_w) * (count - 1) as f32).round() as usize
        }
    });
    if let Some(i) = hovered {
        crosshair(origin, x_of(i), plot_h, window);
    }
    for (curve, (s, points)) in curves.iter().zip(series.iter().zip(&points)) {
        let c = color(&s.color);
        let samples = drawn_to(&curve.samples(2.), curve, reach);
        glowing_line(&samples, origin, 2., c, window);
        // The end marker rides the head of the line as it draws in.
        let head = if reach >= curve.last_x() {
            points.last().copied()
        } else {
            samples.last().copied()
        };
        if hovered.is_none()
            && let Some(head) = head
        {
            marker(window, origin + point(px(head[0]), px(head[1])), MARKER, c);
        }
        if let Some(p) = hovered.and_then(|i| points.get(i)) {
            marker(window, origin + point(px(p[0]), px(p[1])), MARKER, c);
        }
    }
    if let Some(i) = hovered {
        let top = points
            .iter()
            .filter_map(|p| p.get(i))
            .map(|p| p[1])
            .fold(plot_h, f32::min);
        readout(
            &title(i),
            &rows(i),
            origin + point(px(x_of(i)), px(top)),
            bounds,
            window,
            cx,
        );
    }
}

/// The round end marker of a line, as wide as two of the old cells.
const MARKER: f32 = 6.;

/// One bar, relative to the plot's origin.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Bar {
    x: f32,
    top: f32,
    width: f32,
    height: f32,
    /// Rises above the axis (rounded on top) or hangs below it.
    up: bool,
    series: usize,
    category: usize,
}

/// Lays out every bar: one flat mark per series and category, grouped
/// round each category's centre. `rise` is how far category `i` has grown.
fn bar_layout(
    series: &[Series],
    count: usize,
    scale: &Scale,
    plot_h: f32,
    band: f32,
    rise: impl Fn(usize) -> f32,
) -> Vec<Bar> {
    let n = series.len().max(1);
    let width = ((band * 0.7 - BAR_GAP * (n - 1) as f32) / n as f32)
        .clamp(1., MAX_BAR)
        .round();
    let group = width * n as f32 + BAR_GAP * (n - 1) as f32;
    let y_of = |v: f64| scale.depth(v) * plot_h;
    let zero = y_of(scale.min.max(0.).min(scale.max));
    let mut bars = Vec::new();
    for i in 0..count {
        let grown = rise(i);
        let start = (band * (i as f32 + 0.5) - group / 2.).round();
        for (j, s) in series.iter().enumerate() {
            let Some(value) = s.values.get(i) else {
                continue;
            };
            let end = zero + (y_of(*value) - zero) * grown;
            let (top, bottom) = (end.min(zero), end.max(zero));
            bars.push(Bar {
                x: start + j as f32 * (width + BAR_GAP),
                top,
                width,
                height: bottom - top,
                up: end <= zero,
                series: j,
                category: i,
            });
        }
    }
    bars
}

/// A mark's corners: rounded at the end away from the axis, never more than
/// half its width or its whole length.
fn bar_corners(bar: &Bar) -> Corners<Pixels> {
    let r = px(BAR_RADIUS.min(bar.width / 2.).min(bar.height).max(0.));
    let zero = px(0.);
    if bar.up {
        Corners {
            top_left: r,
            top_right: r,
            bottom_right: zero,
            bottom_left: zero,
        }
    } else {
        Corners {
            top_left: zero,
            top_right: zero,
            bottom_right: r,
            bottom_left: r,
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn bar_marks(
    series: &[Series],
    count: usize,
    scale: &Scale,
    origin: Point<Pixels>,
    plot_h: f32,
    band: f32,
    hovered: Option<usize>,
    motion: Motion,
    window: &mut Window,
    cx: &mut App,
) {
    let last = count - 1;
    // Each group rises from the axis, a beat after the one before.
    let rises: Vec<f32> = (0..count)
        .map(|i| motion.at((i as f32 * 30.).min(360.), 700., window, cx))
        .collect();
    let settled = rises.iter().all(|r| *r >= 1.);
    let bars = bar_layout(series, count, scale, plot_h, band, |i| rises[i]);
    let colors: Vec<Hsla> = series.iter().map(|s| color(&s.color)).collect();
    for bar in &bars {
        if bar.height <= 0. {
            continue;
        }
        // Flat fills; the hovered group comes up to full strength.
        let alpha = if hovered == Some(bar.category) {
            1.
        } else {
            BAR_ALPHA
        };
        window.paint_quad(
            fill(
                Bounds::new(
                    origin + point(px(bar.x), px(bar.top)),
                    size(px(bar.width), px(bar.height)),
                ),
                faint(colors[bar.series], colors[bar.series].a * alpha),
            )
            .corner_radii(bar_corners(bar)),
        );
    }
    // With one series, the latest value is written over its bar once it has
    // risen. A group's value would be ambiguous.
    let last_top = bars
        .iter()
        .filter(|b| b.category == last)
        .map(|b| b.top)
        .next_back();
    if let ([s], Some(top)) = (series, last_top)
        && settled
        && hovered.is_none()
        && let Some(value) = s.values.get(last)
    {
        Label::mono(10., content(0.9)).paint(
            &compact(*value, scale.step / 10.),
            origin + point(px(band * (last as f32 + 0.5)), px(top - 9.)),
            Align::Center,
            window,
            cx,
        );
    }
}

/// The closed outline under a drawn line, down to `baseline`.
fn area_outline(line: &[[f32; 2]], baseline: f32) -> Option<Vec<[f32; 2]>> {
    let (first, last) = (*line.first()?, *line.last()?);
    if line.len() < 2 {
        return None;
    }
    let mut area = line.to_vec();
    area.push([last[0], baseline]);
    area.push([first[0], baseline]);
    Some(area)
}

/// A continuous vertical fade of `color` over the shape it fills, from its
/// top edge to the axis, so an area reads as one soft sheet, not halftone.
fn area_fill(color: Hsla) -> gpui::Background {
    let dim = if super::dither::light() { 0.7 } else { 1. };
    linear_gradient(
        180.,
        linear_color_stop(faint(color, AREA_TOP * dim), 0.),
        linear_color_stop(faint(color, AREA_BOTTOM * dim), 1.),
    )
}

/// Fills the closed polygon `points` (relative to `origin`).
fn paint_shape(
    points: &[[f32; 2]],
    origin: Point<Pixels>,
    color: impl Into<gpui::Background>,
    window: &mut Window,
) {
    if points.len() < 3 {
        return;
    }
    let mut path = PathBuilder::fill();
    for (i, p) in points.iter().enumerate() {
        let p = origin + point(px(p[0]), px(p[1]));
        if i == 0 {
            path.move_to(p);
        } else {
            path.line_to(p);
        }
    }
    path.close();
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}

/// Points along a circle of `radius` round `center`, from angle `from` to
/// `to` in radians clockwise from twelve o'clock, about 2px apart.
fn arc_points(center: [f32; 2], radius: f32, from: f32, to: f32) -> Vec<[f32; 2]> {
    let steps = ((to - from).abs() * radius / 2.).ceil().max(2.) as usize;
    (0..=steps)
        .map(|i| {
            let a = from + (to - from) * i as f32 / steps as f32;
            [center[0] + radius * a.sin(), center[1] - radius * a.cos()]
        })
        .collect()
}

/// A solid arc of `width` with round ends, for gauges.
#[allow(clippy::too_many_arguments)]
fn stroke_arc(
    origin: Point<Pixels>,
    center: [f32; 2],
    radius: f32,
    from: f32,
    to: f32,
    width: f32,
    color: Hsla,
    window: &mut Window,
) {
    if to <= from {
        return;
    }
    let points = arc_points(center, radius, from, to);
    super::paint_path(&points, origin, 1., width, false, color, window);
    for p in [points[0], points[points.len() - 1]] {
        window.paint_quad(
            fill(
                Bounds::new(
                    origin + point(px(p[0] - width / 2.), px(p[1] - width / 2.)),
                    size(px(width), px(width)),
                ),
                color,
            )
            .corner_radii(px(width / 2.)),
        );
    }
}

/// A ring slice between radii `inner` and `outer`, from `from` to `to`.
fn ring_slice(center: [f32; 2], inner: f32, outer: f32, from: f32, to: f32) -> Vec<[f32; 2]> {
    let mut points = arc_points(center, outer, from, to);
    let mut back = arc_points(center, inner, from, to);
    back.reverse();
    points.extend(back);
    points
}

/// One rounded calendar-style cell: a flat fill, or a neutral outline when
/// it holds nothing.
pub(crate) fn paint_cell(window: &mut Window, at: Point<Pixels>, ink: Option<Hsla>) {
    let bounds = Bounds::new(at, size(px(CELL_SIDE), px(CELL_SIDE)));
    let quad = match ink {
        Some(color) => fill(bounds, color),
        None => fill(bounds, transparent_black())
            .border_widths(px(CELL_EDGE))
            .border_color(empty_cell_edge()),
    };
    window.paint_quad(quad.corner_radii(px(CELL_RADIUS)));
}

/// The sparkline under a stat: a line over a continuous fade.
pub(super) fn trend(values: Vec<f64>, tint: Hsla, motion: Motion) -> AnyElement {
    const HEIGHT: f32 = 56.;
    canvas(
        |_, _, _| {},
        move |bounds, _, window, cx| {
            if values.len() < 2 {
                return;
            }
            let origin = point(
                px(bounds.origin.x.as_f32().round()),
                px(bounds.origin.y.as_f32().round()),
            );
            let width = bounds.size.width.as_f32().floor();
            let height = HEIGHT;
            let low = values.iter().copied().fold(f64::MAX, f64::min);
            let high = values.iter().copied().fold(f64::MIN, f64::max);
            let range = if high > low { high - low } else { 1. };
            let (top, floor) = (6., height * 0.3);
            let points: Vec<[f32; 2]> = values
                .iter()
                .enumerate()
                .map(|(i, v)| {
                    [
                        i as f32 / (values.len() - 1) as f32 * width,
                        top + (1. - ((v - low) / range) as f32) * (height - top - floor),
                    ]
                })
                .collect();
            let curve = Curve::new(&points);
            let reach = motion.at(150., 900., window, cx) * width;
            let samples = drawn_to(&curve.samples(2.), &curve, reach);
            if let Some(area) = area_outline(&samples, height) {
                paint_shape(&area, origin, area_fill(tint), window);
            }
            glowing_line(&samples, origin, 1.5, tint, window);
            if let Some(end) = samples.last() {
                marker(
                    window,
                    origin + point(px(end[0].min(width - MARKER / 2.)), px(end[1])),
                    MARKER,
                    tint,
                );
            }
        },
    )
    .w_full()
    .h(px(HEIGHT))
    .into_any_element()
}

/// A signed change drawn with an arrow in the good or bad colour.
pub(super) fn delta(text: &str, lower_is_better: bool) -> AnyElement {
    let down = text.starts_with('-') || text.starts_with('−');
    let tone = color(if down != lower_is_better {
        &ThemeColor::Negative
    } else {
        &ThemeColor::Positive
    });
    div()
        .flex()
        .items_center()
        .gap_1()
        .flex_shrink_0()
        .text_size(px(12.))
        .font_family(crate::fonts::mono())
        .text_color(tone)
        .child(if down { "▼" } else { "▲" })
        .child(text.to_owned())
        .into_any_element()
}

/// Splits a leading signed change off a stat's detail: "+12.4% vs last
/// month" becomes ("+12.4%", "vs last month").
pub(super) fn split_delta(detail: &str) -> Option<(&str, &str)> {
    let mut chars = detail.chars();
    let sign = chars.next()?;
    if !matches!(sign, '+' | '-' | '−') || !chars.next()?.is_ascii_digit() {
        return None;
    }
    let (delta, rest) = detail.split_once(' ').unwrap_or((detail, ""));
    Some((delta, rest.trim()))
}

/// A radial dial: a solid arc over its track, with round ends.
pub(super) fn gauge(
    label: String,
    value: f64,
    min: f64,
    max: f64,
    unit: Option<String>,
    token: ThemeColor,
    motion: Motion,
) -> AnyElement {
    /// The dial's open sweep, centred on six o'clock.
    const SPAN: f32 = 0.75 * TAU;
    const START: f32 = -0.375 * TAU;
    let ratio = ((value - min) / (max - min)).clamp(0., 1.) as f32;
    let format = move |value: f64| match unit.as_deref() {
        Some("%") => format!("{}%", compact(value, 1.)),
        Some(unit) => format!("{} {unit}", compact(value, 0.1)),
        None => compact(value, 0.1),
    };
    let size = 220f32;
    let outer = size / 2. - 4.;
    let height = size / 2. + (outer + 3.) * std::f32::consts::FRAC_1_SQRT_2 + 18.;
    canvas(
        |_, _, _| {},
        move |bounds, _, window, cx| {
            let tint = color(&token);
            let size = size.min(bounds.size.width.as_f32());
            let left = ((bounds.size.width.as_f32() - size) / 2.).round();
            let origin = point(
                px((bounds.origin.x.as_f32() + left).round()),
                px(bounds.origin.y.as_f32().round()),
            );
            let center = [size / 2., size / 2.];
            let outer = size / 2. - 4.;
            let thickness = (size * 0.12).round().max(6.);
            let middle = outer - thickness / 2.;
            // The arc sweeps out as the reading counts up.
            let grow = motion.at(0., 1000., window, cx);
            let reading = format(min + (value - min) * grow as f64);
            // Round ends reach past the angle by half the stroke; start and
            // end inside the span by that much so the dial keeps its shape.
            let inset = (thickness / 2.) / middle;
            let (from, to) = (START + inset, START + SPAN - inset);
            stroke_arc(
                origin,
                center,
                middle,
                from,
                to,
                thickness,
                faint(tint, 0.14),
                window,
            );
            let reach = ratio * grow;
            if reach > 0. {
                stroke_arc(
                    origin,
                    center,
                    middle,
                    from,
                    from + (to - from) * reach,
                    thickness,
                    tint,
                    window,
                );
            }
            let at = |dx: f32, dy: f32| origin + point(px(center[0] + dx), px(center[1] + dy));
            Label::sans((size * 0.15).round(), content(1.), FontWeight::SEMIBOLD).paint(
                &reading,
                at(0., -4.),
                Align::Center,
                window,
                cx,
            );
            Label::sans(12., content(0.6), FontWeight::NORMAL).paint(
                &label,
                at(0., size * 0.1 + 6.),
                Align::Center,
                window,
                cx,
            );
            let ends = middle * std::f32::consts::FRAC_1_SQRT_2;
            for (dx, value) in [(-ends, min), (ends, max)] {
                axis().paint(
                    &compact(value, 1.),
                    at(dx, ends + thickness / 2. + 12.),
                    Align::Center,
                    window,
                    cx,
                );
            }
        },
    )
    .w_full()
    .h(px(height))
    .into_any_element()
}

/// The angle of a slice boundary after `running` of `total`.
fn slice_edges(slices: &[Slice], total: f64) -> Vec<f32> {
    let mut edges = Vec::with_capacity(slices.len());
    let mut running = 0.;
    for s in slices {
        edges.push((running / total.max(1e-9)) as f32 * TAU);
        running += s.value.max(0.);
    }
    edges
}

/// Parts of a whole as a solid ring with a legend.
pub(super) fn donut(
    slices: Vec<Slice>,
    label: Option<String>,
    value: Option<String>,
    motion: Motion,
    id: SharedString,
) -> AnyElement {
    const SIZE: f32 = 184.;
    /// The space between two slices, measured along the ring's middle.
    const GAP: f32 = 2.;
    let total: f64 = slices.iter().map(|s| s.value.max(0.)).sum();
    let total_reading = value.unwrap_or_else(|| {
        let s = format!("{total:.0}");
        if total.abs() >= 1e4 {
            // 106000 → 106,000: the hole has room for the full figure.
            let digits: Vec<char> = s.chars().collect();
            let mut out = String::new();
            for (i, c) in digits.iter().enumerate() {
                if i > 0 && (digits.len() - i).is_multiple_of(3) && c.is_ascii_digit() {
                    out.push(',');
                }
                out.push(*c);
            }
            out
        } else {
            compact(total, 0.1)
        }
    });
    let legend = div()
        .flex_1()
        .min_w(px(140.))
        .max_w(px(320.))
        .flex()
        .flex_col()
        .gap_2()
        .children(slices.iter().map(|s| {
            let share = if total > 0. {
                s.value / total * 100.
            } else {
                0.
            };
            div()
                .flex()
                .items_center()
                .gap_2()
                .text_size(px(12.))
                .child(swatch(color(&s.color)))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_color(content(0.8))
                        .child(s.label.clone()),
                )
                .child(
                    div()
                        .font_family(crate::fonts::mono())
                        .text_color(content(0.5))
                        .child(format!("{} · {share:.0}%", compact(s.value, 0.1))),
                )
        }));
    let ring = canvas(
        |_, _, _| {},
        move |bounds, _, window, cx| {
            let origin = point(
                px(bounds.origin.x.as_f32().round()),
                px(bounds.origin.y.as_f32().round()),
            );
            let half = SIZE / 2.;
            let outer = half - 6.;
            let inner = outer - (SIZE * 0.17).round();
            let center_xy = [half, half];
            // The ring sweeps round from twelve o'clock.
            let sweep = motion.at(0., 900., window, cx) * TAU;
            let angle_of = |dx: f32, dy: f32| {
                let a = dx.atan2(-dy);
                if a < 0. { a + TAU } else { a }
            };
            let edges = slice_edges(&slices, total);
            let shown = slices.iter().filter(|s| s.value > 0.).count();
            // The hovered slice stays bright and the others dim.
            let hovered = pointer(bounds, window).and_then(|(x, y)| {
                let (dx, dy) = (x - half, y - half);
                let r = (dx * dx + dy * dy).sqrt();
                (r >= inner - 3. && r <= outer + 3.)
                    .then(|| edges.iter().rposition(|e| angle_of(dx, dy) >= *e))
                    .flatten()
            });
            let half_gap = if shown > 1 {
                GAP / 2. / ((outer + inner) / 2.)
            } else {
                0.
            };
            for (i, s) in slices.iter().enumerate() {
                if s.value <= 0. {
                    continue;
                }
                let start = edges[i];
                let end = edges.get(i + 1).copied().unwrap_or(TAU);
                let (from, to) = (start + half_gap, end.min(sweep) - half_gap);
                if to <= from {
                    continue;
                }
                let c = color(&s.color);
                let c = if hovered.is_some_and(|h| h != i) {
                    faint(c, 0.25)
                } else {
                    c
                };
                paint_shape(
                    &ring_slice(center_xy, inner, outer, from, to),
                    origin,
                    c,
                    window,
                );
            }
            let center = origin + point(px(half), px(half));
            // The middle names the hovered slice, else the whole.
            let (caption, figure, share) = match hovered.and_then(|h| slices.get(h)) {
                Some(s) => (
                    Some(s.label.clone()),
                    reading(s.value),
                    Some(format!("{:.0}%", s.value / total.max(1e-9) * 100.)),
                ),
                None => (label.clone(), total_reading.clone(), None),
            };
            if let Some(caption) = &caption {
                let caption: String = caption.to_uppercase().chars().take(18).collect();
                axis().paint(
                    &caption,
                    center - point(px(0.), px(16.)),
                    Align::Center,
                    window,
                    cx,
                );
            }
            let fit = ((inner * 2. - 16.) / (figure.chars().count().max(1) as f32 * 0.62)).min(26.);
            Label::sans(fit.floor(), content(1.), FontWeight::SEMIBOLD).paint(
                &figure,
                center + point(px(0.), px(if caption.is_some() { 4. } else { 0. })),
                Align::Center,
                window,
                cx,
            );
            if let Some(share) = share {
                axis().paint(
                    &share,
                    center + point(px(0.), px(24.)),
                    Align::Center,
                    window,
                    cx,
                );
            }
        },
    )
    .size_full();
    div()
        .w_full()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_6()
        .child(hoverable(id).size(px(SIZE)).flex_shrink_0().child(ring))
        .child(legend)
        .into_any_element()
}

/// A heatmap cell's fill strength for `value` of the largest `high`, before
/// it grows in: a quarter for the faintest, solid for the largest.
fn heat_alpha(value: f64, high: f64) -> Option<f32> {
    (value > 0.).then(|| 0.25 + 0.75 * (value / high.max(1e-9)).min(1.) as f32)
}

/// A grid of rounded squares, as the Contributions calendar: flat cells in
/// the series colour, empty ones as a neutral outline.
pub(super) fn heatmap(
    values: Vec<Vec<f64>>,
    rows: Vec<String>,
    columns: Vec<String>,
    token: ThemeColor,
    motion: Motion,
    id: SharedString,
) -> AnyElement {
    let width = values.first().map_or(0, Vec::len) as i32;
    let gutter = if rows.is_empty() { 0. } else { 34. };
    let top = if columns.is_empty() { 0. } else { 18. };
    let height = top + values.len() as f32 * CELL_PITCH;
    let high = values
        .iter()
        .flatten()
        .copied()
        .fold(0f64, f64::max)
        .max(1e-9);
    let map = canvas(
        |_, _, _| {},
        move |bounds, _, window, cx| {
            let tint = color(&token);
            let origin = point(
                px((bounds.origin.x.as_f32() + gutter).round()),
                px((bounds.origin.y.as_f32() + top).round()),
            );
            let room = bounds.size.width.as_f32() - gutter;
            // A narrow heatmap keeps its latest columns, as calendars do.
            let fits = (((room + CELL_PITCH - CELL_SIDE) / CELL_PITCH).floor() as i32).max(1);
            let skip = (width - fits).max(0);
            // Each column fills in, left to right.
            let levels: Vec<f32> = (0..fits)
                .map(|c| motion.at(c as f32 * 14., 420., window, cx))
                .collect();
            let hovered = pointer(bounds, window).and_then(|(x, y)| {
                let (x, y) = (x - gutter, y - top);
                if x < 0. || y < 0. {
                    return None;
                }
                let (c, r) = ((x / CELL_PITCH) as i32, (y / CELL_PITCH) as i32);
                (c < fits && (r as usize) < values.len()).then_some((c, r))
            });
            for (r, row) in values.iter().enumerate() {
                for c in 0..fits.min(width - skip) {
                    let Some(v) = row.get((c + skip) as usize) else {
                        continue;
                    };
                    let at = origin + point(px(c as f32 * CELL_PITCH), px(r as f32 * CELL_PITCH));
                    let ink = heat_alpha(*v, high).map(|alpha| {
                        let mut alpha = alpha * levels[c as usize];
                        // The hovered square lights up.
                        if hovered == Some((c, r as i32)) {
                            alpha = (alpha + 0.3).min(1.);
                        }
                        faint(tint, tint.a * alpha)
                    });
                    paint_cell(window, at, ink);
                }
            }
            for (i, label) in rows.iter().enumerate() {
                // Every other row, as calendars label Mon, Wed, Fri.
                if rows.len() > 4 && i % 2 == 1 {
                    continue;
                }
                axis().paint(
                    label,
                    origin + point(px(-gutter), px(i as f32 * CELL_PITCH + CELL_SIDE / 2.)),
                    Align::Left,
                    window,
                    cx,
                );
            }
            // Each new label (a month over its weeks) is written where it
            // starts, when it clears the one before.
            let mut previous: Option<(&String, f32)> = None;
            for (i, label) in columns.iter().enumerate().skip(skip as usize) {
                let x = (i - skip as usize) as f32 * CELL_PITCH;
                if previous.is_some_and(|(p, at)| p == label || x - at < 36.) {
                    continue;
                }
                previous = Some((label, x));
                axis().paint(
                    label,
                    origin + point(px(x), px(-top / 2.)),
                    Align::Left,
                    window,
                    cx,
                );
            }
            if let Some((c, r)) = hovered
                && let Some(v) = values
                    .get(r as usize)
                    .and_then(|row| row.get((c + skip) as usize))
            {
                let name = [
                    rows.get(r as usize).cloned(),
                    columns.get((c + skip) as usize).cloned(),
                ]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(" · ");
                let square = CELL_SIDE;
                readout(
                    &name,
                    &[(tint, "Value".into(), reading(*v))],
                    origin
                        + point(
                            px(c as f32 * CELL_PITCH + square),
                            px(r as f32 * CELL_PITCH + square / 2.),
                        ),
                    bounds,
                    window,
                    cx,
                );
            }
        },
    )
    .size_full();
    hoverable(id)
        .w_full()
        .h(px(height))
        .child(map)
        .into_any_element()
}

/// A rounded progress bar: a solid fill over a faint track.
pub(super) fn progress(
    label: String,
    value: f64,
    max: f64,
    detail: Option<String>,
    token: ThemeColor,
    motion: Motion,
) -> AnyElement {
    const HEIGHT: f32 = 8.;
    let ratio = (value / max).clamp(0., 1.) as f32;
    let bar = canvas(
        |_, _, _| {},
        move |bounds, _, window, cx| {
            let tint = color(&token);
            let origin = point(
                px(bounds.origin.x.as_f32().round()),
                px(bounds.origin.y.as_f32().round()),
            );
            let width = bounds.size.width.as_f32().floor();
            let grow = motion.at(0., 800., window, cx);
            let head = (width * ratio * grow).round();
            window.paint_quad(
                fill(
                    Bounds::new(origin, size(px(width), px(HEIGHT))),
                    faint(tint, 0.14),
                )
                .corner_radii(px(HEIGHT / 2.)),
            );
            if head > 0. {
                let filled = Bounds::new(origin, size(px(head.max(HEIGHT)), px(HEIGHT)));
                glow(window, filled, tint, 0.3);
                window.paint_quad(fill(filled, tint).corner_radii(px(HEIGHT / 2.)));
            }
        },
    )
    .w_full()
    .h(px(HEIGHT));
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap_2()
        .child(
            div()
                .flex()
                .items_baseline()
                .gap_2()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(px(13.))
                        .child(label),
                )
                .child(
                    div()
                        .font_family(crate::fonts::mono())
                        .text_size(px(12.))
                        .text_color(content(0.55))
                        .child(format!("{:.0}%", ratio * 100.)),
                ),
        )
        .child(bar)
        .children(detail.map(|d| div().text_size(px(12.)).text_color(content(0.55)).child(d)))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use solar_core::visual::{Series, ThemeColor};

    fn series(values: &[f64]) -> Series {
        Series {
            label: "s".into(),
            values: values.to_vec(),
            color: ThemeColor::Accent,
        }
    }

    #[test]
    fn stat_details_lend_their_leading_change_to_the_delta() {
        assert_eq!(
            super::split_delta("+12.4% vs last month"),
            Some(("+12.4%", "vs last month"))
        );
        assert_eq!(super::split_delta("-3"), Some(("-3", "")));
        assert_eq!(super::split_delta("requests per day"), None);
        assert_eq!(super::split_delta("+ more"), None);
    }

    #[test]
    fn charts_paint_no_halftone_cells() {
        // The round visual language: no Bayer cells left in any chart.
        let source = include_str!("charts.rs");
        for pattern in [
            concat!("ink", "ed("),
            concat!("Grid", "::"),
            concat!(".pa", "int(window, |col"),
        ] {
            assert!(!source.contains(pattern), "charts still use {pattern}");
        }
    }

    #[test]
    fn each_bar_is_one_flat_mark_with_a_rounded_end() {
        let data = [series(&[4., 8., 2.]), series(&[6., 1., 3.])];
        let scale = Scale::nice(data.iter().flat_map(|s| s.values.clone()), true);
        let (plot_h, band) = (120., 60.);
        let bars = bar_layout(&data, 3, &scale, plot_h, band, |_| 1.);
        // One mark per series and category, nothing more.
        assert_eq!(bars.len(), 6);
        for bar in &bars {
            assert!(bar.up && bar.height > 0. && bar.width <= MAX_BAR);
            assert!(
                (bar.top + bar.height - plot_h).abs() < 0.01,
                "sits on the axis"
            );
            let corners = bar_corners(bar);
            assert!(corners.top_left > px(0.) && corners.top_right > px(0.));
            assert_eq!(corners.bottom_left, px(0.));
            assert!(corners.top_left.as_f32() <= bar.width / 2.);
        }
        // Bars of one group don't overlap and stay inside their band.
        for i in 0..3 {
            let group: Vec<_> = bars.iter().filter(|b| b.category == i).collect();
            assert!(group[0].x + group[0].width < group[1].x);
            assert!(
                group[0].x >= band * i as f32
                    && group[1].x + group[1].width <= band * (i + 1) as f32
            );
        }
        // A bar still rising is shorter, with a radius no longer than itself.
        let low = bar_layout(&data, 3, &scale, plot_h, band, |_| 0.01);
        for bar in &low {
            assert!(bar_corners(bar).top_left.as_f32() <= bar.height + 1e-4);
        }
    }

    #[test]
    fn negative_bars_hang_below_the_axis_rounded_at_the_bottom() {
        let data = [series(&[-5., 5.])];
        let scale = Scale::nice([-5., 5.], true);
        let bars = bar_layout(&data, 2, &scale, 100., 40., |_| 1.);
        assert!(!bars[0].up && bars[1].up);
        let corners = bar_corners(&bars[0]);
        assert_eq!(corners.top_left, px(0.));
        assert!(corners.bottom_left > px(0.));
    }

    #[test]
    fn arcs_and_ring_slices_follow_their_circle() {
        let points = arc_points([50., 50.], 40., 0., TAU / 4.);
        assert!((points[0][0] - 50.).abs() < 1e-3 && (points[0][1] - 10.).abs() < 1e-3);
        let end = points[points.len() - 1];
        assert!((end[0] - 90.).abs() < 1e-3 && (end[1] - 50.).abs() < 1e-3);
        for p in &points {
            assert!(((p[0] - 50.).hypot(p[1] - 50.) - 40.).abs() < 1e-3);
        }
        // Smooth: neighbours a couple of pixels apart at most.
        for w in points.windows(2) {
            assert!((w[0][0] - w[1][0]).hypot(w[0][1] - w[1][1]) <= 2.01);
        }
        let slice = ring_slice([50., 50.], 30., 40., 0., 1.);
        let r = |p: &[f32; 2]| (p[0] - 50.).hypot(p[1] - 50.);
        assert!(
            slice
                .iter()
                .all(|p| (r(p) - 30.).abs() < 1e-3 || (r(p) - 40.).abs() < 1e-3)
        );
    }

    #[test]
    fn slices_split_the_whole_turn() {
        let slice = |value| Slice {
            label: "x".into(),
            value,
            color: ThemeColor::Accent,
        };
        let edges = slice_edges(&[slice(1.), slice(1.), slice(2.)], 4.);
        assert_eq!(edges, vec![0., TAU / 4., TAU / 2.]);
    }

    #[test]
    fn heat_cells_fill_flat_and_empty_ones_stay_outlined() {
        assert_eq!(heat_alpha(0., 10.), None);
        assert_eq!(heat_alpha(10., 10.), Some(1.));
        let faint = heat_alpha(1., 10.).unwrap();
        assert!(faint > 0.25 && faint < 0.4);
        // The calendar's geometry from the board: 12pt cells, 15pt pitch.
        assert_eq!(
            (CELL_SIDE, CELL_PITCH, CELL_RADIUS, CELL_EDGE),
            (12., 15., crate::geometry::RADIUS_CONTROL, 1.5)
        );
    }
}
