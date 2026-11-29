use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

/// Input modality for a navigation binding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Modality {
    Touch,
    Touchpad,
    Stylus,
    Mouse,
    External,
    Keyboard,
}

impl Modality {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Touch => "touch",
            Self::Touchpad => "touchpad",
            Self::Stylus => "stylus",
            Self::Mouse => "mouse",
            Self::External => "external",
            Self::Keyboard => "keyboard",
        }
    }
}

/// Precedence layer for scoped navigation resolution.
///
/// Strict order (lowest to highest):
/// `Global < DeviceClass < Device < Profile < AppId`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ScopeLayer {
    Global = 0,
    DeviceClass = 1,
    Device = 2,
    Profile = 3,
    AppId = 4,
}

impl ScopeLayer {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Global => "global",
            Self::DeviceClass => "device-class",
            Self::Device => "device",
            Self::Profile => "profile",
            Self::AppId => "app-id",
        }
    }
}

/// Scope metadata attached to a binding rule or resolved entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NavScope {
    pub layer: ScopeLayer,
    pub device_class: Option<String>,
    pub device: Option<String>,
    pub profile: Option<String>,
    pub app_id: Option<String>,
}

impl NavScope {
    pub fn global() -> Self {
        Self {
            layer: ScopeLayer::Global,
            device_class: None,
            device: None,
            profile: None,
            app_id: None,
        }
    }

    pub fn device_class(modality: Modality) -> Self {
        Self {
            layer: ScopeLayer::DeviceClass,
            device_class: Some(modality.as_str().to_string()),
            device: None,
            profile: None,
            app_id: None,
        }
    }

    pub fn device(name: Option<&str>, vendor_product: Option<&str>) -> Self {
        let label = match (name, vendor_product) {
            (Some(n), Some(vp)) => format!("{n} ({vp})"),
            (Some(n), None) => n.to_string(),
            (None, Some(vp)) => vp.to_string(),
            (None, None) => "unknown".to_string(),
        };
        Self {
            layer: ScopeLayer::Device,
            device_class: None,
            device: Some(label),
            profile: None,
            app_id: None,
        }
    }

    pub fn profile(name: &str) -> Self {
        Self {
            layer: ScopeLayer::Profile,
            device_class: None,
            device: None,
            profile: Some(name.to_string()),
            app_id: None,
        }
    }

    pub fn app_id(app_id: &str) -> Self {
        Self {
            layer: ScopeLayer::AppId,
            device_class: None,
            device: None,
            profile: None,
            app_id: Some(app_id.to_string()),
        }
    }

    pub fn chain_label(&self) -> String {
        match self.layer {
            ScopeLayer::Global => "global".to_string(),
            ScopeLayer::DeviceClass => format!(
                "device-class:{}",
                self.device_class.as_deref().unwrap_or("unknown")
            ),
            ScopeLayer::Device => {
                format!("device:{}", self.device.as_deref().unwrap_or("unknown"))
            }
            ScopeLayer::Profile => {
                format!("profile:{}", self.profile.as_deref().unwrap_or("default"))
            }
            ScopeLayer::AppId => {
                format!("app-id:{}", self.app_id.as_deref().unwrap_or("*"))
            }
        }
    }
}

/// Metadata for a canonical intent in the vocabulary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IntentMeta {
    pub description: String,
    pub default_action: String,
}

/// Returns the canonical intent vocabulary.
pub fn canonical_intents() -> BTreeMap<&'static str, IntentMeta> {
    let mut map = BTreeMap::new();
    map.insert(
        "workspace.next",
        IntentMeta {
            description: "Focus next workspace down".into(),
            default_action: "focus-workspace-down".into(),
        },
    );
    map.insert(
        "workspace.prev",
        IntentMeta {
            description: "Focus previous workspace up".into(),
            default_action: "focus-workspace-up".into(),
        },
    );
    map.insert(
        "column.left",
        IntentMeta {
            description: "Focus column left".into(),
            default_action: "focus-column-left".into(),
        },
    );
    map.insert(
        "column.right",
        IntentMeta {
            description: "Focus column right".into(),
            default_action: "focus-column-right".into(),
        },
    );
    map.insert(
        "overview.toggle",
        IntentMeta {
            description: "Toggle workspace overview".into(),
            default_action: "toggle-overview".into(),
        },
    );
    map.insert(
        "overview.open",
        IntentMeta {
            description: "Open workspace overview".into(),
            default_action: "open-overview".into(),
        },
    );
    map.insert(
        "overview.close",
        IntentMeta {
            description: "Close workspace overview".into(),
            default_action: "close-overview".into(),
        },
    );
    map.insert(
        "window.close",
        IntentMeta {
            description: "Close focused window".into(),
            default_action: "close-window".into(),
        },
    );
    map.insert(
        "keyboard.toggle",
        IntentMeta {
            description: "Toggle on-screen keyboard".into(),
            default_action: "spawn pixos keyboard toggle".into(),
        },
    );
    map.insert(
        "radial.open",
        IntentMeta {
            description: "Open stylus radial menu".into(),
            default_action: "spawn pixos radial open".into(),
        },
    );
    map.insert(
        "slot.next",
        IntentMeta {
            description: "Switch to next Z-axis slot".into(),
            default_action: "spawn /home/super/.local/bin/atop switch next".into(),
        },
    );
    map.insert(
        "slot.prev",
        IntentMeta {
            description: "Switch to previous Z-axis slot".into(),
            default_action: "spawn /home/super/.local/bin/atop switch prev".into(),
        },
    );
    map.insert(
        "whisper.toggle",
        IntentMeta {
            description: "Toggle Superwhisper voice dictation".into(),
            default_action: "spawn pixos whisper toggle".into(),
        },
    );
    map.insert(
        "profile.set",
        IntentMeta {
            description: "Switch active navigation profile".into(),
            default_action: "profile-set".into(),
        },
    );
    map
}

