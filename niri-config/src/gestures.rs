use crate::intents::{
    is_canonical_intent, Modality, NavRule, NavScope, NavSettings, NavTable,
};
use crate::utils::MergeWith;
use crate::FloatOrInt;

#[derive(Debug, Clone, PartialEq)]
pub struct Gestures {
    pub dnd_edge_view_scroll: DndEdgeViewScroll,
    pub dnd_edge_workspace_switch: DndEdgeWorkspaceSwitch,
    pub hot_corners: HotCorners,
    pub palm_grace_ms: u32,
    pub target_forgiveness: f64,
    pub touch: ModalityGestures,
    pub touchpad: ModalityGestures,
    pub stylus: ModalityGestures,
    pub mouse: ModalityGestures,
    pub external: ModalityGestures,
    pub devices: Vec<DeviceGestures>,
    pub profiles: Vec<ProfileGestures>,
    pub apps: Vec<AppGestures>,
}

impl Default for Gestures {
    fn default() -> Self {
        Self {
            dnd_edge_view_scroll: DndEdgeViewScroll::default(),
            dnd_edge_workspace_switch: DndEdgeWorkspaceSwitch::default(),
            hot_corners: HotCorners::default(),
            palm_grace_ms: 250,
            target_forgiveness: 40.0,
            touch: ModalityGestures::default(),
            touchpad: ModalityGestures::default(),
            stylus: ModalityGestures::default(),
            mouse: ModalityGestures::default(),
            external: ModalityGestures::default(),
            devices: Vec::new(),
            profiles: Vec::new(),
            apps: Vec::new(),
        }
    }
}

#[derive(knuffel::Decode, Debug, Default, Clone, PartialEq)]
pub struct GesturesPart {
    #[knuffel(child)]
    pub dnd_edge_view_scroll: Option<DndEdgeViewScrollPart>,
    #[knuffel(child)]
    pub dnd_edge_workspace_switch: Option<DndEdgeWorkspaceSwitchPart>,
    #[knuffel(child)]
    pub hot_corners: Option<HotCornersPart>,
    #[knuffel(child, unwrap(argument))]
    pub palm_grace_ms: Option<u32>,
    #[knuffel(child, unwrap(argument))]
    pub target_forgiveness: Option<FloatOrInt<0, 65535>>,
    #[knuffel(child)]
    pub touch: Option<ModalityGesturesPart>,
    #[knuffel(child)]
    pub touchpad: Option<ModalityGesturesPart>,
    #[knuffel(child)]
    pub stylus: Option<ModalityGesturesPart>,
    #[knuffel(child)]
    pub mouse: Option<ModalityGesturesPart>,
    #[knuffel(child)]
    pub external: Option<ModalityGesturesPart>,
    #[knuffel(children(name = "device"))]
    pub devices: Vec<DeviceGesturesPart>,
    #[knuffel(children(name = "profile"))]
    pub profiles: Vec<ProfileGesturesPart>,
    #[knuffel(children(name = "app"))]
    pub apps: Vec<AppGesturesPart>,
}

