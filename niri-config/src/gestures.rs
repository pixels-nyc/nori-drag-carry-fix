use crate::utils::MergeWith;
use crate::FloatOrInt;

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Gestures {
    pub dnd_edge_view_scroll: DndEdgeViewScroll,
    pub dnd_edge_workspace_switch: DndEdgeWorkspaceSwitch,
    pub hot_corners: HotCorners,
}

#[derive(knuffel::Decode, Debug, Default, Clone, PartialEq)]
pub struct GesturesPart {
    #[knuffel(child)]
    pub dnd_edge_view_scroll: Option<DndEdgeViewScrollPart>,
    #[knuffel(child)]
    pub dnd_edge_workspace_switch: Option<DndEdgeWorkspaceSwitchPart>,
    #[knuffel(child)]
    pub hot_corners: Option<HotCornersPart>,
}

impl MergeWith<GesturesPart> for Gestures {
    fn merge_with(&mut self, part: &GesturesPart) {
        merge!(
            (self, part),
            dnd_edge_view_scroll,
            dnd_edge_workspace_switch,
        );
        if let Some(part) = &part.hot_corners {
            self.hot_corners.merge_with(part);
        }
    }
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