/// Returns `true` if `id` is in the canonical intent vocabulary.
pub fn is_canonical_intent(id: &str) -> bool {
    canonical_intents().contains_key(id)
}

/// Maps a canonical intent ID to its default `niri_config::Action`, if applicable.
pub fn intent_to_action(id: &str, args: Option<&serde_json::Value>) -> Option<crate::binds::Action> {
    use crate::binds::Action;
    match id {
        "workspace.next" => Some(Action::FocusWorkspaceDown),
        "workspace.prev" => Some(Action::FocusWorkspaceUp),
        "column.left" => Some(Action::FocusColumnLeft),
        "column.right" => Some(Action::FocusColumnRight),
        "overview.toggle" => Some(Action::ToggleOverview),
        "overview.open" => Some(Action::OpenOverview),
        "overview.close" => Some(Action::CloseOverview),
        "window.close" => Some(Action::CloseWindow),
        "keyboard.toggle" => Some(Action::Spawn(vec![
            "pixos".into(),
            "keyboard".into(),
            "toggle".into(),
        ])),
        "radial.open" => Some(Action::Spawn(vec![
            "pixos".into(),
            "radial".into(),
            "open".into(),
        ])),
        "slot.next" => Some(Action::Spawn(vec![
            "/home/super/.local/bin/atop".into(),
            "switch".into(),
            "next".into(),
        ])),
        "slot.prev" => Some(Action::Spawn(vec![
            "/home/super/.local/bin/atop".into(),
            "switch".into(),
            "prev".into(),
        ])),
        "whisper.toggle" => Some(Action::Spawn(vec![
            "pixos".into(),
            "whisper".into(),
            "toggle".into(),
        ])),
        "profile.set" => {
            let _ = args;
            None
        }
        _ => None,
    }
}

/// Formats a `niri_config::Action` into a concise human-readable string for `nav.json`.
pub fn format_action(action: &crate::binds::Action) -> String {
    use crate::binds::Action;
    match action {
        Action::FocusWorkspaceDown => "focus-workspace-down".into(),
        Action::FocusWorkspaceUp => "focus-workspace-up".into(),
        Action::FocusColumnLeft => "focus-column-left".into(),
        Action::FocusColumnRight => "focus-column-right".into(),
        Action::ToggleOverview => "toggle-overview".into(),
        Action::OpenOverview => "open-overview".into(),
        Action::CloseOverview => "close-overview".into(),
        Action::CloseWindow => "close-window".into(),
        Action::Spawn(cmd) => format!("spawn {}", cmd.join(" ")),
        Action::SpawnSh(cmd) => format!("spawn-sh {cmd}"),
        other => format!("{other:?}"),
    }
}

/// A single scoped binding rule in the `NavTable`.
#[derive(Debug, Clone, PartialEq)]
pub struct NavRule {
    pub modality: Modality,
    pub trigger: String,
    pub intent: String,
    pub action: Option<crate::binds::Action>,
    pub scope: NavScope,
    pub device_name: Option<String>,
    pub vendor_product: Option<String>,
    pub threshold: Option<f64>,
    pub forgiveness_px: Option<f64>,
}

/// Query context for resolving the winning binding at runtime.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct NavQuery<'a> {
    pub modality: Option<Modality>,
    pub device_name: Option<&'a str>,
    pub vendor_product: Option<&'a str>,
    pub profile: Option<&'a str>,
    pub app_id: Option<&'a str>,
}

