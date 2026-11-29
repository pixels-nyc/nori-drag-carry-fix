//! Z-Axis 2D Stack Overlay, Preview Ring & Pre-Warm Tracker
//!
//! Renders vertically stacked preview rectangles along a Z-axis for the
//! active node's sockets (`Mod+Z`) and slides horizontally across physical
//! fleet nodes (`Mod+Shift+Z`). Holding `Mod` keeps the stack interactive,
//! triggers debounced pre-warming (`120ms` dwell), and releasing `Mod`
//! locks in the focused viewport while preserving `[Mod+Esc]` keystroke-inhibit
//! semantics and logging all transitions to `~/.local/state/atop/zaxis/events.jsonl`.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use pango::FontDescription;
use pangocairo::cairo::{self, ImageSurface};
use serde::{Deserialize, Serialize};
use smithay::backend::allocator::Fourcc;
use smithay::backend::renderer::element::utils::{
    Relocate, RelocateRenderElement, RescaleRenderElement,
};
use smithay::backend::renderer::gles::{GlesRenderer, GlesTexture};
use smithay::output::Output;
use smithay::utils::{Logical, Point, Rectangle, Scale, Size};

use crate::animation::{Animation, Clock};
use crate::niri_render_elements;
use crate::render_helpers::primary_gpu_texture::PrimaryGpuTextureRenderElement;
use crate::render_helpers::solid_color::{SolidColorBuffer, SolidColorRenderElement};
use crate::render_helpers::texture::{TextureBuffer, TextureRenderElement};
use crate::render_helpers::renderer::NiriRenderer;
use crate::utils::output_size;

niri_render_elements! {
    ZAxisStackRenderElement => {
        SolidColor = SolidColorRenderElement,
        Preview = RelocateRenderElement<RescaleRenderElement<PrimaryGpuTextureRenderElement>>,
        Badge = RelocateRenderElement<PrimaryGpuTextureRenderElement>,
    }
}

/// Dwell duration before a focused card triggers speculative pre-warming.
pub const PREWARM_DWELL: Duration = Duration::from_millis(120);

/// Scale factor per step away from the foreground Z-card (`0.88^|dz|`).
pub const Z_STACK_SCALE_STEP: f64 = 0.88;

/// Vertical separation in logical pixels between stacked Z-axis cards.
pub const Z_STACK_VERTICAL_STEP: f64 = 44.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AttachRule {
    #[serde(alias = "auto-fit")]
    MatchHost1To1,
    ForceAllHeads,
}

