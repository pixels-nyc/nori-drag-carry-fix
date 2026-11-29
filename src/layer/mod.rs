use std::cell::RefCell;
use std::time::Duration;

use niri_config::layer_rule::{LayerRule, Match};
use niri_config::utils::MergeWith as _;
use niri_config::{BackgroundEffect, BlockOutFrom, CornerRadius, ResolvedPopupsRules, ShadowRule};
use smithay::desktop::{layer_map_for_output, LayerSurface};
use smithay::output::Output;
use smithay::utils::{Logical, Rectangle, Size};
use smithay::wayland::shell::wlr_layer::Layer;

use crate::utils::output_size;

pub mod mapped;
pub use mapped::MappedLayer;

/// Rules fully resolved for a layer-shell surface.
#[derive(Debug, Default, PartialEq)]
pub struct ResolvedLayerRules {
    /// Extra opacity to draw this layer surface with.
    pub opacity: Option<f32>,

    /// Whether to block out this layer surface from certain render targets.
    pub block_out_from: Option<BlockOutFrom>,

    /// Shadow overrides.
    pub shadow: ShadowRule,

    /// Corner radius to assume this layer surface has.
    pub geometry_corner_radius: Option<CornerRadius>,

    /// Whether to place this layer surface within the overview backdrop.
    pub place_within_backdrop: bool,

    /// Whether to bob this window up and down.
    pub baba_is_float: bool,

    /// Grace duration (in ms) to hold this surface's exclusive zone after unmap/disconnect.
    pub sticky_exclusive_zone_ms: u64,

    /// Background effect configuration.
    pub background_effect: BackgroundEffect,

    /// Rules for this layer surface's popups.
    pub popups: ResolvedPopupsRules,
}

impl ResolvedLayerRules {
    pub fn compute(rules: &[LayerRule], surface: &LayerSurface, is_at_startup: bool) -> Self {
        let _span = tracy_client::span!("ResolvedLayerRules::compute");

        let mut resolved = ResolvedLayerRules::default();

        for rule in rules {
            let matches = |m: &Match| {
                if let Some(at_startup) = m.at_startup {
                    if at_startup != is_at_startup {
                        return false;
                    }
                }

                surface_matches(surface, m)
            };

            if !(rule.matches.is_empty() || rule.matches.iter().any(matches)) {
                continue;
            }

            if rule.excludes.iter().any(matches) {
                continue;
            }

            if let Some(x) = rule.opacity {
                resolved.opacity = Some(x);
            }
            if let Some(x) = rule.block_out_from {
                resolved.block_out_from = Some(x);
            }
            if let Some(x) = rule.geometry_corner_radius {
                resolved.geometry_corner_radius = Some(x);
            }
            if let Some(x) = rule.place_within_backdrop {
                resolved.place_within_backdrop = x;
            }
            if let Some(x) = rule.baba_is_float {
                resolved.baba_is_float = x;
            }
            if let Some(x) = rule.sticky_exclusive_zone_ms {
                resolved.sticky_exclusive_zone_ms = x;
            }

            resolved.shadow.merge_with(&rule.shadow);

            resolved
                .background_effect
                .merge_with(&rule.background_effect);

            resolved.popups.merge_with(&rule.popups);
        }

        resolved
    }
}