/// A resolved binding entry (also serialized into `nav.json`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NavBinding {
    pub modality: Modality,
    pub trigger: String,
    pub intent: String,
    pub action: String,
    pub scope: NavScope,
    pub precedence_chain: Vec<String>,
    pub threshold: Option<f64>,
    pub forgiveness_px: Option<f64>,
}

/// Global settings exported in `nav.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NavSettings {
    pub palm_grace_ms: u32,
    pub stylus_padding: f64,
    pub allow_2f_with_stylus_apps: Vec<String>,
}

impl Default for NavSettings {
    fn default() -> Self {
        Self {
            palm_grace_ms: 250,
            stylus_padding: 40.0,
            allow_2f_with_stylus_apps: Vec::new(),
        }
    }
}

/// Serializable `$XDG_RUNTIME_DIR/nori/nav.json` snapshot.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NavJson {
    pub version: u32,
    pub active_profile: String,
    pub generated_at_unix_ms: u64,
    pub intents: BTreeMap<String, IntentMeta>,
    pub bindings: Vec<NavBinding>,
    pub settings: NavSettings,
}

/// Compiled, validated navigation table with layered precedence resolution.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct NavTable {
    pub rules: Vec<NavRule>,
    pub settings: NavSettings,
}

impl NavTable {
    /// Compiled safe defaults used on startup fallback or `Ctrl+Alt+Shift+Backspace` safe-mode reset.
    pub fn compiled_defaults() -> Self {
        let defaults = [
            (Modality::Touch, "3f-pinch-in", "overview.open", Some(30.0)),
            (Modality::Touch, "3f-pinch-out", "overview.close", Some(30.0)),
            (Modality::Touch, "3f-swipe-left", "column.right", Some(30.0)),
            (Modality::Touch, "3f-swipe-right", "column.left", Some(30.0)),
            (Modality::Touch, "3f-swipe-up", "workspace.next", Some(30.0)),
            (Modality::Touch, "3f-swipe-down", "workspace.prev", Some(30.0)),
            (Modality::Touch, "4f-tap", "overview.toggle", None),
            (Modality::Touchpad, "3f-swipe-left", "column.right", Some(24.0)),
            (Modality::Touchpad, "3f-swipe-right", "column.left", Some(24.0)),
            (Modality::Touchpad, "3f-swipe-up", "workspace.next", Some(24.0)),
            (Modality::Touchpad, "3f-swipe-down", "workspace.prev", Some(24.0)),
            (Modality::Touchpad, "3f-pinch-in", "overview.toggle", Some(24.0)),
            (Modality::Stylus, "barrel-tap", "radial.open", None),
        ];

        let rules = defaults
            .into_iter()
            .map(|(modality, trigger, intent, threshold)| NavRule {
                modality,
                trigger: trigger.to_string(),
                intent: intent.to_string(),
                action: None,
                scope: NavScope::global(),
                device_name: None,
                vendor_product: None,
                threshold,
                forgiveness_px: None,
            })
            .collect();

        Self {
            rules,
            settings: NavSettings::default(),
        }
    }

    /// Resolves the winning binding for `(modality, trigger)` under the given query context.
    ///
    /// Precedence: `Global < DeviceClass < Device < Profile < AppId`.
    pub fn resolve(&self, modality: Modality, trigger: &str, query: &NavQuery<'_>) -> Option<NavBinding> {
        let mut matching: Vec<&NavRule> = self
            .rules
            .iter()
            .filter(|r| r.modality == modality && r.trigger == trigger && rule_matches(r, query))
            .collect();

        if matching.is_empty() {
            return None;
        }

        // Stable sort by precedence layer ascending; last element is the winner.
        matching.sort_by_key(|r| r.scope.layer);
        let winner = *matching.last().unwrap();
        let precedence_chain = matching
            .iter()
            .map(|r| r.scope.chain_label())
            .collect();

        Some(rule_to_binding(winner, precedence_chain))
    }

    /// Resolves all distinct `(modality, trigger)` pairs for a given query context.
    pub fn resolve_for_query(&self, query: &NavQuery<'_>) -> Vec<NavBinding> {
        let mut keys: Vec<(Modality, String)> = self
            .rules
            .iter()
            .filter(|r| query.modality.map_or(true, |m| r.modality == m))
            .filter(|r| rule_matches(r, query))
            .map(|r| (r.modality, r.trigger.clone()))
            .collect();
        keys.sort();
        keys.dedup();

        keys.into_iter()
            .filter_map(|(m, t)| self.resolve(m, &t, query))
            .collect()
    }