impl AttachRule {
    pub fn toggle(self) -> Self {
        match self {
            Self::MatchHost1To1 => Self::ForceAllHeads,
            Self::ForceAllHeads => Self::MatchHost1To1,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::MatchHost1To1 => "AutoFit 1:1 (Park Extra)",
            Self::ForceAllHeads => "Force All Heads (--no-fit)",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SlotTarget {
    pub node: Option<String>,
    pub slot: u32,
}

impl SlotTarget {
    pub fn key(&self) -> String {
        match &self.node {
            Some(n) => format!("remote-{n}-slot-{}", self.slot),
            None => format!("local-slot-{}", self.slot),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PreviewMeta {
    pub node: Option<String>,
    pub slot: u32,
    pub width: u32,
    pub height: u32,
    #[serde(default = "default_heads")]
    pub heads: u32,
    #[serde(default)]
    pub state: String,
    #[serde(default)]
    pub frozen: bool,
    #[serde(default)]
    pub agent_claim: Option<String>,
    #[serde(default)]
    pub transport: Option<String>,
    #[serde(default)]
    pub latency_ms: Option<f64>,
    #[serde(default)]
    pub updated_at_ms: u64,
}

fn default_heads() -> u32 {
    1
}

fn format_badge_key_and_title(
    target: &SlotTarget,
    meta: Option<&PreviewMeta>,
    is_active: bool,
    rule: AttachRule,
) -> (String, String) {
    let heads = meta.map(|m| m.heads).unwrap_or(1);
    let claim = meta.and_then(|m| m.agent_claim.as_deref()).unwrap_or("");
    let transport = meta.and_then(|m| m.transport.as_deref()).unwrap_or("");
    let rtt = meta
        .and_then(|m| m.latency_ms)
        .map(|ms| format!("{ms:.0}ms"))
        .unwrap_or_default();
    let frozen_tag = if meta.is_some_and(|m| m.frozen) {
        " · FROZEN"
    } else {
        ""
    };
    let node_str = target.node.as_deref().unwrap_or("local");
    let badge_key = format!(
        "{}:{is_active}:{:?}:{heads}:{claim}:{transport}:{rtt}:{frozen_tag}",
        target.key(),
        rule
    );
    let net_tag = match (transport.is_empty(), rtt.is_empty()) {
        (false, false) => format!(" · {transport} {rtt}"),
        (false, true) => format!(" · {transport}"),
        _ => String::new(),
    };
    let title = if target.node.is_none() && target.slot == 0 {
        "Host (Slot 0)".to_string()
    } else if claim.is_empty() {
        format!(
            "@{node_str} Slot {} · {heads}h{net_tag}{frozen_tag} · {}",
            target.slot,
            rule.label()
        )
    } else {
        format!(
            "@{node_str} Slot {} · {claim} · {heads}h{net_tag}{frozen_tag} · {}",
            target.slot,
            rule.label()
        )
    };
    (badge_key, title)
}

/// Reads pre-loaded RGBA thumbnails and metadata from `/run/user/$UID/atop-previews/`.
pub struct ZAxisPreviewRing {
    base_dir: PathBuf,
    textures: HashMap<String, TextureBuffer<GlesTexture>>,
    metas: HashMap<String, PreviewMeta>,
    badges: HashMap<String, TextureBuffer<GlesTexture>>,
}

impl ZAxisPreviewRing {
    pub fn new() -> Self {
        let runtime_dir = std::env::var_os("XDG_RUNTIME_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("/tmp"));
        Self {
            base_dir: runtime_dir.join("atop-previews"),
            textures: HashMap::new(),
            metas: HashMap::new(),
            badges: HashMap::new(),
        }
    }

    pub fn get_or_render_badge(
        &mut self,
        renderer: &mut GlesRenderer,
        target: &SlotTarget,
        is_active: bool,
        rule: AttachRule,
    ) -> Option<TextureBuffer<GlesTexture>> {
        let meta = self.metas.get(&target.key());
        let (badge_key, title) = format_badge_key_and_title(target, meta, is_active, rule);
        if let Some(existing) = self.badges.get(&badge_key) {
            return Some(existing.clone());
        }
        let font = FontDescription::from_string("monospace bold 11");
        let probe = ImageSurface::create(cairo::Format::ARgb32, 1, 1).ok()?;
        let probe_cr = cairo::Context::new(&probe).ok()?;
        let layout = pangocairo::functions::create_layout(&probe_cr);
        layout.set_single_paragraph_mode(true);
        layout.set_font_description(Some(&font));
        layout.set_text(&title);
        let (tw, th) = layout.pixel_size();
        if tw <= 0 || th <= 0 {
            return None;
        }
        let pad_x = 12;
        let pad_y = 6;
        let w = tw + pad_x * 2;
        let h = th + pad_y * 2;
        let surface = ImageSurface::create(cairo::Format::ARgb32, w, h).ok()?;
        let cr = cairo::Context::new(&surface).ok()?;
        if is_active {
            cr.set_source_rgba(0.04, 0.28, 0.21, 0.94);
        } else {
            cr.set_source_rgba(0.06, 0.09, 0.14, 0.88);
        }
        cr.rectangle(0.0, 0.0, w as f64, h as f64);
        let _ = cr.fill();
        cr.set_source_rgba(0.95, 0.98, 1.0, 1.0);
        cr.move_to(pad_x as f64, pad_y as f64);
        pangocairo::functions::show_layout(&cr, &layout);
        drop(cr);
        let data = surface.take_data().ok()?;
        let buf = TextureBuffer::from_memory(
            renderer,
            &data,
            Fourcc::Argb8888,
            (w, h),
            false,
            Scale::from(1.0),
            smithay::utils::Transform::Normal,
            Vec::new(),
        )
        .ok()?;
        self.badges.insert(badge_key, buf.clone());
        Some(buf)
    }

    pub fn base_dir(&self) -> &Path {
        &self.base_dir
    }

    pub fn meta(&self, target: &SlotTarget) -> Option<&PreviewMeta> {
        self.metas.get(&target.key())
    }

    pub fn texture(
        &self,
        target: &SlotTarget,
    ) -> Option<&TextureBuffer<smithay::backend::renderer::gles::GlesTexture>> {
        self.textures.get(&target.key())
    }

    /// Refreshes metadata and RGBA preview texture for `target` if present on tmpfs.
    pub fn refresh_target(&mut self, renderer: &mut GlesRenderer, target: &SlotTarget) {
        let key = target.key();
        let meta_path = self.base_dir.join(format!("{key}.json"));
        if let Ok(raw) = fs::read_to_string(&meta_path) {
            if let Ok(meta) = serde_json::from_str::<PreviewMeta>(&raw) {
                let rgba_path = self.base_dir.join(format!("{key}.rgba"));
                let expected_len = (meta.width as usize)
                    .saturating_mul(meta.height as usize)
                    .saturating_mul(4);
                if expected_len > 0 {
                    if let Ok(bytes) = fs::read(&rgba_path) {
                        if bytes.len() == expected_len {
                            if let Ok(buf) = TextureBuffer::from_memory(
                                renderer,
                                &bytes,
                                Fourcc::Abgr8888,
                                (meta.width as i32, meta.height as i32),
                                false,
                                Scale::from(1.0),
                                smithay::utils::Transform::Normal,
                                Vec::new(),
                            ) {
                                self.textures.insert(key.clone(), buf);
                            }
                        }
                    }
                }
                self.metas.insert(key, meta);
            }
        }
    }
}

/// Appends structured local/remote Z-Axis events to `~/.local/state/atop/zaxis/events.jsonl`.
#[derive(Debug, Clone)]
pub struct ZAxisTracker {
    events_path: PathBuf,
}

#[derive(Debug, Serialize)]
struct TrackerEvent<'a> {
    ts_ms: u128,
    event: &'a str,
    node: Option<&'a str>,
    slot: u32,
    rule: AttachRule,
    inhibit_locked: bool,
}

impl ZAxisTracker {
    pub fn new() -> Self {
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("/tmp"));
        Self {
            events_path: home.join(".local/state/atop/zaxis/events.jsonl"),
        }
    }

    pub fn record(
        &self,
        event: &str,
        target: &SlotTarget,
        rule: AttachRule,
        inhibit_locked: bool,
    ) {
        if let Some(parent) = self.events_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let ts_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        let payload = TrackerEvent {
            ts_ms,
            event,
            node: target.node.as_deref(),
            slot: target.slot,
            rule,
            inhibit_locked,
        };
        if let Ok(line) = serde_json::to_string(&payload) {
            if let Ok(mut f) = OpenOptions::new()
                .create(true)
                .append(true)
                .open(&self.events_path)
            {
                let _ = writeln!(f, "{line}");
            }
        }
    }
}

/// Computed layout geometry for one rectangle in the vertical Z-axis stack.
#[derive(Debug, Clone, Copy)]
pub struct ZCardGeometry {
    pub rect: Rectangle<f64, Logical>,
    pub scale: f64,
    pub alpha: f32,
    pub z_depth: f64,
}

/// Interactive 2D Z-Axis Stack overlay state (vertical sockets + horizontal nodes).
pub struct ZAxisStack {
    pub open: bool,
    pub nodes: Vec<Option<String>>,
    pub slots_by_node: Vec<Vec<u32>>,
    pub node_idx: usize,
    pub slot_idx: usize,
    pub rule: AttachRule,
    pub inhibit_locked: bool,
    pub focused_since: Option<Duration>,
    pub prewarmed_targets: HashSet<SlotTarget>,
    pub open_anim: Option<Animation>,
    pub step_anim: Option<Animation>,
    pub node_anim: Option<Animation>,
    pub lock_in_anim: Option<Animation>,
    pub preview_ring: RefCell<ZAxisPreviewRing>,
    pub tracker: ZAxisTracker,
    backdrop: RefCell<SolidColorBuffer>,
}

impl ZAxisStack {
    pub fn new() -> Self {
        Self {
            open: false,
            nodes: vec![None],
            slots_by_node: vec![vec![0, 1]],
            node_idx: 0,
            slot_idx: 0,
            rule: AttachRule::MatchHost1To1,
            inhibit_locked: true,
            focused_since: None,
            prewarmed_targets: HashSet::new(),
            open_anim: None,
            step_anim: None,
            node_anim: None,
            lock_in_anim: None,
            preview_ring: RefCell::new(ZAxisPreviewRing::new()),
            tracker: ZAxisTracker::new(),
            backdrop: RefCell::new(SolidColorBuffer::new((1.0, 1.0), [0.02, 0.03, 0.06, 0.55])),
        }
    }

    pub fn current_target(&self) -> SlotTarget {
        let node = self.nodes.get(self.node_idx).cloned().flatten();
        let slot = self
            .slots_by_node
            .get(self.node_idx)
            .and_then(|s| s.get(self.slot_idx))
            .copied()
            .unwrap_or(0);
        SlotTarget { node, slot }
    }

    pub fn step_socket(&mut self, delta: isize, clock: &Clock, anim_cfg: niri_config::Animation) {
        let count = self
            .slots_by_node
            .get(self.node_idx)
            .map(|v| v.len())
            .unwrap_or(1)
            .max(1);
        let prev = self.slot_idx as f64;
        self.slot_idx = (self.slot_idx as isize + delta).rem_euclid(count as isize) as usize;
        self.step_anim = Some(Animation::new(
            clock.clone(),
            prev,
            self.slot_idx as f64,
            0.0,
            anim_cfg,
        ));
        self.focused_since = Some(clock.now_unadjusted());
        let target = self.current_target();
        self.tracker
            .record("step_socket", &target, self.rule, self.inhibit_locked);
    }

    pub fn step_node(&mut self, delta: isize, clock: &Clock, anim_cfg: niri_config::Animation) {
        let count = self.nodes.len().max(1);
        let prev = self.node_idx as f64;
        self.node_idx = (self.node_idx as isize + delta).rem_euclid(count as isize) as usize;
        let slot_count = self
            .slots_by_node
            .get(self.node_idx)
            .map(|v| v.len())
            .unwrap_or(1)
            .max(1);
        if self.slot_idx >= slot_count {
            self.slot_idx = 0;
        }
        self.node_anim = Some(Animation::new(
            clock.clone(),
            prev,
            self.node_idx as f64,
            0.0,
            anim_cfg,
        ));
        self.focused_since = Some(clock.now_unadjusted());
        let target = self.current_target();
        self.tracker
            .record("step_node", &target, self.rule, self.inhibit_locked);
    }

    pub fn toggle_rule(&mut self) {
        self.rule = self.rule.toggle();
        let target = self.current_target();
        self.tracker
            .record("toggle_rule", &target, self.rule, self.inhibit_locked);
    }

    /// Returns `Some(target)` once `PREWARM_DWELL` (`120ms`) has elapsed on an un-warmed card.
    pub fn poll_prewarm_due(&mut self, now: Duration) -> Option<SlotTarget> {
        let since = self.focused_since?;
        if now.saturating_sub(since) < PREWARM_DWELL {
            return None;
        }
        let target = self.current_target();
        if target.node.is_none() && target.slot == 0 {
            return None;
        }
        if self.prewarmed_targets.insert(target.clone()) {
            self.tracker
                .record("prewarm", &target, self.rule, self.inhibit_locked);
            return Some(target);
        }
        None
    }

    /// Computes stacked vertical rectangle geometry along the Z-axis for `card_idx`.
    pub fn card_geometry(&self, viewport: Size<f64, Logical>, card_idx: usize) -> ZCardGeometry {
        let visual_idx = self
            .step_anim
            .as_ref()
            .map(|a| a.value())
            .unwrap_or(self.slot_idx as f64);
        let dz = card_idx as f64 - visual_idx;
        let scale = Z_STACK_SCALE_STEP.powf(dz.abs()).clamp(0.45, 1.0);
        let base_w = viewport.w * 0.56;
        let base_h = viewport.h * 0.56;
        let w = base_w * scale;
        let h = base_h * scale;
        let x = (viewport.w - w) * 0.5;
        let y = (viewport.h - h) * 0.5 + dz * Z_STACK_VERTICAL_STEP;
        let alpha = (1.0 - dz.abs() as f32 * 0.22).clamp(0.2, 1.0);
        ZCardGeometry {
            rect: Rectangle::new(Point::from((x, y)), Size::from((w, h))),
            scale,
            alpha,
            z_depth: dz,
        }
    }

    /// Confirms the focused target on `Mod` release and returns targets needing rollback.
    pub fn confirm_lock_in(&mut self) -> (SlotTarget, Vec<SlotTarget>) {
        let chosen = self.current_target();
        let rollback: Vec<SlotTarget> = self
            .prewarmed_targets
            .drain()
            .filter(|t| t != &chosen)
            .collect();
        self.open = false;
        self.focused_since = None;
        self.tracker
            .record("lock_in", &chosen, self.rule, self.inhibit_locked);
        (chosen, rollback)
    }

    /// Cancels selection (`Esc`) and returns all speculatively pre-warmed targets for rollback.
    pub fn cancel(&mut self) -> Vec<SlotTarget> {
        let target = self.current_target();
        let rollback: Vec<SlotTarget> = self.prewarmed_targets.drain().collect();
        self.open = false;
        self.focused_since = None;
        self.tracker
            .record("cancel", &target, self.rule, self.inhibit_locked);
        rollback
    }

    pub fn backdrop_buffer(&self, viewport: Size<f64, Logical>) -> SolidColorRenderElement {
        let mut bd = self.backdrop.borrow_mut();
        bd.resize((viewport.w, viewport.h));
        SolidColorRenderElement::from_buffer(
            &bd,
            Point::from((0.0, 0.0)),
            1.0,
            smithay::backend::renderer::element::Kind::Unspecified,
        )
    }

    pub fn refresh_catalog(&mut self) {
        let runtime_dir = std::env::var_os("XDG_RUNTIME_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("/tmp"));
        let mut local_slots = vec![0u32];
        if let Ok(entries) = fs::read_dir(&runtime_dir) {
            for entry in entries.flatten() {
                let name = entry.file_name();
                let s = name.to_string_lossy();
                if let Some(rest) = s.strip_prefix("wayland-nori-") {
                    if !rest.ends_with(".lock") {
                        if let Ok(sid) = rest.parse::<u32>() {
                            if !local_slots.contains(&sid) {
                                local_slots.push(sid);
                            }
                        }
                    }
                }
            }
        }
        local_slots.sort_unstable();
        if local_slots.len() == 1 {
            local_slots.push(1);
        }
        self.nodes = vec![None];
        self.slots_by_node = vec![local_slots];

        // Discover cached remote previews from atop-previews/
        let mut remote_map: HashMap<String, Vec<u32>> = HashMap::new();
        if let Ok(entries) = fs::read_dir(self.preview_ring.borrow().base_dir()) {
            for entry in entries.flatten() {
                let name = entry.file_name();
                let s = name.to_string_lossy();
                if let Some(rest) = s.strip_prefix("remote-").and_then(|x| x.strip_suffix(".json")) {
                    if let Some((node, slot_part)) = rest.rsplit_once("-slot-") {
                        if let Ok(sid) = slot_part.parse::<u32>() {
                            remote_map.entry(node.to_string()).or_default().push(sid);
                        }
                    }
                }
            }
        }
        let mut remote_nodes: Vec<String> = remote_map.keys().cloned().collect();
        remote_nodes.sort();
        for rn in remote_nodes {
            let mut sids = remote_map.remove(&rn).unwrap_or_default();
            sids.sort_unstable();
            sids.dedup();
            if sids.is_empty() {
                sids.push(1);
            }
            self.nodes.push(Some(rn));
            self.slots_by_node.push(sids);
        }
        if self.node_idx >= self.nodes.len() {
            self.node_idx = 0;
        }
        let cur_len = self.slots_by_node.get(self.node_idx).map(|v| v.len()).unwrap_or(1);
        if self.slot_idx >= cur_len {
            self.slot_idx = 0;
        }
    }

    pub fn open_or_step_socket(&mut self, clock: &Clock, anim_cfg: niri_config::Animation) {
        if !self.open {
            self.refresh_catalog();
            self.open = true;
            self.open_anim = Some(Animation::new(clock.clone(), 0.0, 1.0, 0.0, anim_cfg.clone()));
        }
        self.step_socket(1, clock, anim_cfg);
    }

    pub fn open_or_step_node(&mut self, clock: &Clock, anim_cfg: niri_config::Animation) {
        if !self.open {
            self.refresh_catalog();
            self.open = true;
            self.open_anim = Some(Animation::new(clock.clone(), 0.0, 1.0, 0.0, anim_cfg.clone()));
        }
        self.step_node(1, clock, anim_cfg);
    }

    pub fn advance_animations(&mut self) {
        if let Some(a) = &self.open_anim {
            if a.is_done() {
                self.open_anim = None;
            }
        }
        if let Some(a) = &self.step_anim {
            if a.is_done() {
                self.step_anim = None;
            }
        }
        if let Some(a) = &self.node_anim {
            if a.is_done() {
                self.node_anim = None;
            }
        }
        if let Some(a) = &self.lock_in_anim {
            if a.is_done() {
                self.lock_in_anim = None;
            }
        }
    }

    pub fn are_animations_ongoing(&self) -> bool {
        self.open_anim.is_some()
            || self.step_anim.is_some()
            || self.node_anim.is_some()
            || self.lock_in_anim.is_some()
    }

    pub fn render_output<R: NiriRenderer>(
        &self,
        renderer: &mut R,
        output: &Output,
        push: &mut dyn FnMut(ZAxisStackRenderElement),
    ) {
        if !self.open {
            return;
        }
        let gles = renderer.as_gles_renderer();
        let viewport = output_size(output);
        let scale = Scale::from(output.current_scale().fractional_scale());
        let node = self.nodes.get(self.node_idx).cloned().flatten();
        let slots = self.slots_by_node.get(self.node_idx).cloned().unwrap_or_default();

        // Render foreground-to-background (push is top-down in niri render order).
        let mut order: Vec<usize> = (0..slots.len()).collect();
        let cur = self.slot_idx;
        order.sort_by_key(|&i| (i as isize - cur as isize).abs());

        let mut ring = self.preview_ring.borrow_mut();
        for idx in order {
            let sid = slots[idx];
            let target = SlotTarget {
                node: node.clone(),
                slot: sid,
            };
            ring.refresh_target(gles, &target);
            let geom = self.card_geometry(viewport, idx);
            let is_active = idx == cur;

            // Header badge pill (drawn on top of the card).
            if let Some(badge_buf) = ring.get_or_render_badge(gles, &target, is_active, self.rule) {
                let b_elem = TextureRenderElement::from_texture_buffer(
                    badge_buf,
                    Point::from((0.0, 0.0)),
                    geom.alpha,
                    None,
                    None,
                    smithay::backend::renderer::element::Kind::Unspecified,
                );
                let b_loc = Point::from((geom.rect.loc.x + 12.0, geom.rect.loc.y + 10.0));
                let b_rel = RelocateRenderElement::from_element(
                    PrimaryGpuTextureRenderElement(b_elem),
                    b_loc.to_physical_precise_round(scale),
                    Relocate::Relative,
                );
                push(b_rel.into());
            }

            let mut drew_tex = false;
            if let Some(tex) = ring.texture(&target) {
                let tex_size = tex.logical_size();
                if tex_size.w > 0.0 && tex_size.h > 0.0 {
                    let sx = geom.rect.size.w / tex_size.w;
                    let sy = geom.rect.size.h / tex_size.h;
                    let elem = TextureRenderElement::from_texture_buffer(
                        tex.clone(),
                        Point::from((0.0, 0.0)),
                        geom.alpha,
                        None,
                        None,
                        smithay::backend::renderer::element::Kind::Unspecified,
                    );
                    let rescaled = RescaleRenderElement::from_element(
                        PrimaryGpuTextureRenderElement(elem),
                        (0, 0).into(),
                        (sx, sy),
                    );
                    let relocated = RelocateRenderElement::from_element(
                        rescaled,
                        geom.rect.loc.to_physical_precise_round(scale),
                        Relocate::Relative,
                    );
                    push(relocated.into());
                    drew_tex = true;
                }
            }
            if !drew_tex {
                let fallback_color = if is_active {
                    [0.06, 0.24, 0.20, 0.94 * geom.alpha]
                } else {
                    [0.10, 0.14, 0.22, 0.84 * geom.alpha]
                };
                let mut card = SolidColorBuffer::new((geom.rect.size.w, geom.rect.size.h), fallback_color);
                card.resize((geom.rect.size.w, geom.rect.size.h));
                push(
                    SolidColorRenderElement::from_buffer(
                        &card,
                        geom.rect.loc,
                        1.0,
                        smithay::backend::renderer::element::Kind::Unspecified,
                    )
                    .into(),
                );
            }

            // Emerald focus border behind foreground card (or subtle slate border on background cards).
            let pad = if is_active { 3.0 } else { 1.5 };
            let b_color = if is_active {
                [0.06, 0.72, 0.51, 0.96]
            } else {
                [0.35, 0.42, 0.52, 0.55 * geom.alpha]
            };
            let mut border = SolidColorBuffer::new(
                (geom.rect.size.w + pad * 2.0, geom.rect.size.h + pad * 2.0),
                b_color,
            );
            border.resize((geom.rect.size.w + pad * 2.0, geom.rect.size.h + pad * 2.0));
            push(
                SolidColorRenderElement::from_buffer(
                    &border,
                    Point::from((geom.rect.loc.x - pad, geom.rect.loc.y - pad)),
                    1.0,
                    smithay::backend::renderer::element::Kind::Unspecified,
                )
                .into(),
            );
        }

        push(self.backdrop_buffer(viewport).into());
    }
}

#[allow(dead_code)]
type _UnusedPreviewElemAlias = (
    TextureRenderElement<smithay::backend::renderer::gles::GlesTexture>,
    PrimaryGpuTextureRenderElement,
);
#[allow(dead_code)]
fn _assert_renderer_trait<R: NiriRenderer>() {}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_stack() -> ZAxisStack {
        let mut stack = ZAxisStack::new();
        stack.tracker.events_path =
            std::env::temp_dir().join(format!("nori-zaxis-test-{}.jsonl", std::process::id()));
        stack
    }

    #[test]
    fn attach_rule_toggle_round_trip() {
        assert_eq!(
            AttachRule::MatchHost1To1.toggle(),
            AttachRule::ForceAllHeads
        );
        assert_eq!(
            AttachRule::ForceAllHeads.toggle(),
            AttachRule::MatchHost1To1
        );
        assert_eq!(
            AttachRule::MatchHost1To1.toggle().toggle(),
            AttachRule::MatchHost1To1
        );
        assert_eq!(
            AttachRule::ForceAllHeads.toggle().toggle(),
            AttachRule::ForceAllHeads
        );
    }

    #[test]
    fn confirm_lock_in_returns_chosen_and_excludes_it_from_rollback() {
        let mut stack = test_stack();
        stack.open = true;
        stack.nodes = vec![None, Some("inspiron".to_string())];
        stack.slots_by_node = vec![vec![0, 1, 2], vec![1, 2]];
        stack.node_idx = 0;
        stack.slot_idx = 1; // local slot 1
        stack.focused_since = Some(Duration::from_millis(500));

        let chosen_target = SlotTarget {
            node: None,
            slot: 1,
        };
        let other_local = SlotTarget {
            node: None,
            slot: 2,
        };
        let remote = SlotTarget {
            node: Some("inspiron".to_string()),
            slot: 1,
        };
        stack.prewarmed_targets.insert(chosen_target.clone());
        stack.prewarmed_targets.insert(other_local.clone());
        stack.prewarmed_targets.insert(remote.clone());

        let (chosen, rollback) = stack.confirm_lock_in();

        assert_eq!(chosen, chosen_target);
        assert!(!rollback.contains(&chosen_target));
        assert_eq!(rollback.len(), 2);
        assert!(rollback.contains(&other_local));
        assert!(rollback.contains(&remote));
        assert!(stack.prewarmed_targets.is_empty());
        assert!(!stack.open);
        assert!(stack.focused_since.is_none());
    }

    #[test]
    fn cancel_drains_all_prewarmed_targets() {
        let mut stack = test_stack();
        stack.open = true;
        stack.nodes = vec![None, Some("inspiron".to_string())];
        stack.slots_by_node = vec![vec![0, 1], vec![1]];
        stack.node_idx = 1;
        stack.slot_idx = 0;
        stack.focused_since = Some(Duration::from_millis(500));

        let t1 = SlotTarget {
            node: None,
            slot: 1,
        };
        let t2 = SlotTarget {
            node: Some("inspiron".to_string()),
            slot: 1,
        };
        stack.prewarmed_targets.insert(t1.clone());
        stack.prewarmed_targets.insert(t2.clone());

        let rollback = stack.cancel();

        assert_eq!(rollback.len(), 2);
        assert!(rollback.contains(&t1));
        assert!(rollback.contains(&t2));
        assert!(stack.prewarmed_targets.is_empty());
        assert!(!stack.open);
        assert!(stack.focused_since.is_none());
    }

    #[test]
    fn attach_rule_serde_supports_auto_fit_alias_and_label() {
        let parsed: AttachRule = serde_json::from_str("\"auto-fit\"").unwrap();
        assert_eq!(parsed, AttachRule::MatchHost1To1);
        let canonical: AttachRule = serde_json::from_str("\"match-host1-to1\"").unwrap();
        assert_eq!(canonical, AttachRule::MatchHost1To1);
        assert_eq!(AttachRule::MatchHost1To1.label(), "AutoFit 1:1 (Park Extra)");
    }

    #[test]
    fn badge_formatting_includes_transport_latency_and_frozen() {
        let target = SlotTarget {
            node: Some("inspiron".to_string()),
            slot: 2,
        };
        let meta = PreviewMeta {
            node: Some("inspiron".to_string()),
            slot: 2,
            heads: 2,
            frozen: true,
            agent_claim: Some("codex".to_string()),
            transport: Some("VNC-DERP".to_string()),
            latency_ms: Some(185.4),
            ..Default::default()
        };
        let (key, title) =
            format_badge_key_and_title(&target, Some(&meta), true, AttachRule::MatchHost1To1);
        assert!(key.contains("VNC-DERP"));
        assert!(key.contains("185ms"));
        assert!(key.contains("FROZEN"));
        assert_eq!(
            title,
            "@inspiron Slot 2 · codex · 2h · VNC-DERP 185ms · FROZEN · AutoFit 1:1 (Park Extra)"
        );

        let local_target = SlotTarget {
            node: None,
            slot: 0,
        };
        let (_, host_title) =
            format_badge_key_and_title(&local_target, None, false, AttachRule::ForceAllHeads);
        assert_eq!(host_title, "Host (Slot 0)");
    }
}
