pub(crate) use crate::geometry::{self, Rounding};
use gpui::{AnyElement, Div, Hsla, Role, Stateful, Svg, div, img, prelude::*, px, rgb, rgba, svg};
// Shared appearance tokens. Interaction fills use translucent content ink
// rather than opaque replacement greys.
pub(crate) const CHAT: u32 = 0x141414;
pub(crate) const TEXT: u32 = 0xebebeb;
pub(crate) const MUTED: u32 = 0x969696;
pub(crate) const ACCENT: u32 = 0x4da3f5;
/// Solar Blue: only the active Send and Stop faces wear it, with black ink
/// (client rule). Its old light variant is listed so a saved preference
/// holding either is read as the reserved colour, not as an accent.
pub(crate) const SOLAR_BLUE: u32 = 0xa9c9ff;
const SOLAR_RESERVED: [u32; 2] = [SOLAR_BLUE, 0x0050d8];
pub(crate) const COLUMN: f32 = 832.;
/// The transcript's side padding inside `COLUMN`: the docked composer's
/// 10px inset, 1px border and 12px text padding, so prose lines up with the
/// composer's text as it scrolls past.
pub(crate) const COLUMN_PAD: f32 = 23.;
pub(crate) const TITLE_BAR_HEIGHT: f32 = 40.;
pub(crate) const TITLE_TAB_TEXT_SIZE: f32 = 13.;
pub(crate) const TITLE_TAB_MAX_WIDTH: f32 = 224.;
pub(crate) const PANE_HEADER_HEIGHT: f32 = 36.;
/// Every tab's plate: title, file and terminal tabs, and the new-tab button.
pub(crate) const TAB_PLATE_HEIGHT: f32 = 27.;

/// Attachment previews keep a fixed crop, independent of image dimensions.
pub(crate) fn attachment_thumbnail(source: impl Into<gpui::ImageSource>) -> gpui::AnyElement {
    div()
        .size(px(36.))
        .min_w(px(36.))
        .min_h(px(36.))
        .max_w(px(36.))
        .max_h(px(36.))
        .flex_shrink_0()
        .rounded_row()
        .overflow_hidden()
        .child(
            img(source)
                .size(px(36.))
                .aspect_square()
                .flex_shrink_0()
                .rounded_row()
                .object_fit(gpui::ObjectFit::Cover),
        )
        .into_any_element()
}

#[derive(Clone, Copy, PartialEq)]
struct Tokens {
    light: bool,
    ink: Hsla,
    accent: Hsla,
    user_accent: Option<Hsla>,
    shell: Hsla,
    pane: Hsla,
    inset_pane: Hsla,
    /// The palette's opaque `solid` role: Solar's graphite field.
    solid: Hsla,
    /// The Solar palette in dark mode: graphite composer and menus, Solar
    /// Blue send button, and the horizon on the empty home.
    solar: bool,
    /// The Solar palette in either mode: Solar Blue is reserved for Send and
    /// Stop, every other accent role is a neutral (client, 2026-11-24).
    solar_palette: bool,
    /// Solar on see-through glass: secondary ink is lifted so small labels
    /// keep their contrast over a bright desktop.
    glass_ink: bool,
    /// In light appearances, the faintest secondary ink alpha that still
    /// reads at 4.5:1 on a selected row (QA audit M12); 0 in dark ones.
    light_ink_floor: f32,
    syntax: [u32; 11],
    diff: [u32; 4],
    diff_strong: bool,
}
thread_local! {
    /// What views paint with: the target, or a step of the tween toward it.
    static TOKENS: std::cell::RefCell<Option<Tokens>> = const { std::cell::RefCell::new(None) };
    static TARGET: std::cell::RefCell<Option<Tokens>> = const { std::cell::RefCell::new(None) };
    static TWEEN: std::cell::Cell<Option<(Tokens, std::time::Instant)>> = const { std::cell::Cell::new(None) };
}
/// Switching to a project with other colors blends into them over this long.
const TWEEN_LENGTH: std::time::Duration = std::time::Duration::from_millis(360);

#[cfg(test)]
pub(crate) fn configure(p: &crate::settings::Preferences, system_light: bool) -> bool {
    configure_project(p, None, system_light, false)
}
/// Paint with `project`'s colors in place of the app-wide ones. With
/// `animate`, a change of colors blends from what is on screen; call again
/// each frame while [`tweening`] so the blend advances. Returns whether the
/// painted colors changed.
pub(crate) fn configure_project(
    p: &crate::settings::Preferences,
    project: Option<&solar_core::project_appearance::ProjectTheme>,
    system_light: bool,
    animate: bool,
) -> bool {
    let light = p.theme == "light" || (p.theme == "system" && system_light);
    let (workspace_theme, accent_color, hue, saturation, dark_lightness) = match project {
        Some(t) => (
            t.workspace_theme.as_str(),
            t.accent_color.as_deref(),
            t.hue,
            t.saturation,
            t.dark_lightness,
        ),
        None => (
            p.workspace_theme.as_str(),
            p.accent_color.as_deref(),
            p.theme_hue,
            p.theme_saturation,
            p.theme_dark_lightness,
        ),
    };
    let palette = crate::settings::palette(workspace_theme, light);
    let glass = window_glass(p, system_light);
    let solar = workspace_theme == "solar" && !light;
    let glass_alpha = if glass {
        glass_opacity(p.sidebar_opacity, solar)
    } else {
        1.
    };
    // Both layouts derive their surface roles from the same saved settings.
    let shell = gpui::hsla(
        hue.min(360) as f32 / 360.,
        saturation.min(100) as f32 / 100.,
        if light {
            0.97
        } else {
            dark_lightness.min(30) as f32 / 100.
        },
        glass_alpha,
    );
    let mut pane = shell;
    pane.a = if glass && p.body_glass { 0.28 } else { 1. };
    // The window already paints its glass tint. A glass content card reveals
    // that layer directly; adding another tint would hide the desktop twice.
    // Solid content keeps its deeper dark tone or white light appearance.
    let mut inset_pane = shell;
    inset_pane.l = if light { 1. } else { shell.l * 0.45 };
    inset_pane.a = if glass && p.body_glass { 0. } else { 1. };
    let solar_palette = workspace_theme == "solar";
    let custom = accent_color
        .filter(|s| s.len() == 7)
        .and_then(|s| u32::from_str_radix(s.trim_start_matches('#'), 16).ok())
        // In Solar, a saved Solar Blue (or its light variant) is the
        // reserved Send/Stop colour, not an accent for other roles.
        .filter(|c| !(solar_palette && SOLAR_RESERVED.contains(c)));
    let tokens = Tokens {
        light,
        light_ink_floor: if light {
            light_ink_floor(palette.content)
        } else {
            0.
        },
        ink: rgb(palette.content).into(),
        accent: rgb(custom.unwrap_or(palette.accent)).into(),
        user_accent: custom.map(|c| rgb(c).into()),
        shell,
        pane,
        inset_pane,
        solid: rgb(palette.solid).into(),
        solar,
        solar_palette,
        glass_ink: solar && glass_alpha < 1.,
        diff: diff_palette(&p.diff_palette, light),
        diff_strong: p.diff_palette == "high-contrast",
        syntax: syntax_palette(workspace_theme, light),
    };
    let now = std::time::Instant::now();
    if TARGET.with(|t| t.replace(Some(tokens))) != Some(tokens) {
        let shown = TOKENS.with(|t| *t.borrow());
        // A light/dark flip repaints too much at once to blend well.
        TWEEN.set(
            shown
                .filter(|shown| animate && shown.light == light)
                .map(|shown| (shown, now)),
        );
    }
    let painted = match TWEEN.get() {
        Some((from, start)) => {
            let t = (now - start).as_secs_f32() / TWEEN_LENGTH.as_secs_f32();
            if t >= 1. {
                TWEEN.set(None);
                tokens
            } else {
                // Ease out: quick to respond, gentle to settle.
                from.mix(&tokens, 1. - (1. - t).powi(3))
            }
        }
        None => tokens,
    };
    TOKENS.with(|current| current.replace(Some(painted)) != Some(painted))
}
/// Whether colors are still blending toward a project's theme.
pub(crate) fn tweening() -> bool {
    TWEEN.get().is_some()
}
impl Tokens {
    fn mix(&self, to: &Self, t: f32) -> Self {
        let color = |a: Hsla, b: Hsla| -> Hsla {
            let (a, b) = (a.to_rgb(), b.to_rgb());
            gpui::Rgba {
                r: a.r + (b.r - a.r) * t,
                g: a.g + (b.g - a.g) * t,
                b: a.b + (b.b - a.b) * t,
                a: a.a + (b.a - a.a) * t,
            }
            .into()
        };
        let hex = |a: u32, b: u32| -> u32 {
            [16, 8, 0].iter().fold(0, |out, shift| {
                let (a, b) = (((a >> shift) & 0xff) as f32, ((b >> shift) & 0xff) as f32);
                out | (((a + (b - a) * t).round() as u32) << shift)
            })
        };
        Self {
            ink: color(self.ink, to.ink),
            accent: color(self.accent, to.accent),
            // Going to or from the theme's own accent blends through it.
            user_accent: match (self.user_accent, to.user_accent) {
                (None, None) => None,
                (from, to_accent) => Some(color(
                    from.unwrap_or(self.accent),
                    to_accent.unwrap_or(to.accent),
                )),
            },
            shell: color(self.shell, to.shell),
            pane: color(self.pane, to.pane),
            inset_pane: color(self.inset_pane, to.inset_pane),
            solid: color(self.solid, to.solid),
            syntax: std::array::from_fn(|i| hex(self.syntax[i], to.syntax[i])),
            diff: std::array::from_fn(|i| hex(self.diff[i], to.diff[i])),
            ..*to
        }
    }
}

