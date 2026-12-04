//! Finishing geometry (lot E, CHARTE-FINITION.md): the validated tokens of
//! Identité & Design System, in logical points.
//!
//! Source of truth: `design/design-tokens.json`, a copy of
//! `02-identite/design-system/design-tokens.json`. The test below reads it,
//! so a token changed there fails here until this file follows.
//!
//! Rules:
//! - Every corner goes through a role (`rounded_row`, `rounded_control`, …);
//!   a nested corner is computed with [`inner_radius`], never written by hand.
//! - Every icon button is [`ICON_BUTTON`] square, [`ICON_BUTTON_RADIUS`],
//!   one hover fill ([`ICON_BUTTON_HOVER`]).
//! - Every command glyph is drawn in an [`ICON`] box.
//!
//! `tests::no_literal_radius` keeps literal radii out of the code.

use gpui::{Styled, px};

/// The window frame Solar draws (macOS and Windows keep their own corners).
pub(crate) const RADIUS_WINDOW: f32 = 16.;
/// Menus, popovers, the composer and question cards.
pub(crate) const RADIUS_POPOVER: f32 = 12.;
/// Hover and selection of a row: sidebar, rails, menus, lists, palette.
pub(crate) const RADIUS_ROW: f32 = 8.;
/// Small controls: icon buttons, fields, chips, keys.
pub(crate) const RADIUS_CONTROL: f32 = 4.;
/// Cards and dialogs.
pub(crate) const RADIUS_CARD: f32 = 16.;

/// A popover against a window corner: the same inset on both edges, so the
/// two curves share a centre. (No popover sits in a corner of the window
/// Solar draws today; the token and its relation stay checked.)
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) const POPOVER_CORNER_INSET: f32 = 4.;
/// From a menu's outer edge to its rows, hairline included.
pub(crate) const MENU_PADDING: f32 = 4.;
/// The menu's hairline.
pub(crate) const HAIRLINE: f32 = 1.;
/// Padding inside the hairline, so rows land [`MENU_PADDING`] from the edge.
pub(crate) const MENU_INNER_PADDING: f32 = MENU_PADDING - HAIRLINE;
/// From a menu's outer edge to the end of shortcuts, chevrons and badges.
pub(crate) const MENU_INSET_RIGHT: f32 = 12.;
/// Between a row's edge and its content.
pub(crate) const ROW_PADDING_X: f32 = 8.;
/// A control inside a card, from the card's edge.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) const CARD_CONTROL_INSET: f32 = 12.;
/// Widest a menu grows to fit its longest label.
pub(crate) const MENU_MAX_WIDTH: f32 = 228.;

/// Smallest pointer target on desktop.
pub(crate) const CONTROL_MIN: f32 = 24.;
/// The one icon button: a square of this side.
pub(crate) const ICON_BUTTON: f32 = CONTROL_MIN;
pub(crate) const ICON_BUTTON_RADIUS: f32 = RADIUS_CONTROL;
/// The one hover and pressed fill of an icon button (neutral ink).
pub(crate) const ICON_BUTTON_HOVER: f32 = 0.08;
pub(crate) const ICON_BUTTON_PRESSED: f32 = 0.12;
/// A collapsed rail's tile: a row whose label is hidden, so it keeps
/// [`RADIUS_ROW`].
pub(crate) const RAIL_TILE: f32 = 32.;

/// Box of a command glyph (Hugeicons Stroke Rounded, 24-unit grid).
pub(crate) const ICON: f32 = 16.;
/// Stroke of a command glyph, in SVG units.
pub(crate) const ICON_STROKE: f32 = 1.75;

/// The radius of a shape inset `inset` inside a corner of radius `outer`:
/// the two curves share a centre.
pub(crate) const fn inner_radius(outer: f32, inset: f32) -> f32 {
    let r = outer - inset;
    if r < 0. { 0. } else { r }
}

/// A solid mark drawn as part of a glyph or a scrollbar (the Stop square, a
/// diff square, a scrollbar thumb): its corner follows the mark, not a
/// container's role.
pub(crate) const RADIUS_MARK: f32 = 2.;
/// A mark a few points thin (an overview ruler's tick): one hairline.
pub(crate) const RADIUS_MARK_FINE: f32 = HAIRLINE;

