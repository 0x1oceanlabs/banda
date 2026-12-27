//! The five corner radii and the resolved CSS variables of a [`crate::Look`].

use crate::settings::{self, Corner, Settings};
use banda_theme::{elevation, thousandths};
use std::collections::BTreeMap;

/// A pill's corner: past half of any side, so its ends are round.
const PILL: f64 = 9999.0;

/// The room inside a tile, between its edge and a card in it, as the
/// window lays them out (docs/design): a card's corner is the tile's
/// less it, so the two are concentric while that is no less than a
/// control's.
const PADDING: f64 = 8.0;

/// The five corners (ADR 0080, decision 6), in pixels: the window's and
/// a control's as the layers say them, times `[shape] roundness`; a
/// tile's the window's less the outer gap, unless `[tile] radius` says
/// it; a card's the tile's less its padding, or what `[shape] card`
/// says, and either way never below a control's, so a card holds its
/// controls (Roma, 2026-11-10); a chip's 0.6 of a control's, in whole
/// pixels, so its edge is sharp, or what `[shape] small` says but never
/// above a control's. None is below 0. With `[shape] pill`,
/// controls and chips are pills; a card's floor is still the control's
/// number.
pub(crate) fn corners(all: &Settings) -> [(&'static str, f64); 5] {
    let shape = &all.shape;
    let roundness = shape.roundness.unwrap_or(1.0);
    let window = shape.window.unwrap_or(0.0) * roundness;
    let control = shape.control.unwrap_or(0.0) * roundness;
    let tile = match all.tile.radius {
        Some(Corner::Step(step)) => control * step.factor(),
        Some(Corner::Pixels(px)) => px * roundness,
        None => window - all.gaps.outer.unwrap_or(0.0),
    }
    .max(0.0);
    let card = match shape.card {
        Some(card) => card * roundness,
        None => tile - PADDING,
    }
    .max(control)
    .max(0.0);
    let (control, small) = if shape.pill == Some(true) {
        (PILL, PILL)
    } else {
        let small = shape
            .small
            .map_or((control * 0.6).round(), |small| small * roundness);
        (control, small.min(control).max(0.0))
    };
    [
        ("window-radius", window),
        ("tile-radius", tile),
        ("card-radius", card),
        ("control-radius", control),
        ("small-radius", small),
    ]
}

/// The sizes as CSS variables, in pixels.
pub(crate) fn vars(all: &Settings) -> BTreeMap<String, String> {
    let mut vars = BTreeMap::new();
    let mut put = |name: &str, value: Option<f64>, unit: &str| {
        if let Some(value) = value.filter(|v| v.is_finite() && *v >= 0.0) {
            vars.insert(format!("--{name}"), format!("{}{unit}", thousandths(value)));
        }
    };
    for (name, corner) in corners(all) {
        put(name, Some(corner), "px");
    }
    put("tile-border", all.tile.border, "px");
    put("gap-inner", all.gaps.inner, "px");
    put("gap-outer", all.gaps.outer, "px");
    put("bar-height", all.bar.height, "px");
    put("focus-ring", all.focus.ring, "px");
    // Banda's glass: how frosted, and how vivid the wallpaper under it.
    put("desk-blur", all.desk.blur, "px");
    put("desk-saturation", all.desk.saturation, "");
    let mut put_share = |name: &str, value: Option<f64>, percent: bool| {
        if let Some(value) = value.filter(|v| settings::is_share(*v)) {
            let value = if percent {
                format!("{}%", thousandths(value * 100.0))
            } else {
                thousandths(value).to_string()
            };
            vars.insert(format!("--{name}"), value);
        }
    };
    put_share("tile-dim", all.tile.dim_inactive, false);
    // How solid the desk and the tiles are over glass, as percents for
    // color-mix(); the page uses them only where its window is glass
    // (ADR 0023).
    put_share("desk-opacity", all.desk.opacity, true);
    put_share("tile-opacity", all.tile.opacity, true);
    // How dark the shadows over glass are: a tile's, and the sidebar's.
    put_share("tile-shadow-strength", all.tile.shadow, false);
    put_share("sidebar-shadow-strength", all.desk.sidebar_shadow, false);
    // The focused tile's, glass or not (ADR 0075, decision 5).
    put_share("focus-shadow-strength", all.focus.shadow, false);
    put_share("desk-grain", all.desk.grain, false);
    // The elevations, each its shadows at the strength the theme says
    // (ADR 0113, decision 4).
    for (name, shadows, strength) in [
        ("float-shadow", elevation::FLOAT, all.shadow.float),
        ("lift-shadow", elevation::LIFT, all.shadow.lift),
    ] {
        if let Some(strength) = strength.filter(|v| settings::is_share(*v)) {
            vars.insert(format!("--{name}"), elevation::css(shadows, strength));
        }
    }
    vars
}