/// Platforms whose compositor blurs the desktop behind the window: macOS
/// vibrancy and Windows Acrylic. Linux blur is compositor-dependent, so it
/// stays opaque rather than exposing the raw desktop.
pub(crate) const GLASS_PLATFORM: bool = cfg!(any(target_os = "macos", target_os = "windows"));
pub(crate) fn window_glass(p: &crate::settings::Preferences, system_light: bool) -> bool {
    GLASS_PLATFORM && p.theme != "light" && !(p.theme == "system" && system_light)
}
/// The interface zoom (View ▸ Zoom In / Out, 50–200%) as a window zoom.
/// Every Solar window follows it, not only the main one (QA audit M10).
pub(crate) fn interface_zoom(cx: &gpui::App) -> f32 {
    cx.try_global::<crate::settings::Preferences>()
        .map_or(1., |p| p.ui_scale.clamp(50, 200) as f32 / 100.)
}
/// Keeps a secondary window at the interface zoom; call it from the
/// window's root render. The change lands after the frame, so layout never
/// runs against a viewport that changes mid-draw.
pub(crate) fn follow_interface_zoom(window: &mut gpui::Window, cx: &mut gpui::App) {
    let zoom = interface_zoom(cx);
    if (window.content_zoom() - zoom).abs() >= f32::EPSILON {
        window.defer(cx, move |window, cx| window.set_content_zoom(zoom, cx));
    }
}
/// What the compositor puts behind a window that does or doesn't paint glass.
pub(crate) fn window_backdrop(glass: bool) -> gpui::WindowBackgroundAppearance {
    if glass && GLASS_PLATFORM {
        gpui::WindowBackgroundAppearance::Blurred
    } else {
        gpui::WindowBackgroundAppearance::Opaque
    }
}
pub(crate) fn accent_color() -> Hsla {
    TOKENS.with(|t| {
        t.borrow()
            .as_ref()
            .map(|t| t.accent)
            .unwrap_or_else(|| rgb(ACCENT).into())
    })
}
pub(crate) fn content(alpha: f32) -> Hsla {
    let (mut color, glass_ink, solar, floor): (Hsla, bool, bool, f32) = TOKENS.with(|t| {
        t.borrow()
            .as_ref()
            .map(|t| (t.ink, t.glass_ink, t.solar, t.light_ink_floor))
            .unwrap_or_else(|| (rgb(TEXT).into(), false, false, 0.))
    });
    // Solar never uses blue-grey (client decision, 2026-11-24): its icy
    // #EAF2FF is for full-strength text only. Every faded ink (secondary
    // text, counts, times, shortcuts, placeholders, washes and hairlines)
    // fades pure white instead, so its grey is neutral.
    if solar && alpha < 1. {
        color = white(1.);
    }
    color.a = if glass_ink {
        glass_ink_alpha(alpha)
    } else if floor > 0. {
        light_ink_alpha(alpha, floor)
    } else {
        alpha
    };
    color
}

/// The light surface secondary text must read on: a selected row, ink at
/// 10% over the window's #F7F7F7. White and the window read better still.
const LIGHT_TEXT_SURFACE: f32 = 0.88;
/// WCAG AA for text, with a little margin for rounding.
const TEXT_CONTRAST: f32 = 4.6;

/// sRGB channel (0–1) to linear light.
fn linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}
/// Linear light back to an sRGB channel.
fn gamma(l: f32) -> f32 {
    if l <= 0.0031308 {
        l * 12.92
    } else {
        1.055 * l.powf(1. / 2.4) - 0.055
    }
}
fn luminance(c: gpui::Rgba) -> f32 {
    0.2126 * linear(c.r) + 0.7152 * linear(c.g) + 0.0722 * linear(c.b)
}

/// The least alpha at which `ink` over `LIGHT_TEXT_SURFACE` reaches
/// `TEXT_CONTRAST` (grey approximation of the ink).
fn light_ink_floor(ink: u32) -> f32 {
    let ink: gpui::Rgba = rgb(ink);
    let ink = gamma(luminance(ink));
    let surface = LIGHT_TEXT_SURFACE;
    let target = gamma((linear(surface) + 0.05) / TEXT_CONTRAST - 0.05);
    ((surface - target) / (surface - ink).max(0.01)).clamp(0., 1.)
}

/// Secondary ink (30–85% of the ink: section labels, hints, times, counts,
/// Deny) is lifted in light appearances so the faintest reads at 4.5:1 and
/// the levels keep their order (QA audit M12: 30% read at 2.1:1, 50% at
/// 3.95:1). Fills and hairlines (under 30%) and full ink are left as they
/// are.
fn light_ink_alpha(alpha: f32, floor: f32) -> f32 {
    const LOW: f32 = 0.3;
    const HIGH: f32 = 0.85;
    if !(LOW..HIGH).contains(&alpha) {
        alpha
    } else if floor >= HIGH {
        alpha.max(floor)
    } else {
        floor + (alpha - LOW) * (HIGH - floor) / (HIGH - LOW)
    }
}

/// A fixed colour (status, diff, error) used as text or an icon. In light
/// appearances it darkens, keeping its hue, until it reads at 4.5:1 on a
/// light row (QA audit M12); dark appearances keep it.
pub(crate) fn legible(color: impl Into<Hsla>) -> Hsla {
    let color: Hsla = color.into();
    if !is_light() {
        return color;
    }
    let surface = linear(LIGHT_TEXT_SURFACE);
    let ratio = |c: Hsla| (surface + 0.05) / (luminance(c.to_rgb()) + 0.05);
    if ratio(color) >= TEXT_CONTRAST {
        return color;
    }
    let (mut low, mut high) = (0., color.l);
    for _ in 0..24 {
        let mid = (low + high) / 2.;
        if ratio(Hsla { l: mid, ..color }) >= TEXT_CONTRAST {
            low = mid;
        } else {
            high = mid;
        }
    }
    Hsla { l: low, ..color }
}

/// The muted grey for secondary labels: #969696 in dark appearances, the
/// lifted secondary ink in light ones (QA audit M12: #969696 on white was
/// 2.96:1).
pub(crate) fn muted() -> Hsla {
    if is_light() {
        content(0.5)
    } else {
        rgb(MUTED).into()
    }
}

/// Solar never lets the desktop show through more than a quarter: at the
/// slider's 15% the window is still 75% black, so a bright wallpaper reads
/// as dark slate rather than milky grey and the home horizon stays visible.
/// The slider's 15–100% range maps onto that 75–100%.
pub(crate) const SOLAR_GLASS_FLOOR: f32 = 0.75;

/// How opaque the window's tint is for a saved sidebar opacity.
pub(crate) fn glass_opacity(sidebar_opacity: u32, solar: bool) -> f32 {
    let saved = sidebar_opacity.clamp(15, 100) as f32 / 100.;
    if solar {
        SOLAR_GLASS_FLOOR + (1. - SOLAR_GLASS_FLOOR) * (saved - 0.15) / 0.85
    } else {
        saved
    }
}

/// Secondary ink (section labels, counts, times, hints: 30–70% of the ink)
/// moves a fifth of the way toward full ink on Solar glass. Fills and
/// hairlines (under 30%) and full ink are left as they are.
fn glass_ink_alpha(alpha: f32) -> f32 {
    if (0.3..0.7).contains(&alpha) {
        alpha + (1. - alpha) * 0.2
    } else {
        alpha
    }
}