    /// Resolves all rules into a snapshot for `$XDG_RUNTIME_DIR/nori/nav.json`.
    pub fn to_nav_json(&self, active_profile: &str) -> NavJson {
        let query = NavQuery {
            modality: None,
            device_name: None,
            vendor_product: None,
            profile: Some(active_profile),
            app_id: None,
        };

        // Include resolved bindings for the active profile plus explicit scoped entries
        // (device/profile/app overrides) so CLI `explain` / `list` see the full table.
        let mut bindings = self.resolve_for_query(&query);

        // Also append any device/non-active-profile/app-id rules that aren't already represented
        // so `pix-nav list --by device|profile` and `explain` have full visibility.
        for rule in &self.rules {
            if matches!(
                rule.scope.layer,
                ScopeLayer::Device | ScopeLayer::AppId
            ) || (rule.scope.layer == ScopeLayer::Profile
                && rule.scope.profile.as_deref() != Some(active_profile))
            {
                let mut chain = Vec::new();
                if let Some(base) = self.resolve(
                    rule.modality,
                    &rule.trigger,
                    &NavQuery {
                        profile: Some(active_profile),
                        ..Default::default()
                    },
                ) {
                    chain.extend(base.precedence_chain);
                }
                let label = rule.scope.chain_label();
                if !chain.contains(&label) {
                    chain.push(label);
                }
                bindings.push(rule_to_binding(rule, chain));
            }
        }

        let intents = canonical_intents()
            .into_iter()
            .map(|(k, v)| (k.to_string(), v))
            .collect();

        let generated_at_unix_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);

        NavJson {
            version: 1,
            active_profile: active_profile.to_string(),
            generated_at_unix_ms,
            intents,
            bindings,
            settings: self.settings.clone(),
        }
    }

    /// Looks up the `niri_config::Action` for an intent ID, checking custom rule actions first,
    /// then falling back to the canonical intent vocabulary.
    pub fn resolve_intent_action(
        &self,
        intent_id: &str,
        query: &NavQuery<'_>,
        args: Option<&serde_json::Value>,
    ) -> Option<crate::binds::Action> {
        let mut matching: Vec<&NavRule> = self
            .rules
            .iter()
            .filter(|r| r.intent == intent_id && r.action.is_some() && rule_matches(r, query))
            .collect();
        matching.sort_by_key(|r| r.scope.layer);
        if let Some(winner) = matching.last() {
            if let Some(action) = &winner.action {
                return Some(action.clone());
            }
        }
        intent_to_action(intent_id, args)
    }
}

fn rule_matches(rule: &NavRule, query: &NavQuery<'_>) -> bool {
    match rule.scope.layer {
        ScopeLayer::Global | ScopeLayer::DeviceClass => true,
        ScopeLayer::Device => {
            let vp_match = match (&rule.vendor_product, query.vendor_product) {
                (Some(rvp), Some(qvp)) => rvp.eq_ignore_ascii_case(qvp),
                _ => false,
            };
            let name_match = match (&rule.device_name, query.device_name) {
                (Some(rn), Some(qn)) => qn.contains(rn.as_str()) || rn == qn,
                _ => false,
            };
            vp_match || name_match
        }
        ScopeLayer::Profile => match (rule.scope.profile.as_deref(), query.profile) {
            (Some(rp), Some(qp)) => rp == qp,
            _ => false,
        },
        ScopeLayer::AppId => match (rule.scope.app_id.as_deref(), query.app_id) {
            (Some(ra), Some(qa)) => ra == qa,
            _ => false,
        },
    }
}

fn rule_to_binding(rule: &NavRule, precedence_chain: Vec<String>) -> NavBinding {
    let action = if let Some(act) = &rule.action {
        format_action(act)
    } else if let Some(meta) = canonical_intents().get(rule.intent.as_str()) {
        meta.default_action.to_string()
    } else {
        rule.intent.clone()
    };

    NavBinding {
        modality: rule.modality,
        trigger: rule.trigger.clone(),
        intent: rule.intent.clone(),
        action,
        scope: rule.scope.clone(),
        precedence_chain,
        threshold: rule.threshold,
        forgiveness_px: rule.forgiveness_px,
    }
}

/// Returns `$XDG_RUNTIME_DIR/nori/nav.json` if `XDG_RUNTIME_DIR` is set.
pub fn default_nav_json_path() -> Option<PathBuf> {
    std::env::var_os("XDG_RUNTIME_DIR").map(|dir| PathBuf::from(dir).join("nori").join("nav.json"))
}

/// Atomically writes `NavJson` to `path` via a temporary file + rename.
pub fn write_nav_json_atomic(path: &Path, nav: &NavJson) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp_path = path.with_extension("json.tmp");
    let json = serde_json::to_vec_pretty(nav)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    std::fs::write(&tmp_path, json)?;
    std::fs::rename(&tmp_path, path)?;
    Ok(())
}