impl MergeWith<GesturesPart> for Gestures {
    fn merge_with(&mut self, part: &GesturesPart) {
        merge!(
            (self, part),
            dnd_edge_view_scroll,
            dnd_edge_workspace_switch,
            touch,
            touchpad,
            stylus,
            mouse,
            external,
        );
        if let Some(part) = &part.hot_corners {
            self.hot_corners.merge_with(part);
        }
        if let Some(v) = part.palm_grace_ms {
            self.palm_grace_ms = v;
        }
        if let Some(v) = part.target_forgiveness {
            self.target_forgiveness = v.0;
        }
        for dev in &part.devices {
            let mut d = DeviceGestures {
                name: dev.name.clone(),
                vendor_product: dev.vendor_product.clone(),
                ..Default::default()
            };
            d.merge_with(dev);
            self.devices.push(d);
        }
        for prof in &part.profiles {
            let mut p = ProfileGestures {
                name: prof.name.clone(),
                ..Default::default()
            };
            p.merge_with(prof);
            self.profiles.push(p);
        }
        for app in &part.apps {
            let mut a = AppGestures {
                app_id: app.app_id.clone(),
                allow_2f_with_stylus: app.allow_2f_with_stylus,
                ..Default::default()
            };
            a.merge_with(app);
            self.apps.push(a);
        }
    }
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct ModalityGestures {
    pub threshold: Option<f64>,
    pub forgiveness_px: Option<f64>,
    pub palm_grace_ms: Option<u32>,
    pub binds: Vec<GestureBind>,
}

#[derive(knuffel::Decode, Debug, Default, Clone, PartialEq)]
pub struct ModalityGesturesPart {
    #[knuffel(child, unwrap(argument))]
    pub threshold: Option<FloatOrInt<0, 65535>>,
    #[knuffel(child, unwrap(argument))]
    pub forgiveness_px: Option<FloatOrInt<0, 65535>>,
    #[knuffel(child, unwrap(argument))]
    pub palm_grace_ms: Option<u32>,
    #[knuffel(children(name = "bind"))]
    pub binds: Vec<GestureBindPart>,
}

impl MergeWith<ModalityGesturesPart> for ModalityGestures {
    fn merge_with(&mut self, part: &ModalityGesturesPart) {
        if let Some(v) = part.threshold {
            self.threshold = Some(v.0);
        }
        if let Some(v) = part.forgiveness_px {
            self.forgiveness_px = Some(v.0);
        }
        if let Some(v) = part.palm_grace_ms {
            self.palm_grace_ms = Some(v);
        }
        for b in &part.binds {
            self.binds.push(GestureBind {
                trigger: b.trigger.clone(),
                intent: b.intent.clone(),
                threshold: b.threshold.map(|v| v.0),
                forgiveness_px: b.forgiveness_px.map(|v| v.0),
                action: b.actions.first().cloned(),
            });
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GestureBind {
    pub trigger: String,
    pub intent: Option<String>,
    pub threshold: Option<f64>,
    pub forgiveness_px: Option<f64>,
    pub action: Option<crate::binds::Action>,
}

#[derive(knuffel::Decode, Debug, Clone, PartialEq)]
pub struct GestureBindPart {
    #[knuffel(argument)]
    pub trigger: String,
    #[knuffel(property)]
    pub intent: Option<String>,
    #[knuffel(property)]
    pub threshold: Option<FloatOrInt<0, 65535>>,
    #[knuffel(property(name = "forgiveness-px"))]
    pub forgiveness_px: Option<FloatOrInt<0, 65535>>,
    #[knuffel(children)]
    pub actions: Vec<crate::binds::Action>,
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct DeviceGestures {
    pub name: Option<String>,
    pub vendor_product: Option<String>,
    pub touch: ModalityGestures,
    pub touchpad: ModalityGestures,
    pub stylus: ModalityGestures,
    pub mouse: ModalityGestures,
    pub external: ModalityGestures,
}

#[derive(knuffel::Decode, Debug, Default, Clone, PartialEq)]
pub struct DeviceGesturesPart {
    #[knuffel(property)]
    pub name: Option<String>,
    #[knuffel(property(name = "vendor-product"))]
    pub vendor_product: Option<String>,
    #[knuffel(child)]
    pub touch: Option<ModalityGesturesPart>,
    #[knuffel(child)]
    pub touchpad: Option<ModalityGesturesPart>,
    #[knuffel(child)]
    pub stylus: Option<ModalityGesturesPart>,
    #[knuffel(child)]
    pub mouse: Option<ModalityGesturesPart>,
    #[knuffel(child)]
    pub external: Option<ModalityGesturesPart>,
}

impl MergeWith<DeviceGesturesPart> for DeviceGestures {
    fn merge_with(&mut self, part: &DeviceGesturesPart) {
        merge!((self, part), touch, touchpad, stylus, mouse, external);
    }
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct ProfileGestures {
    pub name: String,
    pub touch: ModalityGestures,
    pub touchpad: ModalityGestures,
    pub stylus: ModalityGestures,
    pub mouse: ModalityGestures,
    pub external: ModalityGestures,
}

#[derive(knuffel::Decode, Debug, Default, Clone, PartialEq)]
pub struct ProfileGesturesPart {
    #[knuffel(argument)]
    pub name: String,
    #[knuffel(child)]
    pub touch: Option<ModalityGesturesPart>,
    #[knuffel(child)]
    pub touchpad: Option<ModalityGesturesPart>,
    #[knuffel(child)]
    pub stylus: Option<ModalityGesturesPart>,
    #[knuffel(child)]
    pub mouse: Option<ModalityGesturesPart>,
    #[knuffel(child)]
    pub external: Option<ModalityGesturesPart>,
}

impl MergeWith<ProfileGesturesPart> for ProfileGestures {
    fn merge_with(&mut self, part: &ProfileGesturesPart) {
        merge!((self, part), touch, touchpad, stylus, mouse, external);
    }
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct AppGestures {
    pub app_id: String,
    pub allow_2f_with_stylus: bool,
    pub touch: ModalityGestures,
    pub touchpad: ModalityGestures,
    pub stylus: ModalityGestures,
    pub mouse: ModalityGestures,
    pub external: ModalityGestures,
}

#[derive(knuffel::Decode, Debug, Default, Clone, PartialEq)]
pub struct AppGesturesPart {
    #[knuffel(property(name = "app-id"))]
    pub app_id: String,
    #[knuffel(property(name = "allow-2f-with-stylus"), default)]
    pub allow_2f_with_stylus: bool,
    #[knuffel(child)]
    pub touch: Option<ModalityGesturesPart>,
    #[knuffel(child)]
    pub touchpad: Option<ModalityGesturesPart>,
    #[knuffel(child)]
    pub stylus: Option<ModalityGesturesPart>,
    #[knuffel(child)]
    pub mouse: Option<ModalityGesturesPart>,
    #[knuffel(child)]
    pub external: Option<ModalityGesturesPart>,
}

impl MergeWith<AppGesturesPart> for AppGestures {
    fn merge_with(&mut self, part: &AppGesturesPart) {
        merge!((self, part), touch, touchpad, stylus, mouse, external);
    }
}

impl Gestures {
    /// Validates and compiles the declarative `Gestures` config into a `NavTable`.
    ///
    /// Used during transactional reload: if this returns `Err`, the compositor retains
    /// the last-good `NavTable` and displays `config_error_notification`.
    pub fn build_nav_table(&self) -> Result<NavTable, String> {
        let mut table = NavTable::compiled_defaults();
        table.settings = NavSettings {
            palm_grace_ms: self.palm_grace_ms,
            stylus_padding: self.hot_corners.stylus_padding.max(self.target_forgiveness),
            allow_2f_with_stylus_apps: self
                .apps
                .iter()
                .filter(|a| a.allow_2f_with_stylus)
                .map(|a| a.app_id.clone())
                .collect(),
        };

        // Device-class layer
        push_modality_rules(
            &mut table.rules,
            Modality::Touch,
            &self.touch,
            NavScope::device_class(Modality::Touch),
            None,
            None,
        )?;
        push_modality_rules(
            &mut table.rules,
            Modality::Touchpad,
            &self.touchpad,
            NavScope::device_class(Modality::Touchpad),
            None,
            None,
        )?;
        push_modality_rules(
            &mut table.rules,
            Modality::Stylus,
            &self.stylus,
            NavScope::device_class(Modality::Stylus),
            None,
            None,
        )?;
        push_modality_rules(
            &mut table.rules,
            Modality::Mouse,
            &self.mouse,
            NavScope::device_class(Modality::Mouse),
            None,
            None,
        )?;
        push_modality_rules(
            &mut table.rules,
            Modality::External,
            &self.external,
            NavScope::device_class(Modality::External),
            None,
            None,
        )?;

        // Device layer
        for dev in &self.devices {
            if dev.name.is_none() && dev.vendor_product.is_none() {
                return Err("device block must specify `name` or `vendor-product`".to_string());
            }
            let scope = NavScope::device(dev.name.as_deref(), dev.vendor_product.as_deref());
            for (modality, mg) in [
                (Modality::Touch, &dev.touch),
                (Modality::Touchpad, &dev.touchpad),
                (Modality::Stylus, &dev.stylus),
                (Modality::Mouse, &dev.mouse),
                (Modality::External, &dev.external),
            ] {
                push_modality_rules(
                    &mut table.rules,
                    modality,
                    mg,
                    scope.clone(),
                    dev.name.clone(),
                    dev.vendor_product.clone(),
                )?;
            }
        }

        // Profile layer
        for prof in &self.profiles {
            if prof.name.trim().is_empty() {
                return Err("profile block name cannot be empty".to_string());
            }
            let scope = NavScope::profile(&prof.name);
            for (modality, mg) in [
                (Modality::Touch, &prof.touch),
                (Modality::Touchpad, &prof.touchpad),
                (Modality::Stylus, &prof.stylus),
                (Modality::Mouse, &prof.mouse),
                (Modality::External, &prof.external),
            ] {
                push_modality_rules(&mut table.rules, modality, mg, scope.clone(), None, None)?;
            }
        }

        // App-id layer
        for app in &self.apps {
            if app.app_id.trim().is_empty() {
                return Err("app block app-id cannot be empty".to_string());
            }
            let scope = NavScope::app_id(&app.app_id);
            for (modality, mg) in [
                (Modality::Touch, &app.touch),
                (Modality::Touchpad, &app.touchpad),
                (Modality::Stylus, &app.stylus),
                (Modality::Mouse, &app.mouse),
                (Modality::External, &app.external),
            ] {
                push_modality_rules(&mut table.rules, modality, mg, scope.clone(), None, None)?;
            }
        }

        Ok(table)
    }
}

fn push_modality_rules(
    out: &mut Vec<NavRule>,
    modality: Modality,
    mg: &ModalityGestures,
    scope: NavScope,
    device_name: Option<String>,
    vendor_product: Option<String>,
) -> Result<(), String> {
    for bind in &mg.binds {
        let intent = match (&bind.intent, &bind.action) {
            (Some(id), None) => {
                if !is_canonical_intent(id) {
                    return Err(format!(
                        "unknown intent `{id}` on {} bind `{}` without custom action",
                        modality.as_str(),
                        bind.trigger
                    ));
                }
                id.clone()
            }
            (Some(id), Some(_)) => id.clone(),
            (None, Some(_)) => "custom".to_string(),
            (None, None) => {
                return Err(format!(
                    "{} bind `{}` must specify `intent=\"...\"` or a child action",
                    modality.as_str(),
                    bind.trigger
                ));
            }
        };

        out.push(NavRule {
            modality,
            trigger: bind.trigger.clone(),
            intent,
            action: bind.action.clone(),
            scope: scope.clone(),
            device_name: device_name.clone(),
            vendor_product: vendor_product.clone(),
            threshold: bind.threshold.or(mg.threshold),
            forgiveness_px: bind.forgiveness_px.or(mg.forgiveness_px),
        });
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DndEdgeViewScroll {
    pub trigger_width: f64,
    pub delay_ms: u16,
    pub max_speed: f64,
}

impl Default for DndEdgeViewScroll {
    fn default() -> Self {
        Self {
            trigger_width: 30., // Taken from GTK 4.
            delay_ms: 100,
            max_speed: 1500.,
        }
    }
}

#[derive(knuffel::Decode, Debug, Clone, Copy, PartialEq)]
pub struct DndEdgeViewScrollPart {
    #[knuffel(child, unwrap(argument))]
    pub trigger_width: Option<FloatOrInt<0, 65535>>,
    #[knuffel(child, unwrap(argument))]
    pub delay_ms: Option<u16>,
    #[knuffel(child, unwrap(argument))]
    pub max_speed: Option<FloatOrInt<0, 1_000_000>>,
}

impl MergeWith<DndEdgeViewScrollPart> for DndEdgeViewScroll {
    fn merge_with(&mut self, part: &DndEdgeViewScrollPart) {
        merge!((self, part), trigger_width, max_speed);
        merge_clone!((self, part), delay_ms);
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DndEdgeWorkspaceSwitch {
    pub trigger_height: f64,
    pub delay_ms: u16,
    pub max_speed: f64,
}

impl Default for DndEdgeWorkspaceSwitch {
    fn default() -> Self {
        Self {
            trigger_height: 50.,
            delay_ms: 100,
            max_speed: 1500.,
        }
    }
}

#[derive(knuffel::Decode, Debug, Clone, Copy, PartialEq)]
pub struct DndEdgeWorkspaceSwitchPart {
    #[knuffel(child, unwrap(argument))]
    pub trigger_height: Option<FloatOrInt<0, 65535>>,
    #[knuffel(child, unwrap(argument))]
    pub delay_ms: Option<u16>,
    #[knuffel(child, unwrap(argument))]
    pub max_speed: Option<FloatOrInt<0, 1_000_000>>,
}

impl MergeWith<DndEdgeWorkspaceSwitchPart> for DndEdgeWorkspaceSwitch {
    fn merge_with(&mut self, part: &DndEdgeWorkspaceSwitchPart) {
        merge!((self, part), trigger_height, max_speed);
        merge_clone!((self, part), delay_ms);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HotCorners {
    pub off: bool,
    pub top_left: Option<HotCornerAction>,
    pub top_right: Option<HotCornerAction>,
    pub bottom_left: Option<HotCornerAction>,
    pub bottom_right: Option<HotCornerAction>,
    /// Extra trigger-zone radius (logical px) around each corner for
    /// tablet/stylus pointers, which are harder to park on the 1px mouse
    /// corner. Defaults to 24px; 0 keeps the 1px zone for stylus too.
    pub stylus_padding: f64,
}

impl Default for HotCorners {
    fn default() -> Self {
        Self {
            off: false,
            top_left: None,
            top_right: None,
            bottom_left: None,
            bottom_right: None,
            stylus_padding: 24.,
        }
    }
}

#[derive(knuffel::Decode, Debug, Default, Clone, PartialEq)]
pub struct HotCornersPart {
    #[knuffel(child)]
    pub off: bool,
    #[knuffel(child)]
    pub top_left: Option<HotCornerAction>,
    #[knuffel(child)]
    pub top_right: Option<HotCornerAction>,
    #[knuffel(child)]
    pub bottom_left: Option<HotCornerAction>,
    #[knuffel(child)]
    pub bottom_right: Option<HotCornerAction>,
    #[knuffel(child, unwrap(argument))]
    pub stylus_padding: Option<FloatOrInt<0, 65535>>,
}

impl MergeWith<HotCornersPart> for HotCorners {
    fn merge_with(&mut self, part: &HotCornersPart) {
        self.off |= part.off;
        merge_clone_opt!((self, part), top_left, top_right, bottom_left, bottom_right);
        merge!((self, part), stylus_padding);
    }
}

/// Action bound to a single hot corner.
///
/// Bare presence (`top-left` with no children) keeps the historical
/// overview toggle. A nested action node overrides it with any bind action:
///
/// ```kdl
/// hot-corners {
///     bottom-right {
///         spawn "pixos" "whisper" "voice-type"
///     }
/// }
/// ```
#[derive(knuffel::Decode, Debug, Default, Clone, PartialEq)]
pub struct HotCornerAction {
    #[knuffel(children)]
    pub actions: Vec<crate::binds::Action>,
}

impl HotCornerAction {
    /// Historical behavior: bare corner name toggles the overview.
    pub fn overview() -> Self {
        Self { actions: Vec::new() }
    }

    pub fn is_enabled(&self) -> bool {
        true
    }

    pub fn action(&self) -> crate::binds::Action {
        self.actions
            .first()
            .cloned()
            .unwrap_or(crate::binds::Action::ToggleOverview)
    }
}