/// `[data-composer-box]::before` uses content ink at 3% over its backdrop.
/// Light mode instead gives the box the solid `background-base` surface.
pub(crate) fn composer_fill() -> Hsla {
    if solar() {
        return solid_fill();
    }
    let light = TOKENS.with(|tokens| tokens.borrow().as_ref().is_some_and(|t| t.light));
    if light {
        let mut background = shell_fill();
        background.a = 1.;
        background
    } else {
        content(0.03)
    }
}

/// The inset composer's frost; the solid light surface has no backdrop blur.
pub(crate) fn composer_blur() -> f32 {
    let light = TOKENS.with(|tokens| tokens.borrow().as_ref().is_some_and(|t| t.light));
    if light || solar() { 0. } else { 24. }
}

/// Whether the Solar palette paints in dark mode.
pub(crate) fn solar() -> bool {
    TOKENS.with(|tokens| tokens.borrow().as_ref().is_some_and(|t| t.solar))
}
/// The palette's opaque `solid` role; Solar's graphite field.
pub(crate) fn solid_fill() -> Hsla {
    TOKENS
        .with(|tokens| tokens.borrow().as_ref().map(|t| t.solid))
        .unwrap_or_else(|| rgb(CHAT).into())
}
/// Solar's control outline on focus: neutral white at 45% (≈ #737373 on
/// black). Solar never uses blue-grey (client decision, 2026-11-24).
const SOLAR_CONTROL_BORDER_ALPHA: f32 = 0.45;