/// A row inside a menu: concentric with the menu's corner.
pub(crate) const MENU_ROW_RADIUS: f32 = inner_radius(RADIUS_POPOVER, MENU_PADDING);
/// A popover in a window corner.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) const CORNER_POPOVER_RADIUS: f32 = inner_radius(RADIUS_WINDOW, POPOVER_CORNER_INSET);

/// Corners by role. Use these, not `.rounded(px(…))`.
pub(crate) trait Rounding: Styled + Sized {
    fn rounded_row(self) -> Self {
        self.rounded(px(RADIUS_ROW))
    }
    fn rounded_control(self) -> Self {
        self.rounded(px(RADIUS_CONTROL))
    }
    fn rounded_popover(self) -> Self {
        self.rounded(px(RADIUS_POPOVER))
    }
    fn rounded_card(self) -> Self {
        self.rounded(px(RADIUS_CARD))
    }
    /// Concentric with a container of radius `outer`, `inset` from its edge.
    fn rounded_inside(self, outer: f32, inset: f32) -> Self {
        self.rounded(px(inner_radius(outer, inset)))
    }
}
impl<T: Styled + Sized> Rounding for T {}

#[cfg(test)]
mod tests {
    use super::*;

    fn tokens() -> serde_json::Value {
        let text = include_str!("../design/design-tokens.json");
        serde_json::from_str(text).expect("design tokens parse")
    }

    /// Follows `{a.b}` aliases down to a number of points.
    fn points(all: &serde_json::Value, path: &str) -> f32 {
        let mut node = all;
        for key in path.split('.') {
            node = &node[key];
        }
        let value = node.get("$value").unwrap_or(node);
        match value {
            serde_json::Value::Number(n) => n.as_f64().unwrap() as f32,
            serde_json::Value::String(s) if s.starts_with('{') => {
                points(all, s.trim_matches(|c| c == '{' || c == '}'))
            }
            serde_json::Value::String(s) => s
                .trim_end_matches("px")
                .parse()
                .unwrap_or_else(|_| panic!("{path}: {s}")),
            other => panic!("{path}: {other}"),
        }
    }

    #[test]
    fn constants_follow_the_design_tokens() {
        let t = tokens();
        for (path, value) in [
            ("radius.window", RADIUS_WINDOW),
            ("radius.popover", RADIUS_POPOVER),
            ("radius.row", RADIUS_ROW),
            ("radius.control", RADIUS_CONTROL),
            ("radius.card", RADIUS_CARD),
            ("popover.corner-inset", POPOVER_CORNER_INSET),
            ("menu.padding", MENU_PADDING),
            ("menu.inset-right", MENU_INSET_RIGHT),
            ("row.padding-x", ROW_PADDING_X),
            ("card.control-inset", CARD_CONTROL_INSET),
            ("control.minimum", CONTROL_MIN),
            ("control.compact", RAIL_TILE),
            ("icon-button.size", ICON_BUTTON),
            ("icon-button.radius", ICON_BUTTON_RADIUS),
            ("icon.size", ICON),
            ("icon.stroke", ICON_STROKE),
        ] {
            assert_eq!(points(&t, path), value, "{path}");
        }
    }

    #[test]
    fn nested_corners_are_concentric() {
        // R16 window − 4 = R12 popover; R12 popover − 4 = R8 row.
        assert_eq!(CORNER_POPOVER_RADIUS, RADIUS_POPOVER);
        assert_eq!(MENU_ROW_RADIUS, RADIUS_ROW);
        // A control 12 inside a card: 16 − 12 = 4.
        assert_eq!(
            inner_radius(RADIUS_CARD, CARD_CONTROL_INSET),
            RADIUS_CONTROL
        );
        // Accessories end on the same axis: menu padding + row padding.
        assert_eq!(MENU_PADDING + ROW_PADDING_X, MENU_INSET_RIGHT);
        assert_eq!(inner_radius(4., 8.), 0.);
    }