fn surface_matches(surface: &LayerSurface, m: &Match) -> bool {
    if let Some(namespace_re) = &m.namespace {
        if !namespace_re.0.is_match(surface.namespace()) {
            return false;
        }
    }

    if let Some(layer) = m.layer {
        let surface_layer = match surface.layer() {
            Layer::Background => niri_ipc::Layer::Background,
            Layer::Bottom => niri_ipc::Layer::Bottom,
            Layer::Top => niri_ipc::Layer::Top,
            Layer::Overlay => niri_ipc::Layer::Overlay,
        };
        if layer != surface_layer {
            return false;
        }
    }

    true
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StickyEdge {
    Top,
    Bottom,
    Left,
    Right,
}

#[derive(Debug, Clone)]
struct StickyHold {
    namespace: String,
    edge: StickyEdge,
    inset: i32,
    expires_at: Duration,
}

#[derive(Debug, Default)]
struct StickyExclusiveZones {
    holds: Vec<StickyHold>,
}

fn edge_insets(rect: Rectangle<i32, Logical>, full: Size<i32, Logical>) -> (i32, i32, i32, i32) {
    let top = rect.loc.y.max(0);
    let left = rect.loc.x.max(0);
    let right = (full.w - (rect.loc.x + rect.size.w)).max(0);
    let bottom = (full.h - (rect.loc.y + rect.size.h)).max(0);
    (top, bottom, left, right)
}

fn with_sticky_zones<R>(output: &Output, f: impl FnOnce(&mut StickyExclusiveZones) -> R) -> R {
    output
        .user_data()
        .insert_if_missing(|| RefCell::new(StickyExclusiveZones::default()));
    let cell = output
        .user_data()
        .get::<RefCell<StickyExclusiveZones>>()
        .unwrap();
    f(&mut cell.borrow_mut())
}

/// Record sticky exclusive-zone holds for any edge whose inset shrank when `namespace` unmapped.
/// Returns `true` if at least one hold was recorded.
pub fn record_sticky_holds(
    output: &Output,
    namespace: &str,
    before: Rectangle<i32, Logical>,
    after: Rectangle<i32, Logical>,
    now: Duration,
    grace: Duration,
) -> bool {
    if grace.is_zero() {
        return false;
    }

    let full = output_size(output).to_i32_round();
    if full.w <= 0 || full.h <= 0 {
        return false;
    }

    let (b_top, b_bottom, b_left, b_right) = edge_insets(before, full);
    let (a_top, a_bottom, a_left, a_right) = edge_insets(after, full);
    let expires_at = now.saturating_add(grace);

    let candidates = [
        (StickyEdge::Top, b_top, a_top),
        (StickyEdge::Bottom, b_bottom, a_bottom),
        (StickyEdge::Left, b_left, a_left),
        (StickyEdge::Right, b_right, a_right),
    ];

    let mut recorded = false;
    with_sticky_zones(output, |zones| {
        for (edge, b_inset, a_inset) in candidates {
            if b_inset > a_inset {
                zones
                    .holds
                    .retain(|h| !(h.namespace == namespace && h.edge == edge));
                zones.holds.push(StickyHold {
                    namespace: namespace.to_string(),
                    edge,
                    inset: b_inset,
                    expires_at,
                });
                recorded = true;
            }
        }
    });
    recorded
}

/// Clear sticky holds owned by `namespace` once it remaps with a live exclusive zone.
pub fn clear_sticky_holds_for_namespace(output: &Output, namespace: &str) -> bool {
    with_sticky_zones(output, |zones| {
        let before = zones.holds.len();
        zones.holds.retain(|h| h.namespace != namespace);
        zones.holds.len() != before
    })
}

/// Clear any sticky hold whose edge is already satisfied by a live surface (`live_inset >= held`).
pub fn clear_satisfied_sticky_holds(output: &Output, live: Rectangle<i32, Logical>) -> bool {
    let full = output_size(output).to_i32_round();
    if full.w <= 0 || full.h <= 0 {
        return false;
    }
    let (l_top, l_bottom, l_left, l_right) = edge_insets(live, full);
    with_sticky_zones(output, |zones| {
        let before = zones.holds.len();
        zones.holds.retain(|h| {
            let live_inset = match h.edge {
                StickyEdge::Top => l_top,
                StickyEdge::Bottom => l_bottom,
                StickyEdge::Left => l_left,
                StickyEdge::Right => l_right,
            };
            live_inset < h.inset
        });
        zones.holds.len() != before
    })
}

/// Prune holds whose grace window has elapsed (`now >= expires_at`).
/// Returns `true` if any hold was removed.
pub fn prune_expired_sticky_holds(output: &Output, now: Duration) -> bool {
    let Some(cell) = output.user_data().get::<RefCell<StickyExclusiveZones>>() else {
        return false;
    };
    let mut zones = cell.borrow_mut();
    let before = zones.holds.len();
    zones.holds.retain(|h| now < h.expires_at);
    zones.holds.len() != before
}

/// Returns the output's effective non-exclusive zone, taking the per-edge maximum of live
/// layer-shell exclusive zones and any active sticky exclusive-zone holds.
pub fn effective_non_exclusive_zone(output: &Output) -> Rectangle<i32, Logical> {
    let live = layer_map_for_output(output).non_exclusive_zone();
    let Some(cell) = output.user_data().get::<RefCell<StickyExclusiveZones>>() else {
        return live;
    };
    let zones = cell.borrow();
    if zones.holds.is_empty() {
        return live;
    }

    let full = output_size(output).to_i32_round();
    if full.w <= 0 || full.h <= 0 {
        return live;
    }

    let (mut top, mut bottom, mut left, mut right) = edge_insets(live, full);
    for hold in &zones.holds {
        match hold.edge {
            StickyEdge::Top => top = top.max(hold.inset),
            StickyEdge::Bottom => bottom = bottom.max(hold.inset),
            StickyEdge::Left => left = left.max(hold.inset),
            StickyEdge::Right => right = right.max(hold.inset),
        }
    }

    Rectangle::new(
        (left, top).into(),
        ((full.w - left - right).max(0), (full.h - top - bottom).max(0)).into(),
    )
}