/// The accent picked in Settings; `None` keeps the theme's neutral ink.
fn user_accent() -> Option<Hsla> {
    TOKENS.with(|t| t.borrow().as_ref().and_then(|t| t.user_accent))
}
/// `var(--user-accent-color, var(--color-accent))`.
pub(crate) fn picked_accent() -> Hsla {
    user_accent().unwrap_or_else(accent_color)
}
/// `.user-message-bubble`: a picked accent tints sent messages at 24%.
pub(crate) fn user_bubble_fill() -> Hsla {
    user_accent().map_or(content(0.1), |a| a.opacity(0.24))
}
/// `.user-message-bubble[data-draft]`: an 8% wash inside a 38% dashed edge.
pub(crate) fn draft_bubble_fill() -> Hsla {
    user_accent().map_or(content(0.04), |a| a.opacity(0.08))
}
pub(crate) fn draft_bubble_edge() -> Hsla {
    user_accent().map_or(content(0.3), |a| a.opacity(0.38))
}
/// `.primary-action` under `has-user-accent`: the accent, with black or white
/// ink by its relative luminance; `None` keeps the default solid button.
pub(crate) fn primary_action(enabled: bool) -> Option<(Hsla, Hsla)> {
    primary_action_for(true, enabled)
}
/// The composer button's colours for a face: `send_stop` for Send and Stop,
/// false for Queue, Steer, Save draft and Start. In Solar only Send and Stop
/// wear Solar Blue; the other faces take the Primary ink with inverse ink.
pub(crate) fn primary_action_for(send_stop: bool, enabled: bool) -> Option<(Hsla, Hsla)> {
    let accent = match user_accent() {
        Some(accent) => accent,
        // Solar Blue lights the send button only once it can send, with
        // black ink; at rest it is a graphite key with muted ink.
        None if solar_palette() => {
            if !enabled {
                return solar().then(|| (solid_fill(), content(0.55)));
            }
            return Some(if send_stop {
                (send_stop_fill(), black(1.))
            } else if is_light() {
                (rgb(SOLAR_PRIMARY_LIGHT).into(), white(1.))
            } else {
                (rgb(SOLAR_PRIMARY_DARK).into(), black(1.))
            });
        }
        None => return None,
    };
    if !enabled {
        return Some((accent.opacity(0.28), content(0.35)));
    }
    let rgba = accent.to_rgb();
    let linear = |v: f32| {
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    let luminance = 0.2126 * linear(rgba.r) + 0.7152 * linear(rgba.g) + 0.0722 * linear(rgba.b);
    Some((
        accent,
        if luminance > 0.179 {
            black(1.)
        } else {
            white(1.)
        },
    ))
}

/// Selected text is tinted with the accent; light surfaces get a paler wash
/// so dark ink stays readable on top. Solar uses its neutral highlight.
pub(crate) fn text_selection() -> Hsla {
    solar_text_highlight(true)
        .unwrap_or_else(|| accent_color().opacity(if is_light() { 0.2 } else { 0.35 }))
}

// Solar roles from the Solar Blue replacement table (Identité & Design
// System, 2026-11-29). Each returns `None` outside the Solar palette, so the
// other palettes keep MonoCode's accent exactly. Every grey is neutral
// (equal channels): Solar never uses blue-grey.
pub(crate) const SOLAR_PRIMARY_DARK: u32 = 0xeaf2ff;
pub(crate) const SOLAR_PRIMARY_LIGHT: u32 = 0x171717;
pub(crate) const SOLAR_FOCUS_DARK: u32 = 0x929292;
pub(crate) const SOLAR_FOCUS_LIGHT: u32 = 0x595959;

/// The Solar palette, dark or light.
pub(crate) fn solar_palette() -> bool {
    TOKENS.with(|tokens| tokens.borrow().as_ref().is_some_and(|t| t.solar_palette))
}
fn solar_pick(dark: u32, light: u32) -> Option<Hsla> {
    solar_palette().then(|| rgb(if is_light() { light } else { dark }).into())
}
/// The fill of the active Send and Stop faces, and nothing else.
pub(crate) fn send_stop_fill() -> Hsla {
    rgb(SOLAR_BLUE).into()
}
/// Primary: labels, underlined links, check marks, unread dots.
pub(crate) fn solar_primary() -> Option<Hsla> {
    solar_pick(SOLAR_PRIMARY_DARK, SOLAR_PRIMARY_LIGHT)
}
/// Primary in Solar, the accent elsewhere: unread dots, check marks, links.
pub(crate) fn primary_or_accent() -> Hsla {
    solar_primary().unwrap_or_else(accent_color)
}
/// Focus in Solar, the accent elsewhere: rings, insertion bars, outlines.
pub(crate) fn focus_or_accent() -> Hsla {
    solar_focus().unwrap_or_else(accent_color)
}
/// Primary in Solar, a fixed MonoCode colour elsewhere.
pub(crate) fn primary_or_accent_hex(hex: u32) -> Hsla {
    solar_primary().unwrap_or_else(|| rgb(hex).into())
}
/// Focus in Solar, a fixed MonoCode colour elsewhere.
pub(crate) fn focus_or_hex(hex: u32) -> Hsla {
    solar_focus().unwrap_or_else(|| rgb(hex).into())
}
/// Secondary in Solar, a fixed MonoCode colour elsewhere.
pub(crate) fn secondary_or_hex(hex: u32) -> Hsla {
    solar_secondary().unwrap_or_else(|| rgb(hex).into())
}
/// Secondary in Solar, the accent elsewhere: activity, secondary icons.
pub(crate) fn secondary_or_accent() -> Hsla {
    solar_secondary().unwrap_or_else(accent_color)
}
/// Solar links share the Primary ink with body text, so an interactive
/// link is underlined; other palettes tell links apart by their accent.
pub(crate) fn link_underline(link: bool) -> Option<gpui::UnderlineStyle> {
    (link && solar_palette()).then_some(gpui::UnderlineStyle {
        thickness: px(1.),
        color: None,
        wavy: false,
    })
}
/// Hover on a link to a file or tool target: `hex` elsewhere; in Solar the
/// Primary ink, underlined to show the action.
pub(crate) fn link_hover(hex: u32) -> impl Fn(gpui::StyleRefinement) -> gpui::StyleRefinement {
    move |style| {
        let style = style.text_color(primary_or_accent_hex(hex));
        if solar_palette() {
            style.underline()
        } else {
            style
        }
    }
}
/// The ink on a Primary fill: black on dark, white on light.
pub(crate) fn solar_on_primary() -> Option<Hsla> {
    solar_palette().then(|| if is_light() { white(1.) } else { black(1.) })
}
/// Secondary: activity status, secondary icons (`status.running`).
pub(crate) fn solar_secondary() -> Option<Hsla> {
    solar_pick(STATUS_RUNNING_DARK, STATUS_RUNNING_LIGHT)
}
/// Focus: functional rings and strokes.
pub(crate) fn solar_focus() -> Option<Hsla> {
    solar_pick(SOLAR_FOCUS_DARK, SOLAR_FOCUS_LIGHT)
}
/// A neutral wash: white at `alpha` on dark, black at two thirds of it on
/// light (selection is white 15% / black 10%).
pub(crate) fn solar_wash(alpha: f32) -> Option<Hsla> {
    solar_palette().then(|| {
        if is_light() {
            black(alpha * 2. / 3.)
        } else {
            white(alpha)
        }
    })
}
/// Selected rows and options.
pub(crate) fn solar_selection() -> Option<Hsla> {
    solar_wash(0.15)
}
/// Text highlight behind selected or matched text; the text keeps its ink.
/// Neutral white or black at the strength that gives the table's opaque
/// values on the theme's own surface (#414141 and #2B2B2B over black,
/// #D4D4D4 and #ECECEC over white), so a highlight painted over glyphs
/// still lets them read.
pub(crate) fn solar_text_highlight(active: bool) -> Option<Hsla> {
    solar_palette().then(|| match (is_light(), active) {
        (false, true) => white(0x41 as f32 / 255.),
        (false, false) => white(0x2b as f32 / 255.),
        (true, true) => black(1. - 0xd4 as f32 / 255.),
        (true, false) => black(1. - 0xec as f32 / 255.),
    })
}
/// A count in a pill: its fill and its ink.
pub(crate) fn solar_count_badge() -> Option<(Hsla, Hsla)> {
    solar_palette().then(|| {
        if is_light() {
            (rgb(0xd4d4d4).into(), rgb(SOLAR_PRIMARY_LIGHT).into())
        } else {
            (rgb(0x454545).into(), rgb(SOLAR_PRIMARY_DARK).into())
        }
    })
}
/// The track of a switch that is on; the knob stays white.
pub(crate) fn solar_toggle_track() -> Option<Hsla> {
    solar_pick(0x727272, 0x595959)
}
/// A switch that is on: Solar's neutral track, the accent elsewhere.
pub(crate) fn toggle_on_fill() -> Hsla {
    solar_toggle_track().unwrap_or_else(accent_color)
}

/// Light mode lifts the solid composer off the matching page with a soft
/// two-layer drop; dark mode's frosted box needs no shadow.
pub(crate) fn composer_shadow() -> Vec<gpui::BoxShadow> {
    if !is_light() {
        return Vec::new();
    }
    vec![
        gpui::BoxShadow::new(px(0.), px(1.), black(0.04)).blur_radius(px(2.)),
        gpui::BoxShadow::new(px(0.), px(6.), black(0.07))
            .blur_radius(px(20.))
            .spread_radius(px(-4.)),
    ]
}

/// `status.running` from the design system: the neutral grey of the working
/// arc (#9F9F9F dark, #595959 light). Never blue-grey (client, 2026-11-24).
pub(crate) const STATUS_RUNNING_DARK: u32 = 0x9f9f9f;
pub(crate) const STATUS_RUNNING_LIGHT: u32 = 0x595959;
pub(crate) fn status_running() -> Hsla {
    rgb(if is_light() {
        STATUS_RUNNING_LIGHT
    } else {
        STATUS_RUNNING_DARK
    })
    .into()
}

/// Light themes paint floating surfaces opaque instead of frosting them.
pub(crate) fn is_light() -> bool {
    TOKENS.with(|tokens| tokens.borrow().as_ref().is_some_and(|t| t.light))
}
/// The opaque card behind popovers and modals in light themes, and wherever
/// the renderer has no backdrop blur.
pub(crate) fn floating_fill() -> Hsla {
    if solar() {
        return solid_fill();
    }
    let mut fill = if is_light() {
        inset_pane_fill()
    } else {
        pane_fill()
    };
    if is_light() {
        fill.l = fill.l.max(0.995);
    }
    fill.a = 1.;
    fill
}

pub(crate) fn composer_border(focused: bool) -> Hsla {
    if solar() {
        // White 12% at rest, the control outline while typing.
        return if focused {
            white(SOLAR_CONTROL_BORDER_ALPHA)
        } else {
            white(0.12)
        };
    }
    // Light: the focused field wears the keyboard's outline, #7E7E7E at
    // 3.79:1 (QA audit M12: 20% was 1.6:1).
    if focused && is_light() {
        return focus_ring();
    }
    content(if focused { 0.2 } else { 0.1 })
}

pub(crate) fn title_tab_fill(selected: bool, hovered: bool) -> Hsla {
    content(if selected {
        0.1
    } else if hovered {
        0.07
    } else {
        0.04
    })
}

/// The plate for session tabs in the title bar.
/// Headline ink owns inactive dimming; the plate never fades its children.
/// Its icon tile sits as far from the left edge as from the top and bottom.
pub(crate) fn title_tab_plate(selected: bool, hovered: bool) -> Div {
    div()
        .h(px(TAB_PLATE_HEIGHT))
        .rounded_row()
        .pl(px(crate::tab_tile::tab_tile_inset()))
        .pr_2()
        .flex()
        .items_center()
        .bg(title_tab_fill(selected, hovered))
}
pub(crate) fn shell_fill() -> Hsla {
    if let Some(fill) = TOKENS.with(|t| t.borrow().as_ref().map(|t| t.shell)) {
        return fill;
    }
    if GLASS_PLATFORM {
        // #0d0d0d at 80%, with the stylesheet's #ebebeb 5% wash above it.
        rgba(0x1b1b1bcf).into()
    } else {
        rgb(0x181818).into()
    }
}
pub(crate) fn pane_fill() -> Hsla {
    if let Some(fill) = TOKENS.with(|t| t.borrow().as_ref().map(|t| t.pane)) {
        return fill;
    }
    if GLASS_PLATFORM {
        rgba(0x06060666).into()
    } else {
        rgb(CHAT).into()
    }
}
/// The main pane's own fill. With Main pane glass on, Solar paints none:
/// the window's glass tint (never under 75% black) already covers the pane,
/// and a second tint made it darker and greyer than the sidebar (client,
/// 2026-11-25). Other palettes keep MonoCode's extra wash.
pub(crate) fn main_pane_fill() -> Hsla {
    let solar_glass = TOKENS.with(|t| {
        t.borrow()
            .as_ref()
            .is_some_and(|t| t.solar && t.inset_pane.a == 0.)
    });
    if solar_glass {
        gpui::transparent_black()
    } else {
        pane_fill()
    }
}
/// `--color-background-base`: the theme's opaque surface, also the ink on
/// solid `bg-content` buttons.
pub(crate) fn background_base() -> Hsla {
    let mut base = shell_fill();
    base.a = 1.;
    base
}
/// `--zen-rail`: ink 14% over the opaque base, the tree rails under tool
/// phases and orchestrator/operator rows. Opaque, so the curve and spine
/// overlapping where they meet don't stack into a brighter pixel.
pub(crate) fn rail_color() -> Hsla {
    // Solar mixes its rails from pure white, so they stay neutral grey.
    let ink = if solar() { white(1.) } else { content(1.) }.to_rgb();
    let base = background_base().to_rgb();
    let mix = |b: f32, i: f32| b + (i - b) * 0.14;
    gpui::Rgba {
        r: mix(base.r, ink.r),
        g: mix(base.g, ink.g),
        b: mix(base.b, ink.b),
        a: 1.,
    }
    .into()
}
/// Apply to surrounding chrome, leaving the content on the window's glass.
pub(crate) fn inset_chrome_wash() -> Hsla {
    content(0.05)
}
/// The sidebar's fill as one opaque colour, for what must match it (a
/// badge's cutout): the shell washed like the inset chrome.
pub(crate) fn sidebar_backdrop() -> Hsla {
    let mut fill = shell_fill();
    fill.a = 1.;
    fill.blend(inset_chrome_wash())
}
/// The main pane's fill as one opaque colour, for a badge's cutout on the
/// Team screen or a Mono's page: the shell under the pane's own wash.
pub(crate) fn pane_backdrop() -> Hsla {
    let mut fill = shell_fill();
    fill.a = 1.;
    let pane = main_pane_fill();
    if pane.a >= 1. { pane } else { fill.blend(pane) }
}
pub(crate) fn inset_pane_fill() -> Hsla {
    TOKENS
        .with(|tokens| tokens.borrow().as_ref().map(|t| t.inset_pane))
        .unwrap_or_else(pane_fill)
}
pub(crate) fn section_label(label: &'static str) -> Div {
    div()
        .h(px(28.))
        .px_2()
        .flex_shrink_0()
        .flex()
        .items_center()
        .gap_1()
        .text_size(px(12.))
        .font_weight(gpui::FontWeight::MEDIUM)
        .text_color(content(0.5))
        .child(div().flex_1().child(label))
}
pub(crate) fn icon(path: &'static str, side: f32) -> Svg {
    svg()
        .path(path)
        .size(px(side))
        .text_color(content(0.5))
        .flex_shrink_0()
}
/// A provider's brand fill for its icon tile, top and bottom of a gentle
/// gradient. `None` for a multicolour logo that keeps a light tile.
pub(crate) fn provider_tile(provider: &str) -> Option<(Hsla, Hsla)> {
    let (top, bottom) = match provider {
        "claude" => (0xE3876A, 0xD06A49),
        "antigravity" => return None,
        // The violet-to-pink of its mark.
        "omp" => (0xC45BE0, 0x8A5CF2),
        "cursor" | "grok" | "pi" | "fx" => (0x343434, 0x161616),
        "opencode" => (0x3B3636, 0x1F1C1C),
        "hermes" | "devin" => (0x3A3A3E, 0x1E1E22),
        // Codex: the blue of its mark's gradient.
        _ => (0x7A8CFF, 0x4048FF),
    };
    Some((rgb(top).into(), rgb(bottom).into()))
}

/// The provider's mark in white, to sit on its [`provider_tile`] colour.
/// A multicolour logo sits on a neutral tile in that tile's ink.
pub(crate) fn provider_glyph(provider: &str, side: f32) -> AnyElement {
    let (path, scale) = match provider {
        // A multicolour logo on a neutral tile: one colour, like the rest.
        "antigravity" => {
            return svg()
                .path("antigravity.svg")
                .size(px(side))
                .text_color(crate::tab_tile::tile_ink())
                .flex_shrink_0()
                .into_any_element();
        }
        // Codex's mark without the white disc behind it, so the prompt cut
        // out of it shows the tile's colour.
        "codex" => ("codex-glyph.svg", 1.),
        "claude" => ("claude.svg", 1.),
        "cursor" => ("cursor.svg", 1.),
        "grok" => ("grok.svg", 1.),
        "opencode" => ("opencode.svg", 1.),
        "pi" => ("pi.svg", 1.),
        "omp" => ("omp.svg", 1.),
        "fx" => ("fx.svg", 1.),
        "hermes" => ("hermes.svg", 0.72),
        "devin" => ("devin.svg", 0.88),
        _ => ("codex-glyph.svg", 1.),
    };
    svg()
        .path(path)
        .size(px(side * scale))
        .text_color(gpui::white())
        .flex_shrink_0()
        .into_any_element()
}

pub(crate) fn provider_icon(provider: &str, side: f32) -> Div {
    let (path, monochrome, scale) = match provider {
        "claude" => ("claude.svg", false, 1.),
        "cursor" => ("cursor.svg", true, 1.),
        "grok" => ("grok.svg", true, 1.),
        "opencode" => ("opencode.svg", true, 1.),
        "antigravity" => ("antigravity.svg", false, 1.),
        "pi" => ("pi.svg", true, 1.),
        "omp" => ("omp.svg", false, 1.),
        "fx" => ("fx.svg", true, 1.),
        "hermes" => ("hermes.svg", true, 0.72),
        "devin" => ("devin.svg", true, 0.88),
        _ => ("codex.svg", false, 1.),
    };
    // Like React's currentColor / CSS masks, GPUI's SVG mask follows the theme.
    // Image rendering preserves brand colors but has no inherited currentColor.
    let mark = if monochrome {
        svg()
            .path(path)
            .size(px(side * scale))
            .text_color(content(1.))
            .flex_shrink_0()
            .into_any_element()
    } else {
        img(path).size(px(side)).flex_shrink_0().into_any_element()
    };
    div()
        .size(px(side))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .child(mark)
}
/// The keyboard's outline: neutral ink at 55% in dark appearances; in light
/// ones the lightest neutral that still reads at 3:1, so it never draws a
/// near-black line (QA audit M2, M5, M12; Direction créative, 2026-12-03).
pub(crate) fn focus_ring() -> Hsla {
    if is_light() {
        rgb(LIGHT_FOCUS_GREY).into()
    } else {
        content(0.55)
    }
}
/// #7E7E7E: the lightest neutral at 3:1 on every light surface a ring
/// meets: 3.02:1 on a selected row (#DEDEDE), 3.79:1 on the #F7F7F7 window
/// and field, 4.06:1 on white. A control outline needs 3:1, not text's 4.5;
/// #858585 would fall to 2.74:1 on a selected row.
const LIGHT_FOCUS_GREY: u32 = 0x7E7E7E;

/// The label of a control that can't be used. WCAG asks no contrast of
/// it; it must read as clearly off next to live text. Dark appearances keep
/// the caller's `dark_alpha`; light ones paint #8A8A8A (3.22:1 on #F7F7F7),
/// well apart from secondary text, which starts at 4.87:1 (Direction
/// créative, 2026-12-03).
pub(crate) fn disabled_text(dark_alpha: f32) -> Hsla {
    if is_light() {
        rgb(LIGHT_DISABLED_TEXT).into()
    } else {
        content(dark_alpha)
    }
}
const LIGHT_DISABLED_TEXT: u32 = 0x8A8A8A;
/// Contrast ratio (WCAG) of `fg`, blended over the opaque `bg`, against `bg`.
#[cfg(test)]
pub(crate) fn contrast_over(fg: Hsla, bg: Hsla) -> f32 {
    let (f, b) = (fg.to_rgb(), bg.to_rgb());
    let mix = |f: f32, b: f32| f * fg.a + b * (1. - fg.a);
    let lin = |c: f32| {
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    let lum = |r: f32, g: f32, b: f32| 0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b);
    let top = lum(mix(f.r, b.r), mix(f.g, b.g), mix(f.b, b.b));
    let under = lum(b.r, b.g, b.b);
    (top.max(under) + 0.05) / (top.min(under) + 0.05)
}
/// Makes `control` reachable from the keyboard (QA audit 2026-11-29, M2):
/// a Tab stop that Enter and Space click, with a neutral outline while the
/// keyboard has it. The outline is a 1 pt border, transparent until then, so
/// focus moves nothing. Neutral grey at 55%: over 3:1 on Solar's black.
pub(crate) fn keyboard_control(control: Stateful<Div>) -> Stateful<Div> {
    control
        .focusable()
        .tab_stop(true)
        .border_1()
        .border_color(gpui::transparent_black())
        .focus_visible(|s| s.border_color(focus_ring()))
}
/// `keyboard_control` for a control that already draws its own border:
/// focus only brightens that border.
pub(crate) fn keyboard_reach(control: Stateful<Div>) -> Stateful<Div> {
    control
        .focusable()
        .tab_stop(true)
        .focus_visible(|s| s.border_color(content(0.55)))
}
/// The one icon button (lot E, F02): [`geometry::ICON_BUTTON`] square,
/// [`geometry::ICON_BUTTON_RADIUS`], one hover and one pressed fill, the
/// glyph in an [`geometry::ICON`] box.
pub(crate) fn icon_button(
    id: &'static str,
    label: &'static str,
    path: &'static str,
) -> Stateful<Div> {
    chrome_button(id, label, path, true)
}
pub(crate) fn icon_button_enabled(
    id: &'static str,
    label: &'static str,
    path: &'static str,
    enabled: bool,
) -> Stateful<Div> {
    chrome_button(id, label, path, enabled)
}
/// The icon button's frame without a glyph, for a control that paints its
/// own (a chevron that turns, a dot over the glyph): same square, corner and
/// fills as [`icon_button`]. Its one hover brightens the ink too: don't add
/// another `.hover` (GPUI allows one).
pub(crate) fn icon_button_frame(id: impl Into<gpui::ElementId>) -> Stateful<Div> {
    div()
        .id(id)
        .role(Role::Button)
        .cursor_pointer()
        .flex()
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .size(px(geometry::ICON_BUTTON))
        .rounded(px(geometry::ICON_BUTTON_RADIUS))
        .hover(|s| {
            s.bg(content(geometry::ICON_BUTTON_HOVER))
                .text_color(content(1.))
        })
        .active(|s| s.bg(content(geometry::ICON_BUTTON_PRESSED)))
}
fn chrome_button(
    id: &'static str,
    label: &'static str,
    path: &'static str,
    enabled: bool,
) -> Stateful<Div> {
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(label)
        .group("chrome-button")
        .cursor_pointer()
        .flex()
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .size(px(geometry::ICON_BUTTON))
        .rounded(px(geometry::ICON_BUTTON_RADIUS))
        .text_color(if enabled {
            content(0.5)
        } else {
            disabled_text(0.25)
        })
        .when(enabled, |d| {
            d.hover(|s| {
                s.bg(content(geometry::ICON_BUTTON_HOVER))
                    .text_color(content(1.))
            })
            .active(|s| s.bg(content(geometry::ICON_BUTTON_PRESSED)))
        })
        .child(
            icon(path, geometry::ICON)
                .text_color(if enabled {
                    content(0.5)
                } else {
                    disabled_text(0.25)
                })
                .when(enabled, |i| {
                    i.group_hover("chrome-button", |s| s.text_color(content(1.)))
                }),
        )
}
/// A plain text tooltip.
pub(crate) struct TextTip(pub gpui::SharedString);
impl gpui::Render for TextTip {
    fn render(&mut self, _: &mut gpui::Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
        div()
            .px(px(geometry::ROW_PADDING_X))
            .py(px(4.))
            .rounded(px(geometry::RADIUS_CONTROL))
            .bg(pane_fill())
            .border_1()
            .border_color(content(0.15))
            .text_size(px(12.))
            .text_color(content(1.))
            .child(self.0.clone())
    }
}
// `.primary-action` paints with literal white and black, not theme ink.
pub(crate) fn white(alpha: f32) -> Hsla {
    gpui::hsla(0., 0., 1., alpha)
}
pub(crate) fn black(alpha: f32) -> Hsla {
    gpui::hsla(0., 0., 0., alpha)
}

/// The most a Solar elevation layer darkens (charles-design-tips 7).
pub(crate) const SOLAR_SHADOW_ALPHA: f32 = 0.16;
/// Solar's raised surfaces (dialogs, the sidebar peek): a 1 pt ring, a tight
/// contact shadow and a soft lift, each at most 16% black and 28 pt of blur.
/// On Solar's black a black shadow cannot show; there the card's hairline
/// border carries the edge, and the layers read over code blocks, tables,
/// the horizon and the glass.
pub(crate) fn solar_elevation() -> Vec<gpui::BoxShadow> {
    let shade = black(SOLAR_SHADOW_ALPHA);
    vec![
        gpui::BoxShadow::new(px(0.), px(0.), shade).spread_radius(px(1.)),
        gpui::BoxShadow::new(px(0.), px(1.), shade).blur_radius(px(3.)),
        gpui::BoxShadow::new(px(0.), px(12.), shade)
            .blur_radius(px(28.))
            .spread_radius(px(-8.)),
    ]
}

const SYNTAX_KEYS: [&str; 11] = [
    "keyword", "callable", "string", "type", "tag", "number", "comment", "property", "meta",
    "invalid", "heading",
];
fn syntax_palette(theme: &str, light: bool) -> [u32; 11] {
    static PALETTES: std::sync::OnceLock<serde_json::Value> = std::sync::OnceLock::new();
    let palettes = PALETTES.get_or_init(|| {
        serde_json::from_str(include_str!("../assets/editor-palettes.json"))
            .expect("bundled editor palettes")
    });
    let palette = palettes.get(theme).unwrap_or(&palettes["default"]);
    let palette = &palette[if light { "light" } else { "dark" }];
    SYNTAX_KEYS.map(|key| {
        u32::from_str_radix(
            palette[key]
                .as_str()
                .unwrap_or("#ebebeb")
                .trim_start_matches('#'),
            16,
        )
        .unwrap_or(0xebebeb)
    })
}
pub(crate) fn syntax_color(kind: &str) -> Hsla {
    let name = kind
        .strip_prefix("var(--syntax-")
        .and_then(|s| s.strip_suffix(')'));
    let index = if kind == "var(--color-markdown-heading)" {
        Some(10)
    } else {
        name.and_then(|name| SYNTAX_KEYS.iter().position(|key| *key == name))
    };
    index.map_or_else(
        || content(1.),
        |index| {
            let color = TOKENS
                .with(|t| t.borrow().as_ref().map(|t| t.syntax[index]))
                .unwrap_or_else(|| syntax_palette("default", false)[index]);
            rgb(color).into()
        },
    )
}

fn diff_palette(name: &str, light: bool) -> [u32; 4] {
    match (name, light) {
        ("colorblind", false) => [0x388bfd, 0xdb6d28, 0x79c0ff, 0xffa657],
        ("colorblind", true) => [0x0969da, 0xbc4c00, 0x0550ae, 0x953800],
        ("high-contrast", false) => [0x58a6ff, 0xf0883e, 0xcae8ff, 0xffdfb6],
        ("high-contrast", true) => [0x0550ae, 0x953800, 0x032563, 0x471700],
        (_, true) => [0x10b981, 0xf43f5e, 0x047857, 0xbe123c],
        _ => [0x10b981, 0xf43f5e, 0x6ee7b7, 0xfda4af],
    }
}
pub(crate) fn diff_foreground(add: bool) -> Hsla {
    let index = if add { 2 } else { 3 };
    let color = TOKENS
        .with(|t| t.borrow().as_ref().map(|t| t.diff[index]))
        .unwrap_or_else(|| diff_palette("default", false)[index]);
    rgb(color).into()
}
pub(crate) fn diff_background(add: bool, gutter: bool) -> Hsla {
    let index = if add { 0 } else { 1 };
    let (color, strong) = TOKENS
        .with(|t| t.borrow().as_ref().map(|t| (t.diff[index], t.diff_strong)))
        .unwrap_or((diff_palette("default", false)[index], false));
    let mut color: Hsla = rgb(color).into();
    color.a = match (gutter, strong) {
        (true, true) => 0.45,
        (true, false) => 0.25,
        (false, true) => 0.28,
        _ => 0.15,
    };
    color
}

#[cfg(test)]
mod composer_tests {
    use super::*;

    #[test]
    fn composer_surface_matches_react_dark_ink_and_solid_light_background() {
        struct Restore(Option<Tokens>);
        impl Drop for Restore {
            fn drop(&mut self) {
                TOKENS.with(|tokens| *tokens.borrow_mut() = self.0);
            }
        }
        let _restore = Restore(TOKENS.with(|tokens| *tokens.borrow()));
        let mut preferences = crate::settings::Preferences::default();
        // MonoCode's own presets keep its frosted composer.
        preferences.apply_workspace_theme("default".into());
        configure(&preferences, false);
        assert!(!solar());
        assert_eq!(primary_action(true), None);
        assert_eq!(composer_fill(), content(0.03));
        assert_eq!(composer_blur(), 24.);
        assert_eq!(composer_border(false), content(0.1));
        assert_eq!(composer_border(true), content(0.2));

        preferences.theme = "light".into();
        preferences.theme_hue = 180;
        preferences.theme_saturation = 20;
        configure(&preferences, false);
        assert_eq!(composer_fill(), gpui::hsla(0.5, 0.2, 0.97, 1.));
        assert_eq!(composer_blur(), 0.);
        assert_eq!(composer_border(false), content(0.1));
        // Focused, the light field wears the keyboard's outline (QA M12).
        assert_eq!(composer_border(true), focus_ring());
    }

    #[test]
    fn solar_is_the_default_continuous_black_with_blue_kept_for_sending() {
        struct Restore(Option<Tokens>);
        impl Drop for Restore {
            fn drop(&mut self) {
                TOKENS.with(|tokens| *tokens.borrow_mut() = self.0);
            }
        }
        let _restore = Restore(TOKENS.with(|tokens| *tokens.borrow()));
        let mut preferences = crate::settings::Preferences::default();
        assert_eq!(preferences.workspace_theme, "solar");
        // Where the compositor blurs (macOS, Windows), Solar defaults to glass
        // with a see-through main pane (client, 2026-11-23 and 2026-11-25).
        if GLASS_PLATFORM {
            configure(&preferences, false);
            assert!(solar());
            assert_eq!(pane_fill().a, 0.28);
            assert_eq!(inset_pane_fill().a, 0.);
        }
        // The rest checks the opaque window, as on Linux or with glass off.
        preferences.sidebar_opacity = 100;
        preferences.body_glass = false;
        configure(&preferences, false);
        assert!(solar());
        // One opaque black for the sidebar, the pane and its inset card.
        let black: Hsla = rgb(0x000000).into();
        assert_eq!(background_base(), black);
        assert_eq!(pane_fill().l, 0.);
        assert_eq!(pane_fill().a, 1.);
        assert_eq!(inset_pane_fill().l, 0.);
        // Icy ink; graphite composer and menus, without frost.
        assert_eq!(content(1.), rgb(0xeaf2ff).into());
        assert_eq!(composer_fill(), rgb(0x171717).into());
        assert_eq!(floating_fill(), rgb(0x171717).into());
        assert_eq!(composer_blur(), 0.);
        assert_eq!(composer_border(true), white(0.45));
        // Solar Blue with black ink once the send button can send; the
        // generic accent is the neutral Secondary grey.
        assert_eq!(accent_color(), rgb(0x9f9f9f).into());
        assert_eq!(primary_action(true), Some((rgb(0xa9c9ff).into(), black)));
        let (rest, _) = primary_action(false).unwrap();
        assert_eq!(rest, rgb(0x171717).into());
        // A picked accent still wins, as in MonoCode.
        preferences.accent_color = Some("#ef4444".into());
        configure(&preferences, false);
        assert_eq!(primary_action(true).unwrap().0, rgb(0xef4444).into());
        // Light mode has no Solar variant yet.
        preferences.theme = "light".into();
        configure(&preferences, false);
        assert!(!solar());
    }

    #[test]
    fn solar_faded_ink_is_neutral_grey() {
        let mut preferences = crate::settings::Preferences {
            sidebar_opacity: 100,
            ..Default::default()
        };
        configure(&preferences, false);
        // Full-strength text keeps the icy white.
        assert_eq!(content(1.), rgb(0xeaf2ff).into());
        // Every faded ink is pure white faded: neutral on any grey.
        for alpha in [0.04, 0.1, 0.35, 0.5, 0.7, 0.9] {
            let ink = content(alpha).to_rgb();
            assert!(ink.r == ink.g && ink.g == ink.b && ink.r == 1., "{alpha}");
            assert_eq!(ink.a, alpha);
        }
        let rail = rail_color().to_rgb();
        assert!(rail.r == rail.g && rail.g == rail.b);
        // On Solar glass the lift still applies, still neutral.
        preferences.sidebar_opacity = 35;
        configure(&preferences, false);
        let ink = content(0.5).to_rgb();
        let lifted = if GLASS_PLATFORM { 0.6 } else { 0.5 };
        assert!((ink.a - lifted).abs() < 1e-6 && ink.r == ink.b);
    }

    #[test]
    fn solar_main_pane_glass_adds_no_second_tint() {
        let mut preferences = crate::settings::Preferences {
            body_glass: true,
            ..Default::default()
        };
        configure(&preferences, false);
        if GLASS_PLATFORM {
            assert_eq!(main_pane_fill().a, 0.);
        }
        // Without main pane glass, or outside Solar, the pane keeps its fill.
        preferences.body_glass = false;
        configure(&preferences, false);
        assert_eq!(main_pane_fill(), pane_fill());
        preferences.body_glass = true;
        preferences.apply_workspace_theme("default".into());
        configure(&preferences, false);
        assert_eq!(main_pane_fill(), pane_fill());
    }

    #[test]
    fn solar_elevation_is_three_light_layers() {
        let layers = solar_elevation();
        assert_eq!(layers.len(), 3);
        for layer in &layers {
            assert!(layer.color.a <= SOLAR_SHADOW_ALPHA);
            assert!(layer.blur_radius <= px(28.));
        }
        // A 1 pt ring, then a tight contact shadow, then the soft lift.
        assert_eq!(layers[0].spread_radius, px(1.));
        assert_eq!(layers[0].blur_radius, px(0.));
        assert!(layers[1].blur_radius < layers[2].blur_radius);
    }

    #[test]
    fn solar_glass_is_on_by_default_and_never_milky() {
        let preferences = crate::settings::Preferences::default();
        assert_eq!(preferences.sidebar_opacity, 35);
        assert!(preferences.body_glass);
        // Solar keeps at least 75% of its black over the desktop; the
        // slider's range maps onto 75–100%, so 100% is still opaque.
        assert_eq!(glass_opacity(15, true), SOLAR_GLASS_FLOOR);
        assert_eq!(glass_opacity(0, true), SOLAR_GLASS_FLOOR);
        assert_eq!(glass_opacity(100, true), 1.);
        let default = glass_opacity(preferences.sidebar_opacity, true);
        assert!(default > 0.8 && default < 0.82, "{default}");
        // Other palettes keep MonoCode's plain mapping.
        assert_eq!(glass_opacity(35, false), 0.35);
        // Secondary ink is lifted a fifth of the way on Solar glass; fills,
        // hairlines and full ink are not.
        assert!((glass_ink_alpha(0.5) - 0.6).abs() < 1e-6);
        assert!((glass_ink_alpha(0.3) - 0.44).abs() < 1e-6);
        assert_eq!(glass_ink_alpha(0.1), 0.1);
        assert_eq!(glass_ink_alpha(1.), 1.);
    }

    #[test]
    fn project_colors_replace_the_app_colors_and_blend_in() {
        let preferences = crate::settings::Preferences::default();
        configure(&preferences, false);
        let app_accent = accent_color();
        let theme = solar_core::project_appearance::ProjectTheme {
            accent_color: Some("#ef4444".into()),
            hue: 20,
            saturation: 40,
            ..Default::default()
        };
        assert!(configure_project(&preferences, Some(&theme), false, true));
        assert!(tweening());
        // The blend starts from the colors on screen.
        assert_eq!(accent_color(), app_accent);
        std::thread::sleep(TWEEN_LENGTH);
        configure_project(&preferences, Some(&theme), false, true);
        assert!(!tweening());
        assert_eq!(accent_color(), rgb(0xef4444).into());
        assert_eq!(picked_accent(), rgb(0xef4444).into());
        assert_eq!(shell_fill().h, 20. / 360.);
        // Without animation the app colors return at once.
        assert!(configure_project(&preferences, None, false, false));
        assert!(!tweening());
        assert_eq!(accent_color(), app_accent);
    }
}

#[cfg(test)]
mod solar_blue_tests {
    use super::*;

    struct Restore(Option<Tokens>);
    impl Drop for Restore {
        fn drop(&mut self) {
            TOKENS.with(|tokens| *tokens.borrow_mut() = self.0);
        }
    }
    fn restore() -> Restore {
        Restore(TOKENS.with(|tokens| *tokens.borrow()))
    }
    fn neutral(color: Hsla) -> bool {
        let c = color.to_rgb();
        (c.r - c.g).abs() < 1e-3 && (c.g - c.b).abs() < 1e-3
    }
    fn blue() -> Hsla {
        rgb(SOLAR_BLUE).into()
    }
    /// Every Solar role outside Send and Stop, for one mode.
    fn roles() -> Vec<(&'static str, Hsla)> {
        let (badge, badge_ink) = solar_count_badge().unwrap();
        vec![
            ("accent", accent_color()),
            ("picked accent", picked_accent()),
            ("secondary", solar_secondary().unwrap()),
            ("focus", solar_focus().unwrap()),
            ("selection", solar_selection().unwrap()),
            ("highlight", solar_text_highlight(true).unwrap()),
            ("highlight 2", solar_text_highlight(false).unwrap()),
            ("text selection", text_selection()),
            ("badge", badge),
            ("badge ink", badge_ink),
            ("toggle", solar_toggle_track().unwrap()),
            ("user bubble", user_bubble_fill()),
            ("draft bubble", draft_bubble_fill()),
            ("draft edge", draft_bubble_edge()),
        ]
    }

    #[test]
    fn solar_dark_keeps_solar_blue_for_send_and_stop_only() {
        let _restore = restore();
        let preferences = crate::settings::Preferences::default();
        configure(&preferences, false);
        assert!(solar_palette());
        assert_eq!(primary_action_for(true, true), Some((blue(), black(1.))));
        assert_eq!(primary_action(true), Some((blue(), black(1.))));
        // Queue, Steer, Save draft and Start: Primary with inverse ink.
        let (fill, ink) = primary_action_for(false, true).unwrap();
        assert_ne!(fill, blue());
        assert_eq!(fill, rgb(SOLAR_PRIMARY_DARK).into());
        assert_eq!(ink, black(1.));
        // At rest every face is the graphite key.
        assert_eq!(primary_action_for(true, false).unwrap().0, solid_fill());
        assert_eq!(solar_primary(), Some(rgb(0xeaf2ff).into()));
        for (role, color) in roles() {
            assert_ne!(color.opacity(1.), blue(), "{role}");
            if role != "badge ink" {
                assert!(neutral(color), "{role} is not neutral: {color:?}");
            }
        }
        assert_eq!(solar_secondary(), Some(rgb(0x9f9f9f).into()));
        assert_eq!(solar_focus(), Some(rgb(0x929292).into()));
        assert_eq!(solar_toggle_track(), Some(rgb(0x727272).into()));
    }

    #[test]
    fn solar_light_keeps_solar_blue_for_send_and_stop_only() {
        let _restore = restore();
        let preferences = crate::settings::Preferences {
            theme: "light".into(),
            ..Default::default()
        };
        configure(&preferences, false);
        assert!(solar_palette() && is_light() && !solar());
        assert_eq!(primary_action_for(true, true), Some((blue(), black(1.))));
        let (fill, ink) = primary_action_for(false, true).unwrap();
        assert_eq!(fill, rgb(SOLAR_PRIMARY_LIGHT).into());
        assert_eq!(ink, white(1.));
        // The old light variant #0050D8 is gone from every role.
        let old: Hsla = rgb(0x0050d8).into();
        for (role, color) in roles() {
            assert_ne!(color.opacity(1.), blue(), "{role}");
            assert_ne!(color.opacity(1.), old, "{role}");
            assert!(neutral(color), "{role} is not neutral: {color:?}");
        }
        assert_eq!(solar_primary(), Some(rgb(0x171717).into()));
        assert_eq!(solar_secondary(), Some(rgb(0x595959).into()));
    }

    #[test]
    fn a_saved_solar_blue_is_not_an_accent_but_other_picks_are_kept() {
        let _restore = restore();
        let mut preferences = crate::settings::Preferences {
            accent_color: Some("#A9C9FF".to_lowercase()),
            ..Default::default()
        };
        configure(&preferences, false);
        assert_eq!(accent_color(), rgb(0x9f9f9f).into());
        assert_eq!(user_bubble_fill(), content(0.1));
        assert_eq!(primary_action(true), Some((blue(), black(1.))));
        preferences.accent_color = Some("#0050d8".into());
        configure(&preferences, false);
        assert!(neutral(accent_color()));
        // Any other saved colour is still the user's accent.
        preferences.accent_color = Some("#ef4444".into());
        configure(&preferences, false);
        assert_eq!(accent_color(), rgb(0xef4444).into());
    }

    #[test]
    fn other_palettes_keep_their_own_accent() {
        let _restore = restore();
        let mut preferences = crate::settings::Preferences::default();
        preferences.apply_workspace_theme("default".into());
        configure(&preferences, false);
        assert!(!solar_palette());
        assert_eq!(accent_color(), rgb(ACCENT).into());
        assert_eq!(primary_or_accent(), accent_color());
        assert_eq!(focus_or_accent(), accent_color());
        assert_eq!(secondary_or_accent(), accent_color());
        assert_eq!(toggle_on_fill(), accent_color());
        assert_eq!(solar_selection(), None);
        assert_eq!(solar_count_badge(), None);
        assert_eq!(link_underline(true), None);
        assert_eq!(primary_action_for(false, true), None);
        assert_eq!(text_selection(), accent_color().opacity(0.35));
        // A palette preview of Solar shows the neutral accent.
        let (_, _, dark, light) = crate::settings::PALETTES[0];
        assert_eq!((dark.accent, light.accent), (0x9f9f9f, 0x595959));
    }
}

/// QA audit M12: the light appearance reaches WCAG AA.
#[cfg(test)]
mod light_contrast_tests {
    use super::*;

    fn light(workspace_theme: &str) {
        configure(
            &crate::settings::Preferences {
                theme: "light".into(),
                workspace_theme: workspace_theme.into(),
                ..Default::default()
            },
            true,
        );
    }
    /// The surfaces text sits on: white cards and menus, the #F7F7F7
    /// window, and a selected row (ink at 10% over the window).
    fn surfaces() -> [Hsla; 3] {
        let mut window = shell_fill();
        window.a = 1.;
        let row = content(0.1);
        let selected = gpui::Rgba {
            r: window.to_rgb().r * (1. - row.a) + row.to_rgb().r * row.a,
            g: window.to_rgb().g * (1. - row.a) + row.to_rgb().g * row.a,
            b: window.to_rgb().b * (1. - row.a) + row.to_rgb().b * row.a,
            a: 1.,
        };
        [white(1.), window, selected.into()]
    }

    #[test]
    fn secondary_text_reads_at_4_5_to_1_in_light_and_keeps_its_levels() {
        for palette in ["solar", "default", "harbor"] {
            light(palette);
            let mut previous = 0.;
            for step in 6..=20 {
                let alpha = step as f32 * 0.05;
                let ink = content(alpha);
                assert!(ink.a >= previous, "{palette}: levels keep their order");
                previous = ink.a;
                for surface in surfaces() {
                    let ratio = contrast_over(ink, surface);
                    assert!(ratio >= 4.5, "{palette} {alpha}: {ratio} on {surface:?}");
                }
            }
            // Fills and hairlines are not text: left as they were.
            assert_eq!(content(0.1).a, 0.1);
        }
        // Dark appearances are untouched: plain ink, or Solar glass's own
        // lift where the platform blurs the desktop (macOS, Windows).
        for opacity in [35, 100] {
            configure(
                &crate::settings::Preferences {
                    sidebar_opacity: opacity,
                    ..Default::default()
                },
                false,
            );
            let glass = TOKENS.with(|t| t.borrow().as_ref().is_some_and(|t| t.glass_ink));
            for step in 6..=20 {
                let alpha = step as f32 * 0.05;
                let want = if glass { glass_ink_alpha(alpha) } else { alpha };
                assert_eq!(content(alpha).a, want, "dark {alpha}, glass {glass}");
            }
            assert_eq!(focus_ring(), content(0.55));
            assert_eq!(disabled_text(0.3), content(0.3));
        }
    }

    #[test]
    fn disabled_text_stands_apart_from_secondary_text_in_light() {
        light("solar");
        let mut window = shell_fill();
        window.a = 1.;
        let disabled = contrast_over(disabled_text(0.3), window);
        assert!((3.0..3.5).contains(&disabled), "{disabled}");
        let gray = disabled_text(0.3).to_rgb();
        assert!(gray.r == gray.g && gray.g == gray.b, "neutral grey");
        // The faintest secondary text is clearly darker.
        assert!(contrast_over(content(0.3), window) - disabled > 1.5);
    }

    #[test]
    fn deny_muted_and_the_focused_field_pass_in_light() {
        light("solar");
        for surface in surfaces() {
            // Deny's label is ink at 50% (QA n8: 3.95:1 before).
            assert!(contrast_over(content(0.5), surface) >= 4.5);
            assert!(contrast_over(muted(), surface) >= 4.5);
        }
        let field = composer_fill();
        let focused = contrast_over(composer_border(true), field);
        // A control outline: 3:1, and no heavier than it needs (DC: 8:1
        // drew a near-black line).
        assert!((3.0..4.0).contains(&focused), "focused field {focused}");
        assert_eq!(composer_border(true), focus_ring(), "one focus grey");
        for surface in surfaces() {
            assert!(contrast_over(focus_ring(), surface) >= 3.);
        }
        let ring = focus_ring().to_rgb();
        assert!(ring.r == ring.g && ring.g == ring.b, "neutral grey");
        configure(&Default::default(), false);
        assert_eq!(muted(), rgb(MUTED).into());
    }

    #[test]
    fn fixed_status_colours_are_darkened_for_light_only() {
        let colours = [
            0xf87171, 0xfbbf24, 0xffb900, 0x2dd4bf, 0x34d399, 0x6ee7b7, 0xfda4af, 0xff6467,
            0xfca5a5, 0x4ade80, 0x10b981, 0xfcd34d, 0xf59e0b,
        ];
        light("solar");
        for colour in colours {
            let shown = legible(rgb(colour));
            let original: Hsla = rgb(colour).into();
            assert!(
                (shown.h - original.h).abs() < 1e-3,
                "{colour:06x} keeps its hue"
            );
            for surface in surfaces() {
                let ratio = contrast_over(shown, surface);
                assert!(ratio >= 4.5, "{colour:06x}: {ratio}");
            }
        }
        configure(&Default::default(), false);
        for colour in colours {
            assert_eq!(legible(rgb(colour)), rgb(colour).into(), "dark keeps it");
        }
    }

    #[test]
    fn code_in_diffs_and_fences_reads_in_light() {
        let colours = crate::syntax::theme_foregrounds();
        assert!(colours.len() > 10 && colours.contains(&0xd4d4d4));
        light("solar");
        // Code sits on a card, the window, or a fence (ink at 6%, lighter
        // than the selected row, the darkest surface here).
        for colour in &colours {
            let shown = crate::syntax::code_ink(*colour);
            for surface in surfaces() {
                let ratio = contrast_over(shown, surface);
                assert!(ratio >= 4.5, "{colour:06x}: {ratio}");
            }
        }
        configure(&Default::default(), false);
        assert_eq!(crate::syntax::code_ink(0xd4d4d4), rgb(0xd4d4d4).into());
    }
}