    /// No literal corner in the code: `.rounded_md()`, `.rounded(px(6.))`,
    /// `.rounded_t(px(10.))`… Only circles (`rounded_full`), square corners
    /// (`rounded_none`) and named geometry pass.
    #[test]
    fn no_literal_radius() {
        // The git graph's lane curve and commit dot: path geometry, not
        // corners.
        const PATH_GEOMETRY: &[&str] = &["SWIMLANE_CURVE_RADIUS", "CIRCLE_RADIUS"];
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut found = Vec::new();
        visit(&root, &mut |path, text| {
            if path.ends_with("geometry.rs") {
                return;
            }
            for (n, line) in text.lines().enumerate() {
                let code = line.split("//").next().unwrap_or("");
                for (at, _) in code.match_indices(".rounded") {
                    let rest = &code[at + ".rounded".len()..];
                    let name: String = rest
                        .chars()
                        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                        .collect();
                    let call = &rest[name.len()..];
                    let allowed = name.ends_with("_full")
                        || name.ends_with("_none")
                        || matches!(
                            name.as_str(),
                            "_row" | "_control" | "_popover" | "_card" | "_inside"
                        );
                    if allowed || !call.starts_with('(') {
                        continue;
                    }
                    // `.rounded(…)` and `.rounded_t(…)`: a named radius only.
                    let args: String = call[1..]
                        .chars()
                        .scan(1, |depth, c| {
                            match c {
                                '(' => *depth += 1,
                                ')' => *depth -= 1,
                                _ => {}
                            }
                            (*depth > 0).then_some(c)
                        })
                        .collect();
                    let literal = args
                        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '.' || c == '_'))
                        .any(|word| word.starts_with(|c: char| c.is_ascii_digit()));
                    let named_only = matches!(
                        name.as_str(),
                        "" | "_t" | "_b" | "_l" | "_r" | "_tl" | "_tr" | "_bl" | "_br"
                    );
                    if literal || !named_only {
                        found.push(format!("{}:{}: {}", path.display(), n + 1, line.trim()));
                    }
                }
                // Painted corners follow the same rule: `corner_radii(px(2.))`
                // and `Corners::all(px(9.))` name a token (lot E, M4).
                for call in ["corner_radii(", "Corners::all("] {
                    for (at, _) in code.match_indices(call) {
                        let arg = code[at + call.len()..].trim_start();
                        let arg = arg.strip_prefix("gpui::").unwrap_or(arg);
                        let literal = arg.strip_prefix("px(").is_some_and(|value| {
                            value.trim_start().starts_with(|c: char| c.is_ascii_digit())
                        });
                        if literal {
                            found.push(format!("{}:{}: {}", path.display(), n + 1, line.trim()));
                        }
                    }
                }
                // So do radius constants: `const …RADIUS: f32 = geometry::…`.
                if let Some(at) = code.find("const ") {
                    let rest = &code[at + "const ".len()..];
                    let name: String = rest
                        .chars()
                        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                        .collect();
                    let literal = rest.split_once('=').is_some_and(|(_, value)| {
                        value.trim_start().starts_with(|c: char| c.is_ascii_digit())
                    });
                    if literal && name.contains("RADIUS") && !PATH_GEOMETRY.contains(&name.as_str())
                    {
                        found.push(format!("{}:{}: {}", path.display(), n + 1, line.trim()));
                    }
                }
            }
        });
        assert!(
            found.is_empty(),
            "{} literal radii; use geometry::Rounding:\n{}",
            found.len(),
            found.join("\n")
        );
    }

    fn visit(dir: &std::path::Path, f: &mut dyn FnMut(&std::path::Path, &str)) {
        let mut entries: Vec<_> = std::fs::read_dir(dir).unwrap().flatten().collect();
        entries.sort_by_key(|e| e.path());
        for entry in entries {
            let path = entry.path();
            if path.is_dir() {
                visit(&path, f);
            } else if path.extension().is_some_and(|e| e == "rs") {
                f(&path, &std::fs::read_to_string(&path).unwrap());
            }
        }
    }
}
