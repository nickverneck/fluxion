mod length_display;
mod viewport;

use std::cell::{Cell, RefCell};
use std::fs;
use std::path::{Path as FsPath, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, AtomicU8, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use electrocad_geometry::{GeometryError, Point3, Polyline3};
use electrocad_project::{Project, ProjectComponentIds, ProjectGeometry};
use electrocad_simulation::{
    demonstration_model, step, time_step_to_target, DischargeRoleId, EnergyAccountingScope,
    EnergyAssessment, EnergyLedger, EnergyTolerance, Material, MaterialProfile, SimError,
    SimulationModel, SimulationState, StepReport, StopEvent,
};
use electrocad_units::{
    AmpHours, Celsius, Joules, Meters, Ohms, Seconds, Volts, WattsPerSquareMeterKelvin,
};
use gpui::{
    canvas, div, gpu_canvas, point, prelude::*, px, rems, rgb, rgba, size, AnyElement, App, Bounds,
    ClipboardItem, Context, CursorStyle, DispatchPhase, FocusHandle, HitboxBehavior,
    InteractiveElement, IntoElement, KeyDownEvent, MouseButton, MouseMoveEvent, MouseUpEvent, Path,
    PathPromptOptions, Pixels, Render, ScrollAnchor, ScrollHandle, ScrollWheelEvent,
    StatefulInteractiveElement, WeakEntity, Window, WindowBounds, WindowOptions,
};
use gpui_interop::{surface_input, SurfaceButton, SurfaceEvent, SurfaceInput, SurfaceScroll};

const BG: u32 = 0x0d1118;
const PANEL: u32 = 0x141a23;
const PANEL_ALT: u32 = 0x1b2330;
const BORDER: u32 = 0x283443;
const TEXT: u32 = 0xe8edf4;
const BODY: u32 = 0xc0c9d6;
const MUTED: u32 = 0x8794a5;
const DIM: u32 = 0x667487;
const ACCENT: u32 = 0x62d6d0;
const GOLD: u32 = 0xf3c969;
const BLUE: u32 = 0x55b9ea;
const HIERARCHY_FOCUS_BACKGROUND: u32 = 0x1b2f40;
const HIERARCHY_FOCUS_MARKER: u32 = GOLD;
const ORANGE: u32 = 0xf0a365;
const PURPLE: u32 = 0xa895ee;
const GOOD: u32 = 0x76d7a5;
const MIN_SUPPORTED_WINDOW_WIDTH: f32 = 1_000.0;
const MIN_SUPPORTED_WINDOW_HEIGHT: f32 = 700.0;
const ROUTE_POINT_INDEX_INPUT_TAB_INDEX: isize = 63;
const ROUTE_POINT_GO_TAB_INDEX: isize = 64;
const ROUTE_POINT_PREVIOUS_TAB_INDEX: isize = 65;
const ROUTE_POINT_NEXT_TAB_INDEX: isize = 66;
const ROUTE_POINT_COORDINATE_TAB_INDICES: [isize; 3] = [67, 68, 69];
const ROUTE_POINT_APPLY_TAB_INDEX: isize = 70;
const ROUTE_POINT_DRAFT_ACTION_TAB_INDEX: isize = 71;
const ROUTE_POINT_KEEP_EDITING_TAB_INDEX: isize = 72;
const ROUTE_POINT_FOCUS_BUTTON_TAB_INDEX: isize = 73;
const COMMAND_PALETTE_FIELD_TAB_INDEX: isize = 74;
const ROUTE_POINT_INSPECT_LOCAL_TAB_INDEX: isize = 75;
const ROUTE_MEASUREMENT_TARGET_TAB_INDEX: isize = 76;
const ROUTE_MEASUREMENT_RUN_TAB_INDEX: isize = 77;
const ROUTE_POINT_RETURN_TO_EDITOR_TAB_INDEX: isize = 78;
const PROPERTIES_SCROLL_UP_TAB_INDEX: isize = 10;
const PROPERTIES_SCROLL_DOWN_TAB_INDEX: isize = 11;
const RESULTS_SAMPLE_DETAILS_TAB_INDEX: isize = 40;
const LOAD_RESISTANCE_TAB_INDEX: isize = 41;
const LOAD_RESISTANCE_APPLY_TAB_INDEX: isize = 42;
const ROUTE_POINT_TABLE_PREVIEW_LIMIT: usize = 64;
const ROUTE_ONLY_VIEWPORT_BADGE: &str =
    "METRIC ROUTE CENTERLINES\nNO COMPONENT POSES, TERMINAL LOCATIONS, OR DIAMETER";
const ROUTE_OVERLAP_SELECTION_HINT: &str =
    "At exact overlaps, clicks keep this route; switch roles in the Design hierarchy.";
const ROUTE_VIEW_GESTURE_HINT_BOTTOM_PX: f32 = 84.0;

const ROLE_ORDER: [DischargeRoleId; 4] = DischargeRoleId::ALL;
const HIERARCHY_BATTERY_SHORTCUT_TAB_INDEX: isize = -1;
const HIERARCHY_BATTERY_SHORTCUT_IS_TAB_STOP: bool = false;
const HIERARCHY_BATTERY_SHORTCUT_TARGET: DischargeRoleId = DischargeRoleId::Battery;
const HIERARCHY_SCROLL_CONTROL_TAB_INDEX: isize = -1;
const HIERARCHY_SCROLL_CONTROL_IS_TAB_STOP: bool = false;
const HIERARCHY_SCROLL_STEP_PX: f32 = 64.0;
const HIERARCHY_SCROLL_CONTROL_SIZE_PX: f32 = 24.0;
const PROPERTIES_SCROLL_STEP_PX: f32 = 64.0;
const PROPERTIES_SCROLL_CONTROL_SIZE_PX: f32 = 24.0;
const RESULTS_SCROLL_STEP_PX: f32 = 160.0;
const RESULTS_SCROLL_CONTROL_SIZE_PX: f32 = 24.0;
const RESULTS_SCROLL_VISIBLE_HINT: &str = "Results · Home: plots · End: ledger + tolerance";
const ASSESS_ENERGY_TOLERANCE_TAB_INDEX: isize = 29;
const RESULTS_CHART_TAB_INDICES: [isize; 3] = [32, 33, 34];
const RESULTS_CHART_DETAILS_TAB_INDICES: [isize; 3] = [35, 36, 37];
const RESULTS_PREVIOUS_SAMPLE_TAB_INDEX: isize = 38;
const RESULTS_NEXT_SAMPLE_TAB_INDEX: isize = 39;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HierarchyScrollDirection {
    Up,
    Down,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PropertiesScrollDirection {
    Up,
    Down,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ResultsScrollDirection {
    Up,
    Down,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ResultsScrollEdge {
    Top,
    Bottom,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ResultsScrollKeyAction {
    ToTop,
    ToBottom,
    None,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ResultsFocusStop {
    SingleStepAction,
    CancelAction,
    AbsoluteTolerance,
    RelativeTolerance,
    ApplyTolerance,
    ViewportTab,
    ResultsTab,
}

fn results_focus_target_after_tab(
    source: ResultsFocusStop,
    reverse: bool,
    cancel_available: bool,
) -> Option<ResultsFocusStop> {
    const TAB_ORDER_WITH_CANCEL: [ResultsFocusStop; 7] = [
        ResultsFocusStop::SingleStepAction,
        ResultsFocusStop::CancelAction,
        ResultsFocusStop::AbsoluteTolerance,
        ResultsFocusStop::RelativeTolerance,
        ResultsFocusStop::ApplyTolerance,
        ResultsFocusStop::ViewportTab,
        ResultsFocusStop::ResultsTab,
    ];
    const TAB_ORDER_WITHOUT_CANCEL: [ResultsFocusStop; 6] = [
        ResultsFocusStop::SingleStepAction,
        ResultsFocusStop::AbsoluteTolerance,
        ResultsFocusStop::RelativeTolerance,
        ResultsFocusStop::ApplyTolerance,
        ResultsFocusStop::ViewportTab,
        ResultsFocusStop::ResultsTab,
    ];
    let tab_order: &[ResultsFocusStop] = if cancel_available {
        &TAB_ORDER_WITH_CANCEL
    } else {
        &TAB_ORDER_WITHOUT_CANCEL
    };
    let index = tab_order.iter().position(|stop| *stop == source)?;
    if reverse {
        index.checked_sub(1).map(|previous| tab_order[previous])
    } else {
        tab_order.get(index + 1).copied()
    }
}

fn results_focus_reveal_edge_before_tab(
    results_selected: bool,
    source: ResultsFocusStop,
    reverse: bool,
    cancel_available: bool,
) -> Option<ResultsScrollEdge> {
    if !results_selected {
        return None;
    }
    let target = results_focus_target_after_tab(source, reverse, cancel_available)?;
    matches!(
        (source, target),
        (
            ResultsFocusStop::ViewportTab,
            ResultsFocusStop::ApplyTolerance
        ) | (
            ResultsFocusStop::CancelAction,
            ResultsFocusStop::AbsoluteTolerance
        ) | (
            ResultsFocusStop::SingleStepAction,
            ResultsFocusStop::AbsoluteTolerance
        )
    )
    .then_some(ResultsScrollEdge::Bottom)
}

fn results_focus_reveal_edge_on_focus(
    results_selected: bool,
    target: ResultsFocusStop,
) -> Option<ResultsScrollEdge> {
    (results_selected
        && matches!(
            target,
            ResultsFocusStop::AbsoluteTolerance
                | ResultsFocusStop::RelativeTolerance
                | ResultsFocusStop::ApplyTolerance
        ))
    .then_some(ResultsScrollEdge::Bottom)
}

fn results_scroll_key_action(key: &str) -> ResultsScrollKeyAction {
    match key {
        "home" => ResultsScrollKeyAction::ToTop,
        "end" => ResultsScrollKeyAction::ToBottom,
        _ => ResultsScrollKeyAction::None,
    }
}

fn results_scroll_key_action_for_view(
    key: &str,
    is_results_tab: bool,
    results_selected: bool,
) -> ResultsScrollKeyAction {
    if is_results_tab && results_selected {
        results_scroll_key_action(key)
    } else {
        ResultsScrollKeyAction::None
    }
}

fn results_scroll_edge_offset(max_offset: Pixels, edge: ResultsScrollEdge) -> Pixels {
    let limit = max_offset.max(px(0.0));
    match edge {
        ResultsScrollEdge::Top => px(0.0),
        ResultsScrollEdge::Bottom => -limit,
    }
}

impl ResultsScrollDirection {
    const fn accessible_name(self) -> &'static str {
        match self {
            Self::Up => "Scroll Results upward",
            Self::Down => "Scroll Results downward",
        }
    }

    const fn glyph(self) -> &'static str {
        match self {
            Self::Up => "↑",
            Self::Down => "↓",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ResultsScrollPosition {
    AllVisible,
    Top,
    Middle,
    Bottom,
}

impl ResultsScrollPosition {
    const fn label(self) -> &'static str {
        match self {
            Self::AllVisible => "all visible",
            Self::Top => "top",
            Self::Middle => "middle",
            Self::Bottom => "bottom",
        }
    }
}

fn results_scroll_position_accessible_name(position: ResultsScrollPosition) -> String {
    format!("Results scroll position: {}", position.label())
}

fn results_scroll_can_step(
    current_offset: Pixels,
    max_offset: Pixels,
    direction: ResultsScrollDirection,
) -> bool {
    let limit = max_offset.max(px(0.0));
    let current = current_offset.clamp(-limit, px(0.0));
    match direction {
        ResultsScrollDirection::Up => current < px(0.0),
        ResultsScrollDirection::Down => current > -limit,
    }
}

fn results_scroll_offset_after_step(
    current_offset: Pixels,
    max_offset: Pixels,
    direction: ResultsScrollDirection,
) -> Pixels {
    let limit = max_offset.max(px(0.0));
    let current = current_offset.clamp(-limit, px(0.0));
    let delta = match direction {
        ResultsScrollDirection::Up => px(RESULTS_SCROLL_STEP_PX),
        ResultsScrollDirection::Down => px(-RESULTS_SCROLL_STEP_PX),
    };
    (current + delta).clamp(-limit, px(0.0))
}

fn results_scroll_position(current_offset: Pixels, max_offset: Pixels) -> ResultsScrollPosition {
    let limit = max_offset.max(px(0.0));
    if limit == px(0.0) {
        return ResultsScrollPosition::AllVisible;
    }
    let current = current_offset.clamp(-limit, px(0.0));
    if current == px(0.0) {
        ResultsScrollPosition::Top
    } else if current == -limit {
        ResultsScrollPosition::Bottom
    } else {
        ResultsScrollPosition::Middle
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PropertiesFocusTarget {
    Commands,
    Up,
    Down,
    Fit,
}

fn properties_focus_target_after_tab(
    current: PropertiesFocusTarget,
    reverse: bool,
    can_scroll_up: bool,
    can_scroll_down: bool,
) -> Option<PropertiesFocusTarget> {
    match (current, reverse) {
        (PropertiesFocusTarget::Commands, false) => Some(if can_scroll_up {
            PropertiesFocusTarget::Up
        } else if can_scroll_down {
            PropertiesFocusTarget::Down
        } else {
            PropertiesFocusTarget::Fit
        }),
        (PropertiesFocusTarget::Commands, true) | (PropertiesFocusTarget::Fit, false) => None,
        (PropertiesFocusTarget::Up, false) if can_scroll_down => Some(PropertiesFocusTarget::Down),
        (PropertiesFocusTarget::Up, false) => Some(PropertiesFocusTarget::Fit),
        (PropertiesFocusTarget::Down, false) => Some(PropertiesFocusTarget::Fit),
        (PropertiesFocusTarget::Down, true) if can_scroll_up => Some(PropertiesFocusTarget::Up),
        (PropertiesFocusTarget::Down, true) => Some(PropertiesFocusTarget::Commands),
        (PropertiesFocusTarget::Up, true) => Some(PropertiesFocusTarget::Commands),
        (PropertiesFocusTarget::Fit, true) if can_scroll_down => Some(PropertiesFocusTarget::Down),
        (PropertiesFocusTarget::Fit, true) if can_scroll_up => Some(PropertiesFocusTarget::Up),
        (PropertiesFocusTarget::Fit, true) => Some(PropertiesFocusTarget::Commands),
    }
}

impl PropertiesScrollDirection {
    const fn accessible_name(self) -> &'static str {
        match self {
            Self::Up => "Scroll Properties upward",
            Self::Down => "Scroll Properties downward",
        }
    }

    const fn glyph(self) -> &'static str {
        match self {
            Self::Up => "↑",
            Self::Down => "↓",
        }
    }

    const fn tab_index(self) -> isize {
        match self {
            Self::Up => PROPERTIES_SCROLL_UP_TAB_INDEX,
            Self::Down => PROPERTIES_SCROLL_DOWN_TAB_INDEX,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PropertiesScrollKeyAction {
    Activate,
    FocusPrevious,
    FocusNext,
    None,
}

fn properties_scroll_key_action(key: &str, shift: bool) -> PropertiesScrollKeyAction {
    match key {
        "enter" | "space" | " " => PropertiesScrollKeyAction::Activate,
        "tab" if shift => PropertiesScrollKeyAction::FocusPrevious,
        "tab" => PropertiesScrollKeyAction::FocusNext,
        _ => PropertiesScrollKeyAction::None,
    }
}

fn properties_scroll_can_step(
    current_offset: Pixels,
    max_offset: Pixels,
    direction: PropertiesScrollDirection,
) -> bool {
    let limit = max_offset.max(px(0.0));
    let current = current_offset.clamp(-limit, px(0.0));
    match direction {
        PropertiesScrollDirection::Up => current < px(0.0),
        PropertiesScrollDirection::Down => current > -limit,
    }
}

fn properties_scroll_offset_after_step(
    current_offset: Pixels,
    max_offset: Pixels,
    direction: PropertiesScrollDirection,
) -> Pixels {
    let limit = max_offset.max(px(0.0));
    let current = current_offset.clamp(-limit, px(0.0));
    let delta = match direction {
        PropertiesScrollDirection::Up => px(PROPERTIES_SCROLL_STEP_PX),
        PropertiesScrollDirection::Down => px(-PROPERTIES_SCROLL_STEP_PX),
    };
    (current + delta).clamp(-limit, px(0.0))
}

impl HierarchyScrollDirection {
    const fn accessible_name(self) -> &'static str {
        match self {
            Self::Up => "Scroll hierarchy upward",
            Self::Down => "Scroll hierarchy downward",
        }
    }

    const fn glyph(self) -> &'static str {
        match self {
            Self::Up => "↑",
            Self::Down => "↓",
        }
    }

    const fn element_id(self) -> &'static str {
        match self {
            Self::Up => "hierarchy-scroll-up",
            Self::Down => "hierarchy-scroll-down",
        }
    }
}

fn hierarchy_scroll_can_step(
    current_offset: Pixels,
    max_offset: Pixels,
    direction: HierarchyScrollDirection,
) -> bool {
    let limit = max_offset.max(px(0.0));
    let current = current_offset.clamp(-limit, px(0.0));
    match direction {
        HierarchyScrollDirection::Up => current < px(0.0),
        HierarchyScrollDirection::Down => current > -limit,
    }
}

fn hierarchy_scroll_offset_after_step(
    current_offset: Pixels,
    max_offset: Pixels,
    direction: HierarchyScrollDirection,
) -> Pixels {
    let limit = max_offset.max(px(0.0));
    let current = current_offset.clamp(-limit, px(0.0));
    let delta = match direction {
        HierarchyScrollDirection::Up => px(HIERARCHY_SCROLL_STEP_PX),
        HierarchyScrollDirection::Down => px(-HIERARCHY_SCROLL_STEP_PX),
    };
    (current + delta).clamp(-limit, px(0.0))
}

#[cfg(debug_assertions)]
const VIEWPORT_FAULT_ENV: &str = "ELECTROCAD_VIEWPORT_FAULT";
#[cfg(debug_assertions)]
const VIEWPORT_FAULT_HOLD_ENV: &str = "ELECTROCAD_VIEWPORT_FAULT_HOLD_MS";
#[cfg(debug_assertions)]
const MAX_VIEWPORT_FAULT_HOLD_MS: u64 = 10_000;

#[cfg(debug_assertions)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ViewportFaultMode {
    InitializationOnce,
    DrawOnce,
}

#[cfg(debug_assertions)]
impl ViewportFaultMode {
    fn parse(value: Option<&str>) -> Option<Self> {
        match value {
            Some("init-once") => Some(Self::InitializationOnce),
            Some("draw-once") => Some(Self::DrawOnce),
            _ => None,
        }
    }
}

/// Developer-only one-shot fault injection for exercising visible viewport
/// failure and recovery. Release builds neither read the environment variable
/// nor compile the injection checks in the GPU callback.
struct ViewportFaultInjector {
    #[cfg(debug_assertions)]
    pending: AtomicU8,
    #[cfg(debug_assertions)]
    hold_for: Duration,
    #[cfg(debug_assertions)]
    hold_until: std::sync::Mutex<Option<std::time::Instant>>,
}

impl ViewportFaultInjector {
    fn from_environment() -> Self {
        #[cfg(debug_assertions)]
        {
            const INITIALIZATION: u8 = 1;
            const DRAW: u8 = 2;

            let mode = std::env::var(VIEWPORT_FAULT_ENV).ok();
            let parsed = ViewportFaultMode::parse(mode.as_deref());
            if mode.is_some() && parsed.is_none() {
                eprintln!("Ignoring unsupported {VIEWPORT_FAULT_ENV}; use init-once or draw-once");
            }
            let hold_ms = if parsed.is_some() {
                match std::env::var(VIEWPORT_FAULT_HOLD_ENV) {
                    Ok(value) => match parse_viewport_fault_hold_ms(Some(&value)) {
                        Ok(value) => value,
                        Err(()) => {
                            eprintln!(
                                "Ignoring invalid {VIEWPORT_FAULT_HOLD_ENV}; expected milliseconds from 0 to {MAX_VIEWPORT_FAULT_HOLD_MS}; using 0"
                            );
                            0
                        }
                    },
                    Err(_) => 0,
                }
            } else {
                0
            };
            let pending = match parsed {
                Some(ViewportFaultMode::InitializationOnce) => INITIALIZATION,
                Some(ViewportFaultMode::DrawOnce) => DRAW,
                None => 0,
            };
            Self {
                pending: AtomicU8::new(pending),
                hold_for: Duration::from_millis(hold_ms),
                hold_until: std::sync::Mutex::new(None),
            }
        }

        #[cfg(not(debug_assertions))]
        {
            Self {}
        }
    }

    #[cfg(debug_assertions)]
    fn take_initialization_failure(&self) -> bool {
        self.take(1)
    }

    #[cfg(debug_assertions)]
    fn take_draw_failure(&self) -> bool {
        self.take(2)
    }

    #[cfg(debug_assertions)]
    fn awaiting_error_observation(&self) -> bool {
        self.pending.load(Ordering::Acquire) == 3
    }

    #[cfg(debug_assertions)]
    fn should_hold_failure_visible(&self) -> bool {
        self.should_hold_failure_visible_at(std::time::Instant::now())
    }

    #[cfg(debug_assertions)]
    fn should_hold_failure_visible_at(&self, now: std::time::Instant) -> bool {
        match self.pending.load(Ordering::Acquire) {
            3 => true,
            4 => self
                .hold_until
                .lock()
                .unwrap()
                .is_some_and(|hold_until| now < hold_until),
            _ => false,
        }
    }

    #[cfg(debug_assertions)]
    fn take_expired_hold_notification(&self) -> bool {
        self.take_expired_hold_notification_at(std::time::Instant::now())
    }

    #[cfg(debug_assertions)]
    fn take_expired_hold_notification_at(&self, now: std::time::Instant) -> bool {
        let expired = self
            .hold_until
            .lock()
            .unwrap()
            .is_some_and(|hold_until| now >= hold_until);
        expired
            && self
                .pending
                .compare_exchange(4, 5, Ordering::AcqRel, Ordering::Acquire)
                .is_ok()
    }

    #[cfg(debug_assertions)]
    fn acknowledge_error_observation(&self) {
        let _ = self
            .pending
            .compare_exchange(3, 4, Ordering::AcqRel, Ordering::Acquire);
    }

    #[cfg(debug_assertions)]
    fn take(&self, expected: u8) -> bool {
        self.take_at(expected, std::time::Instant::now())
    }

    #[cfg(debug_assertions)]
    fn take_at(&self, expected: u8, now: std::time::Instant) -> bool {
        let taken = self
            .pending
            .compare_exchange(expected, 3, Ordering::AcqRel, Ordering::Acquire)
            .is_ok();
        if taken {
            *self.hold_until.lock().unwrap() = now.checked_add(self.hold_for);
        }
        taken
    }
}

#[cfg(debug_assertions)]
fn parse_viewport_fault_hold_ms(value: Option<&str>) -> Result<u64, ()> {
    match value {
        None => Ok(0),
        Some(value) => value
            .parse::<u64>()
            .map(|milliseconds| milliseconds.min(MAX_VIEWPORT_FAULT_HOLD_MS))
            .map_err(|_| ()),
    }
}

#[cfg(all(test, debug_assertions))]
mod viewport_fault_injection_tests {
    use super::{
        parse_viewport_fault_hold_ms, ViewportFaultInjector, ViewportFaultMode,
        MAX_VIEWPORT_FAULT_HOLD_MS,
    };
    use std::sync::atomic::AtomicU8;
    use std::time::{Duration, Instant};

    fn make_injector(pending: u8, hold_for: Duration) -> ViewportFaultInjector {
        ViewportFaultInjector {
            pending: AtomicU8::new(pending),
            hold_for,
            hold_until: std::sync::Mutex::new(None),
        }
    }

    #[test]
    fn fault_mode_accepts_only_the_two_documented_values() {
        assert_eq!(
            ViewportFaultMode::parse(Some("init-once")),
            Some(ViewportFaultMode::InitializationOnce)
        );
        assert_eq!(
            ViewportFaultMode::parse(Some("draw-once")),
            Some(ViewportFaultMode::DrawOnce)
        );
        assert_eq!(ViewportFaultMode::parse(None), None);
        assert_eq!(ViewportFaultMode::parse(Some("always")), None);
    }

    #[test]
    fn a_fault_is_one_shot_and_waits_for_error_observation_before_recovery() {
        let injector = make_injector(1, Duration::ZERO);

        assert!(!injector.should_hold_failure_visible());
        assert!(!injector.take_draw_failure());
        assert!(injector.take_initialization_failure());
        assert!(injector.should_hold_failure_visible());
        assert!(!injector.take_initialization_failure());

        injector.acknowledge_error_observation();
        assert!(!injector.should_hold_failure_visible());
        assert!(!injector.take_initialization_failure());
        assert!(!injector.take_draw_failure());

        let injector = make_injector(2, Duration::ZERO);
        assert!(!injector.take_initialization_failure());
        assert!(injector.take_draw_failure());
        assert!(injector.should_hold_failure_visible());
        injector.acknowledge_error_observation();
        assert!(!injector.should_hold_failure_visible());
        assert!(!injector.take_draw_failure());
    }

    #[test]
    fn configured_fault_hold_keeps_error_visible_after_monitor_acknowledges_it() {
        let hold_for = Duration::from_millis(750);
        let failed_at = Instant::now();
        let injector = make_injector(1, hold_for);

        assert!(injector.take_at(1, failed_at));
        injector.acknowledge_error_observation();
        assert!(injector.should_hold_failure_visible_at(failed_at));
        assert!(injector.should_hold_failure_visible_at(failed_at + hold_for / 2));
        assert!(!injector.should_hold_failure_visible_at(failed_at + hold_for));
        assert!(!injector.take_expired_hold_notification_at(failed_at + hold_for / 2));
        assert!(injector.take_expired_hold_notification_at(failed_at + hold_for));
        assert!(!injector.should_hold_failure_visible_at(failed_at + hold_for));
        assert!(!injector.take_expired_hold_notification_at(failed_at + hold_for));
    }

    #[test]
    fn fault_hold_duration_defaults_clamps_and_rejects_invalid_values() {
        assert_eq!(parse_viewport_fault_hold_ms(None), Ok(0));
        assert_eq!(parse_viewport_fault_hold_ms(Some("0")), Ok(0));
        assert_eq!(parse_viewport_fault_hold_ms(Some("2500")), Ok(2500));
        assert_eq!(
            parse_viewport_fault_hold_ms(Some("999999")),
            Ok(MAX_VIEWPORT_FAULT_HOLD_MS)
        );
        assert!(parse_viewport_fault_hold_ms(Some("-1")).is_err());
        assert!(parse_viewport_fault_hold_ms(Some("later")).is_err());
    }
}

#[cfg(test)]
mod route_viewport_copy_tests {
    use super::{
        viewport_gesture_hint_bottom_px, viewport_header_scale_label, ROUTE_ONLY_VIEWPORT_BADGE,
        ROUTE_VIEW_GESTURE_HINT_BOTTOM_PX,
    };

    #[test]
    fn route_badge_keeps_scope_and_scale_caveats_on_separate_lines() {
        let (title, caveat) = ROUTE_ONLY_VIEWPORT_BADGE
            .split_once('\n')
            .expect("the route badge needs an explicit line break");

        assert_eq!(title, "METRIC ROUTE CENTERLINES");
        assert!(caveat.contains("NO COMPONENT POSES"));
        assert!(caveat.contains("TERMINAL LOCATIONS"));
        assert!(caveat.contains("DIAMETER"));
    }

    #[test]
    fn routed_geometry_uses_metric_reference_label_while_v1_keeps_illustrative_copy() {
        assert_eq!(
            viewport_header_scale_label(true, true),
            "Reference scale · target plane"
        );
        assert_eq!(
            viewport_header_scale_label(true, false),
            "Reference scale · target plane"
        );
        assert_eq!(viewport_header_scale_label(false, true), "Not to scale");
        assert_eq!(
            viewport_header_scale_label(false, false),
            "Illustrative scene · direct wgpu"
        );
    }

    #[test]
    fn route_gesture_hint_sits_above_the_bottom_left_scale_card() {
        assert_eq!(
            viewport_gesture_hint_bottom_px(true),
            ROUTE_VIEW_GESTURE_HINT_BOTTOM_PX
        );
        assert_eq!(viewport_gesture_hint_bottom_px(false), 12.0);
    }
}

fn viewport_header_scale_label(has_route_geometry: bool, compact: bool) -> &'static str {
    if has_route_geometry {
        "Reference scale · target plane"
    } else if compact {
        "Not to scale"
    } else {
        "Illustrative scene · direct wgpu"
    }
}

fn viewport_gesture_hint_bottom_px(has_metric_scale: bool) -> f32 {
    if has_metric_scale {
        ROUTE_VIEW_GESTURE_HINT_BOTTOM_PX
    } else {
        12.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LeftSidebarTab {
    Design,
    Library,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ComponentCatalogKind {
    Battery,
    Conductor,
    ResistiveLoad,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MaterialProfileAction {
    ToggleDetails(Material),
    CopyReferences(Material),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LibraryFocusStop {
    Tab,
    RoleLink(usize),
    ProfileAction(usize),
}

impl ComponentCatalogKind {
    const ALL: [Self; 3] = [Self::Battery, Self::Conductor, Self::ResistiveLoad];

    const fn title(self) -> &'static str {
        match self {
            Self::Battery => "Battery",
            Self::Conductor => "Conductor",
            Self::ResistiveLoad => "Resistive load",
        }
    }

    const fn description(self) -> &'static str {
        match self {
            Self::Battery => "Flat-OCV equivalent circuit",
            Self::Conductor => "Lumped resistive wire with one thermal node",
            Self::ResistiveLoad => "Linear resistive load",
        }
    }

    const fn roles(self) -> &'static [DischargeRoleId] {
        const BATTERY: [DischargeRoleId; 1] = [DischargeRoleId::Battery];
        const CONDUCTORS: [DischargeRoleId; 2] = [
            DischargeRoleId::OutboundConductor,
            DischargeRoleId::ReturnConductor,
        ];
        const LOAD: [DischargeRoleId; 1] = [DischargeRoleId::ResistiveLoad];

        match self {
            Self::Battery => &BATTERY,
            Self::Conductor => &CONDUCTORS,
            Self::ResistiveLoad => &LOAD,
        }
    }
}

const fn component_catalog_kind_index(kind: ComponentCatalogKind) -> usize {
    match kind {
        ComponentCatalogKind::Battery => 0,
        ComponentCatalogKind::Conductor => 1,
        ComponentCatalogKind::ResistiveLoad => 2,
    }
}

fn sidebar_tab_after_key(current: LeftSidebarTab, key: &str) -> Option<LeftSidebarTab> {
    match key {
        "left" | "arrowleft" | "home" => Some(LeftSidebarTab::Design),
        "right" | "arrowright" | "end" => Some(LeftSidebarTab::Library),
        "enter" | "space" | " " => Some(current),
        _ => None,
    }
}

fn library_focus_target_after_tab(
    stop: LibraryFocusStop,
    reverse: bool,
) -> Option<LibraryFocusStop> {
    match (stop, reverse) {
        (LibraryFocusStop::Tab, false) => Some(LibraryFocusStop::RoleLink(0)),
        (LibraryFocusStop::Tab, true) => None,
        (LibraryFocusStop::RoleLink(index), true) if index > 0 && index < 4 => {
            Some(LibraryFocusStop::RoleLink(index - 1))
        }
        (LibraryFocusStop::RoleLink(index), false) if index < 3 => {
            Some(LibraryFocusStop::RoleLink(index + 1))
        }
        (LibraryFocusStop::RoleLink(3), false) => Some(LibraryFocusStop::ProfileAction(0)),
        (LibraryFocusStop::ProfileAction(0), true) => Some(LibraryFocusStop::RoleLink(3)),
        (LibraryFocusStop::ProfileAction(index), true) if index > 0 && index < 4 => {
            Some(LibraryFocusStop::ProfileAction(index - 1))
        }
        (LibraryFocusStop::ProfileAction(index), false) if index < 3 => {
            Some(LibraryFocusStop::ProfileAction(index + 1))
        }
        _ => None,
    }
}

fn hierarchy_focus_target_after_tab(
    role: DischargeRoleId,
    reverse: bool,
) -> Option<DischargeRoleId> {
    let index = role.order_index();
    let target_index = if reverse {
        index.checked_sub(1)
    } else {
        index.checked_add(1).filter(|next| *next < ROLE_ORDER.len())
    }?;
    ROLE_ORDER.get(target_index).copied()
}

fn sidebar_tab_hierarchy_focus_target(
    tab: LeftSidebarTab,
    selected: bool,
    reverse: bool,
) -> Option<DischargeRoleId> {
    match (tab, selected, reverse) {
        (LeftSidebarTab::Library, false, false) => Some(DischargeRoleId::Battery),
        _ => None,
    }
}

struct MaterialCatalogSummary {
    profile: &'static MaterialProfile,
    used_by: Vec<DischargeRoleId>,
}

fn material_catalog_summary(
    material: Material,
    model: Option<&SimulationModel>,
) -> MaterialCatalogSummary {
    let used_by = model.map_or_else(Vec::new, |model| {
        DischargeRoleId::ALL
            .into_iter()
            .filter(|role| {
                role.conductor_index()
                    .is_some_and(|index| model.config().conductors[index].material == material)
            })
            .collect()
    });

    MaterialCatalogSummary {
        profile: material.profile(),
        used_by,
    }
}

/// Workbench-only labels and colors for the model's renderer-independent roles.
trait RolePresentation {
    fn order_index(self) -> usize;
    fn title(self) -> &'static str;
    fn subtitle(self, model: Option<&SimulationModel>) -> String;
    fn color(self) -> u32;
}

impl RolePresentation for DischargeRoleId {
    fn order_index(self) -> usize {
        match self {
            Self::Battery => 0,
            Self::OutboundConductor => 1,
            Self::ReturnConductor => 2,
            Self::ResistiveLoad => 3,
        }
    }

    fn title(self) -> &'static str {
        match self {
            Self::Battery => "Battery",
            Self::OutboundConductor => "Outbound wire",
            Self::ReturnConductor => "Return wire",
            Self::ResistiveLoad => "Load",
        }
    }

    fn subtitle(self, model: Option<&SimulationModel>) -> String {
        let Some(config) = model.map(SimulationModel::config) else {
            return "Unavailable".to_owned();
        };
        match self {
            Self::Battery => format!(
                "{} V · {} Ah",
                config.battery.nominal_voltage.get(),
                config.battery.capacity.get()
            ),
            Self::OutboundConductor | Self::ReturnConductor => {
                let index = self
                    .conductor_index()
                    .expect("wire role has a storage slot");
                let wire = config.conductors[index];
                let material = match wire.material {
                    Material::Copper => "Cu",
                    Material::Aluminum => "Al",
                };
                format!("{material} · AWG {} · {:.2} m", wire.awg, wire.length.get())
            }
            Self::ResistiveLoad => {
                format!("{:.2} Ω resistive", config.load_resistance.get())
            }
        }
    }

    fn color(self) -> u32 {
        match self {
            Self::Battery => GOLD,
            Self::OutboundConductor => BLUE,
            Self::ReturnConductor => ORANGE,
            Self::ResistiveLoad => PURPLE,
        }
    }
}

#[derive(Clone, Debug)]
struct ResultSnapshot {
    finish: WorkerFinish,
    // A pending Cancel can discard the session after the worker has already finished.
    canceled: bool,
    time_s: f64,
    soc: f64,
    current_a: f64,
    terminal_v: f64,
    wire_temperatures_c: [f64; 2],
    ledger: EnergyLedger,
    residual_j: f64,
    scope: EnergyAccountingScope,
    reports: Vec<StepReport>,
    /// Immutable chart inputs are built once per completed result; the report
    /// vector above remains the authoritative history for inspection/export.
    plot_data: Arc<OnceLock<Arc<ResultPlotData>>>,
    stop: Option<StopEvent>,
}

#[derive(Clone, Debug)]
struct RunSession {
    model: SimulationModel,
    state: SimulationState,
    reports: Vec<StepReport>,
    /// Absolute simulation time in seconds, not a duration from the current state.
    target_time_s: f64,
}

impl RunSession {
    fn next_step(&self) -> Result<Option<Seconds>, SimError> {
        time_step_to_target(
            self.state.time(),
            Seconds::new(self.target_time_s)?,
            Seconds::new(1.0).expect("one second is finite"),
        )
    }

    fn target_complete(&self) -> bool {
        self.state.time().get() >= self.target_time_s || matches!(self.next_step(), Ok(None))
    }

    fn cancellation_status(&self, solver_error: Option<&str>) -> String {
        let time_s = self.state.time().get();
        let mut status = format!("Canceled at t = {time_s:.3} s · session discarded");
        if let Some(event) = self.state.stop_event() {
            status.push_str(&format!(" · {event}"));
        }
        if let Some(error) = solver_error {
            status.push_str(&format!(" · simulation error: {error}"));
        }
        status
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
enum WorkerCommand {
    Continue = 0,
    Pause = 1,
    Cancel = 2,
}

impl WorkerCommand {
    fn from_atomic(value: u8) -> Self {
        match value {
            1 => Self::Pause,
            2 => Self::Cancel,
            _ => Self::Continue,
        }
    }

    // Requests for this worker can only progress from Continue to Pause to Cancel.
    fn request(self, signal: &AtomicU8) {
        signal.fetch_max(self as u8, Ordering::AcqRel);
    }

    fn pending(signal: &AtomicU8) -> Self {
        Self::from_atomic(signal.load(Ordering::Acquire))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum WorkerFinish {
    ReachedTarget,
    ReachedTargetWithinResolution,
    Paused,
    Canceled,
    SingleStep,
    Cutoff,
    SolverError(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RunUntilFocusObservation {
    RunUntil,
    TargetTime,
    Pause,
    Unfocused,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RunUntilFocusDestination {
    Pause,
    Resume,
    Results,
    SingleStep,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RunUntilFocusPhase {
    AwaitingPauseHandoff,
    MonitoringPause,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RunUntilFocusDecision {
    Keep,
    Focus(RunUntilFocusDestination),
    Clear,
}

fn run_until_focus_decision(
    phase: RunUntilFocusPhase,
    worker_active: bool,
    stop_pending: bool,
    current_focus: RunUntilFocusObservation,
    other_focus_enabled: bool,
    completion_destination: RunUntilFocusDestination,
) -> RunUntilFocusDecision {
    if worker_active {
        match current_focus {
            RunUntilFocusObservation::RunUntil | RunUntilFocusObservation::TargetTime
                if !stop_pending =>
            {
                RunUntilFocusDecision::Focus(RunUntilFocusDestination::Pause)
            }
            RunUntilFocusObservation::Unfocused
                if !stop_pending && phase == RunUntilFocusPhase::AwaitingPauseHandoff =>
            {
                RunUntilFocusDecision::Focus(RunUntilFocusDestination::Pause)
            }
            RunUntilFocusObservation::RunUntil
            | RunUntilFocusObservation::TargetTime
            | RunUntilFocusObservation::Pause
            | RunUntilFocusObservation::Unfocused
            | RunUntilFocusObservation::Other => RunUntilFocusDecision::Keep,
        }
    } else {
        match current_focus {
            RunUntilFocusObservation::Other if other_focus_enabled => RunUntilFocusDecision::Clear,
            _ => RunUntilFocusDecision::Focus(completion_destination),
        }
    }
}

fn run_until_focus_destination(
    finish: Option<&WorkerFinish>,
    has_results: bool,
    can_resume: bool,
) -> RunUntilFocusDestination {
    match finish {
        Some(WorkerFinish::Paused) if can_resume => RunUntilFocusDestination::Resume,
        _ if has_results => RunUntilFocusDestination::Results,
        _ if can_resume => RunUntilFocusDestination::Resume,
        _ => RunUntilFocusDestination::SingleStep,
    }
}

fn run_until_focus_observation(
    phase: RunUntilFocusPhase,
    current: RunUntilFocusObservation,
) -> RunUntilFocusObservation {
    if phase == RunUntilFocusPhase::MonitoringPause
        && matches!(
            current,
            RunUntilFocusObservation::RunUntil | RunUntilFocusObservation::TargetTime
        )
    {
        RunUntilFocusObservation::Other
    } else {
        current
    }
}

#[cfg(test)]
mod run_until_focus_policy_tests {
    use super::{
        run_until_focus_decision, run_until_focus_destination, run_until_focus_observation,
        RunUntilFocusDecision, RunUntilFocusDestination, RunUntilFocusObservation,
        RunUntilFocusPhase, WorkerFinish,
    };

    #[test]
    fn short_completed_run_until_moves_pause_focus_to_results() {
        let destination =
            run_until_focus_destination(Some(&WorkerFinish::ReachedTarget), true, false);
        let decision = run_until_focus_decision(
            RunUntilFocusPhase::MonitoringPause,
            false,
            false,
            RunUntilFocusObservation::Pause,
            true,
            destination,
        );

        assert_eq!(destination, RunUntilFocusDestination::Results);
        assert_eq!(
            decision,
            RunUntilFocusDecision::Focus(RunUntilFocusDestination::Results)
        );
    }

    #[test]
    fn long_run_until_keeps_pause_as_the_active_focus_destination() {
        assert_eq!(
            run_until_focus_decision(
                RunUntilFocusPhase::AwaitingPauseHandoff,
                true,
                false,
                RunUntilFocusObservation::RunUntil,
                true,
                RunUntilFocusDestination::Results,
            ),
            RunUntilFocusDecision::Focus(RunUntilFocusDestination::Pause)
        );
        assert_eq!(
            run_until_focus_decision(
                RunUntilFocusPhase::MonitoringPause,
                true,
                false,
                RunUntilFocusObservation::Pause,
                true,
                RunUntilFocusDestination::Results,
            ),
            RunUntilFocusDecision::Keep
        );
    }

    #[test]
    fn later_user_focus_is_preserved_after_run_until_completes() {
        assert_eq!(
            run_until_focus_decision(
                RunUntilFocusPhase::MonitoringPause,
                false,
                false,
                RunUntilFocusObservation::Other,
                true,
                RunUntilFocusDestination::Results,
            ),
            RunUntilFocusDecision::Clear
        );
    }

    #[test]
    fn temporary_other_focus_does_not_clear_recovery_while_worker_is_active() {
        assert_eq!(
            run_until_focus_decision(
                RunUntilFocusPhase::MonitoringPause,
                true,
                false,
                RunUntilFocusObservation::Other,
                true,
                RunUntilFocusDestination::Results,
            ),
            RunUntilFocusDecision::Keep
        );
        assert_eq!(
            run_until_focus_decision(
                RunUntilFocusPhase::MonitoringPause,
                true,
                false,
                RunUntilFocusObservation::Pause,
                true,
                RunUntilFocusDestination::Results,
            ),
            RunUntilFocusDecision::Keep
        );

        let destination = run_until_focus_destination(Some(&WorkerFinish::Paused), true, true);
        assert_eq!(
            run_until_focus_decision(
                RunUntilFocusPhase::MonitoringPause,
                false,
                false,
                RunUntilFocusObservation::Pause,
                true,
                destination,
            ),
            RunUntilFocusDecision::Focus(RunUntilFocusDestination::Resume)
        );
    }

    #[test]
    fn unfocused_state_is_reclaimed_only_before_the_initial_pause_handoff() {
        assert_eq!(
            run_until_focus_decision(
                RunUntilFocusPhase::AwaitingPauseHandoff,
                true,
                false,
                RunUntilFocusObservation::Unfocused,
                true,
                RunUntilFocusDestination::Results,
            ),
            RunUntilFocusDecision::Focus(RunUntilFocusDestination::Pause)
        );
        assert_eq!(
            run_until_focus_decision(
                RunUntilFocusPhase::MonitoringPause,
                true,
                false,
                RunUntilFocusObservation::Unfocused,
                true,
                RunUntilFocusDestination::Results,
            ),
            RunUntilFocusDecision::Keep
        );
    }

    #[test]
    fn unavailable_cancel_focus_moves_to_results_when_run_completes() {
        assert_eq!(
            run_until_focus_decision(
                RunUntilFocusPhase::MonitoringPause,
                false,
                false,
                RunUntilFocusObservation::Other,
                false,
                RunUntilFocusDestination::Results,
            ),
            RunUntilFocusDecision::Focus(RunUntilFocusDestination::Results)
        );
    }

    #[test]
    fn target_time_focus_after_handoff_is_treated_as_user_moved_focus() {
        assert_eq!(
            run_until_focus_observation(
                RunUntilFocusPhase::MonitoringPause,
                RunUntilFocusObservation::TargetTime,
            ),
            RunUntilFocusObservation::Other
        );
        assert_eq!(
            run_until_focus_observation(
                RunUntilFocusPhase::MonitoringPause,
                RunUntilFocusObservation::RunUntil,
            ),
            RunUntilFocusObservation::Other
        );
        assert_eq!(
            run_until_focus_observation(
                RunUntilFocusPhase::AwaitingPauseHandoff,
                RunUntilFocusObservation::TargetTime,
            ),
            RunUntilFocusObservation::TargetTime
        );
    }
}

impl WorkerFinish {
    fn solver_error(&self) -> Option<&str> {
        match self {
            Self::SolverError(error) => Some(error),
            _ => None,
        }
    }
}

#[derive(Debug)]
struct WorkerCompletion {
    session: RunSession,
    finish: WorkerFinish,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SimulationAction {
    RunOneHour,
    Pause,
    Resume,
    SingleStep,
    RunUntil,
    Cancel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PaletteCommand {
    SaveProject,
    SaveProjectAs,
    OpenProject,
    RunOneHour,
    RunUntil,
    Pause,
    Resume,
    SingleStep,
    Cancel,
    FitScene,
    ResetView,
}

const PALETTE_COMMANDS: [PaletteCommand; 11] = [
    PaletteCommand::SaveProject,
    PaletteCommand::SaveProjectAs,
    PaletteCommand::OpenProject,
    PaletteCommand::RunOneHour,
    PaletteCommand::RunUntil,
    PaletteCommand::Pause,
    PaletteCommand::Resume,
    PaletteCommand::SingleStep,
    PaletteCommand::Cancel,
    PaletteCommand::FitScene,
    PaletteCommand::ResetView,
];

impl PaletteCommand {
    fn label(self) -> &'static str {
        match self {
            Self::SaveProject => "Save project",
            Self::SaveProjectAs => "Save project as…",
            Self::OpenProject => "Open project",
            Self::RunOneHour => "Run 1 hour",
            Self::RunUntil => "Run until target time",
            Self::Pause => "Pause simulation",
            Self::Resume => "Resume simulation",
            Self::SingleStep => "Advance one simulation step",
            Self::Cancel => "Cancel simulation",
            Self::FitScene => "Fit scene",
            Self::ResetView => "Reset view",
        }
    }

    fn search_terms(self) -> &'static str {
        match self {
            Self::SaveProject => "project file json write",
            Self::SaveProjectAs => "project file json choose location new path",
            Self::OpenProject => "project file json load",
            Self::RunOneHour => "simulation execute start one hour",
            Self::RunUntil => "simulation execute target time seconds",
            Self::Pause => "simulation stop pause",
            Self::Resume => "simulation continue",
            Self::SingleStep => "simulation step advance",
            Self::Cancel => "simulation stop discard",
            Self::FitScene => "camera viewport fit zoom",
            Self::ResetView => "camera viewport reset default",
        }
    }

    fn simulation_action(self) -> Option<SimulationAction> {
        match self {
            Self::RunOneHour => Some(SimulationAction::RunOneHour),
            Self::RunUntil => Some(SimulationAction::RunUntil),
            Self::Pause => Some(SimulationAction::Pause),
            Self::Resume => Some(SimulationAction::Resume),
            Self::SingleStep => Some(SimulationAction::SingleStep),
            Self::Cancel => Some(SimulationAction::Cancel),
            Self::SaveProject
            | Self::SaveProjectAs
            | Self::OpenProject
            | Self::FitScene
            | Self::ResetView => None,
        }
    }
}

fn palette_command_matches(command: PaletteCommand, query: &str) -> bool {
    let searchable = format!("{} {}", command.label(), command.search_terms()).to_lowercase();
    query
        .split_whitespace()
        .all(|term| searchable.contains(&term.to_lowercase()))
}

fn filtered_palette_commands(query: &str) -> Vec<PaletteCommand> {
    PALETTE_COMMANDS
        .into_iter()
        .filter(|command| palette_command_matches(*command, query))
        .collect()
}

fn palette_accessible_label(command: PaletteCommand, unavailable: bool) -> String {
    if unavailable {
        format!("{} unavailable", command.label())
    } else {
        command.label().to_owned()
    }
}

fn palette_accessible_description(
    command: PaletteCommand,
    unavailable_reason: Option<&str>,
    target_complete: bool,
) -> String {
    if let Some(reason) = unavailable_reason {
        reason.to_owned()
    } else if command == PaletteCommand::SingleStep && target_complete {
        "Available. Press Enter to advance one fixed simulation step, pause, and extend the completed target by one second.".to_owned()
    } else {
        "Available. Press Enter to run this workbench command".to_owned()
    }
}

fn single_step_accessible_description(target_complete: bool) -> &'static str {
    if target_complete {
        "Advance exactly one fixed simulation step, then pause. Because the current target is complete, this extends it by one second."
    } else {
        "Advance exactly one fixed simulation step, then pause."
    }
}

fn cancel_action_unavailable_reason(
    worker_command: Option<WorkerCommand>,
    has_session: bool,
    cutoff_occurred: bool,
    target_complete: bool,
) -> Option<&'static str> {
    if worker_command == Some(WorkerCommand::Cancel) {
        Some("Cancellation is already pending")
    } else if worker_command.is_some() || (has_session && !cutoff_occurred && !target_complete) {
        None
    } else {
        Some("No active or paused simulation to cancel")
    }
}

fn is_button_activation_key(key: &str) -> bool {
    matches!(key, "enter" | "space")
}

fn palette_command_unavailable_reason(
    command: PaletteCommand,
    model_available: bool,
    worker_command: Option<WorkerCommand>,
    has_session: bool,
    cutoff_occurred: bool,
    target_complete: bool,
    target_error: Option<&str>,
) -> Option<String> {
    let running = worker_command.is_some();
    match command {
        PaletteCommand::SaveProject | PaletteCommand::SaveProjectAs => {
            if running {
                Some("Unavailable while simulation is running".to_owned())
            } else if !model_available {
                Some("Unavailable because no valid design is loaded".to_owned())
            } else {
                None
            }
        }
        PaletteCommand::OpenProject => {
            running.then(|| "Unavailable while simulation is running".to_owned())
        }
        PaletteCommand::RunOneHour => {
            if running {
                Some("Unavailable while simulation is running".to_owned())
            } else if !model_available {
                Some("Unavailable because no valid design is loaded".to_owned())
            } else {
                None
            }
        }
        PaletteCommand::RunUntil => {
            if running {
                Some("Unavailable while simulation is running".to_owned())
            } else if !model_available {
                Some("Unavailable because no valid design is loaded".to_owned())
            } else if cutoff_occurred {
                Some("Unavailable after the battery cutoff event".to_owned())
            } else {
                target_error.map(|error| format!("Unavailable · {error}"))
            }
        }
        PaletteCommand::Pause => match worker_command {
            None => Some("Available only while simulation is running".to_owned()),
            Some(WorkerCommand::Continue) => None,
            Some(WorkerCommand::Pause | WorkerCommand::Cancel) => {
                Some("A pause or cancel request is already pending".to_owned())
            }
        },
        PaletteCommand::Resume => {
            if running {
                Some("Unavailable while simulation is running".to_owned())
            } else if !has_session {
                Some("Available only when a resumable simulation session exists".to_owned())
            } else if cutoff_occurred {
                Some("Unavailable after the battery cutoff event".to_owned())
            } else if target_complete {
                Some("Set a later target time before resuming".to_owned())
            } else {
                None
            }
        }
        PaletteCommand::SingleStep => {
            if running {
                Some("Unavailable while simulation is running".to_owned())
            } else if !model_available {
                Some("Unavailable because no valid design is loaded".to_owned())
            } else if cutoff_occurred {
                Some("Unavailable after the battery cutoff event".to_owned())
            } else {
                None
            }
        }
        PaletteCommand::Cancel => cancel_action_unavailable_reason(
            worker_command,
            has_session,
            cutoff_occurred,
            target_complete,
        )
        .map(str::to_owned),
        PaletteCommand::FitScene | PaletteCommand::ResetView => None,
    }
}

#[cfg(test)]
mod command_palette_tests {
    use super::*;

    #[derive(Clone, Copy)]
    struct PaletteScenario {
        name: &'static str,
        worker_command: Option<WorkerCommand>,
        has_session: bool,
        cutoff_occurred: bool,
        target_complete: bool,
    }

    const PALETTE_ACTIONS: [PaletteCommand; 6] = [
        PaletteCommand::SaveProject,
        PaletteCommand::SaveProjectAs,
        PaletteCommand::OpenProject,
        PaletteCommand::Pause,
        PaletteCommand::Resume,
        PaletteCommand::Cancel,
    ];

    fn unavailable_reason(command: PaletteCommand, scenario: PaletteScenario) -> Option<String> {
        palette_command_unavailable_reason(
            command,
            true,
            scenario.worker_command,
            scenario.has_session,
            scenario.cutoff_occurred,
            scenario.target_complete,
            None,
        )
    }

    #[test]
    fn palette_filters_case_insensitive_name_and_keyword_terms() {
        assert_eq!(filtered_palette_commands("").len(), PALETTE_COMMANDS.len());
        assert_eq!(
            filtered_palette_commands("project save"),
            [PaletteCommand::SaveProject, PaletteCommand::SaveProjectAs]
        );
        assert_eq!(
            filtered_palette_commands("save as"),
            [PaletteCommand::SaveProjectAs]
        );
        assert_eq!(
            filtered_palette_commands("CAMERA default"),
            [PaletteCommand::ResetView]
        );
        assert_eq!(
            filtered_palette_commands("simulation step"),
            [PaletteCommand::SingleStep]
        );
        assert!(filtered_palette_commands("no-such-command").is_empty());
    }

    #[test]
    fn palette_explains_context_sensitive_simulation_commands() {
        let resume_without_session = palette_command_unavailable_reason(
            PaletteCommand::Resume,
            true,
            None,
            false,
            false,
            false,
            None,
        );
        assert_eq!(
            resume_without_session.as_deref(),
            Some("Available only when a resumable simulation session exists")
        );

        let cutoff = palette_command_unavailable_reason(
            PaletteCommand::SingleStep,
            true,
            None,
            true,
            true,
            false,
            None,
        );
        assert_eq!(
            cutoff.as_deref(),
            Some("Unavailable after the battery cutoff event")
        );

        let invalid_target = palette_command_unavailable_reason(
            PaletteCommand::RunUntil,
            true,
            None,
            false,
            false,
            false,
            Some("target must be later than current simulation time"),
        );
        assert_eq!(
            invalid_target.as_deref(),
            Some("Unavailable · target must be later than current simulation time")
        );
    }

    #[test]
    fn palette_availability_reasons_cover_session_and_worker_transitions() {
        let scenarios = [
            PaletteScenario {
                name: "no session",
                worker_command: None,
                has_session: false,
                cutoff_occurred: false,
                target_complete: false,
            },
            PaletteScenario {
                name: "active worker continuing",
                worker_command: Some(WorkerCommand::Continue),
                has_session: false,
                cutoff_occurred: false,
                target_complete: false,
            },
            PaletteScenario {
                name: "pause request pending",
                worker_command: Some(WorkerCommand::Pause),
                has_session: false,
                cutoff_occurred: false,
                target_complete: false,
            },
            PaletteScenario {
                name: "paused session",
                worker_command: None,
                has_session: true,
                cutoff_occurred: false,
                target_complete: false,
            },
            PaletteScenario {
                name: "cancel request pending",
                worker_command: Some(WorkerCommand::Cancel),
                has_session: false,
                cutoff_occurred: false,
                target_complete: false,
            },
            PaletteScenario {
                name: "battery cutoff",
                worker_command: None,
                has_session: true,
                cutoff_occurred: true,
                target_complete: false,
            },
            PaletteScenario {
                name: "target completed",
                worker_command: None,
                has_session: true,
                cutoff_occurred: false,
                target_complete: true,
            },
        ];

        let expected: [[Option<&str>; PALETTE_ACTIONS.len()]; 7] = [
            [
                None,
                None,
                None,
                Some("Available only while simulation is running"),
                Some("Available only when a resumable simulation session exists"),
                Some("No active or paused simulation to cancel"),
            ],
            [
                Some("Unavailable while simulation is running"),
                Some("Unavailable while simulation is running"),
                Some("Unavailable while simulation is running"),
                None,
                Some("Unavailable while simulation is running"),
                None,
            ],
            [
                Some("Unavailable while simulation is running"),
                Some("Unavailable while simulation is running"),
                Some("Unavailable while simulation is running"),
                Some("A pause or cancel request is already pending"),
                Some("Unavailable while simulation is running"),
                None,
            ],
            [
                None,
                None,
                None,
                Some("Available only while simulation is running"),
                None,
                None,
            ],
            [
                Some("Unavailable while simulation is running"),
                Some("Unavailable while simulation is running"),
                Some("Unavailable while simulation is running"),
                Some("A pause or cancel request is already pending"),
                Some("Unavailable while simulation is running"),
                Some("Cancellation is already pending"),
            ],
            [
                None,
                None,
                None,
                Some("Available only while simulation is running"),
                Some("Unavailable after the battery cutoff event"),
                Some("No active or paused simulation to cancel"),
            ],
            [
                None,
                None,
                None,
                Some("Available only while simulation is running"),
                Some("Set a later target time before resuming"),
                Some("No active or paused simulation to cancel"),
            ],
        ];

        for (scenario, expected_reasons) in scenarios.into_iter().zip(expected) {
            for (command, expected_reason) in PALETTE_ACTIONS.into_iter().zip(expected_reasons) {
                assert_eq!(
                    unavailable_reason(command, scenario).as_deref(),
                    expected_reason,
                    "unexpected availability for {} in {}",
                    command.label(),
                    scenario.name,
                );
            }
        }
    }

    #[test]
    fn palette_accessibility_names_selection_and_unavailability_without_fake_disabled_state() {
        let reason = "Unavailable while simulation is running";
        assert_eq!(
            palette_accessible_label(PaletteCommand::SaveProject, true),
            "Save project unavailable"
        );
        assert_eq!(
            palette_accessible_description(PaletteCommand::SingleStep, Some(reason), false),
            reason
        );
        assert_eq!(
            palette_accessible_label(PaletteCommand::Pause, false),
            "Pause simulation"
        );
        assert_eq!(
            palette_accessible_description(PaletteCommand::Pause, None, false),
            "Available. Press Enter to run this workbench command"
        );
    }

    #[test]
    fn single_step_accessible_copy_explains_when_a_completed_target_is_extended() {
        assert_eq!(
            single_step_accessible_description(false),
            "Advance exactly one fixed simulation step, then pause."
        );
        assert_eq!(
            single_step_accessible_description(true),
            "Advance exactly one fixed simulation step, then pause. Because the current target is complete, this extends it by one second."
        );
        assert_eq!(
            palette_accessible_description(PaletteCommand::SingleStep, None, false),
            "Available. Press Enter to run this workbench command"
        );
        assert_eq!(
            palette_accessible_description(PaletteCommand::SingleStep, None, true),
            "Available. Press Enter to advance one fixed simulation step, pause, and extend the completed target by one second."
        );
    }

    #[test]
    fn cancel_is_available_only_for_active_or_resumable_sessions() {
        assert_eq!(
            cancel_action_unavailable_reason(Some(WorkerCommand::Continue), true, false, false,),
            None,
            "an active worker can be canceled"
        );
        assert_eq!(
            cancel_action_unavailable_reason(None, true, false, false),
            None,
            "a paused, incomplete session can be canceled"
        );
        assert_eq!(
            cancel_action_unavailable_reason(Some(WorkerCommand::Cancel), true, false, false),
            Some("Cancellation is already pending")
        );
        for (cutoff_occurred, target_complete) in [(true, false), (false, true)] {
            assert_eq!(
                cancel_action_unavailable_reason(None, true, cutoff_occurred, target_complete,),
                Some("No active or paused simulation to cancel")
            );
        }
    }

    #[test]
    fn command_button_supports_standard_keyboard_activation_keys() {
        assert!(is_button_activation_key("enter"));
        assert!(is_button_activation_key("space"));
        assert!(!is_button_activation_key("escape"));
        assert!(!is_button_activation_key("tab"));
    }
}

#[derive(Clone, Debug, PartialEq)]
enum ToleranceDisplay {
    NoLimit,
    Invalid(String),
    Assessed(EnergyAssessment),
}

struct ViewportOptions {
    fit_focus: FocusHandle,
    reset_focus: FocusHandle,
    focus_point_focus: FocusHandle,
    view_controls_toggle_focus: FocusHandle,
    view_controls_expanded: bool,
    gizmo_focus: [FocusHandle; 6],
    min_width: f32,
    compact: bool,
}

struct SimulationBarLayout {
    compact: bool,
    dense: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct SimulationSummaryLayout {
    compact: bool,
    fills_available_width: bool,
    min_width_px: f32,
}

fn simulation_summary_layout(compact: bool) -> SimulationSummaryLayout {
    SimulationSummaryLayout {
        compact,
        fills_available_width: true,
        // The summary sits beside the status in a flex row. A zero minimum
        // lets it wrap to the row's available width instead of imposing its
        // long energy-boundary text as the row's intrinsic minimum width.
        min_width_px: 0.0,
    }
}

fn simulation_boundary_info(compact: bool, tolerance_info: &str) -> String {
    if compact {
        format!(
            "Boundary: battery + wire stores; signed ambient flow; load + battery heat out. {tolerance_info}."
        )
    } else {
        format!(
            "Energy boundary: battery chemical reservoir + both wire thermal nodes stored; load delivery + battery internal-resistance heat leave. Net wire-to-ambient convection is signed; negative values mean energy enters from ambient. {tolerance_info}."
        )
    }
}

struct LoadEditorOptions<'a> {
    value: &'a str,
    error: Option<&'a str>,
    enabled: bool,
    input_focus: FocusHandle,
    apply_focus: FocusHandle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BatteryParameter {
    Capacity,
    InternalResistance,
    NominalVoltage,
    CutoffVoltage,
}

impl BatteryParameter {
    const fn index(self) -> usize {
        match self {
            Self::Capacity => 0,
            Self::InternalResistance => 1,
            Self::NominalVoltage => 2,
            Self::CutoffVoltage => 3,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Capacity => "Battery capacity",
            Self::InternalResistance => "Battery internal resistance",
            Self::NominalVoltage => "Battery nominal voltage",
            Self::CutoffVoltage => "Battery voltage cutoff",
        }
    }

    fn unit(self) -> &'static str {
        match self {
            Self::Capacity => "Ah",
            Self::InternalResistance => "Ω",
            Self::NominalVoltage | Self::CutoffVoltage => "V",
        }
    }

    fn input_id(self) -> &'static str {
        match self {
            Self::Capacity => "battery-capacity-input",
            Self::InternalResistance => "battery-internal-resistance-input",
            Self::NominalVoltage => "battery-nominal-voltage-input",
            Self::CutoffVoltage => "battery-voltage-cutoff-input",
        }
    }

    fn apply_id(self) -> &'static str {
        match self {
            Self::Capacity => "battery-capacity-apply",
            Self::InternalResistance => "battery-internal-resistance-apply",
            Self::NominalVoltage => "battery-nominal-voltage-apply",
            Self::CutoffVoltage => "battery-voltage-cutoff-apply",
        }
    }

    fn input_accessible_name(self, enabled: bool) -> &'static str {
        match (self, enabled) {
            (Self::Capacity, true) => "Battery capacity in amp-hours",
            (Self::Capacity, false) => {
                "Battery capacity in amp-hours, unavailable while simulation is running"
            }
            (Self::InternalResistance, true) => "Battery internal resistance in ohms",
            (Self::InternalResistance, false) => {
                "Battery internal resistance in ohms, unavailable while simulation is running"
            }
            (Self::NominalVoltage, true) => "Battery nominal voltage in volts",
            (Self::NominalVoltage, false) => {
                "Battery nominal voltage in volts, unavailable while simulation is running"
            }
            (Self::CutoffVoltage, true) => "Battery terminal voltage cutoff in volts",
            (Self::CutoffVoltage, false) => {
                "Battery terminal voltage cutoff in volts, unavailable while simulation is running"
            }
        }
    }

    fn apply_accessible_name(self, enabled: bool) -> &'static str {
        match (self, enabled) {
            (Self::Capacity, true) => "Apply battery capacity",
            (Self::Capacity, false) => {
                "Apply battery capacity, unavailable while simulation is running"
            }
            (Self::InternalResistance, true) => "Apply battery internal resistance",
            (Self::InternalResistance, false) => {
                "Apply battery internal resistance, unavailable while simulation is running"
            }
            (Self::NominalVoltage, true) => "Apply battery nominal voltage",
            (Self::NominalVoltage, false) => {
                "Apply battery nominal voltage, unavailable while simulation is running"
            }
            (Self::CutoffVoltage, true) => "Apply battery voltage cutoff",
            (Self::CutoffVoltage, false) => {
                "Apply battery voltage cutoff, unavailable while simulation is running"
            }
        }
    }

    fn field_label(self) -> &'static str {
        match self {
            Self::Capacity => "Capacity",
            Self::InternalResistance => "Internal resistance",
            Self::NominalVoltage => "Nominal voltage",
            Self::CutoffVoltage => "Voltage cutoff",
        }
    }

    fn requires_positive(self) -> bool {
        !matches!(self, Self::CutoffVoltage)
    }
}

struct BatteryParameterEditorOptions<'a> {
    parameter: BatteryParameter,
    value: &'a str,
    error: Option<&'a str>,
    enabled: bool,
    input_focus: FocusHandle,
    apply_focus: FocusHandle,
    scroll_target: BatteryScrollTarget,
    input_tab_index: isize,
    apply_tab_index: isize,
}

struct BatteryEditorOptions<'a> {
    capacity_value: &'a str,
    capacity_error: Option<&'a str>,
    resistance_value: &'a str,
    resistance_error: Option<&'a str>,
    nominal_voltage_value: &'a str,
    nominal_voltage_error: Option<&'a str>,
    cutoff_voltage_value: &'a str,
    cutoff_voltage_error: Option<&'a str>,
    enabled: bool,
    capacity_input_focus: FocusHandle,
    capacity_apply_focus: FocusHandle,
    resistance_input_focus: FocusHandle,
    resistance_apply_focus: FocusHandle,
    nominal_voltage_input_focus: FocusHandle,
    nominal_voltage_apply_focus: FocusHandle,
    cutoff_voltage_input_focus: FocusHandle,
    cutoff_voltage_apply_focus: FocusHandle,
    scroll_targets: &'a [BatteryScrollTarget; 4],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BatteryFocusAction {
    Input,
    Apply,
}

impl BatteryFocusAction {
    const fn index(self) -> usize {
        match self {
            Self::Input => 0,
            Self::Apply => 1,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct BatteryFocusStop {
    parameter: BatteryParameter,
    action: BatteryFocusAction,
}

impl BatteryFocusStop {
    const ALL: [Self; 8] = [
        Self::new(BatteryParameter::Capacity, BatteryFocusAction::Input),
        Self::new(BatteryParameter::Capacity, BatteryFocusAction::Apply),
        Self::new(
            BatteryParameter::InternalResistance,
            BatteryFocusAction::Input,
        ),
        Self::new(
            BatteryParameter::InternalResistance,
            BatteryFocusAction::Apply,
        ),
        Self::new(BatteryParameter::NominalVoltage, BatteryFocusAction::Input),
        Self::new(BatteryParameter::NominalVoltage, BatteryFocusAction::Apply),
        Self::new(BatteryParameter::CutoffVoltage, BatteryFocusAction::Input),
        Self::new(BatteryParameter::CutoffVoltage, BatteryFocusAction::Apply),
    ];

    const fn new(parameter: BatteryParameter, action: BatteryFocusAction) -> Self {
        Self { parameter, action }
    }

    fn target_after_tab(self, reverse: bool) -> Option<Self> {
        let index = Self::ALL.iter().position(|candidate| *candidate == self)?;
        if reverse {
            index.checked_sub(1).map(|previous| Self::ALL[previous])
        } else {
            Self::ALL.get(index + 1).copied()
        }
    }
}

#[derive(Clone)]
struct BatteryScrollTarget {
    scroll: ScrollHandle,
    control_bounds: [Rc<RefCell<Option<Bounds<Pixels>>>>; 2],
}

impl BatteryScrollTarget {
    fn for_handle(scroll: ScrollHandle) -> Self {
        Self {
            scroll,
            control_bounds: std::array::from_fn(|_| Rc::default()),
        }
    }

    fn remember_control_bounds(&self, action: BatteryFocusAction, bounds: Bounds<Pixels>) {
        *self.control_bounds[action.index()].borrow_mut() = Some(bounds);
    }

    fn scroll_control_into_view(&self, action: BatteryFocusAction) -> bool {
        let Some(target) = *self.control_bounds[action.index()].borrow() else {
            return false;
        };
        let viewport = self.scroll.bounds();
        let current = self.scroll.offset();
        let Some(next) =
            inspector_reveal_offset(viewport, target, current, self.scroll.max_offset())
        else {
            return false;
        };
        self.scroll.set_offset(next);
        true
    }
}

#[derive(Clone)]
struct WireMaterialScrollTarget {
    scroll: ScrollHandle,
    control_bounds: [Rc<RefCell<Option<Bounds<Pixels>>>>; 2],
}

impl WireMaterialScrollTarget {
    fn for_handle(scroll: ScrollHandle) -> Self {
        Self {
            scroll,
            control_bounds: std::array::from_fn(|_| Rc::default()),
        }
    }

    fn remember_control_bounds(&self, material: Material, bounds: Bounds<Pixels>) {
        *self.control_bounds[wire_material_index(material)].borrow_mut() = Some(bounds);
    }

    fn scroll_control_into_view(&self, material: Material) -> bool {
        let Some(target) = *self.control_bounds[wire_material_index(material)].borrow() else {
            return false;
        };
        let viewport = self.scroll.bounds();
        let current = self.scroll.offset();
        let Some(next) =
            inspector_reveal_offset(viewport, target, current, self.scroll.max_offset())
        else {
            return false;
        };
        self.scroll.set_offset(next);
        true
    }
}

#[derive(Clone)]
struct WireInspectorScrollTarget {
    scroll: ScrollHandle,
    bounds: Rc<RefCell<Option<Bounds<Pixels>>>>,
}

impl WireInspectorScrollTarget {
    fn for_handle(scroll: ScrollHandle) -> Self {
        Self {
            scroll,
            bounds: Rc::default(),
        }
    }

    fn remember_editor_bounds(&self, bounds: Bounds<Pixels>) {
        *self.bounds.borrow_mut() = Some(bounds);
    }

    fn scroll_editor_into_view(&self) -> bool {
        let Some(target) = *self.bounds.borrow() else {
            return false;
        };
        let viewport = self.scroll.bounds();
        let current = self.scroll.offset();
        let Some(next) =
            inspector_reveal_offset(viewport, target, current, self.scroll.max_offset())
        else {
            return false;
        };
        self.scroll.set_offset(next);
        true
    }
}

fn labeled_editor_reveal_bounds(
    label: Bounds<Pixels>,
    control_row: Bounds<Pixels>,
) -> Bounds<Pixels> {
    union_editor_reveal_bounds(label, control_row)
}

fn union_editor_reveal_bounds(first: Bounds<Pixels>, second: Bounds<Pixels>) -> Bounds<Pixels> {
    Bounds::from_corners(
        point(
            px(first.left().0.min(second.left().0)),
            px(first.top().0.min(second.top().0)),
        ),
        point(
            px(first.right().0.max(second.right().0)),
            px(first.bottom().0.max(second.bottom().0)),
        ),
    )
}

const fn wire_material_index(material: Material) -> usize {
    match material {
        Material::Copper => 0,
        Material::Aluminum => 1,
    }
}

fn inspector_reveal_offset(
    viewport: Bounds<Pixels>,
    target: Bounds<Pixels>,
    current: gpui::Point<Pixels>,
    max_offset: gpui::Point<Pixels>,
) -> Option<gpui::Point<Pixels>> {
    let inset = px(4.0);
    let viewport_top = viewport.top() + inset;
    let viewport_bottom = viewport.bottom() - inset;
    let mut next = current;
    if target.top() < viewport_top {
        next.y += viewport_top - target.top();
    } else if target.bottom() > viewport_bottom {
        next.y -= target.bottom() - viewport_bottom;
    }
    next.y = next.y.clamp(-max_offset.y, px(0.0));
    (next != current).then_some(next)
}

#[cfg(test)]
mod inspector_focus_reveal_tests {
    use super::{
        inspector_reveal_offset, labeled_editor_reveal_bounds, union_editor_reveal_bounds,
        BatteryFocusAction, BatteryFocusStop, BatteryParameter, Bounds, Pixels,
    };
    use gpui::{point, px};

    fn pixel_bounds(x: f32, y: f32, width: f32, height: f32) -> Bounds<Pixels> {
        Bounds::from_corners(point(px(x), px(y)), point(px(x + width), px(y + height)))
    }

    fn stop(parameter: BatteryParameter, action: BatteryFocusAction) -> BatteryFocusStop {
        BatteryFocusStop::new(parameter, action)
    }

    #[test]
    fn battery_tab_stops_preserve_order_and_map_each_voltage_control() {
        let stops = BatteryFocusStop::ALL;
        assert_eq!(stops.len(), 8);
        for (index, current) in stops.into_iter().enumerate() {
            assert_eq!(
                current.target_after_tab(false),
                stops.get(index + 1).copied()
            );
            assert_eq!(
                current.target_after_tab(true),
                index.checked_sub(1).map(|previous| stops[previous])
            );
        }

        assert_eq!(
            BatteryFocusStop::ALL[4],
            stop(BatteryParameter::NominalVoltage, BatteryFocusAction::Input)
        );
        assert_eq!(
            BatteryFocusStop::ALL[5],
            stop(BatteryParameter::NominalVoltage, BatteryFocusAction::Apply)
        );
        assert_eq!(
            BatteryFocusStop::ALL[6],
            stop(BatteryParameter::CutoffVoltage, BatteryFocusAction::Input)
        );
        assert_eq!(
            BatteryFocusStop::ALL[7],
            stop(BatteryParameter::CutoffVoltage, BatteryFocusAction::Apply)
        );
    }

    #[test]
    fn visible_inspector_target_does_not_change_the_scroll_offset() {
        let viewport = pixel_bounds(0.0, 100.0, 300.0, 300.0);
        let visible_target = pixel_bounds(12.0, 180.0, 260.0, 44.0);
        let current = point(px(0.0), px(-125.0));

        assert_eq!(
            inspector_reveal_offset(viewport, visible_target, current, point(px(0.0), px(500.0))),
            None,
            "Tab between visible controls must not align their editor row to the viewport top"
        );
    }

    #[test]
    fn clipped_inspector_target_scrolls_by_the_minimum_amount_with_focus_margin() {
        let viewport = pixel_bounds(0.0, 100.0, 300.0, 300.0);
        let current = point(px(0.0), px(-125.0));
        let max_offset = point(px(0.0), px(500.0));

        assert_eq!(
            inspector_reveal_offset(
                viewport,
                pixel_bounds(12.0, 90.0, 260.0, 44.0),
                current,
                max_offset,
            ),
            Some(point(px(0.0), px(-111.0))),
            "a clipped upper row moves down only enough to expose its 4 px marker margin"
        );
        assert_eq!(
            inspector_reveal_offset(
                viewport,
                pixel_bounds(12.0, 380.0, 260.0, 44.0),
                current,
                max_offset,
            ),
            Some(point(px(0.0), px(-153.0))),
            "a clipped lower row moves up only enough to expose its bottom focus border"
        );
    }

    #[test]
    fn apply_reveal_target_includes_validation_error_below_the_button() {
        let viewport = pixel_bounds(0.0, 100.0, 300.0, 300.0);
        let apply = pixel_bounds(12.0, 310.0, 276.0, 44.0);
        let error = pixel_bounds(12.0, 354.0, 276.0, 50.0);
        let apply_and_error = union_editor_reveal_bounds(apply, error);

        assert_eq!(apply_and_error.top().0, apply.top().0);
        assert_eq!(apply_and_error.bottom().0, error.bottom().0);
        assert_eq!(
            inspector_reveal_offset(
                viewport,
                apply_and_error,
                point(px(0.0), px(0.0)),
                point(px(0.0), px(500.0)),
            ),
            Some(point(px(0.0), px(-8.0))),
            "the Apply target scrolls far enough to show the validation message below it"
        );
    }

    #[test]
    fn compact_route_validation_reveal_fits_fresh_error_bounds() {
        // A compact 1000×700 workbench leaves a short Properties viewport. Once
        // the error row has been laid out, revealing the combined Apply/error
        // bounds must keep the complete message inside that viewport.
        let viewport = pixel_bounds(660.0, 260.0, 320.0, 330.0);
        let apply = pixel_bounds(672.0, 540.0, 296.0, 40.0);
        let error = pixel_bounds(672.0, 584.0, 296.0, 66.0);
        let apply_and_error = union_editor_reveal_bounds(apply, error);
        let current = point(px(0.0), px(0.0));
        let max_offset = point(px(0.0), px(400.0));
        let next = inspector_reveal_offset(viewport, apply_and_error, current, max_offset)
            .expect("the validation message is clipped below the compact inspector viewport");

        assert_eq!(next, point(px(0.0), px(-64.0)));
        assert!(apply_and_error.top() + next.y >= viewport.top() + px(4.0));
        assert!(apply_and_error.bottom() + next.y <= viewport.bottom() - px(4.0));
    }

    #[test]
    fn route_point_jump_reveal_includes_its_validation_message() {
        let viewport = pixel_bounds(0.0, 100.0, 300.0, 300.0);
        let jump_row = pixel_bounds(12.0, 365.0, 276.0, 40.0);
        let error = pixel_bounds(12.0, 405.0, 276.0, 50.0);
        let target = union_editor_reveal_bounds(jump_row, error);
        let next = inspector_reveal_offset(
            viewport,
            target,
            point(px(0.0), px(0.0)),
            point(px(0.0), px(500.0)),
        )
        .expect("invalid jump feedback extends below the inspector viewport");

        assert_eq!(next, point(px(0.0), px(-59.0)));
        assert!(target.top() + next.y >= viewport.top() + px(4.0));
        assert!(target.bottom() + next.y <= viewport.bottom() - px(4.0));
    }

    #[test]
    fn labeled_wire_editor_reveal_keeps_label_and_control_row_visible_together() {
        let viewport = pixel_bounds(0.0, 100.0, 300.0, 300.0);
        let label = pixel_bounds(12.0, 90.0, 180.0, 16.0);
        let control_row = pixel_bounds(12.0, 110.0, 260.0, 44.0);
        let editor = labeled_editor_reveal_bounds(label, control_row);

        assert_eq!(editor, pixel_bounds(12.0, 90.0, 260.0, 64.0));
        assert_eq!(
            inspector_reveal_offset(
                viewport,
                editor,
                point(px(0.0), px(-125.0)),
                point(px(0.0), px(500.0)),
            ),
            Some(point(px(0.0), px(-111.0))),
            "wire field label and value row must enter the viewport as one reveal target"
        );
    }

    #[test]
    fn inspector_reveal_offset_never_exceeds_the_scrollable_range() {
        let viewport = pixel_bounds(0.0, 100.0, 300.0, 300.0);
        assert_eq!(
            inspector_reveal_offset(
                viewport,
                pixel_bounds(12.0, 900.0, 260.0, 44.0),
                point(px(0.0), px(-490.0)),
                point(px(0.0), px(500.0)),
            ),
            Some(point(px(0.0), px(-500.0)))
        );
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WireField {
    Awg,
    Length,
    InitialTemperature,
    AmbientTemperature,
    Convection,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WireFocusStop {
    Copper,
    Aluminum,
    AwgInput,
    AwgApply,
    LengthInput,
    LengthApply,
    InitialTemperatureInput,
    InitialTemperatureApply,
    AmbientTemperatureInput,
    AmbientTemperatureApply,
    ConvectionInput,
    ConvectionApply,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RoutePointFocusStop {
    PointNumber,
    Go,
    Previous,
    Next,
    X,
    Y,
    Z,
    Apply,
}

impl RoutePointFocusStop {
    const ALL: [Self; 8] = [
        Self::PointNumber,
        Self::Go,
        Self::Previous,
        Self::Next,
        Self::X,
        Self::Y,
        Self::Z,
        Self::Apply,
    ];

    const fn coordinate(axis: usize) -> Self {
        match axis {
            0 => Self::X,
            1 => Self::Y,
            _ => Self::Z,
        }
    }

    const fn index(self) -> usize {
        match self {
            Self::PointNumber => 0,
            Self::Go => 1,
            Self::Previous => 2,
            Self::Next => 3,
            Self::X => 4,
            Self::Y => 5,
            Self::Z => 6,
            Self::Apply => 7,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum InspectorFocusStop {
    Wire(WireFocusStop),
    Route(RoutePointFocusStop),
}

fn route_point_focus_target_after_tab(
    stop: RoutePointFocusStop,
    reverse: bool,
    previous_enabled: bool,
    next_enabled: bool,
) -> Option<RoutePointFocusStop> {
    let active_stops = std::array::from_fn::<_, 8, _>(|index| {
        let candidate = RoutePointFocusStop::ALL[index];
        let enabled = match candidate {
            RoutePointFocusStop::Previous => previous_enabled,
            RoutePointFocusStop::Next => next_enabled,
            RoutePointFocusStop::PointNumber | RoutePointFocusStop::Go => true,
            RoutePointFocusStop::X
            | RoutePointFocusStop::Y
            | RoutePointFocusStop::Z
            | RoutePointFocusStop::Apply => true,
        };
        enabled.then_some(candidate)
    });
    let index = active_stops
        .iter()
        .position(|candidate| *candidate == Some(stop))?;
    if reverse {
        index.checked_sub(1).and_then(|previous| {
            active_stops[..=previous]
                .iter()
                .rev()
                .find_map(|stop| *stop)
        })
    } else {
        active_stops.iter().skip(index + 1).find_map(|stop| *stop)
    }
}

fn inspector_focus_target_after_tab(
    stop: InspectorFocusStop,
    reverse: bool,
    has_route: bool,
    route_previous_enabled: bool,
    route_next_enabled: bool,
) -> Option<InspectorFocusStop> {
    match stop {
        InspectorFocusStop::Wire(WireFocusStop::ConvectionApply) if !reverse && has_route => {
            Some(InspectorFocusStop::Route(RoutePointFocusStop::PointNumber))
        }
        InspectorFocusStop::Wire(mut wire_stop) => {
            let mut target = wire_focus_target_after_tab(wire_stop, reverse)?;
            while has_route
                && matches!(
                    target,
                    WireFocusStop::LengthInput | WireFocusStop::LengthApply
                )
            {
                wire_stop = target;
                target = wire_focus_target_after_tab(wire_stop, reverse)?;
            }
            Some(InspectorFocusStop::Wire(target))
        }
        InspectorFocusStop::Route(route_stop) => {
            let target = route_point_focus_target_after_tab(
                route_stop,
                reverse,
                route_previous_enabled,
                route_next_enabled,
            );
            if reverse && target.is_none() {
                Some(InspectorFocusStop::Wire(WireFocusStop::ConvectionApply))
            } else {
                target.map(InspectorFocusStop::Route)
            }
        }
    }
}

impl WireFocusStop {
    const ALL: [Self; 12] = [
        Self::Copper,
        Self::Aluminum,
        Self::AwgInput,
        Self::AwgApply,
        Self::LengthInput,
        Self::LengthApply,
        Self::InitialTemperatureInput,
        Self::InitialTemperatureApply,
        Self::AmbientTemperatureInput,
        Self::AmbientTemperatureApply,
        Self::ConvectionInput,
        Self::ConvectionApply,
    ];

    const fn material(material: Material) -> Self {
        match material {
            Material::Copper => Self::Copper,
            Material::Aluminum => Self::Aluminum,
        }
    }

    const fn field(field: WireField, apply: bool) -> Self {
        match (field, apply) {
            (WireField::Awg, false) => Self::AwgInput,
            (WireField::Awg, true) => Self::AwgApply,
            (WireField::Length, false) => Self::LengthInput,
            (WireField::Length, true) => Self::LengthApply,
            (WireField::InitialTemperature, false) => Self::InitialTemperatureInput,
            (WireField::InitialTemperature, true) => Self::InitialTemperatureApply,
            (WireField::AmbientTemperature, false) => Self::AmbientTemperatureInput,
            (WireField::AmbientTemperature, true) => Self::AmbientTemperatureApply,
            (WireField::Convection, false) => Self::ConvectionInput,
            (WireField::Convection, true) => Self::ConvectionApply,
        }
    }

    const fn row(self) -> usize {
        match self {
            Self::Copper | Self::Aluminum => 0,
            Self::AwgInput | Self::AwgApply => 1,
            Self::LengthInput | Self::LengthApply => 2,
            Self::InitialTemperatureInput | Self::InitialTemperatureApply => 3,
            Self::AmbientTemperatureInput | Self::AmbientTemperatureApply => 4,
            Self::ConvectionInput | Self::ConvectionApply => 5,
        }
    }
}

fn wire_focus_target_after_tab(stop: WireFocusStop, reverse: bool) -> Option<WireFocusStop> {
    let index = WireFocusStop::ALL
        .iter()
        .position(|candidate| *candidate == stop)?;
    if reverse {
        index
            .checked_sub(1)
            .map(|previous| WireFocusStop::ALL[previous])
    } else {
        WireFocusStop::ALL.get(index + 1).copied()
    }
}

#[cfg(test)]
fn wire_focus_scroll_row_after_tab(stop: WireFocusStop, reverse: bool) -> Option<usize> {
    let target = wire_focus_target_after_tab(stop, reverse)?;
    (target.row() != stop.row()).then_some(target.row())
}

#[cfg(test)]
fn wire_focus_scroll_row_after_tab_with_routes(
    stop: WireFocusStop,
    reverse: bool,
    has_physical_route: bool,
) -> Option<usize> {
    let mut target = wire_focus_target_after_tab(stop, reverse)?;
    while has_physical_route
        && matches!(
            target,
            WireFocusStop::LengthInput | WireFocusStop::LengthApply
        )
    {
        target = wire_focus_target_after_tab(target, reverse)?;
    }
    (target.row() != stop.row()).then_some(target.row())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WireEdit {
    Material(Material),
    Awg,
    Length,
    InitialTemperature,
    AmbientTemperature,
    Convection,
}

fn wire_edit_block_reason(edit: WireEdit, has_physical_route: bool) -> Option<&'static str> {
    (has_physical_route && edit == WireEdit::Length).then_some(
        "Conductor length is derived from its physical route. Edit the route points in Geometry.",
    )
}

fn wire_field_edit_enabled(
    field: WireField,
    editing_allowed: bool,
    has_physical_route: bool,
) -> bool {
    editing_allowed && !(field == WireField::Length && has_physical_route)
}

fn wire_material_for_arrow(current: Material, key: &str) -> Option<Material> {
    match (current, key) {
        (Material::Copper, "left" | "arrowleft" | "right" | "arrowright") => {
            Some(Material::Aluminum)
        }
        (Material::Aluminum, "left" | "arrowleft" | "right" | "arrowright") => {
            Some(Material::Copper)
        }
        _ => None,
    }
}

fn material_to_focus_after_arrow(
    current: Material,
    key: &str,
    apply_edit: impl FnOnce(Material) -> bool,
) -> Option<Material> {
    let next_material = wire_material_for_arrow(current, key)?;
    apply_edit(next_material).then_some(next_material)
}

#[cfg(test)]
mod wire_material_navigation_tests {
    use super::{material_to_focus_after_arrow, wire_material_for_arrow, Material};

    #[test]
    fn horizontal_arrows_cycle_the_two_material_choices_in_both_directions() {
        for key in ["left", "arrowleft", "right", "arrowright"] {
            assert_eq!(
                wire_material_for_arrow(Material::Copper, key),
                Some(Material::Aluminum)
            );
            assert_eq!(
                wire_material_for_arrow(Material::Aluminum, key),
                Some(Material::Copper)
            );
        }
    }

    #[test]
    fn non_horizontal_arrow_keys_leave_the_material_unchanged() {
        for key in [
            "tab",
            "enter",
            "space",
            "up",
            "arrowup",
            "down",
            "arrowdown",
        ] {
            assert_eq!(wire_material_for_arrow(Material::Copper, key), None);
            assert_eq!(wire_material_for_arrow(Material::Aluminum, key), None);
        }
    }

    #[test]
    fn rejected_material_edit_does_not_move_focus_to_the_unselected_choice() {
        let mut attempted_material = None;
        let next_focus = material_to_focus_after_arrow(Material::Copper, "right", |material| {
            attempted_material = Some(material);
            false
        });

        assert_eq!(attempted_material, Some(Material::Aluminum));
        assert_eq!(next_focus, None);
    }

    #[test]
    fn accepted_material_edit_moves_focus_to_the_new_choice() {
        let next_focus = material_to_focus_after_arrow(Material::Copper, "right", |_| true);

        assert_eq!(next_focus, Some(Material::Aluminum));
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct WireDraft {
    awg_input: String,
    awg_error: Option<String>,
    length_input: String,
    length_error: Option<String>,
    initial_temperature_input: String,
    initial_temperature_error: Option<String>,
    material_error: Option<String>,
}

impl WireDraft {
    fn from_config(
        config: electrocad_simulation::WireConfig,
        initial_temperature: Celsius,
    ) -> Self {
        Self {
            awg_input: config.awg.to_string(),
            length_input: config.length.get().to_string(),
            initial_temperature_input: initial_temperature.get().to_string(),
            ..Default::default()
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct RoutePointDraft {
    role: Option<DischargeRoleId>,
    point_index: usize,
    point_number_input: String,
    coordinates_m: [String; 3],
    error: Option<String>,
    jump_error: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RouteDraftNavigationTarget {
    Point {
        role: DischargeRoleId,
        point_index: usize,
    },
    Role(DischargeRoleId),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct RouteDraftNavigationGuard {
    pending: Option<RouteDraftNavigationTarget>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PinnedRouteContextMode {
    Inspection,
    NavigationDecision,
}

impl PinnedRouteContextMode {
    const fn for_pending_navigation(
        pending_navigation: Option<RouteDraftNavigationTarget>,
    ) -> Self {
        if pending_navigation.is_some() {
            Self::NavigationDecision
        } else {
            Self::Inspection
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RouteDraftNavigationRequest {
    Proceed,
    ConfirmationRequired,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RouteDraftNavigationResolution {
    DiscardAndContinue(RouteDraftNavigationTarget),
    KeepEditing,
    NothingPending,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RouteDraftNavigationRevealTarget {
    HierarchyRole(DischargeRoleId),
    RoutePointX,
}

fn route_draft_navigation_reveal_target(
    resolution: RouteDraftNavigationResolution,
) -> Option<RouteDraftNavigationRevealTarget> {
    match resolution {
        RouteDraftNavigationResolution::DiscardAndContinue(RouteDraftNavigationTarget::Role(
            role,
        )) => Some(RouteDraftNavigationRevealTarget::HierarchyRole(role)),
        RouteDraftNavigationResolution::DiscardAndContinue(RouteDraftNavigationTarget::Point {
            ..
        })
        | RouteDraftNavigationResolution::KeepEditing => {
            Some(RouteDraftNavigationRevealTarget::RoutePointX)
        }
        RouteDraftNavigationResolution::NothingPending => None,
    }
}

impl RoutePointDraft {
    fn reset(&mut self) {
        *self = Self::default();
    }

    fn synchronize(&mut self, geometry: Option<&ProjectGeometry>, role: DischargeRoleId) {
        let Some(route) = geometry.and_then(|geometry| route_for_role(geometry, role)) else {
            self.reset();
            return;
        };
        let point_index = self.point_index.min(route.points().len() - 1);
        if self.role != Some(role) || self.point_index != point_index {
            self.load_point(route, role, point_index);
        }
    }

    fn load_point(&mut self, route: &Polyline3, role: DischargeRoleId, point_index: usize) {
        let point = route.points()[point_index];
        self.role = Some(role);
        self.point_index = point_index;
        self.point_number_input = (point_index + 1).to_string();
        self.coordinates_m = [
            point.x().get().to_string(),
            point.y().get().to_string(),
            point.z().get().to_string(),
        ];
        self.error = None;
        self.jump_error = None;
    }

    fn differs_from_saved_point(&self, geometry: Option<&ProjectGeometry>) -> bool {
        let Some(role) = self.role else {
            return false;
        };
        let Some(route) = geometry.and_then(|geometry| route_for_role(geometry, role)) else {
            return true;
        };
        let Some(point) = route.points().get(self.point_index) else {
            return true;
        };
        let saved = [point.x().get(), point.y().get(), point.z().get()];
        self.error.is_some()
            || self.coordinates_m.iter().zip(saved).any(|(input, saved)| {
                input
                    .trim()
                    .parse::<f64>()
                    .map_or(true, |value| !value.is_finite() || value != saved)
            })
    }
}

fn request_route_draft_navigation(
    draft: &RoutePointDraft,
    geometry: Option<&ProjectGeometry>,
    guard: &mut RouteDraftNavigationGuard,
    target: RouteDraftNavigationTarget,
) -> RouteDraftNavigationRequest {
    let same_saved_point = matches!(target,
        RouteDraftNavigationTarget::Point { role, point_index }
            if draft.role == Some(role) && draft.point_index == point_index
    );
    let same_selected_role = matches!(target,
        RouteDraftNavigationTarget::Role(role) if draft.role == Some(role)
    );
    if same_saved_point || same_selected_role || !draft.differs_from_saved_point(geometry) {
        guard.pending = None;
        RouteDraftNavigationRequest::Proceed
    } else {
        guard.pending = Some(target);
        RouteDraftNavigationRequest::ConfirmationRequired
    }
}

fn resolve_route_draft_navigation(
    guard: &mut RouteDraftNavigationGuard,
    discard: bool,
) -> RouteDraftNavigationResolution {
    match guard.pending.take() {
        Some(target) if discard => RouteDraftNavigationResolution::DiscardAndContinue(target),
        Some(_) => RouteDraftNavigationResolution::KeepEditing,
        None => RouteDraftNavigationResolution::NothingPending,
    }
}

fn apply_route_draft_navigation_target(
    draft: &mut RoutePointDraft,
    geometry: Option<&ProjectGeometry>,
    selected: &Cell<DischargeRoleId>,
    target: RouteDraftNavigationTarget,
) {
    match target {
        RouteDraftNavigationTarget::Point { role, point_index } => {
            selected.set(role);
            if let Some(route) = geometry.and_then(|geometry| route_for_role(geometry, role)) {
                if point_index < route.points().len() {
                    draft.load_point(route, role, point_index);
                }
            }
        }
        RouteDraftNavigationTarget::Role(role) => {
            selected.set(role);
            draft.synchronize(geometry, role);
        }
    }
}

fn request_role_selection_state(
    role: DischargeRoleId,
    selected: &Cell<DischargeRoleId>,
    draft: &mut RoutePointDraft,
    geometry: Option<&ProjectGeometry>,
    guard: &mut RouteDraftNavigationGuard,
) -> bool {
    if selected.get() == role {
        guard.pending = None;
        return false;
    }
    let request = request_route_draft_navigation(
        draft,
        geometry,
        guard,
        RouteDraftNavigationTarget::Role(role),
    );
    if request == RouteDraftNavigationRequest::ConfirmationRequired {
        return false;
    }
    selected.set(role);
    draft.synchronize(geometry, role);
    true
}

fn parse_route_point_number(input: &str, point_count: usize) -> Result<usize, String> {
    let number = input
        .trim()
        .parse::<usize>()
        .map_err(|_| "Enter a whole point number greater than zero".to_owned())?;
    if number == 0 {
        return Err("Point numbers start at 1".to_owned());
    }
    if number > point_count {
        return Err(format!("Enter a point from 1 to {point_count}"));
    }
    Ok(number - 1)
}

#[cfg(test)]
fn jump_route_point(draft: &mut RoutePointDraft, route: &Polyline3, role: DischargeRoleId) -> bool {
    let point_index =
        match parse_route_point_number(&draft.point_number_input, route.points().len()) {
            Ok(point_index) => point_index,
            Err(error) => {
                draft.jump_error = Some(error);
                return false;
            }
        };
    draft.point_number_input = (point_index + 1).to_string();
    draft.jump_error = None;
    if draft.role == Some(role) && draft.point_index == point_index {
        return true;
    }
    draft.load_point(route, role, point_index);
    true
}

fn request_route_point_jump(
    draft: &mut RoutePointDraft,
    geometry: Option<&ProjectGeometry>,
    route: &Polyline3,
    role: DischargeRoleId,
    guard: &mut RouteDraftNavigationGuard,
) -> Result<RouteDraftNavigationRequest, String> {
    let point_index =
        match parse_route_point_number(&draft.point_number_input, route.points().len()) {
            Ok(point_index) => point_index,
            Err(error) => {
                draft.jump_error = Some(error.clone());
                guard.pending = None;
                return Err(error);
            }
        };
    let is_current_point = draft.role == Some(role) && draft.point_index == point_index;
    draft.point_number_input = (point_index + 1).to_string();
    draft.jump_error = None;
    let request = request_route_draft_navigation(
        draft,
        geometry,
        guard,
        RouteDraftNavigationTarget::Point { role, point_index },
    );
    if request == RouteDraftNavigationRequest::Proceed && !is_current_point {
        draft.load_point(route, role, point_index);
    }
    Ok(request)
}

fn update_route_point_number_input(input: &mut String, keystroke: &gpui::Keystroke) -> bool {
    match keystroke.key.as_str() {
        "backspace" => {
            input.pop();
            true
        }
        "delete" => {
            input.clear();
            true
        }
        "a" if keystroke.modifiers.control || keystroke.modifiers.platform => {
            input.clear();
            true
        }
        key if key.len() == 1 && key.as_bytes()[0].is_ascii_digit() => {
            input.push_str(key);
            true
        }
        _ => false,
    }
}

fn route_for_role(geometry: &ProjectGeometry, role: DischargeRoleId) -> Option<&Polyline3> {
    match role {
        DischargeRoleId::OutboundConductor => Some(geometry.outbound()),
        DischargeRoleId::ReturnConductor => Some(geometry.return_conductor()),
        DischargeRoleId::Battery | DischargeRoleId::ResistiveLoad => None,
    }
}

fn selected_route_point_index(
    draft: &RoutePointDraft,
    selected: DischargeRoleId,
    geometry: Option<&ProjectGeometry>,
) -> Option<usize> {
    if draft.role != Some(selected) {
        return None;
    }
    let route = geometry.and_then(|geometry| route_for_role(geometry, selected))?;
    (draft.point_index < route.points().len()).then_some(draft.point_index)
}

#[derive(Clone, Debug, PartialEq)]
struct SavedRoutePointSummary {
    role: DischargeRoleId,
    point_index: usize,
    point_count: usize,
    coordinates_m: [f64; 3],
}

fn saved_route_point_summary(
    role: DischargeRoleId,
    point_index: usize,
    geometry: Option<&ProjectGeometry>,
) -> Option<SavedRoutePointSummary> {
    let route = geometry.and_then(|geometry| route_for_role(geometry, role))?;
    let point = *route.points().get(point_index)?;
    Some(SavedRoutePointSummary {
        role,
        point_index,
        point_count: route.points().len(),
        coordinates_m: [point.x().get(), point.y().get(), point.z().get()],
    })
}

fn saved_route_point_summary_lines(summary: &SavedRoutePointSummary) -> [String; 2] {
    let [x_m, y_m, z_m] = summary.coordinates_m;
    let role = match summary.role {
        DischargeRoleId::Battery => "Battery",
        DischargeRoleId::OutboundConductor => "Outbound",
        DischargeRoleId::ReturnConductor => "Return",
        DischargeRoleId::ResistiveLoad => "Load",
    };
    [
        format!(
            "Saved · {} · P{}/{}",
            role,
            summary.point_index + 1,
            summary.point_count
        ),
        format!("x {x_m} m · y {y_m} m · z {z_m} m"),
    ]
}

fn saved_route_point_summary_accessible_description(summary: &SavedRoutePointSummary) -> String {
    let [x_m, y_m, z_m] = summary.coordinates_m;
    format!(
        "Read-only saved geometry for {} point {} of {}. Saved coordinates in SI metres: x {x_m}, y {y_m}, z {z_m}. The coordinate editors may contain a separate unapplied draft; these saved values change only after Apply. {ROUTE_OVERLAP_SELECTION_HINT}",
        summary.role.title(),
        summary.point_index + 1,
        summary.point_count
    )
}

fn route_point_display_label(point_index: usize) -> String {
    format!("P{}", point_index + 1)
}

fn route_draft_destination_label(target: RouteDraftNavigationTarget) -> String {
    match target {
        RouteDraftNavigationTarget::Point { point_index, .. } => {
            route_point_display_label(point_index)
        }
        RouteDraftNavigationTarget::Role(role) => role.title().to_owned(),
    }
}

fn route_point_draft_status_message(
    pending_navigation: Option<RouteDraftNavigationTarget>,
) -> String {
    match pending_navigation {
        Some(target) => format!(
            "Unapplied route-coordinate draft. Confirm to discard it and continue to {}; Keep editing preserves these values. Project geometry and results are unchanged until Apply.",
            route_draft_destination_label(target)
        ),
        None => "Unapplied route-coordinate draft. These values are not saved or simulated; the selected saved point, project geometry, and results stay unchanged until Apply.".to_owned(),
    }
}

fn route_length_display(meters: f64) -> String {
    length_display::format_approximate_metric_length(meters)
        .unwrap_or_else(|| "Invalid length".to_owned())
}

fn route_point_focus_after_navigation(
    activated_stop: RoutePointFocusStop,
    selected_index: usize,
    point_count: usize,
) -> Option<RoutePointFocusStop> {
    if point_count < 2 || selected_index >= point_count {
        return None;
    }
    match activated_stop {
        RoutePointFocusStop::Previous if selected_index == 0 => Some(RoutePointFocusStop::X),
        RoutePointFocusStop::Next if selected_index + 1 == point_count => {
            Some(RoutePointFocusStop::X)
        }
        RoutePointFocusStop::Previous | RoutePointFocusStop::Next => None,
        RoutePointFocusStop::PointNumber | RoutePointFocusStop::Go => None,
        RoutePointFocusStop::X
        | RoutePointFocusStop::Y
        | RoutePointFocusStop::Z
        | RoutePointFocusStop::Apply => None,
    }
}

// Route buttons already have `on_click`; GPUI synthesizes that click for
// focused Enter/Space activation. Keep their keydown path limited to Tab
// navigation so one activation cannot run twice.
fn route_point_tab_navigation_direction(key: &str, shift: bool) -> Option<bool> {
    (key == "tab").then_some(shift)
}

fn route_segment_display_label(segment_index: usize, length_m: f64) -> String {
    let segment_number = segment_index + 1;
    format!(
        "Segment {segment_number} (P{segment_number} → P{next_point}) · {length}",
        next_point = segment_number + 1,
        length = route_length_display(length_m)
    )
}

#[derive(Debug, PartialEq)]
struct RoutePointContextRow {
    point_index: usize,
    coordinates_m: [f64; 3],
    adjacent_segments: Vec<(usize, f64)>,
}

fn route_point_context_row(
    route: &Polyline3,
    selected_index: usize,
) -> Option<RoutePointContextRow> {
    if selected_index < ROUTE_POINT_TABLE_PREVIEW_LIMIT {
        return None;
    }
    let points = route.points();
    let point = *points.get(selected_index)?;
    let mut adjacent_segments = Vec::with_capacity(2);
    if selected_index > 0 {
        let length_m = points[selected_index - 1]
            .distance_to(point)
            .expect("validated route segment has a representable length")
            .get();
        adjacent_segments.push((selected_index - 1, length_m));
    }
    if let Some(next) = points.get(selected_index + 1) {
        let length_m = point
            .distance_to(*next)
            .expect("validated route segment has a representable length")
            .get();
        adjacent_segments.push((selected_index, length_m));
    }
    Some(RoutePointContextRow {
        point_index: selected_index,
        coordinates_m: [point.x().get(), point.y().get(), point.z().get()],
        adjacent_segments,
    })
}

fn route_point_context_accessible_description(context: &RoutePointContextRow) -> String {
    let [x_m, y_m, z_m] = context.coordinates_m;
    let mut description = format!(
        "Coordinates in SI metres: x {x_m}, y {y_m}, z {z_m}. Adjacent segment lengths in SI metres: "
    );
    for (offset, (segment_index, length_m)) in context.adjacent_segments.iter().enumerate() {
        if offset > 0 {
            description.push_str("; ");
        }
        description.push_str(&format!(
            "Segment {} (P{} to P{}) is {length_m} m",
            segment_index + 1,
            segment_index + 1,
            segment_index + 2
        ));
    }
    description
}

#[allow(clippy::too_many_arguments)]
fn apply_route_point_edit_to_design(
    model: &mut Option<SimulationModel>,
    geometry: &mut Option<ProjectGeometry>,
    component_ids: &ProjectComponentIds,
    wire_drafts: &mut [WireDraft; 2],
    run: &mut DeliveredRun,
    show_results: &mut bool,
    absolute_tolerance_input: &mut String,
    relative_tolerance_input: &mut String,
    tolerance_applied: &mut bool,
    visible_run_id: &mut Option<u64>,
    project_name: &str,
    role: DischargeRoleId,
    point_index: usize,
    coordinates_m: [&str; 3],
    worker_active: bool,
) -> Result<ModelEditOutcome, String> {
    if worker_active {
        return Err("Route editing is unavailable while simulation is running".to_owned());
    }
    let current_model = model
        .as_ref()
        .ok_or_else(|| "No valid simulation model is available".to_owned())?;
    let current_geometry = geometry.as_ref().ok_or_else(|| {
        "This project has no saved conductor routes. Open a V2 routed project to edit geometry."
            .to_owned()
    })?;
    let route = route_for_role(current_geometry, role)
        .ok_or_else(|| "Select an outbound or return conductor route to edit".to_owned())?;
    let current_point = route.points().get(point_index).ok_or_else(|| {
        format!(
            "Point {} is outside the saved {role:?} route",
            point_index + 1
        )
    })?;

    let mut coordinates = [0.0; 3];
    for (axis, value) in coordinates_m.into_iter().enumerate() {
        coordinates[axis] = value
            .trim()
            .parse::<f64>()
            .map_err(|_| "Route coordinates must be finite SI metres".to_owned())?;
        if !coordinates[axis].is_finite() {
            return Err("Route coordinates must be finite SI metres".to_owned());
        }
    }
    let point = Point3::from_meters(coordinates[0], coordinates[1], coordinates[2])
        .map_err(|error| format!("Invalid route point: {error}"))?;
    if *current_point == point {
        return Ok(ModelEditOutcome::Unchanged);
    }

    let mut points = route.points().to_vec();
    points[point_index] = point;
    let edited_route =
        Polyline3::new(points).map_err(|error| format!("Edited route is invalid: {error}"))?;
    let candidate_geometry = match role {
        DischargeRoleId::OutboundConductor => {
            ProjectGeometry::new(edited_route, current_geometry.return_conductor().clone())
        }
        DischargeRoleId::ReturnConductor => {
            ProjectGeometry::new(current_geometry.outbound().clone(), edited_route)
        }
        DischargeRoleId::Battery | DischargeRoleId::ResistiveLoad => {
            return Err("Select an outbound or return conductor route to edit".to_owned());
        }
    };
    let candidate = Project::new_with_geometry(
        project_name,
        current_model.config().clone(),
        candidate_geometry,
    )
    .map_err(|error| format!("Edited route is invalid for this design: {error}"))?
    .with_component_ids(component_ids.clone());
    let (_, candidate_model, candidate_geometry, _) = candidate.into_all_parts();
    let candidate_geometry = candidate_geometry.expect("geometry constructor preserves V2 routes");
    if candidate_geometry == *current_geometry && candidate_model.config() == current_model.config()
    {
        return Ok(ModelEditOutcome::Unchanged);
    }
    let wire_index = role
        .conductor_index()
        .expect("only conductor roles can select a physical route");
    wire_drafts[wire_index].length_input = candidate_model.config().conductors[wire_index]
        .length
        .get()
        .to_string();
    *model = Some(candidate_model);
    *geometry = Some(candidate_geometry);
    *run = DeliveredRun {
        status: "Route point updated · next run starts at t = 0 s".to_owned(),
        ..Default::default()
    };
    *show_results = false;
    absolute_tolerance_input.clear();
    relative_tolerance_input.clear();
    *tolerance_applied = false;
    *visible_run_id = None;
    Ok(ModelEditOutcome::Changed)
}

struct WireEditorOptions<'a> {
    drafts: &'a [WireDraft; 2],
    route_summaries: [Option<String>; 2],
    ambient_temperature_value: &'a str,
    ambient_temperature_error: Option<&'a str>,
    convection_value: &'a str,
    convection_error: Option<&'a str>,
    enabled: bool,
    copper_focus: FocusHandle,
    aluminum_focus: FocusHandle,
    awg_focus: FocusHandle,
    awg_apply_focus: FocusHandle,
    length_focus: FocusHandle,
    length_apply_focus: FocusHandle,
    initial_temperature_focus: FocusHandle,
    initial_temperature_apply_focus: FocusHandle,
    ambient_temperature_focus: FocusHandle,
    ambient_temperature_apply_focus: FocusHandle,
    convection_focus: FocusHandle,
    convection_apply_focus: FocusHandle,
    scroll_anchors: &'a [ScrollAnchor; 6],
    scroll_targets: &'a [WireInspectorScrollTarget; 6],
    material_scroll_target: WireMaterialScrollTarget,
}

struct RoutePointEditorOptions<'a> {
    draft: &'a RoutePointDraft,
    pending_navigation: Option<RouteDraftNavigationTarget>,
    draft_action_focus: FocusHandle,
    keep_editing_focus: FocusHandle,
    draft_action_scroll_target: WireInspectorScrollTarget,
    compact: bool,
    enabled: bool,
    point_number_focus: FocusHandle,
    go_focus: FocusHandle,
    previous_focus: FocusHandle,
    next_focus: FocusHandle,
    coordinate_focus: [FocusHandle; 3],
    apply_focus: FocusHandle,
    scroll_targets: &'a [WireInspectorScrollTarget; 8],
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct RouteInspectionNotice {
    project_revision: u64,
    role: DischargeRoleId,
    point_index: usize,
    message: String,
}

#[derive(Clone, Debug, PartialEq)]
enum RouteMeasurementOutcome {
    Measured {
        target_point_index: usize,
        chord_distance: Meters,
        centerline_distance: Meters,
    },
    InvalidTarget {
        input: String,
        message: String,
    },
    Unavailable {
        target_point_index: usize,
        message: String,
    },
}

#[derive(Clone, Debug, PartialEq)]
struct RouteMeasurementNotice {
    project_revision: u64,
    role: DischargeRoleId,
    source_point_index: usize,
    outcome: RouteMeasurementOutcome,
}

fn route_measurement_notice_for_point(
    notice: Option<&RouteMeasurementNotice>,
    project_revision: u64,
    role: DischargeRoleId,
    source_point_index: Option<usize>,
) -> Option<&RouteMeasurementNotice> {
    notice.filter(|notice| {
        notice.project_revision == project_revision
            && notice.role == role
            && Some(notice.source_point_index) == source_point_index
    })
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum RouteMeasurementError {
    PointOutOfRange { index: usize, point_count: usize },
    Geometry(GeometryError),
}

impl std::fmt::Display for RouteMeasurementError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::PointOutOfRange { index, point_count } => write!(
                formatter,
                "route point index {} is outside the saved route with {point_count} points",
                index.saturating_add(1)
            ),
            Self::Geometry(error) => write!(formatter, "{error}"),
        }
    }
}

fn measure_route_vertices(
    route: &Polyline3,
    source_point_index: usize,
    target_point_index: usize,
) -> Result<(Meters, Meters), RouteMeasurementError> {
    let points = route.points();
    let Some(source) = points.get(source_point_index).copied() else {
        return Err(RouteMeasurementError::PointOutOfRange {
            index: source_point_index,
            point_count: points.len(),
        });
    };
    let Some(target) = points.get(target_point_index).copied() else {
        return Err(RouteMeasurementError::PointOutOfRange {
            index: target_point_index,
            point_count: points.len(),
        });
    };
    let chord_distance = source
        .distance_to(target)
        .map_err(RouteMeasurementError::Geometry)?;
    let start = source_point_index.min(target_point_index);
    let end = source_point_index.max(target_point_index);
    let mut centerline_distance_m = 0.0;
    for pair in points[start..=end].windows(2) {
        centerline_distance_m += pair[0]
            .distance_to(pair[1])
            .map_err(RouteMeasurementError::Geometry)?
            .get();
        if !centerline_distance_m.is_finite() {
            return Err(RouteMeasurementError::Geometry(
                GeometryError::UnrepresentableTotalLength,
            ));
        }
    }
    let centerline_distance = Meters::new(centerline_distance_m)
        .map_err(|_| RouteMeasurementError::Geometry(GeometryError::UnrepresentableTotalLength))?;
    Ok((chord_distance, centerline_distance))
}

fn route_inspection_notice_for_point(
    notice: Option<&RouteInspectionNotice>,
    project_revision: u64,
    role: DischargeRoleId,
    point_index: Option<usize>,
) -> Option<&str> {
    notice
        .filter(|notice| {
            notice.project_revision == project_revision
                && notice.role == role
                && Some(notice.point_index) == point_index
        })
        .map(|notice| notice.message.as_str())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RouteDraftActionsLayout {
    Stacked,
    SideBySide,
}

fn route_draft_actions_layout(compact: bool) -> RouteDraftActionsLayout {
    if compact {
        RouteDraftActionsLayout::Stacked
    } else {
        RouteDraftActionsLayout::SideBySide
    }
}

struct InspectorEditors<'a> {
    load: LoadEditorOptions<'a>,
    battery: BatteryEditorOptions<'a>,
    wire: WireEditorOptions<'a>,
    route_point: RoutePointEditorOptions<'a>,
    route_point_inspect_local_focus: FocusHandle,
    route_point_return_to_editor_focus: FocusHandle,
    route_inspection_notice: Option<&'a str>,
    route_measurement_target_input: &'a str,
    route_measurement_target_focus: FocusHandle,
    route_measurement_run_focus: FocusHandle,
    route_measurement_notice_scroll_target: WireInspectorScrollTarget,
    route_measurement_notice: Option<&'a RouteMeasurementNotice>,
    properties_scroll_focus: [FocusHandle; 2],
    project_geometry: Option<&'a ProjectGeometry>,
}

const VIEWPORT_CLICK_DRAG_THRESHOLD_PX: f32 = 4.0;
const VIEW_CONTROLS_TOGGLE_TAB_INDEX: isize = 13;
const VIEW_SNAP_FIRST_TAB_INDEX: isize = 14;
const FIRST_RUN_ACTION_TAB_INDEX: isize = 20;
const TARGET_TIME_TAB_INDEX: isize = FIRST_RUN_ACTION_TAB_INDEX + 1;

#[derive(Clone, Copy, Debug, PartialEq)]
struct LeftPointerGesture {
    start: (f32, f32),
    previous: (f32, f32),
    orbit_started: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum ViewportPointerMotion {
    Orbit(f32, f32),
    Pan(f32, f32),
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct ViewportPointerRelease {
    motion: Option<ViewportPointerMotion>,
    click_position: Option<(f32, f32)>,
}

#[derive(Default)]
struct ViewportPointerState {
    left_gesture: Option<LeftPointerGesture>,
    pan_button: Option<SurfaceButton>,
    last_position: Option<(f32, f32)>,
}

impl ViewportPointerState {
    fn pointer_down(&mut self, button: SurfaceButton, position: (f32, f32)) {
        match button {
            SurfaceButton::Left => {
                self.left_gesture = Some(LeftPointerGesture::new(position));
                self.pan_button = None;
                self.last_position = Some(position);
            }
            SurfaceButton::Middle | SurfaceButton::Right => {
                self.left_gesture = None;
                self.pan_button = Some(button);
                self.last_position = Some(position);
            }
            SurfaceButton::Other => {}
        }
    }

    fn pointer_move(
        &mut self,
        button: Option<SurfaceButton>,
        position: (f32, f32),
    ) -> Option<ViewportPointerMotion> {
        match button {
            Some(SurfaceButton::Left) => self
                .left_gesture
                .as_mut()
                .and_then(|gesture| gesture.update(position))
                .map(|(delta_x, delta_y)| ViewportPointerMotion::Orbit(delta_x, delta_y)),
            Some(button @ (SurfaceButton::Middle | SurfaceButton::Right))
                if self.pan_button == Some(button) =>
            {
                let previous = self.last_position.replace(position)?;
                Some(ViewportPointerMotion::Pan(
                    position.0 - previous.0,
                    position.1 - previous.1,
                ))
            }
            _ => None,
        }
    }

    fn pointer_up(
        &mut self,
        button: SurfaceButton,
        position: (f32, f32),
    ) -> ViewportPointerRelease {
        match button {
            SurfaceButton::Left => {
                let Some(mut gesture) = self.left_gesture.take() else {
                    return ViewportPointerRelease::default();
                };
                let motion = gesture
                    .update(position)
                    .map(|(delta_x, delta_y)| ViewportPointerMotion::Orbit(delta_x, delta_y));
                self.last_position = None;
                ViewportPointerRelease {
                    motion,
                    click_position: (!gesture.orbit_started).then_some(position),
                }
            }
            SurfaceButton::Middle | SurfaceButton::Right if self.pan_button == Some(button) => {
                let motion = self.last_position.map(|previous| {
                    ViewportPointerMotion::Pan(position.0 - previous.0, position.1 - previous.1)
                });
                self.pan_button = None;
                self.last_position = None;
                ViewportPointerRelease {
                    motion,
                    click_position: None,
                }
            }
            SurfaceButton::Other | SurfaceButton::Middle | SurfaceButton::Right => {
                ViewportPointerRelease::default()
            }
        }
    }

    fn cancel(&mut self, button: SurfaceButton) {
        match button {
            SurfaceButton::Left => {
                self.left_gesture = None;
                self.last_position = None;
            }
            SurfaceButton::Middle | SurfaceButton::Right if self.pan_button == Some(button) => {
                self.pan_button = None;
                self.last_position = None;
            }
            SurfaceButton::Other | SurfaceButton::Middle | SurfaceButton::Right => {}
        }
    }

    fn cancel_all(&mut self) {
        self.left_gesture = None;
        self.pan_button = None;
        self.last_position = None;
    }
}

fn viewport_surface_input_allowed(viewport_error_present: bool) -> bool {
    !viewport_error_present
}

fn viewport_pick_allowed_at_release_target(viewport_hitbox_is_hovered: Option<bool>) -> bool {
    viewport_hitbox_is_hovered == Some(true)
}

fn logical_surface_point(
    input: SurfaceInput,
    position: gpui_interop::SurfacePoint,
) -> Option<(f32, f32)> {
    if !input.scale.is_finite() || input.scale <= 0.0 {
        return None;
    }
    let point = (position.x / input.scale, position.y / input.scale);
    (point.0.is_finite() && point.1.is_finite()).then_some(point)
}

fn pan_motion_from_window_move(
    pointer_state: &RefCell<ViewportPointerState>,
    bounds: Option<viewport::CanvasBounds>,
    pressed_button: Option<MouseButton>,
    window_position: (f32, f32),
) -> Option<ViewportPointerMotion> {
    let button = match pressed_button? {
        MouseButton::Middle => SurfaceButton::Middle,
        MouseButton::Right => SurfaceButton::Right,
        MouseButton::Left | MouseButton::Navigate(_) => return None,
    };
    let position = bounds?.local_point_from_window(window_position.0, window_position.1)?;
    pointer_state
        .borrow_mut()
        .pointer_move(Some(button), position)
}

fn apply_pointer_motion(
    camera: &Cell<viewport::CameraState>,
    motion: ViewportPointerMotion,
    pending_ui_update: &Cell<bool>,
) {
    let mut view_camera = camera.get();
    match motion {
        ViewportPointerMotion::Orbit(delta_x, delta_y) => view_camera.orbit(delta_x, delta_y),
        ViewportPointerMotion::Pan(delta_x, delta_y) => view_camera.pan(delta_x, delta_y),
    }
    camera.set(view_camera);
    pending_ui_update.set(true);
}

fn apply_viewport_release_motion(
    camera: &Cell<viewport::CameraState>,
    release: ViewportPointerRelease,
    pending_ui_update: &Cell<bool>,
) -> bool {
    let Some(motion) = release.motion else {
        return false;
    };
    apply_pointer_motion(camera, motion, pending_ui_update);
    true
}

fn apply_viewport_zoom(
    camera: &Cell<viewport::CameraState>,
    delta_y: f32,
    pending_ui_update: &Cell<bool>,
) {
    let mut view_camera = camera.get();
    view_camera.zoom(delta_y);
    camera.set(view_camera);
    pending_ui_update.set(true);
}

fn flush_viewport_ui_update(
    pending_ui_update: &Cell<bool>,
    notify_workbench: impl FnOnce(),
) -> bool {
    if !pending_ui_update.replace(false) {
        return false;
    }
    notify_workbench();
    true
}

fn pick_role_if_viewport_ready(
    error_present: bool,
    pick: impl FnOnce() -> Option<DischargeRoleId>,
) -> Option<DischargeRoleId> {
    (!error_present).then(pick).flatten()
}

impl LeftPointerGesture {
    fn new(position: (f32, f32)) -> Self {
        Self {
            start: position,
            previous: position,
            orbit_started: false,
        }
    }

    fn update(&mut self, position: (f32, f32)) -> Option<(f32, f32)> {
        if !position.0.is_finite() || !position.1.is_finite() {
            return None;
        }

        if !self.orbit_started {
            let total = (position.0 - self.start.0, position.1 - self.start.1);
            if total.0.hypot(total.1) < VIEWPORT_CLICK_DRAG_THRESHOLD_PX {
                self.previous = position;
                return None;
            }
            self.orbit_started = true;
            self.previous = position;
            return Some(total);
        }

        let delta = (position.0 - self.previous.0, position.1 - self.previous.1);
        self.previous = position;
        Some(delta)
    }
}

fn apply_viewport_pick(
    selected: &Cell<DischargeRoleId>,
    picked: Option<DischargeRoleId>,
    pending_ui_update: &Cell<bool>,
    pending_role: &Cell<Option<DischargeRoleId>>,
) -> bool {
    // A newer pointer result supersedes any role that was waiting for the
    // next workbench render, including a miss or a pick of the active role.
    pending_role.set(None);
    let Some(picked) = picked else {
        return false;
    };
    if selected.get() == picked {
        return false;
    }
    // Always defer selection to Workbench::render. The viewport event closure
    // may outlive the draft state it was rendered with; checking the current
    // draft only when consuming this intent prevents a rapid edit-and-pick
    // sequence from replacing the selected role and discarding that draft.
    pending_role.set(Some(picked));
    pending_ui_update.set(true);
    true
}

struct PublishedTerminalAnnouncement {
    run_generation: u64,
    status: String,
    message: &'static str,
}

struct PublishedRunStartAnnouncement {
    worker_generation: u64,
    message: &'static str,
}

#[derive(Clone, Copy)]
struct RunUntilFocusRecovery {
    worker_generation: u64,
    phase: RunUntilFocusPhase,
}

struct Workbench {
    model: Option<SimulationModel>,
    project_geometry: Option<ProjectGeometry>,
    component_ids: ProjectComponentIds,
    model_error: Option<String>,
    project_name: String,
    project_path_input: String,
    project_saved_path: Option<PathBuf>,
    project_baseline_config: Option<electrocad_simulation::SimulationConfig>,
    project_baseline_geometry: Option<ProjectGeometry>,
    project_baseline_name: Option<String>,
    project_error: Option<String>,
    project_notice: Option<String>,
    project_open_confirmation: bool,
    project_open_canceled: bool,
    project_picker_pending: bool,
    project_path_expanded: bool,
    project_name_edit: ProjectTextEditState,
    project_path_edit: ProjectTextEditState,
    left_sidebar_tab: LeftSidebarTab,
    material_details_open: Option<Material>,
    selected: Rc<Cell<DischargeRoleId>>,
    viewport_pending_role: Rc<Cell<Option<DischargeRoleId>>>,
    camera: Rc<Cell<viewport::CameraState>>,
    viewport_pointer_state: Rc<RefCell<ViewportPointerState>>,
    viewport_pending_ui_update: Rc<Cell<bool>>,
    viewport_canvas_bounds: Rc<Cell<Option<viewport::CanvasBounds>>>,
    view_controls_expanded: bool,
    viewport_scene: viewport::SharedViewport,
    viewport_error: Arc<std::sync::Mutex<Option<String>>>,
    observed_viewport_error: Option<String>,
    viewport_fault: Arc<ViewportFaultInjector>,
    root_focus: FocusHandle,
    command_palette_focus: FocusHandle,
    command_palette_button_focus: FocusHandle,
    command_palette_return_focus: Option<FocusHandle>,
    command_palette_open: bool,
    command_palette_query: String,
    command_palette_selected: usize,
    project_name_focus: FocusHandle,
    project_path_focus: FocusHandle,
    project_path_toggle_focus: FocusHandle,
    project_save_focus: FocusHandle,
    project_save_as_focus: FocusHandle,
    project_open_focus: FocusHandle,
    project_replace_focus: FocusHandle,
    project_keep_focus: FocusHandle,
    properties_scroll_up_focus: FocusHandle,
    properties_scroll_down_focus: FocusHandle,
    hierarchy_focus: [FocusHandle; 4],
    hierarchy_role_scroll_anchors: [ScrollAnchor; 4],
    keyboard_focused_hierarchy_role: Option<DischargeRoleId>,
    last_window_size: Option<(u32, u32)>,
    library_profile_action_controls: [ProfileActionFocusControl; 4],
    library_role_scroll_anchors: [ScrollAnchor; 4],
    library_copy_feedback: Option<String>,
    design_tab_focus: FocusHandle,
    library_tab_focus: FocusHandle,
    hierarchy_scroll: ScrollHandle,
    library_scroll: ScrollHandle,
    inspector_scroll: ScrollHandle,
    battery_scroll_targets: [BatteryScrollTarget; 4],
    wire_material_scroll_target: WireMaterialScrollTarget,
    wire_inspector_scroll_anchors: [ScrollAnchor; 6],
    wire_inspector_scroll_targets: [WireInspectorScrollTarget; 6],
    route_point_scroll_targets: [WireInspectorScrollTarget; 8],
    route_draft_action_scroll_target: WireInspectorScrollTarget,
    route_measurement_notice_scroll_target: WireInspectorScrollTarget,
    fit_focus: FocusHandle,
    reset_focus: FocusHandle,
    view_controls_toggle_focus: FocusHandle,
    gizmo_focus: [FocusHandle; 6],
    run_focus: FocusHandle,
    target_focus: FocusHandle,
    run_until_focus: FocusHandle,
    pause_focus: FocusHandle,
    resume_focus: FocusHandle,
    single_step_focus: FocusHandle,
    cancel_focus: FocusHandle,
    load_resistance_focus: FocusHandle,
    load_apply_focus: FocusHandle,
    load_resistance_input: String,
    load_resistance_error: Option<String>,
    battery_capacity_focus: FocusHandle,
    battery_capacity_apply_focus: FocusHandle,
    battery_capacity_input: String,
    battery_capacity_error: Option<String>,
    battery_resistance_focus: FocusHandle,
    battery_resistance_apply_focus: FocusHandle,
    battery_resistance_input: String,
    battery_resistance_error: Option<String>,
    battery_nominal_voltage_focus: FocusHandle,
    battery_nominal_voltage_apply_focus: FocusHandle,
    battery_nominal_voltage_input: String,
    battery_nominal_voltage_error: Option<String>,
    battery_cutoff_voltage_focus: FocusHandle,
    battery_cutoff_voltage_apply_focus: FocusHandle,
    battery_cutoff_voltage_input: String,
    battery_cutoff_voltage_error: Option<String>,
    wire_drafts: [WireDraft; 2],
    route_point_draft: RoutePointDraft,
    route_draft_navigation: RouteDraftNavigationGuard,
    project_revision: u64,
    route_inspection_notice: Option<RouteInspectionNotice>,
    route_measurement_target_input: String,
    route_measurement_notice: Option<RouteMeasurementNotice>,
    ambient_temperature_input: String,
    ambient_temperature_error: Option<String>,
    convection_input: String,
    convection_error: Option<String>,
    wire_copper_focus: FocusHandle,
    wire_aluminum_focus: FocusHandle,
    wire_awg_focus: FocusHandle,
    wire_awg_apply_focus: FocusHandle,
    wire_length_focus: FocusHandle,
    wire_length_apply_focus: FocusHandle,
    wire_initial_temperature_focus: FocusHandle,
    wire_initial_temperature_apply_focus: FocusHandle,
    wire_ambient_temperature_focus: FocusHandle,
    wire_ambient_temperature_apply_focus: FocusHandle,
    wire_convection_focus: FocusHandle,
    wire_convection_apply_focus: FocusHandle,
    route_point_number_focus: FocusHandle,
    route_point_go_focus: FocusHandle,
    route_point_previous_focus: FocusHandle,
    route_point_next_focus: FocusHandle,
    route_point_coordinate_focus: [FocusHandle; 3],
    route_point_apply_focus: FocusHandle,
    route_draft_action_focus: FocusHandle,
    route_draft_keep_focus: FocusHandle,
    route_point_focus_point_focus: FocusHandle,
    route_point_inspect_local_focus: FocusHandle,
    route_point_return_to_editor_focus: FocusHandle,
    route_measurement_target_focus: FocusHandle,
    route_measurement_run_focus: FocusHandle,
    run_counter: u64,
    visible_run_id: Option<u64>,
    worker_generation: u64,
    run_until_focus_recovery: Option<RunUntilFocusRecovery>,
    worker_command: Option<Arc<AtomicU8>>,
    run_start_live_announcement: Option<PublishedRunStartAnnouncement>,
    terminal_live_announcement: Option<PublishedTerminalAnnouncement>,
    run: DeliveredRun,
    target_time_input: String,
    show_results: bool,
    absolute_tolerance_input: String,
    relative_tolerance_input: String,
    tolerance_applied: bool,
    absolute_tolerance_focus: FocusHandle,
    relative_tolerance_focus: FocusHandle,
    assess_tolerance_focus: FocusHandle,
    viewport_tab_focus: FocusHandle,
    results_tab_focus: FocusHandle,
    results_scroll: ScrollHandle,
    results_chart_focus: [FocusHandle; 3],
    results_chart_details_focus: [FocusHandle; 3],
    results_chart_scroll_anchors: [ScrollAnchor; 3],
    results_chart_details_open: [bool; 3],
    results_sample_scroll_anchor: ScrollAnchor,
    results_previous_sample_focus: FocusHandle,
    results_next_sample_focus: FocusHandle,
    results_sample_details_focus: FocusHandle,
    results_sample_details_open: bool,
    selected_result_sample: usize,
}

#[cfg(test)]
mod viewport_interaction_tests {
    use super::{
        apply_pointer_motion, apply_viewport_pick, apply_viewport_release_motion,
        apply_viewport_zoom, flush_viewport_ui_update, logical_surface_point,
        pan_motion_from_window_move, pick_role_if_viewport_ready, simulation_action_tab_index,
        tolerance_field_tab_index, view_tab_index, LeftPointerGesture, SimulationAction,
        ToleranceField, ViewportPointerMotion, ViewportPointerState,
        ASSESS_ENERGY_TOLERANCE_TAB_INDEX, FIRST_RUN_ACTION_TAB_INDEX, TARGET_TIME_TAB_INDEX,
        VIEW_CONTROLS_TOGGLE_TAB_INDEX, VIEW_SNAP_FIRST_TAB_INDEX,
    };
    use crate::{viewport, DischargeRoleId, SurfaceButton};
    use gpui::MouseButton;
    use gpui_interop::{SurfaceEvent, SurfaceInput, SurfaceModifiers, SurfacePoint};
    use std::{
        cell::{Cell, RefCell},
        rc::Rc,
    };

    #[test]
    fn view_controls_tab_order_is_toggle_then_all_snaps_then_run() {
        let snap_indices = (0..viewport::AxisSide::ALL.len())
            .map(|index| VIEW_SNAP_FIRST_TAB_INDEX + index as isize)
            .collect::<Vec<_>>();

        assert_eq!(VIEW_CONTROLS_TOGGLE_TAB_INDEX, 13);
        assert_eq!(snap_indices, vec![14, 15, 16, 17, 18, 19]);
        assert_eq!(FIRST_RUN_ACTION_TAB_INDEX, 20);
        assert_eq!(TARGET_TIME_TAB_INDEX, 21);
        assert_eq!(view_tab_index(false), 30);
        assert_eq!(view_tab_index(true), 31);
        assert_eq!(tolerance_field_tab_index(ToleranceField::Absolute), 27);
        assert_eq!(tolerance_field_tab_index(ToleranceField::Relative), 28);
        assert_eq!(ASSESS_ENERGY_TOLERANCE_TAB_INDEX, 29);
        assert_eq!(
            simulation_action_tab_index(SimulationAction::RunOneHour),
            20
        );
        assert_eq!(simulation_action_tab_index(SimulationAction::RunUntil), 22);
        assert_eq!(simulation_action_tab_index(SimulationAction::Pause), 23);
        assert_eq!(simulation_action_tab_index(SimulationAction::Resume), 24);
        assert_eq!(
            simulation_action_tab_index(SimulationAction::SingleStep),
            25
        );
        assert_eq!(simulation_action_tab_index(SimulationAction::Cancel), 26);
    }

    #[test]
    fn left_pointer_gesture_distinguishes_click_from_orbit_drag() {
        let mut gesture = LeftPointerGesture::new((100.0, 50.0));
        assert_eq!(gesture.update((102.0, 52.0)), None);
        assert!(!gesture.orbit_started);

        // Reaching the documented four logical-pixel threshold begins orbit
        // and applies the whole accumulated motion, avoiding a threshold jump.
        assert_eq!(gesture.update((104.0, 50.0)), Some((4.0, 0.0)));
        assert!(gesture.orbit_started);
        assert_eq!(gesture.update((106.0, 51.0)), Some((2.0, 1.0)));
    }

    #[test]
    fn left_drag_keeps_orbit_and_release_after_leaving_the_canvas() {
        let mut pointer = ViewportPointerState::default();
        pointer.pointer_down(SurfaceButton::Left, (80.0, 40.0));

        // SurfaceInput's GPUI drag path continues reporting this motion when the
        // cursor is outside the canvas bounds.
        assert_eq!(
            pointer.pointer_move(Some(SurfaceButton::Left), (110.0, 55.0)),
            Some(ViewportPointerMotion::Orbit(30.0, 15.0))
        );
        let release = pointer.pointer_up(SurfaceButton::Left, (128.0, 64.0));
        assert_eq!(
            release.motion,
            Some(ViewportPointerMotion::Orbit(18.0, 9.0))
        );
        assert_eq!(release.click_position, None);
        assert!(pointer.left_gesture.is_none());
    }

    #[test]
    fn middle_and_right_pan_continue_for_window_moves_outside_the_canvas() {
        let bounds = viewport::CanvasBounds::new(100.0, 50.0, 200.0, 100.0);
        for (button, surface_button) in [
            (MouseButton::Middle, SurfaceButton::Middle),
            (MouseButton::Right, SurfaceButton::Right),
        ] {
            let state = RefCell::new(ViewportPointerState::default());
            state
                .borrow_mut()
                .pointer_down(surface_button, (80.0, 40.0));

            // Window position maps to a local point beyond the right edge.
            assert_eq!(
                pan_motion_from_window_move(&state, Some(bounds), Some(button), (410.0, 90.0),),
                Some(ViewportPointerMotion::Pan(230.0, 0.0))
            );
            // Re-entering the viewport continues from the last outside point.
            assert_eq!(
                pan_motion_from_window_move(&state, Some(bounds), Some(button), (125.0, 75.0),),
                Some(ViewportPointerMotion::Pan(-285.0, -15.0))
            );
        }
    }

    #[test]
    fn viewport_failure_cancels_an_in_flight_orbit_or_pan() {
        for button in [
            SurfaceButton::Left,
            SurfaceButton::Middle,
            SurfaceButton::Right,
        ] {
            let mut pointer = ViewportPointerState::default();
            pointer.pointer_down(button, (10.0, 20.0));
            pointer.cancel_all();

            assert_eq!(pointer.pointer_move(Some(button), (15.0, 25.0)), None);
            assert_eq!(
                pointer.pointer_up(button, (15.0, 25.0)),
                super::ViewportPointerRelease::default()
            );
        }
    }

    #[test]
    fn surface_points_convert_from_physical_pixels_at_one_and_two_x_scale() {
        let logical_at_one_x = logical_surface_point(
            SurfaceInput {
                event: SurfaceEvent::PointerMove {
                    position: SurfacePoint { x: 12.0, y: 18.0 },
                    pressed: None,
                    modifiers: SurfaceModifiers::default(),
                },
                scale: 1.0,
            },
            SurfacePoint { x: 12.0, y: 18.0 },
        );
        let logical_at_two_x = logical_surface_point(
            SurfaceInput {
                event: SurfaceEvent::PointerMove {
                    position: SurfacePoint { x: 24.0, y: 36.0 },
                    pressed: None,
                    modifiers: SurfaceModifiers::default(),
                },
                scale: 2.0,
            },
            SurfacePoint { x: 24.0, y: 36.0 },
        );
        assert_eq!(logical_at_one_x, Some((12.0, 18.0)));
        assert_eq!(logical_at_two_x, logical_at_one_x);
    }

    #[test]
    fn surface_point_conversion_rejects_invalid_scales_and_coordinates() {
        for scale in [0.0, -1.0, f32::NAN, f32::INFINITY] {
            let input = SurfaceInput {
                event: SurfaceEvent::PointerMove {
                    position: SurfacePoint { x: 12.0, y: 18.0 },
                    pressed: None,
                    modifiers: SurfaceModifiers::default(),
                },
                scale,
            };
            assert_eq!(
                logical_surface_point(input, SurfacePoint { x: 12.0, y: 18.0 }),
                None
            );
        }
        let input = SurfaceInput {
            event: SurfaceEvent::PointerMove {
                position: SurfacePoint {
                    x: f32::INFINITY,
                    y: 18.0,
                },
                pressed: None,
                modifiers: SurfaceModifiers::default(),
            },
            scale: 1.0,
        };
        assert_eq!(
            logical_surface_point(
                input,
                SurfacePoint {
                    x: f32::INFINITY,
                    y: 18.0,
                }
            ),
            None
        );
    }

    #[test]
    fn viewport_pick_defers_shared_role_selection_and_ignores_misses() {
        let selected = Rc::new(Cell::new(DischargeRoleId::Battery));
        let hierarchy_selection = selected.clone();
        let pending_ui_update = Cell::new(false);
        let pending_role = Cell::new(None);

        assert!(apply_viewport_pick(
            &selected,
            Some(DischargeRoleId::ReturnConductor),
            &pending_ui_update,
            &pending_role,
        ));
        assert_eq!(hierarchy_selection.get(), DischargeRoleId::Battery);
        assert_eq!(pending_role.get(), Some(DischargeRoleId::ReturnConductor));
        assert!(pending_ui_update.get());
        pending_role.set(Some(DischargeRoleId::Battery));
        assert!(!apply_viewport_pick(
            &selected,
            None,
            &pending_ui_update,
            &pending_role,
        ));
        assert_eq!(
            pending_role.get(),
            None,
            "a newer pointer miss cancels an older queued pick"
        );
        pending_role.set(Some(DischargeRoleId::Battery));
        assert!(!apply_viewport_pick(
            &selected,
            Some(DischargeRoleId::Battery),
            &pending_ui_update,
            &pending_role,
        ));
        assert_eq!(selected.get(), DischargeRoleId::Battery);
        assert_eq!(
            pending_role.get(),
            None,
            "picking the active role cancels an older queued role"
        );
    }

    #[test]
    fn viewport_pick_always_defers_role_change_until_current_draft_is_checked() {
        let selected = Cell::new(DischargeRoleId::OutboundConductor);
        let pending_role = Cell::new(None);
        let pending_ui_update = Cell::new(false);

        // This models an event closure created while no draft was dirty. The
        // function intentionally has no captured draft-state argument: by
        // deferring every pick, Workbench checks the live draft at render time.
        assert!(apply_viewport_pick(
            &selected,
            Some(DischargeRoleId::ResistiveLoad),
            &pending_ui_update,
            &pending_role,
        ));
        assert_eq!(selected.get(), DischargeRoleId::OutboundConductor);
        assert_eq!(pending_role.get(), Some(DischargeRoleId::ResistiveLoad));
        assert!(pending_ui_update.get());
    }

    #[test]
    fn viewport_click_flushes_selection_through_workbench_notification_callback() {
        let selected = Cell::new(DischargeRoleId::Battery);
        let pending_ui_update = Cell::new(false);
        let pending_role = Cell::new(None);
        let notification_count = Cell::new(0);

        // gpui_interop delivers PointerUp in Capture. The parent Bubble handler flushes the
        // pending intent after the viewport stores it and invokes cx.notify exactly once;
        // Workbench::render consumes the role and checks the current draft before selection.
        assert!(apply_viewport_pick(
            &selected,
            Some(DischargeRoleId::ResistiveLoad),
            &pending_ui_update,
            &pending_role,
        ));
        assert_eq!(selected.get(), DischargeRoleId::Battery);
        assert_eq!(pending_role.get(), Some(DischargeRoleId::ResistiveLoad));
        assert_eq!(notification_count.get(), 0);
        assert!(flush_viewport_ui_update(&pending_ui_update, || {
            notification_count.set(notification_count.get() + 1);
        }));
        assert_eq!(notification_count.get(), 1);
        assert!(!flush_viewport_ui_update(&pending_ui_update, || {
            notification_count.set(notification_count.get() + 1);
        }));
        assert_eq!(notification_count.get(), 1);
        assert_eq!(pending_role.take(), Some(DischargeRoleId::ResistiveLoad));
        assert_eq!(selected.get(), DischargeRoleId::Battery);
    }

    #[test]
    fn viewport_camera_events_change_state_before_workbench_notification() {
        let camera = Cell::new(viewport::CameraState::default());
        let initial = camera.get();
        let pending_ui_update = Cell::new(false);
        let notification_count = Cell::new(0);

        apply_pointer_motion(
            &camera,
            ViewportPointerMotion::Orbit(24.0, -12.0),
            &pending_ui_update,
        );
        assert_ne!(camera.get(), initial);
        assert!(flush_viewport_ui_update(&pending_ui_update, || {
            notification_count.set(notification_count.get() + 1);
        }));
        assert_eq!(notification_count.get(), 1);

        let before_zoom = camera.get();
        apply_viewport_zoom(&camera, 1.0, &pending_ui_update);
        assert_ne!(camera.get(), before_zoom);
        assert!(flush_viewport_ui_update(&pending_ui_update, || {
            notification_count.set(notification_count.get() + 1);
        }));
        assert_eq!(notification_count.get(), 2);
    }

    #[test]
    fn every_button_release_flushes_its_final_camera_delta_inside_or_outside_viewport() {
        for button in [
            SurfaceButton::Left,
            SurfaceButton::Middle,
            SurfaceButton::Right,
        ] {
            for release_position in [(40.0, 35.0), (400.0, 300.0)] {
                let camera = Cell::new(viewport::CameraState::default());
                let mut pointer = ViewportPointerState::default();
                let pending_ui_update = Cell::new(false);
                let notification_count = Cell::new(0);
                pointer.pointer_down(button, (20.0, 20.0));

                // A prior drag move was published. Mouse-up may still carry a final
                // delta; the window Bubble listener flushes it for all buttons whether
                // release remains inside the viewport hitbox or falls outside.
                let move_motion = pointer
                    .pointer_move(Some(button), (30.0, 25.0))
                    .expect("drag should produce camera motion");
                apply_pointer_motion(&camera, move_motion, &pending_ui_update);
                assert!(flush_viewport_ui_update(&pending_ui_update, || {
                    notification_count.set(notification_count.get() + 1);
                }));
                let before_release = camera.get();

                let release = pointer.pointer_up(button, release_position);
                assert!(
                    release.motion.is_some(),
                    "missing release motion for {button:?}"
                );
                assert!(apply_viewport_release_motion(
                    &camera,
                    release,
                    &pending_ui_update,
                ));
                assert_ne!(camera.get(), before_release);
                assert!(flush_viewport_ui_update(&pending_ui_update, || {
                    notification_count.set(notification_count.get() + 1);
                }));
                assert_eq!(notification_count.get(), 2);
                assert!(!flush_viewport_ui_update(&pending_ui_update, || {
                    notification_count.set(notification_count.get() + 1);
                }));
            }
        }
    }

    #[test]
    fn persistent_viewport_gesture_survives_notification_redraw_for_all_drag_buttons() {
        for button in [
            SurfaceButton::Left,
            SurfaceButton::Middle,
            SurfaceButton::Right,
        ] {
            let pointer_state = Rc::new(RefCell::new(ViewportPointerState::default()));
            let pending_ui_update = Rc::new(Cell::new(false));
            let camera = Cell::new(viewport::CameraState::default());
            let notification_count = Cell::new(0);
            pointer_state
                .borrow_mut()
                .pointer_down(button, (10.0, 10.0));

            let first_motion = pointer_state
                .borrow_mut()
                .pointer_move(Some(button), (16.0, 14.0))
                .expect("first drag move should produce camera motion");
            apply_pointer_motion(&camera, first_motion, &pending_ui_update);
            assert!(flush_viewport_ui_update(&pending_ui_update, || {
                notification_count.set(notification_count.get() + 1);
            }));

            // A Workbench notification redraw recreates viewport_panel and its event
            // closures. Those closures must receive clones of the Workbench-owned Rc
            // values instead of allocating a fresh, default gesture state.
            let pointer_state_after_redraw = pointer_state.clone();
            let pending_ui_update_after_redraw = pending_ui_update.clone();
            assert!(Rc::ptr_eq(&pointer_state, &pointer_state_after_redraw));
            assert!(Rc::ptr_eq(
                &pending_ui_update,
                &pending_ui_update_after_redraw
            ));
            match button {
                SurfaceButton::Left => {
                    assert!(pointer_state_after_redraw.borrow().left_gesture.is_some())
                }
                SurfaceButton::Middle | SurfaceButton::Right => {
                    assert_eq!(pointer_state_after_redraw.borrow().pan_button, Some(button))
                }
                SurfaceButton::Other => unreachable!("only drag buttons are covered"),
            }

            let second_motion = pointer_state_after_redraw
                .borrow_mut()
                .pointer_move(Some(button), (20.0, 17.0))
                .expect("gesture state should continue after redraw");
            assert_eq!(
                second_motion,
                match button {
                    SurfaceButton::Left => ViewportPointerMotion::Orbit(4.0, 3.0),
                    SurfaceButton::Middle | SurfaceButton::Right => {
                        ViewportPointerMotion::Pan(4.0, 3.0)
                    }
                    SurfaceButton::Other => unreachable!("only drag buttons are covered"),
                }
            );
            apply_pointer_motion(&camera, second_motion, &pending_ui_update_after_redraw);
            assert!(flush_viewport_ui_update(
                &pending_ui_update_after_redraw,
                || {
                    notification_count.set(notification_count.get() + 1);
                }
            ));

            let release = pointer_state_after_redraw
                .borrow_mut()
                .pointer_up(button, (22.0, 18.0));
            assert_eq!(
                release.motion,
                Some(match button {
                    SurfaceButton::Left => ViewportPointerMotion::Orbit(2.0, 1.0),
                    SurfaceButton::Middle | SurfaceButton::Right => {
                        ViewportPointerMotion::Pan(2.0, 1.0)
                    }
                    SurfaceButton::Other => unreachable!("only drag buttons are covered"),
                })
            );
            assert!(apply_viewport_release_motion(
                &camera,
                release,
                &pending_ui_update_after_redraw,
            ));
            assert!(flush_viewport_ui_update(
                &pending_ui_update_after_redraw,
                || {
                    notification_count.set(notification_count.get() + 1);
                }
            ));
            assert_eq!(notification_count.get(), 3);
            assert!(!flush_viewport_ui_update(
                &pending_ui_update_after_redraw,
                || {
                    notification_count.set(notification_count.get() + 1);
                }
            ));

            let pointer_after_release = pointer_state_after_redraw.borrow();
            assert!(pointer_after_release.left_gesture.is_none());
            assert!(pointer_after_release.pan_button.is_none());
            assert!(pointer_after_release.last_position.is_none());
        }
    }

    #[test]
    fn cpu_pick_is_skipped_until_the_viewport_error_clears() {
        let picker_called = Cell::new(false);
        assert_eq!(
            pick_role_if_viewport_ready(true, || {
                picker_called.set(true);
                Some(DischargeRoleId::ResistiveLoad)
            }),
            None
        );
        assert!(!picker_called.get());

        assert_eq!(
            pick_role_if_viewport_ready(false, || {
                picker_called.set(true);
                Some(DischargeRoleId::ResistiveLoad)
            }),
            Some(DischargeRoleId::ResistiveLoad)
        );
        assert!(picker_called.get());
    }
}

#[derive(Clone)]
struct ProfileActionFocusControl {
    focus: FocusHandle,
    scroll_anchor: ScrollAnchor,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct RoleLinkAppearance {
    selected: bool,
    focused: bool,
}

const fn role_link_appearance(selected: bool, focused: bool) -> RoleLinkAppearance {
    RoleLinkAppearance { selected, focused }
}

fn scroll_library_anchor(anchor: &ScrollAnchor, window: &mut Window, cx: &mut Context<Workbench>) {
    anchor.scroll_to(window, cx);

    // ScrollAnchor updates the handle after the current frame was painted. Ask
    // GPUI to repaint once that offset has been applied so the scroll is visible.
    cx.on_next_frame(window, |_, _, cx| cx.notify());
}

fn scroll_hierarchy_anchor(
    anchor: &ScrollAnchor,
    window: &mut Window,
    cx: &mut Context<Workbench>,
) {
    anchor.scroll_to(window, cx);
    cx.on_next_frame(window, |_, _, cx| cx.notify());
}

fn scroll_wire_inspector_anchor(
    anchor: &ScrollAnchor,
    window: &mut Window,
    cx: &mut Context<Workbench>,
) {
    anchor.scroll_to(window, cx);
    cx.on_next_frame(window, |_, _, cx| cx.notify());
}

fn scroll_results_content_anchor(
    anchor: &ScrollAnchor,
    window: &mut Window,
    cx: &mut Context<Workbench>,
) {
    anchor.scroll_to(window, cx);
    cx.on_next_frame(window, |_, _, cx| cx.notify());
}

fn reveal_inspector_target_after_frame(
    target: WireInspectorScrollTarget,
    window: &mut Window,
    cx: &mut Context<Workbench>,
) {
    cx.on_next_frame(window, move |_, window, cx| {
        // The target may have appeared or moved when the pending decision was
        // rendered. GPUI drains callbacks before drawing, so request a frame
        // first and read the prepainted bounds on the following frame.
        cx.notify();
        cx.on_next_frame(window, move |_, _, cx| {
            let changed = target.scroll_editor_into_view();
            if changed {
                cx.notify();
            }
        });
    });
}

impl Workbench {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let hierarchy_scroll = ScrollHandle::new();
        let library_scroll = ScrollHandle::new();
        let inspector_scroll = ScrollHandle::new();
        let results_scroll = ScrollHandle::new();
        let results_chart_focus = std::array::from_fn(|index| {
            cx.focus_handle()
                .tab_index(RESULTS_CHART_TAB_INDICES[index])
                .tab_stop(true)
        });
        let results_chart_details_focus = std::array::from_fn(|index| {
            cx.focus_handle()
                .tab_index(RESULTS_CHART_DETAILS_TAB_INDICES[index])
                .tab_stop(true)
        });
        let results_chart_scroll_anchors: [ScrollAnchor; 3] =
            std::array::from_fn(|_| ScrollAnchor::for_handle(results_scroll.clone()));
        let results_sample_scroll_anchor = ScrollAnchor::for_handle(results_scroll.clone());
        let battery_scroll_targets: [BatteryScrollTarget; 4] =
            std::array::from_fn(|_| BatteryScrollTarget::for_handle(inspector_scroll.clone()));
        let wire_material_scroll_target =
            WireMaterialScrollTarget::for_handle(inspector_scroll.clone());
        let wire_inspector_scroll_anchors: [ScrollAnchor; 6] =
            std::array::from_fn(|_| ScrollAnchor::for_handle(inspector_scroll.clone()));
        let wire_inspector_scroll_targets: [WireInspectorScrollTarget; 6] =
            std::array::from_fn(|_| {
                WireInspectorScrollTarget::for_handle(inspector_scroll.clone())
            });
        let route_point_scroll_targets: [WireInspectorScrollTarget; 8] =
            std::array::from_fn(|_| {
                WireInspectorScrollTarget::for_handle(inspector_scroll.clone())
            });
        let route_draft_action_scroll_target =
            WireInspectorScrollTarget::for_handle(inspector_scroll.clone());
        let route_measurement_notice_scroll_target =
            WireInspectorScrollTarget::for_handle(inspector_scroll.clone());
        let library_role_scroll_anchors: [ScrollAnchor; 4] =
            std::array::from_fn(|_| ScrollAnchor::for_handle(library_scroll.clone()));
        let hierarchy_role_scroll_anchors: [ScrollAnchor; 4] =
            std::array::from_fn(|_| ScrollAnchor::for_handle(hierarchy_scroll.clone()));
        let library_profile_action_anchors: [ScrollAnchor; 4] =
            std::array::from_fn(|_| ScrollAnchor::for_handle(library_scroll.clone()));
        let library_profile_action_controls: [ProfileActionFocusControl; 4] =
            std::array::from_fn(|index| ProfileActionFocusControl {
                focus: cx
                    .focus_handle()
                    .tab_index(index as isize + 7)
                    .tab_stop(true),
                scroll_anchor: library_profile_action_anchors[index].clone(),
            });
        let viewport_fault = Arc::new(ViewportFaultInjector::from_environment());
        let model_result = demonstration_model();
        let workbench = match model_result {
            Ok(model) => Self {
                project_name: project_name(Some(&model)),
                project_path_input: "electrocad.json".to_owned(),
                project_saved_path: None,
                project_baseline_config: Some(model.config().clone()),
                project_baseline_geometry: None,
                project_baseline_name: Some(project_name(Some(&model))),
                project_error: None,
                project_notice: None,
                project_open_confirmation: false,
                project_open_canceled: false,
                project_picker_pending: false,
                project_path_expanded: false,
                project_name_edit: ProjectTextEditState::default(),
                project_path_edit: ProjectTextEditState::default(),
                left_sidebar_tab: LeftSidebarTab::Design,
                material_details_open: None,
                load_resistance_input: model.config().load_resistance.get().to_string(),
                battery_capacity_input: model.config().battery.capacity.get().to_string(),
                battery_resistance_input: model
                    .config()
                    .battery
                    .internal_resistance
                    .get()
                    .to_string(),
                battery_nominal_voltage_input: model
                    .config()
                    .battery
                    .nominal_voltage
                    .get()
                    .to_string(),
                battery_cutoff_voltage_input: model
                    .config()
                    .battery
                    .cutoff_voltage
                    .get()
                    .to_string(),
                wire_drafts: [
                    WireDraft::from_config(
                        model.config().conductors[0],
                        model.config().initial_wire_temperatures[0],
                    ),
                    WireDraft::from_config(
                        model.config().conductors[1],
                        model.config().initial_wire_temperatures[1],
                    ),
                ],
                route_point_draft: RoutePointDraft::default(),
                route_draft_navigation: RouteDraftNavigationGuard::default(),
                project_revision: 0,
                route_inspection_notice: None,
                route_measurement_target_input: "1".to_owned(),
                route_measurement_notice: None,
                ambient_temperature_input: model.config().ambient_temperature.get().to_string(),
                ambient_temperature_error: None,
                convection_input: model.config().convection_coefficient.get().to_string(),
                convection_error: None,
                model: Some(model),
                project_geometry: None,
                component_ids: ProjectComponentIds::fixed_model_defaults(),
                model_error: None,
                selected: Rc::new(Cell::new(DischargeRoleId::Battery)),
                viewport_pending_role: Rc::new(Cell::new(None)),
                camera: Rc::new(Cell::new(viewport::CameraState::default())),
                viewport_pointer_state: Rc::new(RefCell::new(ViewportPointerState::default())),
                viewport_pending_ui_update: Rc::new(Cell::new(false)),
                viewport_canvas_bounds: Rc::new(Cell::new(None)),
                view_controls_expanded: false,
                viewport_scene: viewport::shared(),
                viewport_error: Arc::new(std::sync::Mutex::new(None)),
                observed_viewport_error: None,
                viewport_fault: viewport_fault.clone(),
                root_focus: cx.focus_handle(),
                command_palette_focus: cx
                    .focus_handle()
                    .tab_index(COMMAND_PALETTE_FIELD_TAB_INDEX)
                    .tab_stop(true),
                command_palette_button_focus: cx
                    .focus_handle()
                    .tab_index(COMMAND_PALETTE_BUTTON_TAB_INDEX)
                    .tab_stop(true),
                command_palette_return_focus: None,
                command_palette_open: false,
                command_palette_query: String::new(),
                command_palette_selected: 0,
                project_name_focus: cx
                    .focus_handle()
                    .tab_index(project_text_field_tab_index(ProjectTextField::Name))
                    .tab_stop(true),
                project_path_focus: cx
                    .focus_handle()
                    .tab_index(project_text_field_tab_index(ProjectTextField::Path))
                    .tab_stop(true),
                project_save_focus: cx
                    .focus_handle()
                    .tab_index(project_action_tab_index(ProjectAction::Save))
                    .tab_stop(true),
                project_save_as_focus: cx
                    .focus_handle()
                    .tab_index(project_action_tab_index(ProjectAction::SaveAs))
                    .tab_stop(true),
                project_open_focus: cx
                    .focus_handle()
                    .tab_index(project_action_tab_index(ProjectAction::Open))
                    .tab_stop(true),
                project_path_toggle_focus: cx
                    .focus_handle()
                    .tab_index(project_action_tab_index(ProjectAction::TogglePath))
                    .tab_stop(true),
                project_replace_focus: cx
                    .focus_handle()
                    .tab_index(project_action_tab_index(ProjectAction::Replace))
                    .tab_stop(true),
                project_keep_focus: cx
                    .focus_handle()
                    .tab_index(project_action_tab_index(ProjectAction::Keep))
                    .tab_stop(true),
                properties_scroll_up_focus: cx
                    .focus_handle()
                    .tab_index(PROPERTIES_SCROLL_UP_TAB_INDEX)
                    .tab_stop(true),
                properties_scroll_down_focus: cx
                    .focus_handle()
                    .tab_index(PROPERTIES_SCROLL_DOWN_TAB_INDEX)
                    .tab_stop(true),
                hierarchy_focus: std::array::from_fn(|index| {
                    cx.focus_handle()
                        .tab_index(index as isize + 3)
                        .tab_stop(true)
                }),
                hierarchy_role_scroll_anchors,
                keyboard_focused_hierarchy_role: None,
                last_window_size: None,
                library_profile_action_controls,
                library_role_scroll_anchors,
                library_copy_feedback: None,
                design_tab_focus: cx.focus_handle().tab_index(1).tab_stop(true),
                library_tab_focus: cx.focus_handle().tab_index(2).tab_stop(true),
                hierarchy_scroll,
                library_scroll,
                inspector_scroll,
                battery_scroll_targets: battery_scroll_targets.clone(),
                wire_material_scroll_target: wire_material_scroll_target.clone(),
                wire_inspector_scroll_anchors,
                wire_inspector_scroll_targets: wire_inspector_scroll_targets.clone(),
                route_point_scroll_targets: route_point_scroll_targets.clone(),
                route_draft_action_scroll_target: route_draft_action_scroll_target.clone(),
                route_measurement_notice_scroll_target: route_measurement_notice_scroll_target
                    .clone(),
                fit_focus: cx.focus_handle().tab_index(11).tab_stop(true),
                reset_focus: cx.focus_handle().tab_index(12).tab_stop(true),
                view_controls_toggle_focus: cx
                    .focus_handle()
                    .tab_index(VIEW_CONTROLS_TOGGLE_TAB_INDEX)
                    .tab_stop(true),
                gizmo_focus: std::array::from_fn(|index| {
                    cx.focus_handle()
                        .tab_index(index as isize + VIEW_SNAP_FIRST_TAB_INDEX)
                        .tab_stop(true)
                }),
                run_focus: cx
                    .focus_handle()
                    .tab_index(FIRST_RUN_ACTION_TAB_INDEX)
                    .tab_stop(true),
                target_focus: cx
                    .focus_handle()
                    .tab_index(TARGET_TIME_TAB_INDEX)
                    .tab_stop(true),
                run_until_focus: cx.focus_handle().tab_index(22).tab_stop(true),
                pause_focus: cx.focus_handle().tab_index(23).tab_stop(true),
                resume_focus: cx.focus_handle().tab_index(24).tab_stop(true),
                single_step_focus: cx.focus_handle().tab_index(25).tab_stop(true),
                cancel_focus: cx.focus_handle().tab_index(26).tab_stop(true),
                load_resistance_focus: cx
                    .focus_handle()
                    .tab_index(LOAD_RESISTANCE_TAB_INDEX)
                    .tab_stop(true),
                load_apply_focus: cx
                    .focus_handle()
                    .tab_index(LOAD_RESISTANCE_APPLY_TAB_INDEX)
                    .tab_stop(true),
                load_resistance_error: None,
                battery_capacity_focus: cx.focus_handle().tab_index(43).tab_stop(true),
                battery_capacity_apply_focus: cx.focus_handle().tab_index(44).tab_stop(true),
                battery_capacity_error: None,
                battery_resistance_focus: cx.focus_handle().tab_index(45).tab_stop(true),
                battery_resistance_apply_focus: cx.focus_handle().tab_index(46).tab_stop(true),
                battery_resistance_error: None,
                battery_nominal_voltage_focus: cx.focus_handle().tab_index(47).tab_stop(true),
                battery_nominal_voltage_apply_focus: cx.focus_handle().tab_index(48).tab_stop(true),
                battery_nominal_voltage_error: None,
                battery_cutoff_voltage_focus: cx.focus_handle().tab_index(49).tab_stop(true),
                battery_cutoff_voltage_apply_focus: cx.focus_handle().tab_index(50).tab_stop(true),
                battery_cutoff_voltage_error: None,
                wire_copper_focus: cx.focus_handle().tab_index(51).tab_stop(true),
                wire_aluminum_focus: cx.focus_handle().tab_index(52).tab_stop(true),
                wire_awg_focus: cx.focus_handle().tab_index(53).tab_stop(true),
                wire_awg_apply_focus: cx.focus_handle().tab_index(54).tab_stop(true),
                wire_length_focus: cx.focus_handle().tab_index(55).tab_stop(true),
                wire_length_apply_focus: cx.focus_handle().tab_index(56).tab_stop(true),
                wire_initial_temperature_focus: cx.focus_handle().tab_index(57).tab_stop(true),
                wire_initial_temperature_apply_focus: cx
                    .focus_handle()
                    .tab_index(58)
                    .tab_stop(true),
                wire_ambient_temperature_focus: cx.focus_handle().tab_index(59).tab_stop(true),
                wire_ambient_temperature_apply_focus: cx
                    .focus_handle()
                    .tab_index(60)
                    .tab_stop(true),
                wire_convection_focus: cx.focus_handle().tab_index(61).tab_stop(true),
                wire_convection_apply_focus: cx.focus_handle().tab_index(62).tab_stop(true),
                route_point_number_focus: cx
                    .focus_handle()
                    .tab_index(ROUTE_POINT_INDEX_INPUT_TAB_INDEX)
                    .tab_stop(true),
                route_point_go_focus: cx
                    .focus_handle()
                    .tab_index(ROUTE_POINT_GO_TAB_INDEX)
                    .tab_stop(true),
                route_point_previous_focus: cx
                    .focus_handle()
                    .tab_index(ROUTE_POINT_PREVIOUS_TAB_INDEX)
                    .tab_stop(true),
                route_point_next_focus: cx
                    .focus_handle()
                    .tab_index(ROUTE_POINT_NEXT_TAB_INDEX)
                    .tab_stop(true),
                route_point_coordinate_focus: std::array::from_fn(|index| {
                    cx.focus_handle()
                        .tab_index(ROUTE_POINT_COORDINATE_TAB_INDICES[index])
                        .tab_stop(true)
                }),
                route_point_apply_focus: cx
                    .focus_handle()
                    .tab_index(ROUTE_POINT_APPLY_TAB_INDEX)
                    .tab_stop(true),
                route_draft_action_focus: cx
                    .focus_handle()
                    .tab_index(ROUTE_POINT_DRAFT_ACTION_TAB_INDEX)
                    .tab_stop(true),
                route_draft_keep_focus: cx
                    .focus_handle()
                    .tab_index(ROUTE_POINT_KEEP_EDITING_TAB_INDEX)
                    .tab_stop(true),
                route_point_focus_point_focus: cx
                    .focus_handle()
                    .tab_index(ROUTE_POINT_FOCUS_BUTTON_TAB_INDEX)
                    .tab_stop(true),
                route_point_inspect_local_focus: cx
                    .focus_handle()
                    .tab_index(ROUTE_POINT_INSPECT_LOCAL_TAB_INDEX)
                    .tab_stop(true),
                route_point_return_to_editor_focus: cx
                    .focus_handle()
                    .tab_index(ROUTE_POINT_RETURN_TO_EDITOR_TAB_INDEX)
                    .tab_stop(true),
                route_measurement_target_focus: cx
                    .focus_handle()
                    .tab_index(ROUTE_MEASUREMENT_TARGET_TAB_INDEX)
                    .tab_stop(true),
                route_measurement_run_focus: cx
                    .focus_handle()
                    .tab_index(ROUTE_MEASUREMENT_RUN_TAB_INDEX)
                    .tab_stop(true),
                run_counter: 0,
                visible_run_id: None,
                worker_generation: 0,
                run_until_focus_recovery: None,
                worker_command: None,
                run_start_live_announcement: None,
                terminal_live_announcement: None,
                run: DeliveredRun {
                    status: "Ready · 1 s fixed steps · 1 h run".to_owned(),
                    ..Default::default()
                },
                target_time_input: "3600".to_owned(),
                show_results: false,
                absolute_tolerance_input: String::new(),
                relative_tolerance_input: String::new(),
                tolerance_applied: false,
                absolute_tolerance_focus: cx
                    .focus_handle()
                    .tab_index(tolerance_field_tab_index(ToleranceField::Absolute))
                    .tab_stop(true),
                relative_tolerance_focus: cx
                    .focus_handle()
                    .tab_index(tolerance_field_tab_index(ToleranceField::Relative))
                    .tab_stop(true),
                assess_tolerance_focus: cx
                    .focus_handle()
                    .tab_index(ASSESS_ENERGY_TOLERANCE_TAB_INDEX)
                    .tab_stop(true),
                viewport_tab_focus: cx
                    .focus_handle()
                    .tab_index(view_tab_index(false))
                    .tab_stop(true),
                results_tab_focus: cx
                    .focus_handle()
                    .tab_index(view_tab_index(true))
                    .tab_stop(true),
                results_scroll: results_scroll.clone(),
                results_chart_focus: results_chart_focus.clone(),
                results_chart_details_focus: results_chart_details_focus.clone(),
                results_chart_scroll_anchors: results_chart_scroll_anchors.clone(),
                results_chart_details_open: [false; 3],
                results_sample_scroll_anchor: results_sample_scroll_anchor.clone(),
                results_previous_sample_focus: cx
                    .focus_handle()
                    .tab_index(RESULTS_PREVIOUS_SAMPLE_TAB_INDEX)
                    .tab_stop(true),
                results_next_sample_focus: cx
                    .focus_handle()
                    .tab_index(RESULTS_NEXT_SAMPLE_TAB_INDEX)
                    .tab_stop(false),
                results_sample_details_focus: cx
                    .focus_handle()
                    .tab_index(RESULTS_SAMPLE_DETAILS_TAB_INDEX)
                    .tab_stop(true),
                results_sample_details_open: false,
                selected_result_sample: 0,
            },
            Err(error) => Self {
                project_name: "Discharge bench".to_owned(),
                project_path_input: "electrocad.json".to_owned(),
                project_saved_path: None,
                project_baseline_config: None,
                project_baseline_geometry: None,
                project_baseline_name: None,
                project_error: None,
                project_notice: None,
                project_open_confirmation: false,
                project_open_canceled: false,
                project_picker_pending: false,
                project_path_expanded: false,
                project_name_edit: ProjectTextEditState::default(),
                project_path_edit: ProjectTextEditState::default(),
                left_sidebar_tab: LeftSidebarTab::Design,
                material_details_open: None,
                load_resistance_input: String::new(),
                battery_capacity_input: String::new(),
                battery_resistance_input: String::new(),
                battery_nominal_voltage_input: String::new(),
                battery_cutoff_voltage_input: String::new(),
                wire_drafts: [WireDraft::default(), WireDraft::default()],
                route_point_draft: RoutePointDraft::default(),
                route_draft_navigation: RouteDraftNavigationGuard::default(),
                project_revision: 0,
                route_inspection_notice: None,
                route_measurement_target_input: "1".to_owned(),
                route_measurement_notice: None,
                ambient_temperature_input: String::new(),
                ambient_temperature_error: None,
                convection_input: String::new(),
                convection_error: None,
                model: None,
                project_geometry: None,
                component_ids: ProjectComponentIds::fixed_model_defaults(),
                model_error: Some(error.to_string()),
                selected: Rc::new(Cell::new(DischargeRoleId::Battery)),
                viewport_pending_role: Rc::new(Cell::new(None)),
                camera: Rc::new(Cell::new(viewport::CameraState::default())),
                viewport_pointer_state: Rc::new(RefCell::new(ViewportPointerState::default())),
                viewport_pending_ui_update: Rc::new(Cell::new(false)),
                viewport_canvas_bounds: Rc::new(Cell::new(None)),
                view_controls_expanded: false,
                viewport_scene: viewport::shared(),
                viewport_error: Arc::new(std::sync::Mutex::new(None)),
                observed_viewport_error: None,
                viewport_fault,
                root_focus: cx.focus_handle(),
                command_palette_focus: cx
                    .focus_handle()
                    .tab_index(COMMAND_PALETTE_FIELD_TAB_INDEX)
                    .tab_stop(true),
                command_palette_button_focus: cx
                    .focus_handle()
                    .tab_index(COMMAND_PALETTE_BUTTON_TAB_INDEX)
                    .tab_stop(true),
                command_palette_return_focus: None,
                command_palette_open: false,
                command_palette_query: String::new(),
                command_palette_selected: 0,
                project_name_focus: cx
                    .focus_handle()
                    .tab_index(project_text_field_tab_index(ProjectTextField::Name))
                    .tab_stop(true),
                project_path_focus: cx
                    .focus_handle()
                    .tab_index(project_text_field_tab_index(ProjectTextField::Path))
                    .tab_stop(true),
                project_save_focus: cx
                    .focus_handle()
                    .tab_index(project_action_tab_index(ProjectAction::Save))
                    .tab_stop(true),
                project_save_as_focus: cx
                    .focus_handle()
                    .tab_index(project_action_tab_index(ProjectAction::SaveAs))
                    .tab_stop(true),
                project_open_focus: cx
                    .focus_handle()
                    .tab_index(project_action_tab_index(ProjectAction::Open))
                    .tab_stop(true),
                project_path_toggle_focus: cx
                    .focus_handle()
                    .tab_index(project_action_tab_index(ProjectAction::TogglePath))
                    .tab_stop(true),
                project_replace_focus: cx
                    .focus_handle()
                    .tab_index(project_action_tab_index(ProjectAction::Replace))
                    .tab_stop(true),
                project_keep_focus: cx
                    .focus_handle()
                    .tab_index(project_action_tab_index(ProjectAction::Keep))
                    .tab_stop(true),
                properties_scroll_up_focus: cx
                    .focus_handle()
                    .tab_index(PROPERTIES_SCROLL_UP_TAB_INDEX)
                    .tab_stop(true),
                properties_scroll_down_focus: cx
                    .focus_handle()
                    .tab_index(PROPERTIES_SCROLL_DOWN_TAB_INDEX)
                    .tab_stop(true),
                hierarchy_focus: std::array::from_fn(|index| {
                    cx.focus_handle()
                        .tab_index(index as isize + 3)
                        .tab_stop(true)
                }),
                hierarchy_role_scroll_anchors,
                keyboard_focused_hierarchy_role: None,
                last_window_size: None,
                library_profile_action_controls,
                library_role_scroll_anchors,
                library_copy_feedback: None,
                design_tab_focus: cx.focus_handle().tab_index(1).tab_stop(true),
                library_tab_focus: cx.focus_handle().tab_index(2).tab_stop(true),
                hierarchy_scroll,
                library_scroll,
                inspector_scroll,
                battery_scroll_targets,
                wire_material_scroll_target,
                wire_inspector_scroll_anchors,
                wire_inspector_scroll_targets,
                route_point_scroll_targets,
                route_draft_action_scroll_target,
                route_measurement_notice_scroll_target,
                fit_focus: cx.focus_handle().tab_index(11).tab_stop(true),
                reset_focus: cx.focus_handle().tab_index(12).tab_stop(true),
                view_controls_toggle_focus: cx
                    .focus_handle()
                    .tab_index(VIEW_CONTROLS_TOGGLE_TAB_INDEX)
                    .tab_stop(true),
                gizmo_focus: std::array::from_fn(|index| {
                    cx.focus_handle()
                        .tab_index(index as isize + VIEW_SNAP_FIRST_TAB_INDEX)
                        .tab_stop(true)
                }),
                run_focus: cx
                    .focus_handle()
                    .tab_index(FIRST_RUN_ACTION_TAB_INDEX)
                    .tab_stop(true),
                target_focus: cx
                    .focus_handle()
                    .tab_index(TARGET_TIME_TAB_INDEX)
                    .tab_stop(true),
                run_until_focus: cx.focus_handle().tab_index(22).tab_stop(true),
                pause_focus: cx.focus_handle().tab_index(23).tab_stop(true),
                resume_focus: cx.focus_handle().tab_index(24).tab_stop(true),
                single_step_focus: cx.focus_handle().tab_index(25).tab_stop(true),
                cancel_focus: cx.focus_handle().tab_index(26).tab_stop(true),
                load_resistance_focus: cx
                    .focus_handle()
                    .tab_index(LOAD_RESISTANCE_TAB_INDEX)
                    .tab_stop(true),
                load_apply_focus: cx
                    .focus_handle()
                    .tab_index(LOAD_RESISTANCE_APPLY_TAB_INDEX)
                    .tab_stop(true),
                load_resistance_error: None,
                battery_capacity_focus: cx.focus_handle().tab_index(43).tab_stop(true),
                battery_capacity_apply_focus: cx.focus_handle().tab_index(44).tab_stop(true),
                battery_capacity_error: None,
                battery_resistance_focus: cx.focus_handle().tab_index(45).tab_stop(true),
                battery_resistance_apply_focus: cx.focus_handle().tab_index(46).tab_stop(true),
                battery_resistance_error: None,
                battery_nominal_voltage_focus: cx.focus_handle().tab_index(47).tab_stop(true),
                battery_nominal_voltage_apply_focus: cx.focus_handle().tab_index(48).tab_stop(true),
                battery_nominal_voltage_error: None,
                battery_cutoff_voltage_focus: cx.focus_handle().tab_index(49).tab_stop(true),
                battery_cutoff_voltage_apply_focus: cx.focus_handle().tab_index(50).tab_stop(true),
                battery_cutoff_voltage_error: None,
                wire_copper_focus: cx.focus_handle().tab_index(51).tab_stop(true),
                wire_aluminum_focus: cx.focus_handle().tab_index(52).tab_stop(true),
                wire_awg_focus: cx.focus_handle().tab_index(53).tab_stop(true),
                wire_awg_apply_focus: cx.focus_handle().tab_index(54).tab_stop(true),
                wire_length_focus: cx.focus_handle().tab_index(55).tab_stop(true),
                wire_length_apply_focus: cx.focus_handle().tab_index(56).tab_stop(true),
                wire_initial_temperature_focus: cx.focus_handle().tab_index(57).tab_stop(true),
                wire_initial_temperature_apply_focus: cx
                    .focus_handle()
                    .tab_index(58)
                    .tab_stop(true),
                wire_ambient_temperature_focus: cx.focus_handle().tab_index(59).tab_stop(true),
                wire_ambient_temperature_apply_focus: cx
                    .focus_handle()
                    .tab_index(60)
                    .tab_stop(true),
                wire_convection_focus: cx.focus_handle().tab_index(61).tab_stop(true),
                wire_convection_apply_focus: cx.focus_handle().tab_index(62).tab_stop(true),
                route_point_number_focus: cx
                    .focus_handle()
                    .tab_index(ROUTE_POINT_INDEX_INPUT_TAB_INDEX)
                    .tab_stop(true),
                route_point_go_focus: cx
                    .focus_handle()
                    .tab_index(ROUTE_POINT_GO_TAB_INDEX)
                    .tab_stop(true),
                route_point_previous_focus: cx
                    .focus_handle()
                    .tab_index(ROUTE_POINT_PREVIOUS_TAB_INDEX)
                    .tab_stop(true),
                route_point_next_focus: cx
                    .focus_handle()
                    .tab_index(ROUTE_POINT_NEXT_TAB_INDEX)
                    .tab_stop(true),
                route_point_coordinate_focus: std::array::from_fn(|index| {
                    cx.focus_handle()
                        .tab_index(ROUTE_POINT_COORDINATE_TAB_INDICES[index])
                        .tab_stop(true)
                }),
                route_point_apply_focus: cx
                    .focus_handle()
                    .tab_index(ROUTE_POINT_APPLY_TAB_INDEX)
                    .tab_stop(true),
                route_draft_action_focus: cx
                    .focus_handle()
                    .tab_index(ROUTE_POINT_DRAFT_ACTION_TAB_INDEX)
                    .tab_stop(true),
                route_draft_keep_focus: cx
                    .focus_handle()
                    .tab_index(ROUTE_POINT_KEEP_EDITING_TAB_INDEX)
                    .tab_stop(true),
                route_point_focus_point_focus: cx
                    .focus_handle()
                    .tab_index(ROUTE_POINT_FOCUS_BUTTON_TAB_INDEX)
                    .tab_stop(true),
                route_point_inspect_local_focus: cx
                    .focus_handle()
                    .tab_index(ROUTE_POINT_INSPECT_LOCAL_TAB_INDEX)
                    .tab_stop(true),
                route_point_return_to_editor_focus: cx
                    .focus_handle()
                    .tab_index(ROUTE_POINT_RETURN_TO_EDITOR_TAB_INDEX)
                    .tab_stop(true),
                route_measurement_target_focus: cx
                    .focus_handle()
                    .tab_index(ROUTE_MEASUREMENT_TARGET_TAB_INDEX)
                    .tab_stop(true),
                route_measurement_run_focus: cx
                    .focus_handle()
                    .tab_index(ROUTE_MEASUREMENT_RUN_TAB_INDEX)
                    .tab_stop(true),
                run_counter: 0,
                visible_run_id: None,
                worker_generation: 0,
                run_until_focus_recovery: None,
                worker_command: None,
                run_start_live_announcement: None,
                terminal_live_announcement: None,
                run: DeliveredRun {
                    status: "Example model could not be created".to_owned(),
                    ..Default::default()
                },
                target_time_input: "3600".to_owned(),
                show_results: false,
                absolute_tolerance_input: String::new(),
                relative_tolerance_input: String::new(),
                tolerance_applied: false,
                absolute_tolerance_focus: cx
                    .focus_handle()
                    .tab_index(tolerance_field_tab_index(ToleranceField::Absolute))
                    .tab_stop(true),
                relative_tolerance_focus: cx
                    .focus_handle()
                    .tab_index(tolerance_field_tab_index(ToleranceField::Relative))
                    .tab_stop(true),
                assess_tolerance_focus: cx
                    .focus_handle()
                    .tab_index(ASSESS_ENERGY_TOLERANCE_TAB_INDEX)
                    .tab_stop(true),
                viewport_tab_focus: cx
                    .focus_handle()
                    .tab_index(view_tab_index(false))
                    .tab_stop(true),
                results_tab_focus: cx
                    .focus_handle()
                    .tab_index(view_tab_index(true))
                    .tab_stop(true),
                results_scroll,
                results_chart_focus,
                results_chart_details_focus,
                results_chart_scroll_anchors,
                results_chart_details_open: [false; 3],
                results_sample_scroll_anchor,
                results_previous_sample_focus: cx
                    .focus_handle()
                    .tab_index(RESULTS_PREVIOUS_SAMPLE_TAB_INDEX)
                    .tab_stop(true),
                results_next_sample_focus: cx
                    .focus_handle()
                    .tab_index(RESULTS_NEXT_SAMPLE_TAB_INDEX)
                    .tab_stop(false),
                results_sample_details_focus: cx
                    .focus_handle()
                    .tab_index(RESULTS_SAMPLE_DETAILS_TAB_INDEX)
                    .tab_stop(true),
                results_sample_details_open: false,
                selected_result_sample: 0,
            },
        };

        for (focus, target) in [
            (
                &workbench.absolute_tolerance_focus,
                ResultsFocusStop::AbsoluteTolerance,
            ),
            (
                &workbench.relative_tolerance_focus,
                ResultsFocusStop::RelativeTolerance,
            ),
            (
                &workbench.assess_tolerance_focus,
                ResultsFocusStop::ApplyTolerance,
            ),
        ] {
            cx.on_focus(focus, window, move |this, _, cx| {
                if let Some(edge) = results_focus_reveal_edge_on_focus(this.show_results, target) {
                    this.scroll_results_to_edge(edge, cx);
                }
            })
            .detach();
        }

        for focus in [
            &workbench.results_previous_sample_focus,
            &workbench.results_next_sample_focus,
        ] {
            cx.on_focus(focus, window, move |this, window, cx| {
                if this.show_results {
                    scroll_results_content_anchor(&this.results_sample_scroll_anchor, window, cx);
                }
            })
            .detach();
        }

        for (focus, anchor) in workbench
            .results_chart_focus
            .iter()
            .zip(workbench.results_chart_scroll_anchors.iter())
        {
            let focus = focus.clone();
            let anchor = anchor.clone();
            cx.on_focus(&focus, window, move |this, window, cx| {
                if this.show_results {
                    scroll_results_content_anchor(&anchor, window, cx);
                }
            })
            .detach();
        }

        for (focus, anchor) in workbench
            .results_chart_details_focus
            .iter()
            .zip(workbench.results_chart_scroll_anchors.iter())
        {
            let focus = focus.clone();
            let anchor = anchor.clone();
            cx.on_focus(&focus, window, move |this, window, cx| {
                if this.show_results {
                    scroll_results_content_anchor(&anchor, window, cx);
                }
            })
            .detach();
        }

        // gpu_canvas's draw callback has no GPUI entity context. Poll its tiny
        // error slot and notify only when the visible error state changes.
        let monitor = cx.spawn(async move |this, cx| loop {
            cx.background_executor()
                .timer(Duration::from_millis(100))
                .await;
            let result = this.update(cx, |view, cx| {
                let current = view.viewport_error.lock().unwrap().clone();
                if current != view.observed_viewport_error {
                    if let Some(message) = &current {
                        eprintln!("[viewport] {message}");
                        view.viewport_pointer_state.borrow_mut().cancel_all();
                        #[cfg(debug_assertions)]
                        if let Some(viewport) = view.viewport_scene.borrow_mut().as_mut() {
                            viewport.end_frame_diagnostics_interaction();
                        }
                    } else if view.observed_viewport_error.is_some() {
                        eprintln!("[viewport] recovered after a successful draw");
                    }
                    view.observed_viewport_error = current;
                    cx.notify();
                    #[cfg(debug_assertions)]
                    if view.viewport_fault.awaiting_error_observation() {
                        view.viewport_fault.acknowledge_error_observation();
                    }
                }
                #[cfg(debug_assertions)]
                if view.viewport_fault.take_expired_hold_notification() {
                    // GPUI does not continuously draw idle windows. Wake one frame
                    // after the debug-only fault hold expires so the injected
                    // one-shot failure can recover without unrelated user input.
                    cx.notify();
                }
            });
            if result.is_err() {
                break;
            }
        });
        monitor.detach();

        window.focus(&workbench.hierarchy_focus[0], cx);
        workbench
    }

    fn project_is_dirty(&self) -> bool {
        project_design_is_dirty(
            self.model.as_ref(),
            self.project_geometry.as_ref(),
            &self.project_name,
            self.project_baseline_config.as_ref(),
            self.project_baseline_geometry.as_ref(),
            self.project_baseline_name.as_deref(),
        )
    }

    fn palette_unavailable_reason(&self, command: PaletteCommand) -> Option<String> {
        if self.project_picker_pending
            && matches!(
                command,
                PaletteCommand::SaveProject
                    | PaletteCommand::SaveProjectAs
                    | PaletteCommand::OpenProject
            )
        {
            return Some("Unavailable while a project file picker is open".to_owned());
        }
        let current_time_s = self
            .run
            .session
            .as_ref()
            .map_or(0.0, |session| session.state.time().get());
        let session = self.run.session.as_ref();
        let target_error = (command == PaletteCommand::RunUntil)
            .then(|| parse_absolute_target(&self.target_time_input, current_time_s).err())
            .flatten();
        palette_command_unavailable_reason(
            command,
            self.model.is_some(),
            self.worker_command.as_deref().map(WorkerCommand::pending),
            session.is_some(),
            session
                .and_then(|session| session.state.stop_event())
                .is_some(),
            session.is_some_and(RunSession::target_complete),
            target_error,
        )
    }

    fn open_command_palette(
        &mut self,
        return_focus: FocusHandle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.keyboard_focused_hierarchy_role = None;
        self.command_palette_return_focus = Some(return_focus);
        self.command_palette_open = true;
        self.command_palette_query.clear();
        self.command_palette_selected = 0;
        window.focus(&self.command_palette_focus, cx);
        cx.notify();
    }

    fn reveal_library_target_on_tab(
        &self,
        stop: LibraryFocusStop,
        reverse: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.left_sidebar_tab != LeftSidebarTab::Library {
            return;
        }

        let Some(target) = library_focus_target_after_tab(stop, reverse) else {
            return;
        };
        match target {
            LibraryFocusStop::Tab => {}
            LibraryFocusStop::RoleLink(index) => {
                if let Some(anchor) = self.library_role_scroll_anchors.get(index) {
                    scroll_library_anchor(anchor, window, cx);
                }
            }
            LibraryFocusStop::ProfileAction(index) => {
                if let Some(control) = self.library_profile_action_controls.get(index) {
                    scroll_library_anchor(&control.scroll_anchor, window, cx);
                }
            }
        }
    }

    fn reveal_hierarchy_target(
        &self,
        role: DischargeRoleId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.left_sidebar_tab != LeftSidebarTab::Design {
            return;
        }
        if let Some(anchor) = self.hierarchy_role_scroll_anchors.get(role.order_index()) {
            scroll_hierarchy_anchor(anchor, window, cx);
        }
    }

    fn scroll_hierarchy_by(&mut self, direction: HierarchyScrollDirection, cx: &mut Context<Self>) {
        let current = self.hierarchy_scroll.offset();
        let next_y = hierarchy_scroll_offset_after_step(
            current.y,
            self.hierarchy_scroll.max_offset().y,
            direction,
        );
        if next_y == current.y {
            return;
        }
        self.hierarchy_scroll.set_offset(point(current.x, next_y));
        cx.notify();
    }

    fn scroll_properties_by(
        &mut self,
        direction: PropertiesScrollDirection,
        cx: &mut Context<Self>,
    ) {
        let current = self.inspector_scroll.offset();
        let next_y = properties_scroll_offset_after_step(
            current.y,
            self.inspector_scroll.max_offset().y,
            direction,
        );
        if next_y == current.y {
            return;
        }
        self.inspector_scroll.set_offset(point(current.x, next_y));
        cx.notify();
    }

    fn scroll_results_by(&mut self, direction: ResultsScrollDirection, cx: &mut Context<Self>) {
        let current = self.results_scroll.offset();
        let next_y = results_scroll_offset_after_step(
            current.y,
            self.results_scroll.max_offset().y,
            direction,
        );
        if next_y == current.y {
            return;
        }
        self.results_scroll.set_offset(point(current.x, next_y));
        cx.notify();
    }

    fn scroll_results_to_edge(&mut self, edge: ResultsScrollEdge, cx: &mut Context<Self>) {
        let current = self.results_scroll.offset();
        let next_y = results_scroll_edge_offset(self.results_scroll.max_offset().y, edge);
        if next_y == current.y {
            return;
        }
        self.results_scroll.set_offset(point(current.x, next_y));
        cx.notify();
    }

    fn move_result_sample(&mut self, direction: ResultSampleDirection, cx: &mut Context<Self>) {
        let report_count = self
            .run
            .result
            .as_ref()
            .map_or(0, |result| result.reports.len());
        let Some((next_index, details_open)) = result_sample_navigation_transition(
            self.selected_result_sample,
            report_count,
            direction,
        ) else {
            return;
        };
        self.selected_result_sample = next_index;
        self.results_sample_details_open = details_open;
        cx.notify();
    }

    fn move_result_sample_with_focus_recovery(
        &mut self,
        direction: ResultSampleDirection,
        activated_focus: &FocusHandle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let report_count = self
            .run
            .result
            .as_ref()
            .map_or(0, |result| result.reports.len());
        let focus_target = result_sample_focus_target_after_navigation(
            self.selected_result_sample,
            report_count,
            direction,
            activated_focus.is_focused(window),
        );

        self.move_result_sample(direction, cx);

        match focus_target {
            Some(ResultSampleDirection::Previous) => {
                self.results_previous_sample_focus.focus(window, cx);
            }
            Some(ResultSampleDirection::Next) => {
                self.results_next_sample_focus.focus(window, cx);
            }
            None => {}
        }
    }

    fn toggle_results_sample_details(&mut self, cx: &mut Context<Self>) -> bool {
        self.results_sample_details_open =
            toggle_result_sample_details_state(self.results_sample_details_open);
        cx.notify();
        self.results_sample_details_open
    }

    fn toggle_results_chart_details(&mut self, index: usize, cx: &mut Context<Self>) -> bool {
        let Some(is_open) = self.results_chart_details_open.get_mut(index) else {
            return false;
        };
        *is_open = !*is_open;
        cx.notify();
        *is_open
    }

    fn cancel_action_available(&self) -> bool {
        cancel_action_unavailable_reason(
            self.worker_command.as_deref().map(WorkerCommand::pending),
            self.run.session.is_some(),
            self.run
                .session
                .as_ref()
                .is_some_and(|session| session.state.stop_event().is_some()),
            self.run
                .session
                .as_ref()
                .is_some_and(RunSession::target_complete),
        )
        .is_none()
    }

    fn focus_properties_target(
        &self,
        target: PropertiesFocusTarget,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let focus = match target {
            PropertiesFocusTarget::Commands => &self.command_palette_button_focus,
            PropertiesFocusTarget::Up => &self.properties_scroll_up_focus,
            PropertiesFocusTarget::Down => &self.properties_scroll_down_focus,
            PropertiesFocusTarget::Fit => &self.fit_focus,
        };
        window.focus(focus, cx);
    }

    fn properties_focus_target_after_tab(
        &self,
        current: PropertiesFocusTarget,
        reverse: bool,
    ) -> Option<PropertiesFocusTarget> {
        let offset = self.inspector_scroll.offset().y;
        let max_offset = self.inspector_scroll.max_offset().y;
        properties_focus_target_after_tab(
            current,
            reverse,
            properties_scroll_can_step(offset, max_offset, PropertiesScrollDirection::Up),
            properties_scroll_can_step(offset, max_offset, PropertiesScrollDirection::Down),
        )
    }

    fn reveal_selected_hierarchy_role_after_frame(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let anchor = self.hierarchy_role_scroll_anchors[self.selected.get().order_index()].clone();
        cx.on_next_frame(window, move |_, window, cx| {
            scroll_hierarchy_anchor(&anchor, window, cx);
        });
    }

    fn reveal_focused_wire_material_after_frame(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.left_sidebar_tab != LeftSidebarTab::Design
            || self.selected.get().conductor_index().is_none()
        {
            return;
        }
        let material = if self.wire_copper_focus.is_focused(window) {
            Some(Material::Copper)
        } else if self.wire_aluminum_focus.is_focused(window) {
            Some(Material::Aluminum)
        } else {
            None
        };
        let Some(material) = material else {
            return;
        };
        let scroll_target = self.wire_material_scroll_target.clone();
        cx.on_next_frame(window, move |_, _, cx| {
            if scroll_target.scroll_control_into_view(material) {
                cx.notify();
            }
        });
    }

    fn reveal_wire_target_on_tab(
        &self,
        stop: WireFocusStop,
        reverse: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.reveal_inspector_target_on_tab(InspectorFocusStop::Wire(stop), reverse, window, cx);
    }

    fn reveal_route_point_target_on_tab(
        &self,
        stop: RoutePointFocusStop,
        reverse: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.reveal_inspector_target_on_tab(InspectorFocusStop::Route(stop), reverse, window, cx);
    }

    fn reveal_inspector_target_on_tab(
        &self,
        stop: InspectorFocusStop,
        reverse: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.selected.get().conductor_index().is_none() {
            return;
        }

        let route = self
            .project_geometry
            .as_ref()
            .and_then(|geometry| route_for_role(geometry, self.selected.get()));
        let has_route = route.is_some();
        let route_previous_enabled = route.is_some_and(|route| {
            self.route_point_draft.point_index > 0
                && self.route_point_draft.point_index < route.points().len()
        });
        let route_next_enabled = route
            .is_some_and(|route| self.route_point_draft.point_index + 1 < route.points().len());
        let Some(target) = inspector_focus_target_after_tab(
            stop,
            reverse,
            has_route,
            route_previous_enabled,
            route_next_enabled,
        ) else {
            return;
        };

        match target {
            InspectorFocusStop::Wire(target_stop) => {
                if matches!(stop, InspectorFocusStop::Wire(source) if source.row() == target_stop.row())
                {
                    return;
                }
                let row = target_stop.row();
                if row == 0 {
                    if let Some(anchor) = self.wire_inspector_scroll_anchors.first() {
                        scroll_wire_inspector_anchor(anchor, window, cx);
                    }
                } else if let Some(target) = self.wire_inspector_scroll_targets.get(row) {
                    if target.scroll_editor_into_view() {
                        cx.on_next_frame(window, |_, _, cx| cx.notify());
                    }
                }
            }
            InspectorFocusStop::Route(target_stop) => {
                if let Some(target) = self.route_point_scroll_targets.get(target_stop.index()) {
                    if target.scroll_editor_into_view() {
                        cx.on_next_frame(window, |_, _, cx| cx.notify());
                    }
                }
            }
        }
    }

    fn reveal_wire_focus_entry(&self, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected.get().conductor_index().is_some() {
            if let Some(anchor) = self.wire_inspector_scroll_anchors.first() {
                scroll_wire_inspector_anchor(anchor, window, cx);
            }
        }
    }

    fn reveal_battery_target_on_tab(
        &self,
        stop: BatteryFocusStop,
        reverse: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(target) = stop.target_after_tab(reverse) else {
            return;
        };
        if self.battery_scroll_targets[target.parameter.index()]
            .scroll_control_into_view(target.action)
        {
            cx.notify();
        }
    }

    fn select_sidebar_tab(
        &mut self,
        tab: LeftSidebarTab,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let returning_to_design =
            self.left_sidebar_tab == LeftSidebarTab::Library && tab == LeftSidebarTab::Design;
        self.left_sidebar_tab = tab;
        if tab != LeftSidebarTab::Library {
            self.library_copy_feedback = None;
        }
        if tab != LeftSidebarTab::Design {
            self.keyboard_focused_hierarchy_role = None;
        }
        if returning_to_design {
            self.reveal_selected_hierarchy_role_after_frame(window, cx);
        }
    }

    fn close_command_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.command_palette_open = false;
        self.command_palette_query.clear();
        self.command_palette_selected = 0;
        let return_focus = self
            .command_palette_return_focus
            .take()
            .unwrap_or_else(|| self.command_palette_button_focus.clone());
        window.focus(&return_focus, cx);
    }

    fn execute_palette_command(
        &mut self,
        command: PaletteCommand,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.palette_unavailable_reason(command).is_some() {
            return;
        }
        self.close_command_palette(window, cx);
        match command {
            PaletteCommand::SaveProject => self.save_project(),
            PaletteCommand::SaveProjectAs => self.request_save_project_as(cx),
            PaletteCommand::OpenProject => self.request_open_project_picker(cx),
            PaletteCommand::FitScene => {
                let mut camera = self.camera.get();
                camera.fit_scene();
                self.camera.set(camera);
            }
            PaletteCommand::ResetView => self.camera.set(
                self.project_geometry
                    .as_ref()
                    .and_then(|geometry| viewport::CameraState::for_project_geometry(geometry).ok())
                    .unwrap_or_default(),
            ),
            simulation_command => {
                if let Some(action) = simulation_command.simulation_action() {
                    self.simulation_action(action, cx);
                }
            }
        }
        cx.notify();
    }

    fn handle_command_palette_key(
        &mut self,
        keystroke: &gpui::Keystroke,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let key = keystroke.key.as_str();
        let command_modifier = keystroke.modifiers.control || keystroke.modifiers.platform;
        if command_modifier && keystroke.modifiers.shift && key.eq_ignore_ascii_case("p") {
            if self.command_palette_open {
                self.close_command_palette(window, cx);
            } else {
                let return_focus = window
                    .focused(cx)
                    .unwrap_or_else(|| self.command_palette_button_focus.clone());
                self.open_command_palette(return_focus, window, cx);
            }
            cx.notify();
            return true;
        }

        if !self.command_palette_open {
            return false;
        }

        match key {
            "escape" => {
                self.close_command_palette(window, cx);
            }
            "tab" => {
                // Keep keyboard focus inside the palette; Escape returns to the workbench.
            }
            "up" | "arrowup" | "down" | "arrowdown" => {
                let count = filtered_palette_commands(&self.command_palette_query).len();
                if count > 0 {
                    if key == "up" || key == "arrowup" {
                        self.command_palette_selected =
                            (self.command_palette_selected + count - 1) % count;
                    } else {
                        self.command_palette_selected = (self.command_palette_selected + 1) % count;
                    }
                }
            }
            "enter" => {
                let commands = filtered_palette_commands(&self.command_palette_query);
                if let Some(command) = commands.get(self.command_palette_selected).copied() {
                    if self.palette_unavailable_reason(command).is_none() {
                        self.execute_palette_command(command, window, cx);
                    }
                }
            }
            "backspace" => {
                self.command_palette_query.pop();
                self.command_palette_selected = 0;
            }
            "a" if command_modifier => {
                self.command_palette_query.clear();
                self.command_palette_selected = 0;
            }
            _ if !command_modifier && !keystroke.modifiers.alt => {
                let text = if key == "space" {
                    Some(" ")
                } else {
                    keystroke.key_char.as_deref()
                };
                if let Some(text) = text.filter(|text| !text.chars().any(char::is_control)) {
                    self.command_palette_query.push_str(text);
                    self.command_palette_selected = 0;
                } else {
                    return false;
                }
            }
            _ => return false,
        }
        cx.notify();
        true
    }

    fn update_project_text(
        &mut self,
        field: ProjectTextField,
        keystroke: &gpui::Keystroke,
        pasted_text: Option<&str>,
    ) -> bool {
        let (handled, changed) = match field {
            ProjectTextField::Name => {
                self.project_name_edit
                    .handle_key(&mut self.project_name, keystroke, pasted_text)
            }
            ProjectTextField::Path => self.project_path_edit.handle_key(
                &mut self.project_path_input,
                keystroke,
                pasted_text,
            ),
        };
        if changed {
            self.project_error = None;
            self.project_notice = None;
            self.project_open_canceled = false;
        }
        handled
    }

    fn selected_project_text(&self, field: ProjectTextField) -> Option<String> {
        let (value, edit) = match field {
            ProjectTextField::Name => (&self.project_name, &self.project_name_edit),
            ProjectTextField::Path => (&self.project_path_input, &self.project_path_edit),
        };
        let range = edit.selection_range()?;
        Some(value.chars().skip(range.start).take(range.len()).collect())
    }

    fn delete_project_selection(&mut self, field: ProjectTextField) -> bool {
        let (value, edit) = match field {
            ProjectTextField::Name => (&mut self.project_name, &mut self.project_name_edit),
            ProjectTextField::Path => (&mut self.project_path_input, &mut self.project_path_edit),
        };
        let changed = edit.replace_selection(value, "");
        if changed {
            self.project_error = None;
            self.project_notice = None;
            self.project_open_canceled = false;
        }
        changed
    }

    fn move_project_text_to_end(&mut self, field: ProjectTextField) {
        match field {
            ProjectTextField::Name => self.project_name_edit.move_to_end(&self.project_name),
            ProjectTextField::Path => self.project_path_edit.move_to_end(&self.project_path_input),
        }
    }

    fn move_project_text_to_index(&mut self, field: ProjectTextField, index: usize) {
        match field {
            ProjectTextField::Name => {
                self.project_name_edit
                    .move_cursor(index, false, self.project_name.chars().count())
            }
            ProjectTextField::Path => self.project_path_edit.move_cursor(
                index,
                false,
                self.project_path_input.chars().count(),
            ),
        }
    }

    fn save_project(&mut self) {
        if self.worker_command.is_some() {
            self.project_error = Some("Save is unavailable while simulation is running".to_owned());
            return;
        }
        self.save_project_at(PathBuf::from(self.project_path_input.trim()), None);
    }

    fn save_project_at(&mut self, path: PathBuf, selected_path: Option<String>) {
        if self.worker_command.is_some() {
            self.project_error = Some("Save is unavailable while simulation is running".to_owned());
            self.project_notice = None;
            return;
        }
        let Some(model) = self.model.as_ref() else {
            self.project_error = self
                .model_error
                .clone()
                .or_else(|| Some("No valid design is available to save".to_owned()));
            self.project_notice = None;
            return;
        };
        let project = match project_from_workbench_design(
            self.project_name.clone(),
            model,
            self.project_geometry.clone(),
            &self.component_ids,
        ) {
            Ok(project) => project,
            Err(error) => {
                self.project_error = Some(format!("Project is invalid: {error}"));
                self.project_notice = None;
                return;
            }
        };
        if let Err(error) = save_project_file(&path, &project) {
            self.project_error = Some(error);
            self.project_notice = None;
            return;
        }

        if let Some(path_input) = selected_path {
            self.project_path_input = path_input;
            self.move_project_text_to_end(ProjectTextField::Path);
        }
        self.project_baseline_config = Some(project.model().config().clone());
        self.project_geometry = project.geometry().cloned();
        self.project_baseline_geometry = self.project_geometry.clone();
        self.project_baseline_name = Some(self.project_name.clone());
        self.project_saved_path = Some(path.clone());
        self.project_error = None;
        self.project_notice = Some(format!("Saved {}", path.display()));
        self.project_open_canceled = false;
    }

    fn request_save_project_as(&mut self, cx: &mut Context<Self>) {
        if self.project_picker_pending {
            return;
        }
        if self.worker_command.is_some() {
            self.project_error =
                Some("Save As is unavailable while simulation is running".to_owned());
            self.project_notice = None;
            return;
        }
        if self.model.is_none() {
            self.project_error = self
                .model_error
                .clone()
                .or_else(|| Some("No valid design is available to save".to_owned()));
            self.project_notice = None;
            return;
        }

        let (directory, suggested_name) = save_picker_location(&self.project_path_input);
        let receiver = cx.prompt_for_new_path(&directory, Some(&suggested_name));
        self.project_picker_pending = true;
        self.project_error = None;
        self.project_notice = None;
        let this = cx.entity().downgrade();
        cx.spawn(async move |_, cx| {
            let response = receiver.await;
            let _ = this.update(cx, |workbench, cx| {
                workbench.project_picker_pending = false;
                match response {
                    Ok(Ok(Some(path))) => match path.to_str().map(str::to_owned) {
                        Some(path_input) => workbench.save_project_at(path, Some(path_input)),
                        None => {
                            workbench.project_error = Some(
                                "The selected path cannot be shown in the editable project path field"
                                    .to_owned(),
                            );
                            workbench.project_notice = None;
                        }
                    },
                    Ok(Ok(None)) => {
                        workbench.project_notice =
                            Some("Save As canceled · current project unchanged".to_owned());
                    }
                    Ok(Err(error)) => {
                        workbench.project_error =
                            Some(format!("Could not open save picker: {error}"));
                        workbench.project_notice = None;
                    }
                    Err(error) => {
                        workbench.project_error = Some(format!("Save picker failed: {error}"));
                        workbench.project_notice = None;
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn request_open_project(&mut self) {
        if self.project_picker_pending {
            return;
        }
        self.project_open_canceled = false;
        if self.worker_command.is_some() {
            self.project_error = Some("Open is unavailable while simulation is running".to_owned());
            self.project_notice = None;
        } else if project_open_requires_confirmation(
            self.project_is_dirty(),
            self.route_point_draft
                .differs_from_saved_point(self.project_geometry.as_ref()),
        ) {
            self.project_error = None;
            self.project_notice = None;
            self.project_open_canceled = false;
            self.project_path_expanded = true;
            self.project_open_confirmation = true;
        } else {
            self.open_project_file();
        }
    }

    fn request_open_project_picker(&mut self, cx: &mut Context<Self>) {
        if self.project_picker_pending {
            return;
        }
        if self.worker_command.is_some() {
            self.project_error = Some("Open is unavailable while simulation is running".to_owned());
            self.project_notice = None;
            return;
        }

        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Open project".into()),
        });
        self.project_picker_pending = true;
        self.project_open_canceled = false;
        self.project_error = None;
        self.project_notice = None;
        let this = cx.entity().downgrade();
        cx.spawn(async move |_, cx| {
            let response = receiver.await;
            let _ = this.update(cx, |workbench, cx| {
                workbench.project_picker_pending = false;
                match response {
                    Ok(Ok(Some(paths))) => match paths.into_iter().next() {
                        Some(path) => match path.to_str() {
                            Some(path_input) => {
                                workbench.project_path_input = path_input.to_owned();
                                workbench.move_project_text_to_end(ProjectTextField::Path);
                                workbench.project_path_expanded = true;
                                workbench.request_open_project();
                            }
                            None => {
                                workbench.project_error = Some(
                                    "The selected path cannot be shown in the editable project path field"
                                        .to_owned(),
                                );
                            }
                        },
                        None => {
                            workbench.project_error =
                                Some("The file picker returned no project path".to_owned());
                        }
                    },
                    Ok(Ok(None)) => {
                        workbench.project_open_canceled = true;
                    }
                    Ok(Err(error)) => {
                        workbench.project_error =
                            Some(format!("Could not open file picker: {error}"));
                        workbench.project_notice = None;
                    }
                    Err(error) => {
                        workbench.project_error = Some(format!("File picker failed: {error}"));
                        workbench.project_notice = None;
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn open_project_file(&mut self) {
        if self.worker_command.is_some() {
            self.project_error = Some("Open is unavailable while simulation is running".to_owned());
            self.project_notice = None;
            self.project_open_confirmation = false;
            return;
        }
        let path = PathBuf::from(self.project_path_input.trim());
        let open_result = commit_workbench_project_file(&path, |project| {
            // The loader completes parsing and physical validation before this
            // closure is called, so failed reads leave every active design view
            // and simulation result untouched.
            let (project_name, model, geometry, component_ids) = project.into_all_parts();
            self.sync_project_model_inputs(&model);
            self.project_revision = self.project_revision.wrapping_add(1);
            self.route_inspection_notice = None;
            self.route_measurement_notice = None;
            self.project_name = project_name;
            self.component_ids = component_ids;
            self.project_baseline_config = Some(model.config().clone());
            self.project_geometry = geometry.clone();
            self.route_point_draft.reset();
            self.route_draft_navigation.pending = None;
            self.viewport_pending_role.set(None);
            self.camera.set(
                geometry
                    .as_ref()
                    .and_then(|geometry| viewport::CameraState::for_project_geometry(geometry).ok())
                    .unwrap_or_default(),
            );
            self.project_baseline_geometry = geometry;
            self.project_baseline_name = Some(self.project_name.clone());
            self.project_saved_path = Some(path.clone());
            self.model = Some(model);
            self.model_error = None;
            self.visible_run_id = None;
            self.run = DeliveredRun {
                status: "Project opened · next run starts at t = 0 s".to_owned(),
                ..Default::default()
            };
            self.target_time_input = "3600".to_owned();
            self.reset_result_view();
            self.project_error = None;
            self.project_notice = Some(format!("Opened {}", path.display()));
            self.project_open_confirmation = false;
            self.project_open_canceled = false;
            self.move_project_text_to_end(ProjectTextField::Name);
        });
        if let Err(error) = open_result {
            self.project_error = Some(error);
            self.project_notice = None;
            self.project_open_confirmation = false;
        }
    }

    fn sync_project_model_inputs(&mut self, model: &SimulationModel) {
        let config = model.config();
        self.load_resistance_input = config.load_resistance.get().to_string();
        self.battery_capacity_input = config.battery.capacity.get().to_string();
        self.battery_resistance_input = config.battery.internal_resistance.get().to_string();
        self.battery_nominal_voltage_input = config.battery.nominal_voltage.get().to_string();
        self.battery_cutoff_voltage_input = config.battery.cutoff_voltage.get().to_string();
        self.wire_drafts = [
            WireDraft::from_config(config.conductors[0], config.initial_wire_temperatures[0]),
            WireDraft::from_config(config.conductors[1], config.initial_wire_temperatures[1]),
        ];
        self.ambient_temperature_input = config.ambient_temperature.get().to_string();
        self.convection_input = config.convection_coefficient.get().to_string();
        self.load_resistance_error = None;
        self.battery_capacity_error = None;
        self.battery_resistance_error = None;
        self.battery_nominal_voltage_error = None;
        self.battery_cutoff_voltage_error = None;
        self.ambient_temperature_error = None;
        self.convection_error = None;
    }

    fn run_until_from_focused_control(
        &mut self,
        activated_focus: &FocusHandle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let was_focused = activated_focus.is_focused(window);
        let previous_generation = self.worker_generation;
        self.simulation_action(SimulationAction::RunUntil, cx);
        if was_focused
            && self.worker_generation != previous_generation
            && self.worker_command.is_some()
        {
            self.run_until_focus_recovery = Some(RunUntilFocusRecovery {
                worker_generation: self.worker_generation,
                phase: RunUntilFocusPhase::AwaitingPauseHandoff,
            });
            self.update_run_until_focus_recovery(window, cx);
        }
    }

    fn update_run_until_focus_recovery(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(recovery) = self.run_until_focus_recovery else {
            return;
        };
        if recovery.worker_generation != self.worker_generation {
            self.run_until_focus_recovery = None;
            return;
        }

        let focused = window.focused(cx);
        let current_focus = if self.run_until_focus.is_focused(window) {
            RunUntilFocusObservation::RunUntil
        } else if self.target_focus.is_focused(window) {
            RunUntilFocusObservation::TargetTime
        } else if self.pause_focus.is_focused(window) {
            RunUntilFocusObservation::Pause
        } else if focused.is_none()
            || focused
                .as_ref()
                .is_some_and(|focused| focused == &self.root_focus)
        {
            RunUntilFocusObservation::Unfocused
        } else {
            RunUntilFocusObservation::Other
        };
        let current_focus = run_until_focus_observation(recovery.phase, current_focus);
        if current_focus == RunUntilFocusObservation::Pause {
            if let Some(recovery) = &mut self.run_until_focus_recovery {
                recovery.phase = RunUntilFocusPhase::MonitoringPause;
            }
        }
        let worker_active = self.worker_command.is_some();
        let stop_pending = self
            .worker_command
            .as_deref()
            .is_some_and(|signal| WorkerCommand::pending(signal) != WorkerCommand::Continue);
        let can_resume = self.run.session.as_ref().is_some_and(|session| {
            session.state.stop_event().is_none() && !session.target_complete()
        });
        let destination = run_until_focus_destination(
            self.run.result.as_ref().map(|result| &result.finish),
            self.show_results,
            can_resume,
        );
        let other_focus_enabled = focused
            .as_ref()
            .is_none_or(|focused| focused != &self.cancel_focus || self.cancel_action_available());
        match run_until_focus_decision(
            recovery.phase,
            worker_active,
            stop_pending,
            current_focus,
            other_focus_enabled,
            destination,
        ) {
            RunUntilFocusDecision::Keep => {}
            RunUntilFocusDecision::Clear => self.run_until_focus_recovery = None,
            RunUntilFocusDecision::Focus(destination) => {
                let focus = match destination {
                    RunUntilFocusDestination::Pause => &self.pause_focus,
                    RunUntilFocusDestination::Resume => &self.resume_focus,
                    RunUntilFocusDestination::Results => &self.results_tab_focus,
                    RunUntilFocusDestination::SingleStep => &self.single_step_focus,
                };
                window.focus(focus, cx);
                if destination == RunUntilFocusDestination::Pause
                    && self.pause_focus.is_focused(window)
                {
                    if let Some(recovery) = &mut self.run_until_focus_recovery {
                        recovery.phase = RunUntilFocusPhase::MonitoringPause;
                    }
                } else if !worker_active {
                    self.run_until_focus_recovery = None;
                }
            }
        }
    }

    fn simulation_action(&mut self, action: SimulationAction, cx: &mut Context<Self>) {
        if let Some(signal) = &self.worker_command {
            match action {
                SimulationAction::Pause => WorkerCommand::Pause.request(signal),
                SimulationAction::Cancel => WorkerCommand::Cancel.request(signal),
                _ => return,
            }
            self.run.status = match WorkerCommand::pending(signal) {
                WorkerCommand::Cancel => "Canceling after the current fixed step…",
                _ => "Pausing after the current fixed step…",
            }
            .to_owned();
            cx.notify();
            return;
        }

        match action {
            SimulationAction::RunOneHour => {
                let Some(model) = self.model.clone() else {
                    self.run.status = self
                        .model_error
                        .clone()
                        .unwrap_or_else(|| "No valid model".to_owned());
                    cx.notify();
                    return;
                };
                let target_time_s = 3_600.0;
                self.target_time_input = "3600".to_owned();
                self.begin_new_session(model, target_time_s);
                self.reset_result_view();
                self.launch_worker(None, SimulationAction::RunOneHour, cx);
            }
            SimulationAction::RunUntil => {
                let Some(model) = self.model.clone() else {
                    self.run.status = self
                        .model_error
                        .clone()
                        .unwrap_or_else(|| "No valid model".to_owned());
                    cx.notify();
                    return;
                };
                let current_time_s = self
                    .run
                    .session
                    .as_ref()
                    .map_or(0.0, |session| session.state.time().get());
                let target_time_s =
                    match parse_absolute_target(&self.target_time_input, current_time_s) {
                        Ok(target) => target,
                        Err(error) => {
                            self.run.status = format!("Run Until unavailable · {error}");
                            cx.notify();
                            return;
                        }
                    };
                let mut session = if let Some(mut session) = self.run.session.take() {
                    if let Some(event) = session.state.stop_event() {
                        self.run.status =
                            format!("Cannot resume · battery cutoff already occurred: {event}");
                        self.run.session = Some(session);
                        cx.notify();
                        return;
                    }
                    session.target_time_s = target_time_s;
                    session
                } else {
                    self.begin_new_session(model, target_time_s);
                    self.reset_result_view();
                    self.run
                        .session
                        .take()
                        .expect("new session was just installed")
                };
                // Retain the exact session state and report history when extending a run.
                session.target_time_s = target_time_s;
                self.run.session = Some(session);
                self.launch_worker(None, SimulationAction::RunUntil, cx);
            }
            SimulationAction::Resume => {
                let Some(session) = self.run.session.as_ref() else {
                    self.run.status = "Resume unavailable · no paused simulation".to_owned();
                    cx.notify();
                    return;
                };
                if let Some(event) = session.state.stop_event() {
                    self.run.status =
                        format!("Cannot resume · battery cutoff already occurred: {event}");
                    cx.notify();
                    return;
                }
                if session.target_complete() {
                    self.run.status = "Run Until a later absolute time before resuming".to_owned();
                    cx.notify();
                    return;
                }
                self.launch_worker(None, SimulationAction::Resume, cx);
            }
            SimulationAction::SingleStep => {
                if self.run.session.is_none() {
                    let Some(model) = self.model.clone() else {
                        self.run.status = self
                            .model_error
                            .clone()
                            .unwrap_or_else(|| "No valid model".to_owned());
                        cx.notify();
                        return;
                    };
                    self.begin_new_session(model, 3_600.0);
                    self.target_time_input = "3600".to_owned();
                    self.reset_result_view();
                }
                let session = self.run.session.as_mut().expect("session exists");
                if let Some(event) = session.state.stop_event() {
                    self.run.status =
                        format!("Single Step unavailable · cutoff already occurred: {event}");
                    cx.notify();
                    return;
                }
                // A single step is still permitted after the former target; move the
                // absolute target one second ahead so the session remains resumable.
                if session.target_complete() {
                    session.target_time_s = session.state.time().get() + 1.0;
                    self.target_time_input = format_target_time(session.target_time_s);
                }
                self.launch_worker(Some(1), SimulationAction::SingleStep, cx);
            }
            SimulationAction::Pause => {}
            SimulationAction::Cancel => {
                self.run.cancel_retained();
                self.schedule_terminal_live_announcement(self.worker_generation, cx);
                cx.notify();
            }
        }
    }

    fn begin_new_session(&mut self, model: SimulationModel, target_time_s: f64) {
        self.run_counter = self.run_counter.saturating_add(1);
        self.visible_run_id = Some(self.run_counter);
        self.results_sample_details_open = false;
        close_chart_details(&mut self.results_chart_details_open);
        self.run = DeliveredRun::new_session(RunSession {
            state: model.initial_state(),
            model,
            reports: Vec::new(),
            target_time_s,
        });
    }

    fn reset_result_view(&mut self) {
        self.show_results = false;
        self.results_sample_details_open = false;
        close_chart_details(&mut self.results_chart_details_open);
        self.absolute_tolerance_input.clear();
        self.relative_tolerance_input.clear();
        self.tolerance_applied = false;
    }

    fn launch_worker(
        &mut self,
        max_steps: Option<usize>,
        action: SimulationAction,
        cx: &mut Context<Self>,
    ) {
        self.terminal_live_announcement = None;
        let Some(session) = self.run.session.take() else {
            self.run.status = "Simulation session is unavailable".to_owned();
            cx.notify();
            return;
        };
        let signal = Arc::new(AtomicU8::new(WorkerCommand::Continue as u8));
        self.worker_command = Some(signal.clone());
        self.worker_generation = self.worker_generation.saturating_add(1);
        let generation = self.worker_generation;
        let start_announcement = simulation_start_announcement(action)
            .expect("launch_worker is only called for simulation-start actions");
        self.run_start_live_announcement = Some(PublishedRunStartAnnouncement {
            worker_generation: generation,
            message: start_announcement,
        });
        self.run.status = if max_steps == Some(1) {
            format!(
                "Advancing one fixed step from t = {:.3} s",
                session.state.time().get()
            )
        } else {
            format!(
                "Running asynchronously toward t = {:.3} s",
                session.target_time_s
            )
        };
        cx.notify();

        let executor = cx.background_executor().clone();
        cx.spawn(async move |this, cx| {
            let completion = cx
                .background_executor()
                .spawn(run_session_worker(
                    session,
                    signal.clone(),
                    max_steps,
                    move || executor.timer(Duration::from_millis(1)),
                ))
                .await;
            let _ = this.update(cx, |view, cx| {
                if view.worker_generation != generation {
                    return;
                }
                view.worker_command = None;
                view.apply_delivery(completion.deliver(WorkerCommand::pending(&signal)));
                view.schedule_terminal_live_announcement(generation, cx);
                cx.notify();
            });
        })
        .detach();
    }

    fn schedule_terminal_live_announcement(&mut self, run_generation: u64, cx: &mut Context<Self>) {
        let expected_status = self.run.status.clone();
        let Some(message) = simulation_live_announcement(&expected_status, false) else {
            return;
        };
        let executor = cx.background_executor().clone();
        cx.spawn(async move |this, cx| {
            executor.timer(TERMINAL_ANNOUNCEMENT_DELAY).await;
            let _ = this.update(cx, |view, cx| {
                if terminal_announcement_is_current(
                    run_generation,
                    view.worker_generation,
                    &expected_status,
                    &view.run.status,
                    view.worker_command.is_some(),
                ) {
                    view.terminal_live_announcement = Some(PublishedTerminalAnnouncement {
                        run_generation,
                        status: expected_status.clone(),
                        message,
                    });
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn apply_delivery(&mut self, delivery: DeliveredRun) {
        self.run.update(delivery);
        self.results_sample_details_open = false;
        close_chart_details(&mut self.results_chart_details_open);
        self.selected_result_sample = self
            .run
            .result
            .as_ref()
            .map_or(0, |result| result.reports.len().saturating_sub(1));
        self.show_results = self.run.result.is_some();
    }

    fn apply_load_resistance(&mut self, cx: &mut Context<Self>) {
        let result = apply_load_resistance_edit(
            &mut self.model,
            &mut self.run,
            &mut self.show_results,
            &mut self.absolute_tolerance_input,
            &mut self.relative_tolerance_input,
            &mut self.tolerance_applied,
            &mut self.visible_run_id,
            &self.load_resistance_input,
            self.worker_command.is_some(),
        );
        self.load_resistance_error = result.as_ref().err().cloned();
        cx.notify();
    }

    fn update_battery_draft(
        &mut self,
        parameter: BatteryParameter,
        keystroke: &gpui::Keystroke,
    ) -> bool {
        let (input, error) = match parameter {
            BatteryParameter::Capacity => (
                &mut self.battery_capacity_input,
                &mut self.battery_capacity_error,
            ),
            BatteryParameter::InternalResistance => (
                &mut self.battery_resistance_input,
                &mut self.battery_resistance_error,
            ),
            BatteryParameter::NominalVoltage => (
                &mut self.battery_nominal_voltage_input,
                &mut self.battery_nominal_voltage_error,
            ),
            BatteryParameter::CutoffVoltage => (
                &mut self.battery_cutoff_voltage_input,
                &mut self.battery_cutoff_voltage_error,
            ),
        };
        let changed = update_numeric_input(input, keystroke);
        if changed {
            *error = None;
        }
        changed
    }

    fn apply_battery_parameter(&mut self, parameter: BatteryParameter, cx: &mut Context<Self>) {
        let result = apply_battery_parameter_edit(
            &mut self.model,
            &mut self.run,
            &mut self.show_results,
            &mut self.absolute_tolerance_input,
            &mut self.relative_tolerance_input,
            &mut self.tolerance_applied,
            &mut self.visible_run_id,
            parameter,
            match parameter {
                BatteryParameter::Capacity => &self.battery_capacity_input,
                BatteryParameter::InternalResistance => &self.battery_resistance_input,
                BatteryParameter::NominalVoltage => &self.battery_nominal_voltage_input,
                BatteryParameter::CutoffVoltage => &self.battery_cutoff_voltage_input,
            },
            self.worker_command.is_some(),
        );
        let error = result.as_ref().err().cloned();
        match parameter {
            BatteryParameter::Capacity => self.battery_capacity_error = error,
            BatteryParameter::InternalResistance => self.battery_resistance_error = error,
            BatteryParameter::NominalVoltage => self.battery_nominal_voltage_error = error,
            BatteryParameter::CutoffVoltage => self.battery_cutoff_voltage_error = error,
        }
        cx.notify();
    }

    fn update_wire_draft(
        &mut self,
        wire_index: usize,
        field: WireField,
        keystroke: &gpui::Keystroke,
    ) -> bool {
        if matches!(field, WireField::AmbientTemperature | WireField::Convection) {
            let (input, error) = match field {
                WireField::AmbientTemperature => (
                    &mut self.ambient_temperature_input,
                    &mut self.ambient_temperature_error,
                ),
                WireField::Convection => (&mut self.convection_input, &mut self.convection_error),
                _ => unreachable!("only shared fields reach this branch"),
            };
            let changed = update_numeric_input(input, keystroke);
            if changed {
                *error = None;
            }
            return changed;
        }
        let Some(draft) = self.wire_drafts.get_mut(wire_index) else {
            return false;
        };
        let (input, error) = match field {
            WireField::Awg => (&mut draft.awg_input, &mut draft.awg_error),
            WireField::Length => (&mut draft.length_input, &mut draft.length_error),
            WireField::InitialTemperature => (
                &mut draft.initial_temperature_input,
                &mut draft.initial_temperature_error,
            ),
            WireField::AmbientTemperature | WireField::Convection => {
                unreachable!("shared draft handled above")
            }
        };
        let changed = update_numeric_input(input, keystroke);
        if changed {
            *error = None;
        }
        changed
    }

    fn apply_wire_edit(
        &mut self,
        wire_index: usize,
        edit: WireEdit,
        cx: &mut Context<Self>,
    ) -> bool {
        if let Some(reason) = wire_edit_block_reason(edit, self.project_geometry.is_some()) {
            if let Some(draft) = self.wire_drafts.get_mut(wire_index) {
                draft.length_error = Some(reason.to_owned());
            }
            cx.notify();
            return false;
        }
        let draft = match edit {
            WireEdit::Material(_) => "",
            WireEdit::Awg => self
                .wire_drafts
                .get(wire_index)
                .map_or("", |draft| draft.awg_input.as_str()),
            WireEdit::Length => self
                .wire_drafts
                .get(wire_index)
                .map_or("", |draft| draft.length_input.as_str()),
            WireEdit::InitialTemperature => self
                .wire_drafts
                .get(wire_index)
                .map_or("", |draft| draft.initial_temperature_input.as_str()),
            WireEdit::AmbientTemperature => self.ambient_temperature_input.as_str(),
            WireEdit::Convection => self.convection_input.as_str(),
        };
        let result = apply_wire_edit_to_model(
            &mut self.model,
            &mut self.run,
            &mut self.show_results,
            &mut self.absolute_tolerance_input,
            &mut self.relative_tolerance_input,
            &mut self.tolerance_applied,
            &mut self.visible_run_id,
            wire_index,
            edit,
            draft,
            self.worker_command.is_some(),
        );
        let error = result.as_ref().err().cloned();
        if matches!(edit, WireEdit::AmbientTemperature | WireEdit::Convection) {
            match edit {
                WireEdit::AmbientTemperature => self.ambient_temperature_error = error,
                WireEdit::Convection => self.convection_error = error,
                _ => unreachable!("only shared edits reach this branch"),
            }
        } else if let Some(draft) = self.wire_drafts.get_mut(wire_index) {
            match edit {
                WireEdit::Material(_) => draft.material_error = error,
                WireEdit::Awg => draft.awg_error = error,
                WireEdit::Length => draft.length_error = error,
                WireEdit::InitialTemperature => draft.initial_temperature_error = error,
                WireEdit::AmbientTemperature | WireEdit::Convection => {
                    unreachable!("shared error handled above")
                }
            }
        }
        cx.notify();
        result.is_ok()
    }

    fn update_route_point_coordinate(
        &mut self,
        axis: usize,
        keystroke: &gpui::Keystroke,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let draft_was_visible = self
            .route_point_draft
            .differs_from_saved_point(self.project_geometry.as_ref());
        let Some(input) = self.route_point_draft.coordinates_m.get_mut(axis) else {
            return false;
        };
        let changed = update_numeric_input(input, keystroke);
        if changed {
            self.route_point_draft.error = None;
            let draft_is_visible = self
                .route_point_draft
                .differs_from_saved_point(self.project_geometry.as_ref());
            cx.notify();
            if !draft_was_visible && draft_is_visible {
                reveal_inspector_target_after_frame(
                    self.route_point_scroll_targets[RoutePointFocusStop::coordinate(axis).index()]
                        .clone(),
                    window,
                    cx,
                );
            }
        }
        changed
    }

    fn update_route_point_number(&mut self, keystroke: &gpui::Keystroke) -> bool {
        let changed = update_route_point_number_input(
            &mut self.route_point_draft.point_number_input,
            keystroke,
        );
        if changed {
            self.route_point_draft.jump_error = None;
        }
        changed
    }

    fn request_route_point_navigation(
        &mut self,
        target: RouteDraftNavigationTarget,
    ) -> RouteDraftNavigationRequest {
        // Explicit point/role navigation is newer than an unconsumed viewport
        // pick. Do not let a delayed render overwrite the user's latest intent.
        self.viewport_pending_role.set(None);
        request_route_draft_navigation(
            &self.route_point_draft,
            self.project_geometry.as_ref(),
            &mut self.route_draft_navigation,
            target,
        )
    }

    fn request_role_selection(&mut self, role: DischargeRoleId) -> bool {
        self.viewport_pending_role.set(None);
        request_role_selection_state(
            role,
            &self.selected,
            &mut self.route_point_draft,
            self.project_geometry.as_ref(),
            &mut self.route_draft_navigation,
        )
    }

    fn request_role_selection_from_control(
        &mut self,
        role: DischargeRoleId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        self.request_role_selection(role);
        let confirmation_pending = self.route_draft_navigation.pending.is_some();
        if confirmation_pending {
            window.focus(&self.route_draft_action_focus, cx);
            reveal_inspector_target_after_frame(
                self.route_draft_action_scroll_target.clone(),
                window,
                cx,
            );
        }
        confirmation_pending
    }

    fn activate_hierarchy_role_accessibly(
        &mut self,
        role: DischargeRoleId,
        focus: &FocusHandle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let confirmation_pending = self.request_role_selection_from_control(role, window, cx);
        if !confirmation_pending {
            self.keyboard_focused_hierarchy_role = Some(role);
            self.reveal_hierarchy_target(role, window, cx);
            window.focus(focus, cx);
        }
        cx.notify();
    }

    fn activate_library_role_link(
        &mut self,
        role: DischargeRoleId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.request_role_selection_from_control(role, window, cx);
        self.select_sidebar_tab(LeftSidebarTab::Design, window, cx);
        cx.notify();
    }

    fn resolve_route_draft_navigation(
        &mut self,
        discard: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let resolution = resolve_route_draft_navigation(&mut self.route_draft_navigation, discard);
        let Some(reveal_target) = route_draft_navigation_reveal_target(resolution) else {
            return;
        };
        if let RouteDraftNavigationResolution::DiscardAndContinue(target) = resolution {
            apply_route_draft_navigation_target(
                &mut self.route_point_draft,
                self.project_geometry.as_ref(),
                &self.selected,
                target,
            );
        }

        match reveal_target {
            RouteDraftNavigationRevealTarget::HierarchyRole(role) => {
                window.focus(&self.hierarchy_focus[role.order_index()], cx);
            }
            RouteDraftNavigationRevealTarget::RoutePointX => {
                window.focus(&self.route_point_coordinate_focus[0], cx);
            }
        }
        cx.notify();
        match reveal_target {
            RouteDraftNavigationRevealTarget::HierarchyRole(_) => {
                // The role switch rebuilds both the hierarchy item and its
                // compact layout. Reveal the new selected row after that
                // frame has updated the hierarchy scroll anchors.
                self.reveal_selected_hierarchy_role_after_frame(window, cx);
            }
            RouteDraftNavigationRevealTarget::RoutePointX => {
                let target =
                    self.route_point_scroll_targets[RoutePointFocusStop::X.index()].clone();
                reveal_inspector_target_after_frame(target, window, cx);
            }
        }
    }

    fn reset_route_point_draft(&mut self, cx: &mut Context<Self>) {
        self.route_draft_navigation.pending = None;
        if let Some(role) = self.route_point_draft.role {
            if let Some(route) = self
                .project_geometry
                .as_ref()
                .and_then(|geometry| route_for_role(geometry, role))
            {
                let point_index = self
                    .route_point_draft
                    .point_index
                    .min(route.points().len() - 1);
                self.route_point_draft.load_point(route, role, point_index);
            } else {
                self.route_point_draft.reset();
            }
        } else {
            self.route_point_draft.reset();
        }
        cx.notify();
    }

    fn jump_route_point_from_control(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // An explicit Go request supersedes any role queued by an earlier
        // viewport event, even if the entered point number later proves invalid.
        self.viewport_pending_role.set(None);
        let Some(role) = self.route_point_draft.role else {
            self.route_point_draft.jump_error =
                Some("Open a V2 routed project and select an outbound or return wire".to_owned());
            cx.notify();
            return;
        };
        let Some(route) = self
            .project_geometry
            .as_ref()
            .and_then(|geometry| route_for_role(geometry, role))
        else {
            self.route_point_draft.jump_error =
                Some("Select an outbound or return wire with a saved route".to_owned());
            cx.notify();
            return;
        };
        let request = match request_route_point_jump(
            &mut self.route_point_draft,
            self.project_geometry.as_ref(),
            route,
            role,
            &mut self.route_draft_navigation,
        ) {
            Ok(request) => request,
            Err(_) => {
                cx.notify();
                let scroll_target =
                    self.route_point_scroll_targets[RoutePointFocusStop::Go.index()].clone();
                cx.on_next_frame(window, move |_, window, cx| {
                    cx.notify();
                    cx.on_next_frame(window, move |_, _, cx| {
                        if scroll_target.scroll_editor_into_view() {
                            cx.notify();
                        }
                    });
                });
                return;
            }
        };
        if request == RouteDraftNavigationRequest::ConfirmationRequired {
            window.focus(&self.route_draft_action_focus, cx);
            cx.notify();
            reveal_inspector_target_after_frame(
                self.route_draft_action_scroll_target.clone(),
                window,
                cx,
            );
            return;
        }
        window.focus(&self.route_point_coordinate_focus[0], cx);
        let scroll_target = self.route_point_scroll_targets[RoutePointFocusStop::X.index()].clone();
        if scroll_target.scroll_editor_into_view() {
            cx.on_next_frame(window, |_, _, cx| cx.notify());
        }
        cx.notify();
    }

    fn focus_selected_route_point(&mut self, cx: &mut Context<Self>) {
        let role = self.selected.get();
        let Some(point_index) = selected_route_point_index(
            &self.route_point_draft,
            role,
            self.project_geometry.as_ref(),
        ) else {
            return;
        };
        let Some(geometry) = self.project_geometry.as_ref() else {
            return;
        };
        let mut camera = self.camera.get();
        if matches!(
            camera.focus_route_point(geometry, role, point_index),
            Ok(true)
        ) {
            self.camera.set(camera);
            cx.notify();
        }
    }

    fn inspect_selected_route_point(&mut self, cx: &mut Context<Self>) -> bool {
        let role = self.selected.get();
        let Some(point_index) = selected_route_point_index(
            &self.route_point_draft,
            role,
            self.project_geometry.as_ref(),
        ) else {
            return false;
        };
        let Some(geometry) = self.project_geometry.as_ref() else {
            return false;
        };
        let mut camera = self.camera.get();
        match camera.inspect_route_point(geometry, role, point_index) {
            Ok(true) => {
                self.route_inspection_notice = None;
                self.camera.set(camera);
                cx.notify();
                true
            }
            Ok(false) => false,
            Err(error) => {
                self.route_inspection_notice = Some(RouteInspectionNotice {
                    project_revision: self.project_revision,
                    role,
                    point_index,
                    message: format!("Local view unavailable: {error:#}"),
                });
                cx.notify();
                false
            }
        }
    }

    fn update_route_measurement_target(&mut self, keystroke: &gpui::Keystroke) -> bool {
        update_route_point_number_input(&mut self.route_measurement_target_input, keystroke)
    }

    fn measure_selected_route_to_target(&mut self, cx: &mut Context<Self>) -> bool {
        let role = self.selected.get();
        let Some(source_point_index) = selected_route_point_index(
            &self.route_point_draft,
            role,
            self.project_geometry.as_ref(),
        ) else {
            return false;
        };
        let Some(route) = self
            .project_geometry
            .as_ref()
            .and_then(|geometry| route_for_role(geometry, role))
        else {
            return false;
        };
        let target_input = self.route_measurement_target_input.clone();
        let outcome = match parse_route_point_number(&target_input, route.points().len()) {
            Ok(target_point_index) => {
                match measure_route_vertices(route, source_point_index, target_point_index) {
                    Ok((chord_distance, centerline_distance)) => {
                        RouteMeasurementOutcome::Measured {
                            target_point_index,
                            chord_distance,
                            centerline_distance,
                        }
                    }
                    Err(error) => RouteMeasurementOutcome::Unavailable {
                        target_point_index,
                        message: format!("Measurement unavailable · {error}"),
                    },
                }
            }
            Err(message) => RouteMeasurementOutcome::InvalidTarget {
                input: target_input,
                message,
            },
        };
        self.route_measurement_notice = Some(RouteMeasurementNotice {
            project_revision: self.project_revision,
            role,
            source_point_index,
            outcome,
        });
        cx.notify();
        true
    }

    fn move_route_point_selection(&mut self, delta: isize) -> Option<RouteDraftNavigationRequest> {
        let role = self.selected.get();
        let point_count = self
            .project_geometry
            .as_ref()
            .and_then(|geometry| route_for_role(geometry, role))
            .map(|route| route.points().len())?;
        let next_index = if delta < 0 {
            self.route_point_draft
                .point_index
                .checked_sub(delta.unsigned_abs())
        } else {
            self.route_point_draft
                .point_index
                .checked_add(delta as usize)
        };
        let next_index = next_index.filter(|index| *index < point_count)?;
        let request = self.request_route_point_navigation(RouteDraftNavigationTarget::Point {
            role,
            point_index: next_index,
        });
        if request == RouteDraftNavigationRequest::Proceed
            && self.route_point_draft.point_index != next_index
        {
            if let Some(route) = self
                .project_geometry
                .as_ref()
                .and_then(|geometry| route_for_role(geometry, role))
            {
                self.route_point_draft.load_point(route, role, next_index);
            }
        }
        Some(request)
    }

    fn move_route_point_selection_from_control(
        &mut self,
        delta: isize,
        activated_stop: RoutePointFocusStop,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(request) = self.move_route_point_selection(delta) else {
            return false;
        };
        if request == RouteDraftNavigationRequest::ConfirmationRequired {
            window.focus(&self.route_draft_action_focus, cx);
            cx.notify();
            reveal_inspector_target_after_frame(
                self.route_draft_action_scroll_target.clone(),
                window,
                cx,
            );
            return true;
        }
        let route = self
            .project_geometry
            .as_ref()
            .and_then(|geometry| route_for_role(geometry, self.selected.get()))
            .expect("successful route-point navigation has a selected route");
        if let Some(target) = route_point_focus_after_navigation(
            activated_stop,
            self.route_point_draft.point_index,
            route.points().len(),
        ) {
            let focus = match target {
                RoutePointFocusStop::Previous => &self.route_point_previous_focus,
                RoutePointFocusStop::Next => &self.route_point_next_focus,
                RoutePointFocusStop::X => &self.route_point_coordinate_focus[0],
                RoutePointFocusStop::PointNumber | RoutePointFocusStop::Go => return true,
                RoutePointFocusStop::Y | RoutePointFocusStop::Z | RoutePointFocusStop::Apply => {
                    return true
                }
            };
            window.focus(focus, cx);
            let scroll_target = self.route_point_scroll_targets[target.index()].clone();
            if scroll_target.scroll_editor_into_view() {
                cx.on_next_frame(window, |_, _, cx| cx.notify());
            }
        }
        true
    }

    fn apply_route_point_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(role) = self.route_point_draft.role else {
            self.route_point_draft.error =
                Some("Open a V2 routed project and select an outbound or return wire".to_owned());
            cx.notify();
            return false;
        };
        let result = apply_route_point_edit_to_design(
            &mut self.model,
            &mut self.project_geometry,
            &self.component_ids,
            &mut self.wire_drafts,
            &mut self.run,
            &mut self.show_results,
            &mut self.absolute_tolerance_input,
            &mut self.relative_tolerance_input,
            &mut self.tolerance_applied,
            &mut self.visible_run_id,
            &self.project_name,
            role,
            self.route_point_draft.point_index,
            [
                self.route_point_draft.coordinates_m[0].as_str(),
                self.route_point_draft.coordinates_m[1].as_str(),
                self.route_point_draft.coordinates_m[2].as_str(),
            ],
            self.worker_command.is_some(),
        );
        match result {
            Ok(ModelEditOutcome::Changed) => {
                self.route_draft_navigation.pending = None;
                self.route_point_draft.error = None;
                self.route_inspection_notice = None;
                self.route_measurement_notice = None;
                if let Some(geometry) = self.project_geometry.as_ref() {
                    if let Ok(camera) = viewport::CameraState::for_project_geometry(geometry) {
                        self.camera.set(camera);
                    }
                }
                if let Some(route) = self
                    .project_geometry
                    .as_ref()
                    .and_then(|geometry| route_for_role(geometry, role))
                {
                    self.route_point_draft.load_point(
                        route,
                        role,
                        self.route_point_draft.point_index,
                    );
                }
                cx.notify();
                true
            }
            Ok(ModelEditOutcome::Unchanged) => {
                self.route_draft_navigation.pending = None;
                self.route_point_draft.error = None;
                cx.notify();
                true
            }
            Err(error) => {
                self.route_point_draft.error = Some(error);
                cx.notify();
                let scroll_target =
                    self.route_point_scroll_targets[RoutePointFocusStop::Apply.index()].clone();
                cx.on_next_frame(window, move |_, window, cx| {
                    // Pinned GPUI drains next-frame callbacks before drawing. The
                    // first callback can therefore run before the error row is
                    // prepainted; request a frame with the updated editor, then read
                    // the target bounds captured by that frame's prepaint.
                    cx.notify();
                    cx.on_next_frame(window, move |_, _, cx| {
                        if scroll_target.scroll_editor_into_view() {
                            cx.notify();
                        }
                    });
                });
                false
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ModelEditOutcome {
    Changed,
    Unchanged,
}

/// Applies a validated load edit and invalidates only results produced from a
/// different design. All validation completes before any authoritative state
/// or run history is replaced.
#[allow(clippy::too_many_arguments)]
fn apply_load_resistance_edit(
    model: &mut Option<SimulationModel>,
    run: &mut DeliveredRun,
    show_results: &mut bool,
    absolute_tolerance_input: &mut String,
    relative_tolerance_input: &mut String,
    tolerance_applied: &mut bool,
    visible_run_id: &mut Option<u64>,
    draft: &str,
    worker_active: bool,
) -> Result<ModelEditOutcome, String> {
    if worker_active {
        return Err("Load editing is unavailable while simulation is running".to_owned());
    }
    let current_model = model
        .as_ref()
        .ok_or_else(|| "No valid simulation model is available".to_owned())?;
    let value = draft
        .trim()
        .parse::<f64>()
        .map_err(|_| "Enter a finite, positive load resistance in ohms".to_owned())?;
    if !value.is_finite() || value <= 0.0 {
        return Err("Load resistance must be finite and greater than zero".to_owned());
    }
    let resistance =
        Ohms::new(value).map_err(|error| format!("Invalid load resistance: {error}"))?;
    if resistance == current_model.config().load_resistance {
        return Ok(ModelEditOutcome::Unchanged);
    }

    let mut config = current_model.config().clone();
    config.load_resistance = resistance;
    let candidate = SimulationModel::new(config)
        .map_err(|error| format!("Load configuration is invalid: {error}"))?;

    // Commit all state changes only after the candidate model validates.
    *model = Some(candidate);
    *run = DeliveredRun {
        status: "Load updated · next run starts at t = 0 s".to_owned(),
        ..Default::default()
    };
    *show_results = false;
    absolute_tolerance_input.clear();
    relative_tolerance_input.clear();
    *tolerance_applied = false;
    *visible_run_id = None;
    Ok(ModelEditOutcome::Changed)
}

/// Applies a typed battery edit only after both unit construction and complete
/// candidate-model validation succeed. The inspector exposes only parameters
/// supported by the current flat-OCV equivalent-circuit model.
#[allow(clippy::too_many_arguments)]
fn apply_battery_parameter_edit(
    model: &mut Option<SimulationModel>,
    run: &mut DeliveredRun,
    show_results: &mut bool,
    absolute_tolerance_input: &mut String,
    relative_tolerance_input: &mut String,
    tolerance_applied: &mut bool,
    visible_run_id: &mut Option<u64>,
    parameter: BatteryParameter,
    draft: &str,
    worker_active: bool,
) -> Result<ModelEditOutcome, String> {
    if worker_active {
        return Err(format!(
            "{} editing is unavailable while simulation is running",
            parameter.label()
        ));
    }
    let current_model = model
        .as_ref()
        .ok_or_else(|| "No valid simulation model is available".to_owned())?;
    let domain = if parameter.requires_positive() {
        "finite, positive"
    } else {
        "finite, non-negative"
    };
    let value = draft.trim().parse::<f64>().map_err(|_| {
        format!(
            "Enter a {domain} {} in {}",
            parameter.label().to_lowercase(),
            parameter.unit()
        )
    })?;
    if !value.is_finite() || (parameter.requires_positive() && value <= 0.0) || value < 0.0 {
        return Err(format!(
            "{} must be finite and {}",
            parameter.label(),
            if parameter.requires_positive() {
                "greater than zero"
            } else {
                "non-negative"
            }
        ));
    }

    let mut config = current_model.config().clone();
    let unchanged = match parameter {
        BatteryParameter::Capacity => {
            let capacity = AmpHours::new(value)
                .map_err(|error| format!("Invalid battery capacity: {error}"))?;
            let unchanged = capacity == config.battery.capacity;
            config.battery.capacity = capacity;
            unchanged
        }
        BatteryParameter::InternalResistance => {
            let resistance = Ohms::new(value)
                .map_err(|error| format!("Invalid battery internal resistance: {error}"))?;
            let unchanged = resistance == config.battery.internal_resistance;
            config.battery.internal_resistance = resistance;
            unchanged
        }
        BatteryParameter::NominalVoltage => {
            let voltage = Volts::new(value)
                .map_err(|error| format!("Invalid battery nominal voltage: {error}"))?;
            let unchanged = voltage == config.battery.nominal_voltage;
            config.battery.nominal_voltage = voltage;
            unchanged
        }
        BatteryParameter::CutoffVoltage => {
            let voltage = Volts::new(value)
                .map_err(|error| format!("Invalid battery voltage cutoff: {error}"))?;
            let unchanged = voltage == config.battery.cutoff_voltage;
            config.battery.cutoff_voltage = voltage;
            unchanged
        }
    };
    if unchanged {
        return Ok(ModelEditOutcome::Unchanged);
    }
    let candidate = SimulationModel::new(config)
        .map_err(|error| format!("{} configuration is invalid: {error}", parameter.label()))?;

    // Invalidate reports and tolerance assessment only after the full new
    // design is valid. `run_counter` is not passed here, so run identities stay
    // monotonic when the next session starts.
    *model = Some(candidate);
    *run = DeliveredRun {
        status: format!("{} updated · next run starts at t = 0 s", parameter.label()),
        ..Default::default()
    };
    *show_results = false;
    absolute_tolerance_input.clear();
    relative_tolerance_input.clear();
    *tolerance_applied = false;
    *visible_run_id = None;
    Ok(ModelEditOutcome::Changed)
}

/// Applies a wire-local or shared thermal edit only after its typed input and
/// complete candidate model have both validated. The current lumped wire
/// model supports Copper and Aluminum with AWG 0–40, positive physical length,
/// a shared ambient temperature, and a shared nonnegative convection coefficient.
#[allow(clippy::too_many_arguments)]
fn apply_wire_edit_to_model(
    model: &mut Option<SimulationModel>,
    run: &mut DeliveredRun,
    show_results: &mut bool,
    absolute_tolerance_input: &mut String,
    relative_tolerance_input: &mut String,
    tolerance_applied: &mut bool,
    visible_run_id: &mut Option<u64>,
    wire_index: usize,
    edit: WireEdit,
    draft: &str,
    worker_active: bool,
) -> Result<ModelEditOutcome, String> {
    let wire_name = match wire_index {
        0 => "Outbound wire",
        1 => "Return wire",
        _ => return Err("Select an outbound or return wire to edit".to_owned()),
    };
    let edit_name = match edit {
        WireEdit::Material(_) => wire_name.to_owned(),
        WireEdit::Awg => format!("{wire_name} conductor size"),
        WireEdit::Length => format!("{wire_name} conductor length"),
        WireEdit::InitialTemperature => format!("{wire_name} initial temperature"),
        WireEdit::AmbientTemperature => "Shared ambient temperature".to_owned(),
        WireEdit::Convection => "Shared convection coefficient".to_owned(),
    };
    if worker_active {
        return Err(format!(
            "{edit_name} editing is unavailable while simulation is running"
        ));
    }
    let current_model = model
        .as_ref()
        .ok_or_else(|| "No valid simulation model is available".to_owned())?;
    let mut config = current_model.config().clone();
    let wire = &mut config.conductors[wire_index];
    let unchanged = match edit {
        WireEdit::Material(material) => {
            let unchanged = wire.material == material;
            wire.material = material;
            unchanged
        }
        WireEdit::Awg => {
            let awg = draft.trim().parse::<u8>().map_err(|_| {
                "AWG must be a whole number in the supported range 0 through 40".to_owned()
            })?;
            if awg > 40 {
                return Err("AWG must be in the supported range 0 through 40".to_owned());
            }
            let unchanged = wire.awg == awg;
            wire.awg = awg;
            unchanged
        }
        WireEdit::Length => {
            let value = draft.trim().parse::<f64>().map_err(|_| {
                "Wire length must be finite and greater than zero metres".to_owned()
            })?;
            if !value.is_finite() || value <= 0.0 {
                return Err("Wire length must be finite and greater than zero metres".to_owned());
            }
            let length =
                Meters::new(value).map_err(|error| format!("Invalid wire length: {error}"))?;
            let unchanged = wire.length == length;
            wire.length = length;
            unchanged
        }
        WireEdit::InitialTemperature => {
            let value = draft.trim().parse::<f64>().map_err(|_| {
                "Initial wire temperature must be finite and within the material profile range in °C".to_owned()
            })?;
            let temperature = Celsius::new(value)
                .map_err(|error| format!("Invalid initial wire temperature: {error}"))?;
            let unchanged = config.initial_wire_temperatures[wire_index] == temperature;
            config.initial_wire_temperatures[wire_index] = temperature;
            unchanged
        }
        WireEdit::AmbientTemperature => {
            let value = draft.trim().parse::<f64>().map_err(|_| {
                "Shared ambient temperature must be finite and within both material profile ranges in °C".to_owned()
            })?;
            let temperature = Celsius::new(value)
                .map_err(|error| format!("Invalid shared ambient temperature: {error}"))?;
            let unchanged = config.ambient_temperature == temperature;
            config.ambient_temperature = temperature;
            unchanged
        }
        WireEdit::Convection => {
            let value = draft.trim().parse::<f64>().map_err(|_| {
                "Shared convection coefficient must be finite and non-negative in W/(m²·K)"
                    .to_owned()
            })?;
            if !value.is_finite() || value < 0.0 {
                return Err(
                    "Shared convection coefficient must be finite and non-negative in W/(m²·K)"
                        .to_owned(),
                );
            }
            let coefficient = WattsPerSquareMeterKelvin::new(value)
                .map_err(|error| format!("Invalid shared convection coefficient: {error}"))?;
            let unchanged = config.convection_coefficient == coefficient;
            config.convection_coefficient = coefficient;
            unchanged
        }
    };
    if unchanged {
        return Ok(ModelEditOutcome::Unchanged);
    }
    let candidate = SimulationModel::new(config)
        .map_err(|error| format!("{edit_name} configuration is invalid: {error}"))?;

    // Preserve the visible run counter; only invalidate results belonging to
    // the prior conductor design after the candidate has validated.
    *model = Some(candidate);
    *run = DeliveredRun {
        status: format!("{edit_name} updated · next run starts at t = 0 s"),
        ..Default::default()
    };
    *show_results = false;
    absolute_tolerance_input.clear();
    relative_tolerance_input.clear();
    *tolerance_applied = false;
    *visible_run_id = None;
    Ok(ModelEditOutcome::Changed)
}

#[derive(Default)]
struct DeliveredRun {
    solver_diagnostic: Option<String>,
    result: Option<ResultSnapshot>,
    session: Option<RunSession>,
    status: String,
}

impl DeliveredRun {
    fn new_session(session: RunSession) -> Self {
        Self {
            session: Some(session),
            ..Default::default()
        }
    }

    fn update(&mut self, mut delivery: Self) {
        if delivery.solver_diagnostic.is_none() {
            delivery.solver_diagnostic = self.solver_diagnostic.take();
        }
        *self = delivery;
    }

    fn cancel_retained(&mut self) {
        self.status = match self.session.take() {
            Some(session) => session.cancellation_status(self.solver_diagnostic.as_deref()),
            None => "No active simulation to cancel".to_owned(),
        };
    }
}

impl WorkerCompletion {
    fn deliver(self, pending: WorkerCommand) -> DeliveredRun {
        let Self { session, finish } = self;
        let canceled = pending == WorkerCommand::Cancel || finish == WorkerFinish::Canceled;
        let time_s = session.state.time().get();
        let status = if canceled {
            session.cancellation_status(finish.solver_error())
        } else {
            match &finish {
                WorkerFinish::Paused => format!(
                    "Paused at t = {time_s:.3} s · Resume target = {:.3} s",
                    session.target_time_s
                ),
                WorkerFinish::SingleStep => format!("Single step complete · t = {time_s:.3} s"),
                WorkerFinish::ReachedTarget => format!("Complete · reached t = {time_s:.3} s"),
                WorkerFinish::ReachedTargetWithinResolution => format!(
                    "Complete within clock resolution · target {} s · last sample {time_s} s",
                    session.target_time_s
                ),
                WorkerFinish::Cutoff => format!(
                    "Stopped · {}",
                    session
                        .state
                        .stop_event()
                        .expect("cutoff carries an engine event")
                ),
                WorkerFinish::SolverError(error) => format!("Simulation error · {error}"),
                WorkerFinish::Canceled => unreachable!(),
            }
        };
        DeliveredRun {
            solver_diagnostic: finish.solver_error().map(str::to_owned),
            result: ResultSnapshot::from_session(&session, finish, canceled),
            session: (!canceled).then_some(session),
            status,
        }
    }
}

impl ResultSnapshot {
    fn from_session(session: &RunSession, finish: WorkerFinish, canceled: bool) -> Option<Self> {
        let report = session.reports.last()?;
        Some(Self {
            finish,
            canceled,
            time_s: session.state.time().get(),
            soc: session.state.state_of_charge(),
            current_a: report.current.get(),
            terminal_v: report.battery_terminal_voltage.get(),
            wire_temperatures_c: report
                .conductor_temperatures
                .map(|temperature| temperature.get()),
            ledger: *session.state.energy(),
            residual_j: report.energy_residual.get(),
            scope: report.energy_accounting_scope,
            reports: session.reports.clone(),
            plot_data: Arc::new(OnceLock::new()),
            stop: session.state.stop_event().copied(),
        })
    }

    fn header(&self) -> String {
        let outcome = match (&self.finish, self.canceled) {
            (_, true) | (WorkerFinish::Canceled, _) => "cancellation",
            (WorkerFinish::ReachedTarget, false) => "target completion",
            (WorkerFinish::ReachedTargetWithinResolution, false) => {
                "target completion within clock resolution"
            }
            (WorkerFinish::Paused, false) => "a pause",
            (WorkerFinish::SingleStep, false) => "a single step",
            (WorkerFinish::Cutoff, false) => "a battery cutoff",
            (WorkerFinish::SolverError(_), false) => "a solver error",
        };
        let mut detail = String::new();
        if let Some(event) = self.stop {
            detail.push_str(&format!(" · {event}"));
        }
        if let Some(error) = self.finish.solver_error() {
            detail.push_str(&format!(" · {error}"));
        }
        format!(
            "Last sample · {:.3} s · {} report{} · Snapshot captured after {outcome}{detail} · scroll for ledger/tolerance",
            self.time_s,
            self.reports.len(),
            if self.reports.len() == 1 { "" } else { "s" },
        )
    }
}

async fn run_session_worker<F: std::future::Future<Output = ()>>(
    mut session: RunSession,
    command: Arc<AtomicU8>,
    max_steps: Option<usize>,
    yield_batch: impl Fn() -> F,
) -> WorkerCompletion {
    let mut steps_completed = 0;
    loop {
        if let Some(finish) = session_finish_if_ready(
            &session,
            WorkerCommand::pending(&command),
            max_steps,
            steps_completed,
        ) {
            return WorkerCompletion { session, finish };
        }

        let step_size = match session.next_step() {
            Ok(Some(step_size)) => step_size,
            Ok(None) => {
                return WorkerCompletion {
                    session,
                    finish: WorkerFinish::ReachedTargetWithinResolution,
                }
            }
            Err(error) => {
                return WorkerCompletion {
                    session,
                    finish: WorkerFinish::SolverError(error.to_string()),
                };
            }
        };
        match step(&session.model, &mut session.state, step_size) {
            Ok(report) => {
                session.reports.push(report);
                steps_completed += 1;
            }
            Err(error) => {
                return WorkerCompletion {
                    session,
                    finish: WorkerFinish::SolverError(error.to_string()),
                };
            }
        }

        // Yield regularly so GPUI can service pause/cancel input. This affects
        // wall-clock scheduling only; every physics update remains a fixed
        // simulation step and is independent of render cadence.
        if steps_completed % 32 == 0 {
            yield_batch().await;
        }
    }
}

fn session_finish_if_ready(
    session: &RunSession,
    command: WorkerCommand,
    max_steps: Option<usize>,
    steps_completed: usize,
) -> Option<WorkerFinish> {
    if session.state.stop_event().is_some() {
        return Some(WorkerFinish::Cutoff);
    }
    match command {
        WorkerCommand::Pause => return Some(WorkerFinish::Paused),
        WorkerCommand::Cancel => return Some(WorkerFinish::Canceled),
        WorkerCommand::Continue => {}
    }
    if max_steps.is_some_and(|limit| steps_completed >= limit) {
        return Some(WorkerFinish::SingleStep);
    }
    if session.state.time().get() >= session.target_time_s {
        return Some(WorkerFinish::ReachedTarget);
    }
    None
}

fn parse_absolute_target(input: &str, current_time_s: f64) -> Result<f64, &'static str> {
    let target = input
        .trim()
        .parse::<f64>()
        .map_err(|_| "enter a finite absolute time in seconds")?;
    if !target.is_finite() {
        return Err("enter a finite absolute time in seconds");
    }
    if target <= current_time_s {
        return Err("target must be later than current simulation time");
    }
    Seconds::new(target)
        .map(|seconds| seconds.get())
        .map_err(|_| "target is outside the supported time range")
}

fn format_target_time(time_s: f64) -> String {
    if time_s.fract() == 0.0 {
        format!("{time_s:.0}")
    } else {
        format!("{time_s}")
    }
}

fn load_project_file(path: &FsPath) -> Result<Project, String> {
    if path.as_os_str().is_empty() {
        return Err("Enter a project file path before opening".to_owned());
    }
    let contents = fs::read_to_string(path)
        .map_err(|error| format!("Could not read {}: {error}", path.display()))?;
    Project::from_json(&contents)
        .map_err(|error| format!("Could not open {}: {error}", path.display()))
}

fn project_geometry_route_summaries(geometry: Option<&ProjectGeometry>) -> [Option<String>; 2] {
    let Some(geometry) = geometry else {
        return [None, None];
    };
    [
        Some(route_summary(geometry.outbound())),
        Some(route_summary(geometry.return_conductor())),
    ]
}

fn route_summary(route: &Polyline3) -> String {
    let segment_count = route.segment_count();
    let segment_noun = if segment_count == 1 {
        "segment"
    } else {
        "segments"
    };
    format!(
        "Route centerline: {segment_count} {segment_noun}, {}. Edit SI points in Geometry; component placement, terminal locations, and conductor diameter are not modeled.",
        route_length_display(route.total_length().get())
    )
}

fn load_workbench_project_file(path: &FsPath) -> Result<Project, String> {
    load_project_file(path)
}

fn commit_workbench_project_file(
    path: &FsPath,
    commit: impl FnOnce(Project),
) -> Result<(), String> {
    let project = load_workbench_project_file(path)?;
    commit(project);
    Ok(())
}

fn project_from_workbench_design(
    name: impl Into<String>,
    model: &SimulationModel,
    geometry: Option<ProjectGeometry>,
    component_ids: &ProjectComponentIds,
) -> Result<Project, electrocad_project::ProjectError> {
    let project = match geometry {
        Some(geometry) => Project::new_with_geometry(name, model.config().clone(), geometry),
        None => Project::new(name, model.config().clone()),
    }?;
    Ok(project.with_component_ids(component_ids.clone()))
}

fn save_project_file(path: &FsPath, project: &Project) -> Result<(), String> {
    if path.as_os_str().is_empty() {
        return Err("Enter a project file path before saving".to_owned());
    }
    let json = project
        .to_json_pretty()
        .map_err(|error| format!("Could not encode project: {error}"))?;
    let file_name = path
        .file_name()
        .ok_or_else(|| "Project path must include a file name".to_owned())?
        .to_string_lossy();
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| FsPath::new("."));
    static TEMP_FILE_SEQUENCE: AtomicU64 = AtomicU64::new(0);
    let sequence = TEMP_FILE_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    let temporary_path = parent.join(format!(
        ".{file_name}.tmp-{}-{sequence}",
        std::process::id()
    ));

    if let Err(error) = fs::write(&temporary_path, json) {
        let _ = fs::remove_file(&temporary_path);
        return Err(format!(
            "Could not write temporary project file {}: {error}",
            temporary_path.display()
        ));
    }
    if let Err(error) = fs::rename(&temporary_path, path) {
        let _ = fs::remove_file(&temporary_path);
        return Err(format!("Could not replace {}: {error}", path.display()));
    }
    Ok(())
}

fn save_picker_location(current_path: &str) -> (PathBuf, String) {
    let current_path = PathBuf::from(current_path.trim());
    let suggested_name = current_path
        .file_name()
        .and_then(|name| name.to_str())
        .filter(|name| !name.is_empty())
        .unwrap_or("electrocad.json")
        .to_owned();
    let directory = current_path
        .parent()
        .filter(|directory| !directory.as_os_str().is_empty() && directory.is_dir())
        .map(PathBuf::from)
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_else(|| PathBuf::from("."));
    (directory, suggested_name)
}

impl Render for Workbench {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.update_run_until_focus_recovery(window, cx);
        if let Some(role) = self.viewport_pending_role.take() {
            self.request_role_selection_from_control(role, window, cx);
        }
        self.route_point_draft
            .synchronize(self.project_geometry.as_ref(), self.selected.get());
        let selected_point_for_viewport = selected_route_point_index(
            &self.route_point_draft,
            self.selected.get(),
            self.project_geometry.as_ref(),
        );
        let window_width = window.bounds().size.width.0;
        let window_height = window.bounds().size.height.0;
        let window_size = (window_width.to_bits(), window_height.to_bits());
        if self.last_window_size != Some(window_size) {
            self.last_window_size = Some(window_size);
            // The GPU canvas reports its logical bounds while drawing. Ask for
            // one frame after that paint before rebuilding the metric overlay,
            // so a resize cannot leave its target-plane scale tied to the old
            // viewport dimensions.
            cx.on_next_frame(window, |_, window, cx| {
                cx.notify();
                cx.on_next_frame(window, |_, _, cx| cx.notify());
            });
            if self.left_sidebar_tab == LeftSidebarTab::Design {
                self.reveal_selected_hierarchy_role_after_frame(window, cx);
                self.reveal_focused_wire_material_after_frame(window, cx);
            }
        }
        let compact = window_width < 1_180.0;
        let compact_sidebar = compact || window_height < 800.0;
        let left_width = if compact { 164.0 } else { 226.0 };
        let right_width = if compact { 210.0 } else { 282.0 };
        let viewport_min_width = if compact { 220.0 } else { 260.0 };
        let dense = window_width < 1_080.0 || window_height < 700.0;
        let scene = self.viewport_scene.clone();
        let viewport_error = self.viewport_error.clone();
        let viewport_fault = self.viewport_fault.clone();
        let camera = self.camera.clone();
        let viewport_pointer_state = self.viewport_pointer_state.clone();
        let viewport_pending_ui_update = self.viewport_pending_ui_update.clone();
        let hierarchy_focus = self.hierarchy_focus.clone();
        let library_role_focus = std::array::from_fn(|index| {
            let focus = self.hierarchy_focus[index].clone();
            let is_focused = focus.is_focused(window);
            (focus, is_focused)
        });
        let project_dirty = self.project_is_dirty();

        let tree_rows: Vec<_> = ROLE_ORDER
            .into_iter()
            .map(|part| {
                let focus = hierarchy_focus[part.order_index()].clone();
                let is_focused =
                    focus.is_focused(window) || self.keyboard_focused_hierarchy_role == Some(part);
                tree_row(
                    cx,
                    HierarchyRowOptions {
                        part,
                        selected: self.selected.get() == part,
                        model: self.model.as_ref(),
                        focus,
                        sibling_focus: hierarchy_focus.clone(),
                        scroll_anchor: self.hierarchy_role_scroll_anchors[part.order_index()]
                            .clone(),
                        is_focused,
                    },
                )
            })
            .collect();

        let battery_hierarchy_shortcut = div()
            .px_1()
            .bg(rgb(PANEL_ALT))
            .border_1()
            .border_color(rgb(BORDER))
            .rounded_md()
            .text_xs()
            .text_color(rgb(ACCENT))
            .id("hierarchy-select-battery")
            .tab_index(HIERARCHY_BATTERY_SHORTCUT_TAB_INDEX)
            .tab_stop(HIERARCHY_BATTERY_SHORTCUT_IS_TAB_STOP)
            .role(gpui::accesskit::Role::Button)
            .aria_label("Select Battery")
            .aria_description("Pointer shortcut to select Battery and reveal its hierarchy row.")
            .on_click(cx.listener(|this, _, window, cx| {
                let target = HIERARCHY_BATTERY_SHORTCUT_TARGET;
                let confirmation_pending =
                    this.request_role_selection_from_control(target, window, cx);
                if !confirmation_pending {
                    this.keyboard_focused_hierarchy_role = Some(target);
                    this.reveal_hierarchy_target(target, window, cx);
                    window.focus(&this.hierarchy_focus[target.order_index()], cx);
                }
                cx.notify();
            }))
            .child("Battery");
        let hierarchy_scroll_offset = self.hierarchy_scroll.offset().y;
        let hierarchy_scroll_max = self.hierarchy_scroll.max_offset().y;
        let hierarchy_scroll_up = hierarchy_scroll_button(
            cx,
            HierarchyScrollDirection::Up,
            hierarchy_scroll_can_step(
                hierarchy_scroll_offset,
                hierarchy_scroll_max,
                HierarchyScrollDirection::Up,
            ),
        );
        let hierarchy_scroll_down = hierarchy_scroll_button(
            cx,
            HierarchyScrollDirection::Down,
            hierarchy_scroll_can_step(
                hierarchy_scroll_offset,
                hierarchy_scroll_max,
                HierarchyScrollDirection::Down,
            ),
        );
        let hierarchy_scroll_hint = div()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .child(div().text_xs().text_color(rgb(DIM)).child("Scroll"))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(2.0))
                    .child(hierarchy_scroll_up)
                    .child(hierarchy_scroll_down)
                    .child(battery_hierarchy_shortcut),
            );
        let hierarchy_header = div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(4.0))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(section_label("Hierarchy"))
                    .child(div().text_xs().text_color(rgb(MUTED)).child("4 roles")),
            )
            .when(window_height < 800.0, |header| {
                header.child(hierarchy_scroll_hint)
            })
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(DIM))
                    .child("Tab · ↑/↓ · Enter/Space"),
            )
            .into_any_element();
        let design_content = div()
            .flex()
            .flex_col()
            .gap(px(if compact_sidebar { 6.0 } else { 12.0 }))
            .child(
                div()
                    .id("physical-hierarchy")
                    .flex_none()
                    .role(gpui::accesskit::Role::Tree)
                    .aria_label("Physical component hierarchy")
                    .children(tree_rows),
            )
            .when(!compact, |panel| {
                panel.child(
                    div()
                        .flex_none()
                        .p_2()
                        .bg(rgb(0x19251f))
                        .border_1()
                        .border_color(rgb(0x2e5641))
                        .rounded_md()
                        .text_xs()
                        .text_color(rgb(GOOD))
                        .child("Closed series loop"),
                )
            })
            .into_any_element();
        let sidebar_content = match self.left_sidebar_tab {
            LeftSidebarTab::Design => design_content,
            LeftSidebarTab::Library => library_panel(
                cx,
                self.model.as_ref(),
                self.selected.clone(),
                library_role_focus,
                self.material_details_open,
                self.library_profile_action_controls.clone(),
                self.library_role_scroll_anchors.clone(),
            ),
        };
        let (sidebar_panel_id, sidebar_panel_label, sidebar_scroll) = match self.left_sidebar_tab {
            LeftSidebarTab::Design => (
                "sidebar-panel-design",
                "Design panel",
                self.hierarchy_scroll.clone(),
            ),
            LeftSidebarTab::Library => (
                "sidebar-panel-library",
                "Component and material library panel",
                self.library_scroll.clone(),
            ),
        };
        let sidebar_content_panel = div()
            .id(sidebar_panel_id)
            .flex_1()
            .min_h(px(0.0))
            .w_full()
            .overflow_y_scroll()
            .track_scroll(&sidebar_scroll)
            .on_scroll_wheel(cx.listener(|_, _, _, cx| cx.stop_propagation()))
            .role(gpui::accesskit::Role::TabPanel)
            .aria_label(sidebar_panel_label)
            .child(sidebar_content);
        let sidebar_tabs = left_sidebar_tabs(
            cx,
            self.left_sidebar_tab,
            self.design_tab_focus.clone(),
            self.library_tab_focus.clone(),
        );

        let library_copy_feedback = (self.left_sidebar_tab == LeftSidebarTab::Library)
            .then(|| self.library_copy_feedback.clone())
            .flatten();
        let library_copy_feedback_status = match library_copy_feedback {
            Some(message) => div()
                .min_h(px(24.0))
                .child(
                    div()
                        .px_2()
                        .py_1()
                        .bg(rgb(0x19251f))
                        .border_1()
                        .border_color(rgb(0x2e5641))
                        .rounded_md()
                        .text_xs()
                        .text_color(rgb(GOOD))
                        .id("library-copy-feedback")
                        .role(gpui::accesskit::Role::Status)
                        .aria_label(message.clone())
                        .child(message),
                )
                .into_any_element(),
            None => div().min_h(px(24.0)).into_any_element(),
        };
        let left = div()
            .w(px(left_width))
            .flex_none()
            .min_h(px(0.0))
            .flex()
            .flex_col()
            .gap(px(if compact_sidebar { 6.0 } else { 12.0 }))
            .p(px(if compact_sidebar { 8.0 } else { 12.0 }))
            .bg(rgb(PANEL))
            .border_1()
            .border_color(rgb(BORDER))
            .rounded_md()
            // Project's local stops 1–7 precede root-level workbench controls.
            .child(
                div().tab_group().child(project_panel(
                    window,
                    cx,
                    ProjectPanelOptions {
                        compact: compact_sidebar,
                        sidebar_width: left_width,
                        has_design: self.model.is_some(),
                        name: &self.project_name,
                        path: &self.project_path_input,
                        name_edit: &self.project_name_edit,
                        path_edit: &self.project_path_edit,
                        name_focused: self.project_name_focus.is_focused(window),
                        path_focused: self.project_path_focus.is_focused(window),
                        dirty: project_dirty,
                        route_draft_dirty: self
                            .route_point_draft
                            .differs_from_saved_point(self.project_geometry.as_ref()),
                        saved: self.project_saved_path.is_some(),
                        target_matches_saved: self.project_saved_path.as_ref().is_some_and(
                            |saved| saved == &PathBuf::from(self.project_path_input.trim()),
                        ),
                        active: self.worker_command.is_some() || self.project_picker_pending,
                        confirmation: self.project_open_confirmation,
                        open_canceled: self.project_open_canceled,
                        path_expanded: self.project_path_expanded,
                        error: self.project_error.as_deref(),
                        notice: self.project_notice.as_deref(),
                        name_focus: self.project_name_focus.clone(),
                        path_focus: self.project_path_focus.clone(),
                        path_toggle_focus: self.project_path_toggle_focus.clone(),
                        save_focus: self.project_save_focus.clone(),
                        save_as_focus: self.project_save_as_focus.clone(),
                        open_focus: self.project_open_focus.clone(),
                        replace_focus: self.project_replace_focus.clone(),
                        keep_focus: self.project_keep_focus.clone(),
                    },
                )),
            )
            .child(separator())
            .child(sidebar_tabs)
            .child(library_copy_feedback_status)
            .when(self.left_sidebar_tab == LeftSidebarTab::Design, |panel| {
                panel.child(hierarchy_header)
            })
            .child(sidebar_content_panel);

        let mut viewport_content = || {
            viewport_panel(
                cx,
                scene.clone(),
                viewport_error.clone(),
                viewport_fault.clone(),
                self.selected.clone(),
                self.viewport_pending_role.clone(),
                selected_point_for_viewport,
                camera.clone(),
                self.project_geometry.clone(),
                viewport_pointer_state.clone(),
                viewport_pending_ui_update.clone(),
                self.viewport_canvas_bounds.clone(),
                ViewportOptions {
                    fit_focus: self.fit_focus.clone(),
                    reset_focus: self.reset_focus.clone(),
                    focus_point_focus: self.route_point_focus_point_focus.clone(),
                    view_controls_toggle_focus: self.view_controls_toggle_focus.clone(),
                    view_controls_expanded: self.view_controls_expanded,
                    gizmo_focus: self.gizmo_focus.clone(),
                    min_width: viewport_min_width,
                    compact,
                },
            )
        };
        let tolerance_display = display_for_snapshot(
            self.run.result.as_ref(),
            self.tolerance_applied,
            &self.absolute_tolerance_input,
            &self.relative_tolerance_input,
        );
        let center = if let Some(result) = self.run.result.as_ref() {
            let content = if self.show_results {
                results_panel(
                    window,
                    cx,
                    result,
                    &self.absolute_tolerance_input,
                    &self.relative_tolerance_input,
                    &tolerance_display,
                    self.model.as_ref(),
                    self.absolute_tolerance_focus.clone(),
                    self.relative_tolerance_focus.clone(),
                    self.assess_tolerance_focus.clone(),
                    self.selected_result_sample,
                    self.results_chart_focus.clone(),
                    self.results_chart_details_focus.clone(),
                    self.results_chart_scroll_anchors.clone(),
                    self.results_chart_details_open,
                    self.results_previous_sample_focus.clone(),
                    self.results_next_sample_focus.clone(),
                    self.results_sample_details_focus.clone(),
                    self.results_sample_details_open,
                    self.results_sample_scroll_anchor.clone(),
                    &self.results_scroll,
                )
            } else {
                viewport_content()
            };
            div()
                .flex_1()
                .min_w(px(viewport_min_width))
                .min_h(px(0.0))
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .flex_none()
                        .flex()
                        .flex_row()
                        .gap_2()
                        .child(view_tab(
                            cx,
                            "Viewport",
                            !self.show_results,
                            false,
                            self.viewport_tab_focus.clone(),
                        ))
                        .child(view_tab(
                            cx,
                            "Results",
                            self.show_results,
                            true,
                            self.results_tab_focus.clone(),
                        )),
                )
                .child(content)
                .into_any_element()
        } else {
            viewport_content()
        };

        let right = inspector_panel(
            cx,
            self.selected.get(),
            self.model.as_ref(),
            self.model_error.as_deref(),
            right_width,
            &self.inspector_scroll,
            InspectorEditors {
                properties_scroll_focus: [
                    self.properties_scroll_up_focus.clone(),
                    self.properties_scroll_down_focus.clone(),
                ],
                project_geometry: self.project_geometry.as_ref(),
                route_inspection_notice: route_inspection_notice_for_point(
                    self.route_inspection_notice.as_ref(),
                    self.project_revision,
                    self.selected.get(),
                    selected_point_for_viewport,
                ),
                load: LoadEditorOptions {
                    value: &self.load_resistance_input,
                    error: self.load_resistance_error.as_deref(),
                    enabled: self.worker_command.is_none(),
                    input_focus: self.load_resistance_focus.clone(),
                    apply_focus: self.load_apply_focus.clone(),
                },
                battery: BatteryEditorOptions {
                    capacity_value: &self.battery_capacity_input,
                    capacity_error: self.battery_capacity_error.as_deref(),
                    resistance_value: &self.battery_resistance_input,
                    resistance_error: self.battery_resistance_error.as_deref(),
                    nominal_voltage_value: &self.battery_nominal_voltage_input,
                    nominal_voltage_error: self.battery_nominal_voltage_error.as_deref(),
                    cutoff_voltage_value: &self.battery_cutoff_voltage_input,
                    cutoff_voltage_error: self.battery_cutoff_voltage_error.as_deref(),
                    enabled: self.worker_command.is_none(),
                    capacity_input_focus: self.battery_capacity_focus.clone(),
                    capacity_apply_focus: self.battery_capacity_apply_focus.clone(),
                    resistance_input_focus: self.battery_resistance_focus.clone(),
                    resistance_apply_focus: self.battery_resistance_apply_focus.clone(),
                    nominal_voltage_input_focus: self.battery_nominal_voltage_focus.clone(),
                    nominal_voltage_apply_focus: self.battery_nominal_voltage_apply_focus.clone(),
                    cutoff_voltage_input_focus: self.battery_cutoff_voltage_focus.clone(),
                    cutoff_voltage_apply_focus: self.battery_cutoff_voltage_apply_focus.clone(),
                    scroll_targets: &self.battery_scroll_targets,
                },
                wire: WireEditorOptions {
                    drafts: &self.wire_drafts,
                    route_summaries: project_geometry_route_summaries(
                        self.project_geometry.as_ref(),
                    ),
                    ambient_temperature_value: &self.ambient_temperature_input,
                    ambient_temperature_error: self.ambient_temperature_error.as_deref(),
                    convection_value: &self.convection_input,
                    convection_error: self.convection_error.as_deref(),
                    enabled: self.worker_command.is_none(),
                    copper_focus: self.wire_copper_focus.clone(),
                    aluminum_focus: self.wire_aluminum_focus.clone(),
                    awg_focus: self.wire_awg_focus.clone(),
                    awg_apply_focus: self.wire_awg_apply_focus.clone(),
                    length_focus: self.wire_length_focus.clone(),
                    length_apply_focus: self.wire_length_apply_focus.clone(),
                    initial_temperature_focus: self.wire_initial_temperature_focus.clone(),
                    initial_temperature_apply_focus: self
                        .wire_initial_temperature_apply_focus
                        .clone(),
                    ambient_temperature_focus: self.wire_ambient_temperature_focus.clone(),
                    ambient_temperature_apply_focus: self
                        .wire_ambient_temperature_apply_focus
                        .clone(),
                    convection_focus: self.wire_convection_focus.clone(),
                    convection_apply_focus: self.wire_convection_apply_focus.clone(),
                    scroll_anchors: &self.wire_inspector_scroll_anchors,
                    scroll_targets: &self.wire_inspector_scroll_targets,
                    material_scroll_target: self.wire_material_scroll_target.clone(),
                },
                route_point: RoutePointEditorOptions {
                    draft: &self.route_point_draft,
                    pending_navigation: self.route_draft_navigation.pending,
                    draft_action_focus: self.route_draft_action_focus.clone(),
                    keep_editing_focus: self.route_draft_keep_focus.clone(),
                    draft_action_scroll_target: self.route_draft_action_scroll_target.clone(),
                    compact,
                    enabled: self.worker_command.is_none(),
                    point_number_focus: self.route_point_number_focus.clone(),
                    go_focus: self.route_point_go_focus.clone(),
                    previous_focus: self.route_point_previous_focus.clone(),
                    next_focus: self.route_point_next_focus.clone(),
                    coordinate_focus: self.route_point_coordinate_focus.clone(),
                    apply_focus: self.route_point_apply_focus.clone(),
                    scroll_targets: &self.route_point_scroll_targets,
                },
                route_point_inspect_local_focus: self.route_point_inspect_local_focus.clone(),
                route_point_return_to_editor_focus: self.route_point_return_to_editor_focus.clone(),
                route_measurement_target_input: &self.route_measurement_target_input,
                route_measurement_target_focus: self.route_measurement_target_focus.clone(),
                route_measurement_run_focus: self.route_measurement_run_focus.clone(),
                route_measurement_notice_scroll_target: self
                    .route_measurement_notice_scroll_target
                    .clone(),
                route_measurement_notice: route_measurement_notice_for_point(
                    self.route_measurement_notice.as_ref(),
                    self.project_revision,
                    self.selected.get(),
                    selected_point_for_viewport,
                ),
            },
        );

        let header = header_bar(cx, self, compact, project_dirty);
        let run_start_announcement = self
            .run_start_live_announcement
            .as_ref()
            .filter(|announcement| announcement.worker_generation == self.worker_generation)
            .map(|announcement| (announcement.worker_generation, announcement.message));
        let terminal_announcement =
            self.terminal_live_announcement
                .as_ref()
                .and_then(|announcement| {
                    terminal_announcement_is_current(
                        announcement.run_generation,
                        self.worker_generation,
                        &announcement.status,
                        &self.run.status,
                        self.worker_command.is_some(),
                    )
                    .then_some(announcement.message)
                });
        let sim_bar = simulation_bar(
            cx,
            self.worker_command.as_deref().map(WorkerCommand::pending),
            &self.run.status,
            run_start_announcement,
            terminal_announcement,
            self.run.result.as_ref(),
            self.model_error.as_deref(),
            self.run_focus.clone(),
            &self.target_time_input,
            self.target_focus.clone(),
            self.run_until_focus.clone(),
            self.pause_focus.clone(),
            self.resume_focus.clone(),
            self.single_step_focus.clone(),
            self.cancel_focus.clone(),
            self.run.session.as_ref(),
            &tolerance_display,
            SimulationBarLayout { compact, dense },
        );

        let work_area = div()
            .flex_1()
            .min_h(px(0.0))
            .flex()
            .flex_row()
            .gap(px(if compact { 6.0 } else { 8.0 }))
            .px(px(if compact { 6.0 } else { 10.0 }))
            .pb(px(if compact { 6.0 } else { 10.0 }))
            .child(left)
            .child(center)
            .child(right);

        let fidelity = div()
            .px_2()
            .py_1()
            .bg(rgb(0x2c2631))
            .border_1()
            .border_color(rgb(0x4a3b55))
            .rounded_md()
            .text_xs()
            .text_color(rgb(0xe4c5ef))
            .child("REDUCED-ORDER · SOURCE-BACKED MATERIAL PROFILES · APPROXIMATE");

        let command_palette = self.command_palette_open.then(|| command_palette(cx, self));

        div()
            .size_full()
            .id("electrocad-workbench")
            .track_focus(&self.root_focus)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                if this.handle_command_palette_key(&event.keystroke, window, cx) {
                    window.prevent_default();
                } else if event.keystroke.key == "tab" && !window.default_prevented() {
                    this.keyboard_focused_hierarchy_role = None;
                    if event.keystroke.modifiers.shift {
                        window.focus_prev(cx);
                    } else {
                        window.focus_next(cx);
                    }
                    cx.notify();
                    window.prevent_default();
                }
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    if this.keyboard_focused_hierarchy_role.take().is_some() {
                        cx.notify();
                    }
                }),
            )
            .flex()
            .flex_col()
            .bg(rgb(BG))
            .child(header)
            .child(work_area)
            .child(fidelity)
            .when_some(
                self.run.solver_diagnostic.as_ref(),
                |workbench, diagnostic| {
                    workbench.child(
                        div()
                            .flex_none()
                            .px_2()
                            .py_1()
                            .text_xs()
                            .bg(rgb(PANEL_ALT))
                            .text_color(rgb(ORANGE))
                            .child(format!("Last simulation error · {diagnostic}")),
                    )
                },
            )
            .child(sim_bar)
            .children(command_palette)
    }
}

fn left_sidebar_tabs(
    cx: &mut Context<Workbench>,
    selected: LeftSidebarTab,
    design_focus: FocusHandle,
    library_focus: FocusHandle,
) -> AnyElement {
    div()
        .id("sidebar-tab-list")
        .w_full()
        .flex()
        .gap_1()
        .role(gpui::accesskit::Role::TabList)
        .aria_label("Workbench sidebar views")
        .child(sidebar_tab_button(
            cx,
            "Design",
            LeftSidebarTab::Design,
            selected == LeftSidebarTab::Design,
            1,
            design_focus.clone(),
            [design_focus.clone(), library_focus.clone()],
        ))
        .child(sidebar_tab_button(
            cx,
            "Library",
            LeftSidebarTab::Library,
            selected == LeftSidebarTab::Library,
            2,
            library_focus.clone(),
            [design_focus, library_focus],
        ))
        .into_any_element()
}

fn sidebar_tab_button(
    cx: &mut Context<Workbench>,
    label: &'static str,
    tab: LeftSidebarTab,
    selected: bool,
    tab_index: isize,
    focus: FocusHandle,
    tab_focuses: [FocusHandle; 2],
) -> AnyElement {
    let accessible_name = label.to_owned();
    div()
        .id(format!("sidebar-tab-{label}"))
        .flex_1()
        .min_w(px(0.0))
        .px_2()
        .py_1()
        .bg(rgb(if selected { 0x23303c } else { PANEL }))
        .border_1()
        .border_color(rgb(if selected { ACCENT } else { BORDER }))
        .rounded_md()
        .text_xs()
        .text_color(rgb(if selected { TEXT } else { MUTED }))
        .tab_index(tab_index)
        .track_focus(&focus)
        .focus_visible(|style| style.border_2().border_color(rgb(ACCENT)))
        .role(gpui::accesskit::Role::Tab)
        .aria_label(accessible_name)
        .aria_selected(selected)
        .on_click(cx.listener(move |this, _, window, cx| {
            this.select_sidebar_tab(tab, window, cx);
            cx.notify();
        }))
        .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
            let key = event.keystroke.key.as_str();
            if key == "tab" {
                let reverse = event.keystroke.modifiers.shift;
                if tab == LeftSidebarTab::Library && selected {
                    this.reveal_library_target_on_tab(LibraryFocusStop::Tab, reverse, window, cx);
                }

                this.keyboard_focused_hierarchy_role =
                    sidebar_tab_hierarchy_focus_target(tab, selected, reverse);
                if let Some(role) = this.keyboard_focused_hierarchy_role {
                    this.reveal_hierarchy_target(role, window, cx);
                }
                if reverse {
                    window.focus_prev(cx);
                } else {
                    window.focus_next(cx);
                }
                window.prevent_default();
            } else {
                if let Some(target) = sidebar_tab_after_key(tab, key) {
                    this.select_sidebar_tab(target, window, cx);
                    let target_focus = match target {
                        LeftSidebarTab::Design => &tab_focuses[0],
                        LeftSidebarTab::Library => &tab_focuses[1],
                    };
                    window.focus(target_focus, cx);
                    cx.notify();
                    window.prevent_default();
                }
            }
        }))
        .child(label)
        .into_any_element()
}

fn library_panel(
    cx: &mut Context<Workbench>,
    model: Option<&SimulationModel>,
    selected: Rc<Cell<DischargeRoleId>>,
    hierarchy_focus: [(FocusHandle, bool); 4],
    material_details_open: Option<Material>,
    profile_action_controls: [ProfileActionFocusControl; 4],
    component_role_scroll_anchors: [ScrollAnchor; 4],
) -> AnyElement {
    let component_cards: Vec<_> = ComponentCatalogKind::ALL
        .into_iter()
        .map(|kind| {
            component_catalog_card(
                cx,
                kind,
                model,
                selected.clone(),
                &hierarchy_focus,
                &component_role_scroll_anchors,
            )
        })
        .collect();
    let materials: Vec<_> = [Material::Copper, Material::Aluminum]
        .into_iter()
        .map(|material| {
            let details_index =
                profile_action_focus_index(MaterialProfileAction::ToggleDetails(material));
            let copy_index =
                profile_action_focus_index(MaterialProfileAction::CopyReferences(material));
            material_catalog_card(
                cx,
                material,
                model,
                material_details_open == Some(material),
                profile_action_controls[details_index].clone(),
                profile_action_controls[copy_index].clone(),
            )
        })
        .collect();

    div()
        .w_full()
        .flex()
        .flex_col()
        .gap_2()
        .child(section_label("Components"))
        .child(
            div()
                .text_xs()
                .text_color(rgb(MUTED))
                .child("Supported built-in models · browse only"),
        )
        .children(component_cards)
        .child(separator())
        .child(section_label("Materials"))
        .child(
            div()
                .text_xs()
                .text_color(rgb(MUTED))
                .child("Source-backed profiles used by the lumped wire model"),
        )
        .children(materials)
        .into_any_element()
}

fn component_catalog_card(
    cx: &mut Context<Workbench>,
    kind: ComponentCatalogKind,
    model: Option<&SimulationModel>,
    selected: Rc<Cell<DischargeRoleId>>,
    hierarchy_focus: &[(FocusHandle, bool); 4],
    component_role_scroll_anchors: &[ScrollAnchor; 4],
) -> AnyElement {
    let links = kind.roles().iter().map(|role| {
        let role = *role;
        let role_index = role.order_index();
        let (focus, has_focus) = &hierarchy_focus[role_index];
        let focus = focus.clone();
        let focus_for_a11y = focus.clone();
        let workbench_for_a11y = cx.entity().downgrade();
        let appearance = role_link_appearance(selected.get() == role, *has_focus);
        div()
            .w_full()
            .min_h(px(36.0))
            .px_2()
            .py_1()
            .bg(rgb(if appearance.selected {
                PANEL_ALT
            } else {
                0x111923
            }))
            .border_1()
            .border_color(rgb(if appearance.selected || appearance.focused {
                ACCENT
            } else {
                BORDER
            }))
            .rounded_md()
            .text_xs()
            .text_color(rgb(if appearance.selected { ACCENT } else { BODY }))
            .id(format!("library-role-{}", role.stable_key()))
            .tab_index(role.order_index() as isize + 3)
            .track_focus(&focus)
            .focus_visible(|style| style.border_2().border_color(rgb(ACCENT)))
            .when(appearance.focused, |style| {
                style.border_2().border_color(rgb(ACCENT))
            })
            .role(gpui::accesskit::Role::Button)
            .aria_label(format!("Show {} in design view", role.title()))
            .aria_description(format!("{} · {}", role.title(), role.subtitle(model)))
            .aria_selected(appearance.selected)
            .on_click(cx.listener(move |this, _, window, cx| {
                this.activate_library_role_link(role, window, cx);
            }))
            .on_a11y_action(gpui::accesskit::Action::Click, move |_, window, app| {
                let _ = workbench_for_a11y.update(app, |this, cx| {
                    window.focus(&focus_for_a11y, cx);
                    this.activate_library_role_link(role, window, cx);
                });
            })
            .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "tab" {
                    let reverse = event.keystroke.modifiers.shift;
                    this.reveal_library_target_on_tab(
                        LibraryFocusStop::RoleLink(role_index),
                        reverse,
                        window,
                        cx,
                    );
                    if reverse {
                        window.focus_prev(cx);
                    } else {
                        window.focus_next(cx);
                    }
                    cx.notify();
                    window.prevent_default();
                }
            }))
            .anchor_scroll(Some(component_role_scroll_anchors[role_index].clone()))
            .child(div().text_color(rgb(TEXT)).child(role.title()))
            .child(div().text_color(rgb(DIM)).child(role.subtitle(model)))
    });

    div()
        .w_full()
        .flex()
        .flex_col()
        .gap_1()
        .p_2()
        .bg(rgb(0x101720))
        .border_1()
        .border_color(rgb(BORDER))
        .rounded_md()
        .id(format!(
            "library-component-card-{}",
            component_catalog_kind_index(kind)
        ))
        .child(div().text_sm().text_color(rgb(TEXT)).child(kind.title()))
        .child(
            div()
                .text_xs()
                .text_color(rgb(MUTED))
                .child(kind.description()),
        )
        .children(links)
        .into_any_element()
}

fn material_catalog_card(
    cx: &mut Context<Workbench>,
    material: Material,
    model: Option<&SimulationModel>,
    details_open: bool,
    details_control: ProfileActionFocusControl,
    copy_control: ProfileActionFocusControl,
) -> AnyElement {
    let summary = material_catalog_summary(material, model);
    let profile = summary.profile;
    let used_by = if model.is_none() {
        "Model unavailable".to_owned()
    } else if summary.used_by.is_empty() {
        "Not used in current design".to_owned()
    } else {
        summary
            .used_by
            .iter()
            .map(|role| role.title())
            .collect::<Vec<_>>()
            .join(", ")
    };
    let mut card = div()
        .w_full()
        .flex()
        .flex_col()
        .gap_1()
        .p_2()
        .bg(rgb(0x101720))
        .border_1()
        .border_color(rgb(BORDER))
        .rounded_md()
        .child(
            div()
                .text_sm()
                .text_color(rgb(TEXT))
                .child(profile.profile_name),
        )
        .child(
            div()
                .w_full()
                .flex()
                .flex_col()
                .gap(px(1.0))
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(DIM))
                        .child("Stable profile ID"),
                )
                .child(
                    div()
                        .text_xs()
                        .font_family("monospace")
                        .text_color(rgb(BODY))
                        .child(compact_profile_id(profile.stable_id)),
                ),
        )
        .child(catalog_detail("Used by", used_by))
        .child(catalog_detail(
            "Valid temperature range",
            format!(
                "{:.1}–{:.1} °C",
                profile.valid_temperature_min_c, profile.valid_temperature_max_c
            ),
        ))
        .child(catalog_detail(
            "Reference resistivity",
            format!(
                "{:.4e} Ω·m at {:.1} °C",
                profile.resistivity_ohm_m_at_reference_temperature, profile.reference_temperature_c
            ),
        ))
        .child(catalog_detail(
            "Resistance temp. coefficient",
            format!(
                "{:.5} K⁻¹",
                profile.resistance_temperature_coefficient_per_k
            ),
        ))
        .child(
            div()
                .w_full()
                .flex()
                .gap_1()
                .child(profile_action_button(
                    cx,
                    if details_open {
                        "Hide details"
                    } else {
                        "Full details"
                    },
                    if details_open {
                        format!("Hide full details for {}", profile.profile_name)
                    } else {
                        format!("Show full details for {}", profile.profile_name)
                    },
                    Some(details_open),
                    7 + profile_action_focus_index(MaterialProfileAction::ToggleDetails(material))
                        as isize,
                    details_control,
                    MaterialProfileAction::ToggleDetails(material),
                ))
                .child(profile_action_button(
                    cx,
                    "Copy refs",
                    format!(
                        "Copy full ID and source references for {}",
                        profile.profile_name
                    ),
                    None,
                    7 + profile_action_focus_index(MaterialProfileAction::CopyReferences(material))
                        as isize,
                    copy_control,
                    MaterialProfileAction::CopyReferences(material),
                )),
        );

    if details_open {
        card = card
            .child(catalog_detail("Full stable profile ID", profile.stable_id))
            .child(catalog_detail(
                "Density",
                format!("{:.1} kg/m³", profile.density_kg_per_m3),
            ))
            .child(catalog_detail(
                "Specific heat",
                format!("{:.1} J/(kg·K)", profile.specific_heat_j_per_kg_k),
            ))
            .child(catalog_detail("Provenance", profile.provenance))
            .child(catalog_detail(
                "Uncertainty / limitations",
                profile.uncertainty_note,
            ))
            .child(div().text_xs().text_color(rgb(MUTED)).child("Sources"))
            .children(profile.sources.iter().map(|source| {
                div()
                    .text_xs()
                    .text_color(rgb(BODY))
                    .child((*source).to_owned())
            }));
    }

    card.into_any_element()
}

fn material_index(material: Material) -> usize {
    match material {
        Material::Copper => 0,
        Material::Aluminum => 1,
    }
}

fn profile_action_focus_index(action: MaterialProfileAction) -> usize {
    let (material, action_offset) = match action {
        MaterialProfileAction::ToggleDetails(material) => (material, 0),
        MaterialProfileAction::CopyReferences(material) => (material, 1),
    };
    material_index(material) * 2 + action_offset
}

fn material_copy_feedback(material: Material) -> String {
    let material_name = match material {
        Material::Copper => "Copper",
        Material::Aluminum => "Aluminum",
    };
    format!("{material_name} refs copied")
}

fn compact_profile_id(stable_id: &str) -> String {
    const PREFIX_CHARS: usize = 13;
    const SUFFIX_CHARS: usize = 7;
    let chars: Vec<_> = stable_id.chars().collect();
    if chars.len() <= PREFIX_CHARS + SUFFIX_CHARS + 1 {
        return stable_id.to_owned();
    }
    let prefix: String = chars[..PREFIX_CHARS].iter().collect();
    let suffix: String = chars[chars.len() - SUFFIX_CHARS..].iter().collect();
    format!("{prefix}…{suffix}")
}

fn material_profile_reference_text(profile: &MaterialProfile) -> String {
    format!(
        "Profile: {}\nStable ID: {}\nReference temperature: {:.1} °C\nResistivity at reference: {:.6e} Ω·m\nResistance temperature coefficient: {:.6} K⁻¹\nDensity: {:.1} kg/m³\nSpecific heat: {:.1} J/(kg·K)\nValid temperature range: {:.1}–{:.1} °C\nProvenance: {}\nUncertainty / limitations: {}\nSources:\n{}",
        profile.profile_name,
        profile.stable_id,
        profile.reference_temperature_c,
        profile.resistivity_ohm_m_at_reference_temperature,
        profile.resistance_temperature_coefficient_per_k,
        profile.density_kg_per_m3,
        profile.specific_heat_j_per_kg_k,
        profile.valid_temperature_min_c,
        profile.valid_temperature_max_c,
        profile.provenance,
        profile.uncertainty_note,
        profile.sources.join("\n"),
    )
}

fn profile_action_button(
    cx: &mut Context<Workbench>,
    label: &'static str,
    accessible_name: String,
    expanded: Option<bool>,
    tab_index: isize,
    focus_control: ProfileActionFocusControl,
    action: MaterialProfileAction,
) -> AnyElement {
    let action_index = profile_action_focus_index(action);
    div()
        .flex_1()
        .min_w(px(0.0))
        .px_1()
        .py_1()
        .bg(rgb(PANEL_ALT))
        .border_1()
        .border_color(rgb(BORDER))
        .rounded_md()
        .text_xs()
        .text_color(rgb(ACCENT))
        .id(format!("profile-action-{tab_index}"))
        .tab_index(tab_index)
        .track_focus(&focus_control.focus)
        .anchor_scroll(Some(focus_control.scroll_anchor))
        .focus_visible(|style| style.border_2().border_color(rgb(ACCENT)))
        .role(gpui::accesskit::Role::Button)
        .aria_label(accessible_name)
        .when_some(expanded, |button, expanded| button.aria_expanded(expanded))
        .on_click(cx.listener(move |this, _, _, cx| match action {
            MaterialProfileAction::ToggleDetails(material) => {
                this.material_details_open = if this.material_details_open == Some(material) {
                    None
                } else {
                    Some(material)
                };
                cx.notify();
            }
            MaterialProfileAction::CopyReferences(material) => {
                this.library_copy_feedback = Some(material_copy_feedback(material));
                cx.write_to_clipboard(ClipboardItem::new_string(material_profile_reference_text(
                    material.profile(),
                )));
                cx.notify();
            }
        }))
        .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
            if event.keystroke.key == "tab" {
                let reverse = event.keystroke.modifiers.shift;
                this.reveal_library_target_on_tab(
                    LibraryFocusStop::ProfileAction(action_index),
                    reverse,
                    window,
                    cx,
                );
                if reverse {
                    window.focus_prev(cx);
                } else {
                    window.focus_next(cx);
                }
                window.prevent_default();
            }
        }))
        .child(label)
        .into_any_element()
}

fn catalog_detail(label: &'static str, value: impl Into<String>) -> AnyElement {
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(1.0))
        .child(div().text_xs().text_color(rgb(DIM)).child(label))
        .child(div().text_xs().text_color(rgb(BODY)).child(value.into()))
        .into_any_element()
}

fn command_palette(cx: &mut Context<Workbench>, workbench: &Workbench) -> AnyElement {
    let commands = filtered_palette_commands(&workbench.command_palette_query);
    let selected = if commands.is_empty() {
        0
    } else {
        workbench.command_palette_selected.min(commands.len() - 1)
    };
    let rows = commands.into_iter().enumerate().map(|(index, command)| {
        let unavailable = workbench.palette_unavailable_reason(command);
        let enabled = unavailable.is_none();
        let selected = index == selected;
        let reason_for_accessibility = palette_accessible_description(
            command,
            unavailable.as_deref(),
            workbench
                .run
                .session
                .as_ref()
                .is_some_and(RunSession::target_complete),
        );
        let row = div()
            .w_full()
            .min_h(px(40.0))
            .flex()
            .flex_col()
            .justify_center()
            .gap(px(2.0))
            .px_2()
            .py_1()
            .rounded_md()
            .bg(rgb(if selected { 0x263548 } else { PANEL }))
            .border_1()
            .border_color(rgb(if selected { ACCENT } else { PANEL }))
            .id(format!("command-option-{index}"))
            .role(gpui::accesskit::Role::ListBoxOption)
            .aria_label(palette_accessible_label(command, !enabled))
            .aria_selected(selected)
            .aria_description(reason_for_accessibility)
            .child(
                div()
                    .text_sm()
                    .text_color(rgb(if enabled { TEXT } else { MUTED }))
                    .child(command.label()),
            );
        let row = if let Some(reason) = unavailable.as_deref() {
            row.child(
                div()
                    .text_xs()
                    .text_color(rgb(ORANGE))
                    .child(reason.to_owned()),
            )
        } else {
            row
        };
        if enabled {
            row.on_click(cx.listener(move |this, _, window, cx| {
                this.execute_palette_command(command, window, cx);
            }))
            .into_any_element()
        } else {
            row.into_any_element()
        }
    });

    let query = workbench.command_palette_query.clone();
    let search_value = query.clone();
    let search = div()
        .id("command-palette-query")
        .w_full()
        .h(px(40.0))
        .flex()
        .items_center()
        .px_2()
        .bg(rgb(BG))
        .border_1()
        .border_color(rgb(ACCENT))
        .rounded_md()
        .role(gpui::accesskit::Role::TextInput)
        .aria_label("Search workbench commands")
        .aria_value(search_value.clone())
        .aria_description(
            "Type to filter commands. Use Up and Down to select, Enter to run, and Escape to close.",
        )
        .a11y_synthetic_children(move |builder| {
            push_accessible_text_value(builder, &search_value);
        })
        .track_focus(&workbench.command_palette_focus)
        .focus_visible(|style| style.border_2().border_color(rgb(TEXT)))
        .on_click(cx.listener(|this, _, window, cx| {
            window.focus(&this.command_palette_focus, cx);
        }))
        .child(if query.is_empty() {
            div()
                .text_sm()
                .text_color(rgb(DIM))
                .child("Type a command name or keyword")
        } else {
            div().text_sm().text_color(rgb(TEXT)).child(query)
        });

    let list = if commands_are_empty(&workbench.command_palette_query) {
        div()
            .id("command-palette-command-list")
            .w_full()
            .flex()
            .flex_col()
            .gap_1()
            .role(gpui::accesskit::Role::ListBox)
            .aria_label("Workbench commands")
            .child(
                div()
                    .px_2()
                    .py_3()
                    .text_sm()
                    .text_color(rgb(MUTED))
                    .child("No matching commands"),
            )
    } else {
        div()
            .id("command-palette-command-list")
            .w_full()
            .flex()
            .flex_col()
            .gap_1()
            .role(gpui::accesskit::Role::ListBox)
            .aria_label("Workbench commands")
            .children(rows)
    };

    div()
        .absolute()
        .left(px(0.0))
        .top(px(0.0))
        .right(px(0.0))
        .bottom(px(0.0))
        .flex()
        .justify_center()
        .items_start()
        .pt(px(48.0))
        .bg(rgba(0x050810cc))
        .child(
            div()
                .w(px(560.0))
                .flex()
                .flex_col()
                .gap_2()
                .p_3()
                .bg(rgb(PANEL_ALT))
                .border_1()
                .border_color(rgb(BORDER))
                .rounded_lg()
                .id("command-palette-dialog")
                .role(gpui::accesskit::Role::Dialog)
                .aria_label("Workbench command palette")
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_sm()
                                .text_color(rgb(TEXT))
                                .child("COMMAND PALETTE"),
                        )
                        .child(div().text_xs().text_color(rgb(MUTED)).child("Ctrl+Shift+P")),
                )
                .child(search)
                .child(list)
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(MUTED))
                        .child("↑/↓ select · Enter run · Esc close"),
                ),
        )
        .into_any_element()
}

fn commands_are_empty(query: &str) -> bool {
    filtered_palette_commands(query).is_empty()
}

fn main() {
    if std::env::args().any(|arg| arg == "--help" || arg == "-h") {
        println!(
            "ElectroCAD workbench prototype\n\nRuns the built-in lumped battery, two-wire, and resistor example.\nThe schematic preview is design-only and is not to scale."
        );
        #[cfg(debug_assertions)]
        println!(
            "\nDeveloper validation only: set {VIEWPORT_FAULT_ENV}=init-once or draw-once to check viewport error and recovery feedback."
        );
        return;
    }
    let app = gpui::application();
    app.run(|cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(1440.0), px(900.0)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(
                    px(MIN_SUPPORTED_WINDOW_WIDTH),
                    px(MIN_SUPPORTED_WINDOW_HEIGHT),
                )),
                ..Default::default()
            },
            |window, cx| cx.new(|cx| Workbench::new(window, cx)),
        )
        .expect("ElectroCAD workbench window opens");
        cx.activate(true);
    });
}

fn header_bar(
    cx: &mut Context<Workbench>,
    workbench: &Workbench,
    compact: bool,
    dirty: bool,
) -> AnyElement {
    let run_identity = workbench
        .visible_run_id
        .map_or_else(|| "RUN #—".to_owned(), |id| format!("RUN #{id}"));
    let project_state = project_header_state_label(
        workbench.model.is_some(),
        dirty,
        workbench.project_saved_path.is_some(),
    );
    let project_state_color = if dirty || workbench.project_saved_path.is_none() {
        GOLD
    } else {
        GOOD
    };
    let title = if compact {
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .child(div().text_lg().text_color(rgb(ACCENT)).child("ElectroCAD"))
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(project_state_color))
                    .child(project_state),
            )
            .child(div().text_xs().text_color(rgb(MUTED)).child(run_identity))
    } else {
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap_3()
            .child(div().text_lg().text_color(rgb(ACCENT)).child("ElectroCAD"))
            .child(
                div()
                    .text_sm()
                    .text_color(rgb(TEXT))
                    .child(workbench.project_name.clone()),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(project_state_color))
                    .child(project_state),
            )
            .child(div().text_xs().text_color(rgb(MUTED)).child(run_identity))
    };
    let simulation_time = if compact {
        div()
            .text_xs()
            .text_color(rgb(MUTED))
            .child("Physics time independent of rendering")
    } else {
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(MUTED))
                    .child("SIMULATION TIME"),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(rgb(TEXT))
                    .child("independent of rendering"),
            )
    };
    let command_palette_button_focus = workbench.command_palette_button_focus.clone();
    let command_button = div()
        .px_2()
        .py_1()
        .rounded_md()
        .border_1()
        .border_color(rgb(BORDER))
        .bg(rgb(PANEL_ALT))
        .text_xs()
        .text_color(rgb(ACCENT))
        .id("open-command-palette")
        .tab_index(COMMAND_PALETTE_BUTTON_TAB_INDEX)
        .track_focus(&workbench.command_palette_button_focus)
        .focus_visible(|style| style.border_2().border_color(rgb(ACCENT)))
        .role(gpui::accesskit::Role::Button)
        .aria_label("Open command palette")
        .aria_description("Search Save/Open, simulation, and viewport commands. Keyboard shortcut Control+Shift+P.")
        .aria_keyshortcuts("Control+Shift+P")
        .on_click(cx.listener(move |this, _, window, cx| {
            this.open_command_palette(
                this.command_palette_button_focus.clone(),
                window,
                cx,
            );
        }))
        .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
            if is_button_activation_key(&event.keystroke.key) {
                this.open_command_palette(
                    command_palette_button_focus.clone(),
                    window,
                    cx,
                );
                window.prevent_default();
                cx.stop_propagation();
            } else if event.keystroke.key == "tab" && !event.keystroke.modifiers.shift {
                if let Some(target) = this.properties_focus_target_after_tab(
                    PropertiesFocusTarget::Commands,
                    false,
                ) {
                    this.focus_properties_target(target, window, cx);
                }
                window.prevent_default();
            }
        }))
        .child(if compact {
            "Commands"
        } else {
            "Commands · Ctrl+Shift+P"
        });

    div()
        .h(px(56.0))
        .flex_none()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .px(px(16.0))
        .bg(rgb(0x10151d))
        .border_b_1()
        .border_color(rgb(BORDER))
        .child(title)
        .child(simulation_time)
        .child(div().tab_group().child(command_button))
        .into_any_element()
}

// Focused elements with `on_click` use GPUI's synthesized Enter/Space click.
// Keydown handlers below deliberately process navigation keys only so an
// activation does not run once on keydown and again on synthesized click.
struct HierarchyRowOptions<'a> {
    part: DischargeRoleId,
    selected: bool,
    model: Option<&'a SimulationModel>,
    focus: FocusHandle,
    sibling_focus: [FocusHandle; 4],
    scroll_anchor: ScrollAnchor,
    is_focused: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct HierarchyRowAppearance {
    background: u32,
    border: u32,
    show_focus_marker: bool,
}

const fn hierarchy_row_appearance(selected: bool, focused: bool) -> HierarchyRowAppearance {
    let background = if selected {
        PANEL_ALT
    } else if focused {
        HIERARCHY_FOCUS_BACKGROUND
    } else {
        PANEL
    };
    let border = if selected {
        ACCENT
    } else if focused {
        BLUE
    } else {
        PANEL
    };

    HierarchyRowAppearance {
        background,
        border,
        show_focus_marker: focused,
    }
}

fn tree_row(cx: &mut Context<Workbench>, row: HierarchyRowOptions<'_>) -> AnyElement {
    let HierarchyRowOptions {
        part,
        selected,
        model,
        focus,
        sibling_focus,
        scroll_anchor,
        is_focused,
    } = row;
    let appearance = hierarchy_row_appearance(selected, is_focused);
    let a11y_focus = focus.clone();
    let workbench_for_a11y = cx.entity().downgrade();
    div()
        .w_full()
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .p_2()
        .min_h(px(52.0))
        .flex_none()
        .bg(rgb(appearance.background))
        .rounded_md()
        .border_1()
        .border_color(rgb(appearance.border))
        .id(part.title())
        .debug_selector(move || format!("hierarchy-row-{}", part.stable_key()))
        .tab_index(part.order_index() as isize + 3)
        .track_focus(&focus)
        .focus_visible(|style| style.border_2().border_color(rgb(BLUE)))
        .when(is_focused, |style| {
            style.border_2().border_color(rgb(appearance.border))
        })
        .relative()
        .role(gpui::accesskit::Role::TreeItem)
        .aria_selected(selected)
        .aria_label(format!("{}: {}", part.title(), part.subtitle(model)))
        .aria_description("Use Enter or Space to select. Up and Down move between hierarchy items.")
        .on_click(cx.listener(move |this, _, window, cx| {
            this.request_role_selection_from_control(part, window, cx);
            this.keyboard_focused_hierarchy_role = None;
            this.reveal_hierarchy_target(part, window, cx);
            cx.notify();
        }))
        .on_a11y_action(gpui::accesskit::Action::Click, move |_, window, app| {
            let _ = workbench_for_a11y.update(app, |this, cx| {
                this.activate_hierarchy_role_accessibly(part, &a11y_focus, window, cx);
            });
        })
        .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
            let key = event.keystroke.key.as_str();
            match key {
                "tab" => {
                    let reverse = event.keystroke.modifiers.shift;
                    if let Some(target) = hierarchy_focus_target_after_tab(part, reverse) {
                        this.keyboard_focused_hierarchy_role = Some(target);
                        this.reveal_hierarchy_target(target, window, cx);
                        window.focus(&sibling_focus[target.order_index()], cx);
                    } else {
                        this.keyboard_focused_hierarchy_role = None;
                        if reverse {
                            window.focus_prev(cx);
                        } else {
                            window.focus_next(cx);
                        }
                    }
                    cx.notify();
                    window.prevent_default();
                }
                "up" | "arrowup" | "down" | "arrowdown" => {
                    let offset = if key == "up" || key == "arrowup" {
                        3
                    } else {
                        1
                    };
                    let next = (part.order_index() + offset) % ROLE_ORDER.len();
                    let role = ROLE_ORDER[next];
                    let confirmation_pending =
                        this.request_role_selection_from_control(role, window, cx);
                    if !confirmation_pending {
                        this.keyboard_focused_hierarchy_role = Some(role);
                        window.focus(&sibling_focus[next], cx);
                        this.reveal_hierarchy_target(role, window, cx);
                    }
                    cx.notify();
                }
                _ => {}
            }
        }))
        .anchor_scroll(Some(scroll_anchor))
        .when(appearance.show_focus_marker, |element| {
            element.child(
                div()
                    .absolute()
                    .left(px(4.0))
                    .top(px(8.0))
                    .bottom(px(8.0))
                    .w(px(3.0))
                    .rounded_full()
                    .bg(rgb(HIERARCHY_FOCUS_MARKER)),
            )
        })
        .child(
            div()
                .w(px(8.0))
                .h(px(8.0))
                .rounded_full()
                .bg(rgb(part.color())),
        )
        .child(
            div()
                .flex_1()
                .flex()
                .flex_col()
                .child(div().text_sm().text_color(rgb(TEXT)).child(part.title()))
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(MUTED))
                        .child(part.subtitle(model)),
                ),
        )
        .child(div().text_xs().text_color(rgb(DIM)).child("›"))
        .into_any_element()
}

fn battery_summary_values(model: &SimulationModel) -> Vec<(&'static str, String)> {
    let battery = &model.config().battery;
    vec![("SOC cutoff", format!("{:.0}%", battery.cutoff_soc * 100.0))]
}

struct ProjectPanelOptions<'a> {
    compact: bool,
    sidebar_width: f32,
    has_design: bool,
    name: &'a str,
    path: &'a str,
    name_edit: &'a ProjectTextEditState,
    path_edit: &'a ProjectTextEditState,
    name_focused: bool,
    path_focused: bool,
    dirty: bool,
    route_draft_dirty: bool,
    saved: bool,
    target_matches_saved: bool,
    active: bool,
    confirmation: bool,
    open_canceled: bool,
    path_expanded: bool,
    error: Option<&'a str>,
    notice: Option<&'a str>,
    name_focus: FocusHandle,
    path_focus: FocusHandle,
    path_toggle_focus: FocusHandle,
    save_focus: FocusHandle,
    save_as_focus: FocusHandle,
    open_focus: FocusHandle,
    replace_focus: FocusHandle,
    keep_focus: FocusHandle,
}

#[derive(Clone, Copy)]
enum ProjectTextField {
    Name,
    Path,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct ProjectTextEditState {
    /// Character offset from the start of the single-line value.
    cursor: usize,
    /// Fixed endpoint of an active keyboard selection.
    selection_anchor: Option<usize>,
}

impl ProjectTextEditState {
    fn selection_range(&self) -> Option<std::ops::Range<usize>> {
        self.selection_anchor
            .filter(|anchor| *anchor != self.cursor)
            .map(|anchor| anchor.min(self.cursor)..anchor.max(self.cursor))
    }

    fn move_to_end(&mut self, value: &str) {
        self.cursor = value.chars().count();
        self.selection_anchor = None;
    }

    fn move_cursor(&mut self, target: usize, extend: bool, char_count: usize) {
        let target = target.min(char_count);
        if extend {
            self.selection_anchor.get_or_insert(self.cursor);
        } else {
            self.selection_anchor = None;
        }
        self.cursor = target;
    }

    fn set_selection(&mut self, anchor: usize, cursor: usize, char_count: usize) {
        let anchor = anchor.min(char_count);
        let cursor = cursor.min(char_count);
        self.selection_anchor = (anchor != cursor).then_some(anchor);
        self.cursor = cursor;
    }

    fn replace_selection(&mut self, value: &mut String, replacement: &str) -> bool {
        let range = self.selection_range().unwrap_or(
            self.cursor.min(value.chars().count())..self.cursor.min(value.chars().count()),
        );
        if range.is_empty() && replacement.is_empty() {
            self.selection_anchor = None;
            return false;
        }
        let start = char_to_byte_offset(value, range.start);
        let end = char_to_byte_offset(value, range.end);
        value.replace_range(start..end, replacement);
        self.cursor = range.start + replacement.chars().count();
        self.selection_anchor = None;
        true
    }

    fn handle_key(
        &mut self,
        value: &mut String,
        keystroke: &gpui::Keystroke,
        pasted_text: Option<&str>,
    ) -> (bool, bool) {
        let char_count = value.chars().count();
        let key = keystroke.key.as_str();
        let shift = keystroke.modifiers.shift;
        let command = (keystroke.modifiers.control || keystroke.modifiers.platform)
            && !keystroke.modifiers.alt;
        let alt_graph_text = keystroke.modifiers.alt
            && !keystroke.modifiers.platform
            && keystroke
                .key_char
                .as_deref()
                .is_some_and(|character| character.chars().count() == 1);

        if alt_graph_text {
            return (
                true,
                self.replace_selection(
                    value,
                    keystroke.key_char.as_deref().expect("checked above"),
                ),
            );
        }

        if command {
            match key {
                "a" => {
                    self.selection_anchor = Some(0);
                    self.cursor = char_count;
                    return (true, false);
                }
                "v" => {
                    if let Some(text) = pasted_text {
                        let sanitized: String = text
                            .chars()
                            .map(|character| {
                                if character == '\n' || character == '\r' {
                                    ' '
                                } else {
                                    character
                                }
                            })
                            .collect();
                        let changed = self.replace_selection(value, &sanitized);
                        return (true, changed);
                    }
                    return (true, false);
                }
                "c" | "x" => return (true, false),
                _ => return (false, false),
            }
        }

        match key {
            "left" | "arrowleft" => {
                let target = if !shift {
                    self.selection_range()
                        .map_or_else(|| self.cursor.saturating_sub(1), |range| range.start)
                } else {
                    self.cursor.saturating_sub(1)
                };
                self.move_cursor(target, shift, char_count);
                (true, false)
            }
            "right" | "arrowright" => {
                let target = if !shift {
                    self.selection_range()
                        .map_or_else(|| (self.cursor + 1).min(char_count), |range| range.end)
                } else {
                    (self.cursor + 1).min(char_count)
                };
                self.move_cursor(target, shift, char_count);
                (true, false)
            }
            "home" => {
                self.move_cursor(0, shift, char_count);
                (true, false)
            }
            "end" => {
                self.move_cursor(char_count, shift, char_count);
                (true, false)
            }
            "backspace" => {
                if self.selection_range().is_none() && self.cursor > 0 {
                    self.selection_anchor = Some(self.cursor - 1);
                }
                (true, self.replace_selection(value, ""))
            }
            "delete" => {
                if self.selection_range().is_none() && self.cursor < char_count {
                    self.selection_anchor = Some(self.cursor + 1);
                }
                (true, self.replace_selection(value, ""))
            }
            "space" | " " => (true, self.replace_selection(value, " ")),
            _ if keystroke.key_char.as_deref().unwrap_or(key).chars().count() == 1
                && !keystroke.modifiers.control
                && !keystroke.modifiers.alt
                && !keystroke.modifiers.platform =>
            {
                (
                    true,
                    self.replace_selection(value, keystroke.key_char.as_deref().unwrap_or(key)),
                )
            }
            _ => (false, false),
        }
    }
}

fn char_to_byte_offset(value: &str, char_offset: usize) -> usize {
    value
        .char_indices()
        .nth(char_offset)
        .map_or(value.len(), |(byte_offset, _)| byte_offset)
}

fn is_project_clipboard_shortcut(keystroke: &gpui::Keystroke) -> bool {
    (keystroke.modifiers.control || keystroke.modifiers.platform)
        && !keystroke.modifiers.alt
        && matches!(keystroke.key.as_str(), "c" | "x" | "v")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ProjectAction {
    Save,
    SaveAs,
    Open,
    Replace,
    Keep,
    TogglePath,
}

fn project_text_field_tab_index(field: ProjectTextField) -> isize {
    match field {
        ProjectTextField::Name => 1,
        ProjectTextField::Path => 2,
    }
}

fn project_action_tab_index(action: ProjectAction) -> isize {
    match action {
        ProjectAction::Save => 3,
        ProjectAction::SaveAs => 4,
        ProjectAction::Open => 5,
        ProjectAction::TogglePath => 6,
        ProjectAction::Replace => 7,
        ProjectAction::Keep => 8,
    }
}

// Commands shares Project's default index-0 group after its local stops 1–8.
const COMMAND_PALETTE_BUTTON_TAB_INDEX: isize = 9;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ProjectActionLabels {
    visible: &'static str,
    accessible: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ProjectStateLabels {
    visible: &'static str,
    accessible: &'static str,
}

fn project_state_labels(
    compact: bool,
    has_design: bool,
    dirty: bool,
    saved: bool,
    target_matches_saved: bool,
) -> ProjectStateLabels {
    let accessible = if !has_design {
        "No project"
    } else if dirty {
        "Unsaved changes"
    } else if saved && !target_matches_saved {
        "Target differs from saved file"
    } else if saved {
        "Saved"
    } else {
        "New project"
    };
    let visible = if compact {
        match (has_design, dirty, saved, target_matches_saved) {
            (false, _, _, _) => "No project",
            (true, true, _, _) => "Unsaved",
            (true, false, true, false) => "Different",
            (true, false, true, true) => "Saved",
            (true, false, false, _) => "New",
        }
    } else {
        accessible
    };
    ProjectStateLabels {
        visible,
        accessible,
    }
}

fn project_header_state_label(has_design: bool, dirty: bool, saved: bool) -> &'static str {
    if !has_design {
        "NO PROJECT"
    } else if dirty {
        "UNSAVED CHANGES"
    } else if saved {
        "SAVED PROJECT"
    } else {
        "NEW PROJECT"
    }
}

fn project_field_label(field: ProjectTextField, compact: bool) -> &'static str {
    match (field, compact) {
        (ProjectTextField::Name, _) => "Name",
        (ProjectTextField::Path, true) => "Path",
        (ProjectTextField::Path, false) => "File path",
    }
}

fn project_action_has_intrinsic_width(action: ProjectAction, compact: bool) -> bool {
    compact && action == ProjectAction::TogglePath
}

fn project_action_labels(
    action: ProjectAction,
    compact: bool,
    path_expanded: bool,
) -> ProjectActionLabels {
    match action {
        ProjectAction::Save => ProjectActionLabels {
            visible: "Save",
            accessible: "Save project",
        },
        ProjectAction::SaveAs => ProjectActionLabels {
            visible: "Save As",
            accessible: "Save project as",
        },
        ProjectAction::Open => ProjectActionLabels {
            visible: "Open",
            accessible: "Open project",
        },
        ProjectAction::Replace => ProjectActionLabels {
            visible: "Replace",
            accessible: "Replace project",
        },
        ProjectAction::Keep => ProjectActionLabels {
            visible: if compact { "Keep" } else { "Keep editing" },
            accessible: "Keep editing",
        },
        ProjectAction::TogglePath => ProjectActionLabels {
            visible: match (compact, path_expanded) {
                (true, true) => "Hide",
                (true, false) => "Path",
                (false, true) => "Hide path",
                (false, false) => "Show path",
            },
            accessible: if path_expanded {
                "Hide project path"
            } else {
                "Show project path"
            },
        },
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct ProjectPanelFeedback {
    visible: String,
    accessible: String,
    color: u32,
    single_line: bool,
}

#[allow(clippy::too_many_arguments)]
fn project_panel_feedback(
    compact: bool,
    confirmation: bool,
    open_canceled: bool,
    error: Option<&str>,
    dirty: bool,
    saved: bool,
    target_matches_saved: bool,
    notice: Option<&str>,
) -> Option<ProjectPanelFeedback> {
    if confirmation {
        None
    } else if let Some(error) = error {
        let visible = if compact {
            compact_project_path_error(error).unwrap_or_else(|| error.to_owned())
        } else {
            error.to_owned()
        };
        Some(ProjectPanelFeedback {
            single_line: visible != error,
            visible,
            accessible: error.to_owned(),
            color: ORANGE,
        })
    } else if open_canceled {
        Some(project_panel_feedback_text(
            "Open canceled · current design preserved",
            MUTED,
        ))
    } else if dirty {
        Some(ProjectPanelFeedback {
            // Keep the compact notice to one line so a dirty project does not
            // take vertical space from the physical hierarchy below it. The
            // state label above still identifies the project as Unsaved.
            visible: if compact {
                "Save changes.".to_owned()
            } else {
                "Save to keep these design changes.".to_owned()
            },
            accessible: "Save to keep these design changes.".to_owned(),
            color: MUTED,
            single_line: compact,
        })
    } else if saved && !target_matches_saved {
        Some(project_panel_feedback_text(
            "Save or open to use this path.",
            MUTED,
        ))
    } else {
        notice.map(|notice| {
            let visible = if compact {
                compact_project_notice(notice).unwrap_or_else(|| notice.to_owned())
            } else {
                notice.to_owned()
            };
            ProjectPanelFeedback {
                visible,
                accessible: notice.to_owned(),
                color: MUTED,
                single_line: compact,
            }
        })
    }
}

fn project_panel_feedback_text(text: &str, color: u32) -> ProjectPanelFeedback {
    ProjectPanelFeedback {
        visible: text.to_owned(),
        accessible: text.to_owned(),
        color,
        single_line: false,
    }
}

fn compact_project_notice(notice: &str) -> Option<String> {
    let (action, path) = notice.split_once(' ')?;
    if !matches!(action, "Saved" | "Opened") {
        return None;
    }
    let filename = FsPath::new(path)
        .file_name()
        .and_then(|name| name.to_str())
        .filter(|name| !name.is_empty())
        .unwrap_or("project");
    let concise = format!("{action} {filename}");
    Some(compact_project_feedback_text(&concise, 27))
}

fn compact_project_feedback_text(text: &str, max_visible_chars: usize) -> String {
    let mut characters = text.chars();
    let visible = characters
        .by_ref()
        .take(max_visible_chars)
        .collect::<String>();
    if characters.next().is_some() {
        format!("{visible}…")
    } else {
        visible
    }
}

fn compact_project_path_error(error: &str) -> Option<String> {
    let candidates = [
        ("Could not read ", "Open failed"),
        ("Could not open ", "Open failed"),
        ("Could not write temporary project file ", "Save failed"),
        ("Could not replace ", "Save failed"),
    ];
    for (prefix, action) in candidates {
        if let Some(path_and_detail) = error.strip_prefix(prefix) {
            let (path, _) = path_and_detail.split_once(": ")?;
            let path_filename = FsPath::new(path)
                .file_name()
                .and_then(|name| name.to_str())
                .filter(|name| !name.is_empty())
                .unwrap_or("project");
            let filename = if prefix == "Could not write temporary project file " {
                path_filename
                    .strip_prefix('.')
                    .and_then(|name| name.rsplit_once(".tmp-").map(|(original, _)| original))
                    .filter(|name| !name.is_empty())
                    .unwrap_or(path_filename)
            } else {
                path_filename
            };
            return Some(compact_project_feedback_text(
                &format!("{action} · {filename}"),
                33,
            ));
        }
    }
    None
}

fn set_polite_live_region(node: &mut gpui::accesskit::Node) {
    node.set_live(gpui::accesskit::Live::Polite);
}

const SIMULATION_RUN_STATUS_ROLE: gpui::accesskit::Role = gpui::accesskit::Role::Group;
const SIMULATION_LIVE_ANNOUNCEMENT_ROLE: gpui::accesskit::Role = gpui::accesskit::Role::Status;
const TERMINAL_ANNOUNCEMENT_DELAY: Duration = Duration::from_millis(1_000);

fn simulation_start_announcement(action: SimulationAction) -> Option<&'static str> {
    match action {
        SimulationAction::RunOneHour | SimulationAction::RunUntil => Some("Simulation started."),
        SimulationAction::Resume => Some("Simulation resumed."),
        SimulationAction::SingleStep => Some("Single simulation step started."),
        SimulationAction::Pause | SimulationAction::Cancel => None,
    }
}

fn simulation_run_start_announcement_id(worker_generation: u64) -> String {
    // Keep each polite Status event distinct from the completion region and
    // from earlier runs, including when a worker finishes before another frame.
    format!("simulation-run-start-announcement-{worker_generation}")
}

/// Keep detailed, changing progress available to navigation without making each
/// worker delivery a live announcement. The separate polite status changes only
/// when a run reaches a meaningful terminal state.
fn simulation_live_announcement(status: &str, running: bool) -> Option<&'static str> {
    if running {
        return None;
    }

    let status = status.trim_start();
    if status.starts_with("Complete ·") || status.starts_with("Complete within clock resolution") {
        Some("Simulation complete. Results are available.")
    } else if status.starts_with("Single step complete") {
        Some("Single simulation step complete.")
    } else if status.starts_with("Paused at") {
        Some("Simulation paused.")
    } else if status.starts_with("Stopped ·") {
        Some("Simulation stopped at a battery cutoff.")
    } else if status.starts_with("Canceled at") {
        match (
            status.contains("simulation error:"),
            status.contains("cutoff"),
        ) {
            (true, true) => Some(
                "Simulation canceled at battery cutoff with a solver error. See the visible status and diagnostics.",
            ),
            (true, false) => Some(
                "Simulation canceled after a solver error. See the visible status and diagnostics.",
            ),
            (false, true) => Some("Simulation canceled at battery cutoff."),
            (false, false) => Some("Simulation canceled."),
        }
    } else if status.starts_with("Simulation error") {
        Some("Simulation error. See the visible run status and solver diagnostics.")
    } else {
        None
    }
}

fn terminal_announcement_is_current(
    expected_generation: u64,
    current_generation: u64,
    expected_status: &str,
    current_status: &str,
    running: bool,
) -> bool {
    !running && expected_generation == current_generation && expected_status == current_status
}

fn set_project_control_accessibility_disabled(node: &mut gpui::accesskit::Node, disabled: bool) {
    set_simulation_action_accessibility_disabled(node, disabled);
}

fn project_panel(
    window: &Window,
    cx: &mut Context<Workbench>,
    options: ProjectPanelOptions<'_>,
) -> AnyElement {
    let ProjectPanelOptions {
        compact,
        sidebar_width,
        has_design,
        name,
        path,
        name_edit,
        path_edit,
        name_focused,
        path_focused,
        dirty,
        route_draft_dirty,
        saved,
        target_matches_saved,
        active,
        confirmation,
        open_canceled,
        path_expanded,
        error,
        notice,
        name_focus,
        path_focus,
        path_toggle_focus,
        save_focus,
        save_as_focus,
        open_focus,
        replace_focus,
        keep_focus,
    } = options;
    let state_labels =
        project_state_labels(compact, has_design, dirty, saved, target_matches_saved);
    let state_color = if !has_design || dirty || !saved || !target_matches_saved {
        GOLD
    } else {
        GOOD
    };
    let save_labels = project_action_labels(ProjectAction::Save, compact, path_expanded);
    let save_as_labels = project_action_labels(ProjectAction::SaveAs, compact, path_expanded);
    let open_labels = project_action_labels(ProjectAction::Open, compact, path_expanded);
    let path_labels = project_action_labels(ProjectAction::TogglePath, compact, path_expanded);
    let mut panel = div()
        .flex()
        .flex_col()
        .gap(px(if compact { 5.0 } else { 8.0 }))
        .child(section_label("Project"))
        .child(project_text_field(
            window,
            cx,
            compact,
            project_text_input_content_width(sidebar_width, compact),
            project_field_label(ProjectTextField::Name, compact),
            "project-name-input",
            name,
            name_edit,
            name_focused,
            ProjectTextField::Name,
            name_focus,
            project_text_field_tab_index(ProjectTextField::Name),
            !active,
        ));

    if !compact || path_expanded {
        panel = panel.child(project_text_field(
            window,
            cx,
            compact,
            project_text_input_content_width(sidebar_width, compact),
            project_field_label(ProjectTextField::Path, compact),
            "project-path-input",
            path,
            path_edit,
            path_focused,
            ProjectTextField::Path,
            path_focus.clone(),
            project_text_field_tab_index(ProjectTextField::Path),
            !active,
        ));
    }

    let action_gap = px(if compact { 4.0 } else { 8.0 });
    panel = panel
        .child(
            div()
                .w_full()
                .flex()
                .flex_row()
                .gap(action_gap)
                .child(project_action_button(
                    cx,
                    save_labels.visible,
                    save_labels.accessible,
                    "project-save-button",
                    "Save the current design inputs as an ElectroCAD JSON project.",
                    ProjectAction::Save,
                    save_focus,
                    project_action_tab_index(ProjectAction::Save),
                    !active,
                    compact,
                ))
                .child(project_action_button(
                    cx,
                    save_as_labels.visible,
                    save_as_labels.accessible,
                    "project-save-as-button",
                    "Choose a location and save the current ElectroCAD design as a project.",
                    ProjectAction::SaveAs,
                    save_as_focus,
                    project_action_tab_index(ProjectAction::SaveAs),
                    !active,
                    compact,
                )),
        )
        .child(
            div()
                .w_full()
                .flex()
                .flex_row()
                .gap(action_gap)
                .child(project_action_button(
                    cx,
                    open_labels.visible,
                    open_labels.accessible,
                    "project-open-button",
                    "Choose an ElectroCAD project to open. Press Enter in File path to open the typed path instead.",
                    ProjectAction::Open,
                    open_focus,
                    project_action_tab_index(ProjectAction::Open),
                    !active,
                    compact,
                )),
        )
        .child({
            let state = div()
                .flex_1()
                .min_w(px(0.0))
                .overflow_hidden()
                .whitespace_nowrap()
                .text_xs()
                .text_color(rgb(state_color))
                .id("project-saved-state")
                .aria_label(state_labels.accessible)
                .child(state_labels.visible);
            if compact {
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(4.0))
                    .child(state)
                    .child(project_action_button(
                        cx,
                        path_labels.visible,
                        path_labels.accessible,
                        "project-path-toggle-button",
                        if path_expanded {
                            "Hide the project path field."
                        } else {
                            "Show the project path field to enter a file location."
                        },
                        ProjectAction::TogglePath,
                        path_toggle_focus,
                        project_action_tab_index(ProjectAction::TogglePath),
                        !active,
                        compact,
                    ))
                    .into_any_element()
            } else {
                state.into_any_element()
            }
        });

    if confirmation {
        panel = panel.child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .p_2()
                .bg(rgb(0x30271d))
                .border_1()
                .border_color(rgb(GOLD))
                .rounded_md()
                .text_xs()
                .text_color(rgb(BODY))
                .child(project_open_confirmation_message(dirty, route_draft_dirty))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap_1()
                        .child(project_action_button(
                            cx,
                            project_action_labels(ProjectAction::Replace, compact, false).visible,
                            project_action_labels(ProjectAction::Replace, compact, false)
                                .accessible,
                            "project-confirm-open-button",
                            project_open_confirmation_action_description(
                                dirty,
                                route_draft_dirty,
                            ),
                            ProjectAction::Replace,
                            replace_focus,
                            project_action_tab_index(ProjectAction::Replace),
                            !active,
                            compact,
                        ))
                        .child(project_action_button(
                            cx,
                            project_action_labels(ProjectAction::Keep, compact, false).visible,
                            project_action_labels(ProjectAction::Keep, compact, false).accessible,
                            "project-cancel-open-button",
                            "Cancel opening the project and preserve the current design, selection, and any unapplied route-coordinate draft.",
                            ProjectAction::Keep,
                            keep_focus,
                            project_action_tab_index(ProjectAction::Keep),
                            !active,
                            compact,
                        )),
                ),
        );
    }

    if let Some(feedback) = project_panel_feedback(
        compact,
        confirmation,
        open_canceled,
        error,
        dirty,
        saved,
        target_matches_saved,
        notice,
    ) {
        let feedback = div()
            .id("project-action-feedback")
            .text_xs()
            .text_color(rgb(feedback.color))
            .role(gpui::accesskit::Role::Status)
            .aria_label(feedback.accessible)
            .a11y_synthetic_children(|builder| {
                set_polite_live_region(builder.parent_node());
            })
            .when(feedback.single_line, |element| {
                element
                    .whitespace_nowrap()
                    .overflow_hidden()
                    .text_ellipsis()
            })
            .child(feedback.visible);
        panel = panel.child(feedback);
    }

    panel.into_any_element()
}

#[allow(clippy::too_many_arguments)]
fn project_text_field(
    window: &Window,
    cx: &mut Context<Workbench>,
    compact: bool,
    available_text_width: Pixels,
    label: &'static str,
    id: &'static str,
    value: &str,
    edit: &ProjectTextEditState,
    focused: bool,
    field: ProjectTextField,
    focus: FocusHandle,
    tab_index: isize,
    enabled: bool,
) -> AnyElement {
    let focus_for_click = focus.clone();
    let focus_for_a11y = focus.clone();
    let workbench = cx.entity().downgrade();
    let placeholder = match field {
        ProjectTextField::Name => "Project name",
        ProjectTextField::Path => "File path",
    };
    let text_selection_anchor = edit.selection_anchor;
    let text_cursor = edit.cursor;
    let text_value = value.to_owned();
    let input = div()
        .w_full()
        .min_w(px(0.0))
        .h(px(if compact { 30.0 } else { 36.0 }))
        .px_2()
        .bg(rgb(PANEL_ALT))
        .border_1()
        .border_color(rgb(if enabled { BORDER } else { DIM }))
        .rounded_md()
        .text_xs()
        .text_color(rgb(if enabled { TEXT } else { MUTED }))
        .cursor(CursorStyle::IBeam)
        .overflow_hidden()
        .id(id)
        .role(gpui::accesskit::Role::TextInput)
        .aria_label(match field {
            ProjectTextField::Name => "Project name",
            ProjectTextField::Path => "ElectroCAD project file path",
        })
        .aria_value(value.to_owned())
        .aria_description(match field {
            ProjectTextField::Name => "Name stored in the project file. Names must be non-empty and contain no control characters. Use Left/Right, Home/End, Shift+arrows, Ctrl+A, and clipboard shortcuts to edit.",
            ProjectTextField::Path => "Type a path to a versioned .json project file. Relative paths resolve from the application's working directory. Use Left/Right, Home/End, Shift+arrows, Ctrl+A, and clipboard shortcuts to edit.",
        })
        .a11y_synthetic_children(move |builder| {
            push_accessible_text_input(builder, &text_value, text_selection_anchor, text_cursor);
            set_project_control_accessibility_disabled(builder.parent_node(), !enabled);
        })
        .when(enabled, |input| {
            input
                .tab_index(tab_index)
                .track_focus(&focus)
                .focus_visible(|style| style.border_2().border_color(rgb(ACCENT)))
                .on_click(cx.listener(move |_, _, window, cx| {
                    window.focus(&focus_for_click, cx);
                }))
                .on_a11y_action(gpui::accesskit::Action::SetTextSelection, {
                    let workbench = workbench.clone();
                    move |action_data, window, cx| {
                        let Some(gpui::accesskit::ActionData::SetTextSelection(selection)) =
                            action_data
                        else {
                            return;
                        };

                        let anchor = selection.anchor.character_index;
                        let cursor = selection.focus.character_index;
                        let _ = workbench.update(cx, |this, cx| {
                            match field {
                                ProjectTextField::Name => this.project_name_edit.set_selection(
                                    anchor,
                                    cursor,
                                    this.project_name.chars().count(),
                                ),
                                ProjectTextField::Path => this.project_path_edit.set_selection(
                                    anchor,
                                    cursor,
                                    this.project_path_input.chars().count(),
                                ),
                            }
                            cx.notify();
                        });
                        window.focus(&focus_for_a11y, cx);
                    }
                })
                .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                    let key = event.keystroke.key.as_str();
                    let clipboard_shortcut = is_project_clipboard_shortcut(&event.keystroke);
                    let handled = if clipboard_shortcut && matches!(key, "c" | "x") {
                        if let Some(selected) = this.selected_project_text(field) {
                            cx.write_to_clipboard(ClipboardItem::new_string(selected));
                            if key == "x" {
                                this.delete_project_selection(field);
                            }
                        }
                        true
                    } else if clipboard_shortcut && key == "v" {
                        let pasted = cx
                            .read_from_clipboard()
                            .and_then(|item| item.text());
                        this.update_project_text(field, &event.keystroke, pasted.as_deref())
                    } else {
                        this.update_project_text(field, &event.keystroke, None)
                    };

                    if handled {
                        cx.notify();
                        window.prevent_default();
                    } else if event.keystroke.key == "tab" {
                        if event.keystroke.modifiers.shift {
                            window.focus_prev(cx);
                        } else {
                            window.focus_next(cx);
                        }
                        window.prevent_default();
                    } else if event.keystroke.key == "enter" {
                        match field {
                            ProjectTextField::Name => {
                                this.project_path_expanded = true;
                                this.move_project_text_to_end(ProjectTextField::Path);
                                window.focus(&this.project_path_focus, cx);
                            }
                            ProjectTextField::Path => this.request_open_project(),
                        }
                        cx.notify();
                        window.prevent_default();
                    }
                }))
        })
        .child(project_text_display(
            window,
            cx,
            ProjectTextDisplayOptions {
                value,
                edit,
                focused,
                placeholder,
                field,
                focus: focus.clone(),
                enabled,
                available_text_width,
                max_visible_chars: if compact { 18 } else { 28 },
            },
        ));

    if compact {
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap_1()
            .child(
                div()
                    .w(px(40.0))
                    .flex_none()
                    .text_xs()
                    .whitespace_nowrap()
                    .text_color(rgb(MUTED))
                    .child(label),
            )
            .child(input)
            .into_any_element()
    } else {
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(div().text_xs().text_color(rgb(MUTED)).child(label))
            .child(input)
            .into_any_element()
    }
}

fn project_text_input_content_width(sidebar_width: f32, compact: bool) -> Pixels {
    // Match the project panel's existing horizontal padding, compact Name/Path
    // label row, and the text input's border and inner padding. This keeps the
    // name's visible excerpt tied to the width the custom text display gets.
    let panel_padding = if compact { 16.0 } else { 24.0 };
    let panel_border = 2.0;
    let label_and_gap = if compact { 44.0 } else { 0.0 };
    let input_chrome = 18.0;
    px((sidebar_width - panel_padding - panel_border - label_and_gap - input_chrome).max(0.0))
}

fn project_text_character_widths(value: &str, window: &Window) -> Vec<f32> {
    let mut text_style = window.text_style();
    text_style.font_size = rems(0.75).into();
    let font_size = text_style.font_size.to_pixels(window.rem_size());
    value
        .chars()
        .map(|character| {
            let text = character.to_string();
            let run = text_style.to_run(text.len());
            window
                .text_system()
                .shape_line(text.into(), font_size, &[run], None)
                .width
                .0
        })
        .collect()
}

fn project_text_visible_range(
    character_widths: &[f32],
    cursor: usize,
    available_width: f32,
    ellipsis_width: f32,
    caret_width: f32,
) -> std::ops::Range<usize> {
    let char_count = character_widths.len();
    let cursor = cursor.min(char_count);
    let mut prefix_widths = Vec::with_capacity(char_count + 1);
    prefix_widths.push(0.0_f32);
    for width in character_widths {
        let next_width = prefix_widths.last().copied().unwrap_or_default() + *width;
        if !width.is_finite() || *width < 0.0 || !next_width.is_finite() {
            return cursor..cursor;
        }
        prefix_widths.push(next_width);
    }
    if !available_width.is_finite()
        || available_width < 0.0
        || !ellipsis_width.is_finite()
        || ellipsis_width < 0.0
        || !caret_width.is_finite()
        || caret_width < 0.0
    {
        return cursor..cursor;
    }

    let mut best_range = cursor..cursor;
    let mut best_visible_chars = 0;
    let mut best_balanced_context = 0;
    let mut best_trailing_chars = 0;
    let mut best_used_width = f32::NEG_INFINITY;

    let mut consider = |start: usize, end: usize, visible_width: f32| {
        if start > cursor
            || end < cursor
            || end > char_count
            || !visible_width.is_finite()
            || visible_width > available_width
        {
            return;
        }

        let visible_chars = end - start;
        let balanced_context = (cursor - start).min(end - cursor);
        let trailing_chars = end - cursor;
        let better = visible_chars > best_visible_chars
            || (visible_chars == best_visible_chars && balanced_context > best_balanced_context)
            || (visible_chars == best_visible_chars
                && balanced_context == best_balanced_context
                && trailing_chars > best_trailing_chars)
            || (visible_chars == best_visible_chars
                && balanced_context == best_balanced_context
                && trailing_chars == best_trailing_chars
                && visible_width > best_used_width);
        if better {
            best_range = start..end;
            best_visible_chars = visible_chars;
            best_balanced_context = balanced_context;
            best_trailing_chars = trailing_chars;
            best_used_width = visible_width;
        }
    };

    // For every possible start, the width of a truncated range increases
    // monotonically with its end. Binary-search its furthest fitting end,
    // then test the full suffix separately because it omits the trailing
    // ellipsis. This keeps each candidate bounded and always includes the
    // caret, even when expanding the range to the left changes its budget.
    for start in (0..=cursor).rev() {
        let leading_ellipsis = if start > 0 { ellipsis_width } else { 0.0 };
        if cursor < char_count {
            let mut low = cursor;
            let mut high = char_count;
            while low < high {
                let end = low + (high - low) / 2;
                let width = prefix_widths[end] - prefix_widths[start]
                    + leading_ellipsis
                    + ellipsis_width
                    + caret_width;
                if width.is_finite() && width <= available_width {
                    low = end + 1;
                } else {
                    high = end;
                }
            }
            if low > cursor {
                let end = low - 1;
                let width = prefix_widths[end] - prefix_widths[start]
                    + leading_ellipsis
                    + ellipsis_width
                    + caret_width;
                consider(start, end, width);
            }
        }

        // The complete suffix has no trailing ellipsis. Check it separately,
        // since removing that glyph can make the full-value boundary fit.
        let full_width =
            prefix_widths[char_count] - prefix_widths[start] + leading_ellipsis + caret_width;
        consider(start, char_count, full_width);
    }
    best_range
}

fn accessible_text_run(value: &str) -> gpui::accesskit::Node {
    let mut run = gpui::accesskit::Node::new(gpui::accesskit::Role::TextRun);
    run.set_value(value.to_owned());
    run.set_character_lengths(
        value
            .chars()
            .map(|character| character.len_utf8() as u8)
            .collect::<Vec<_>>(),
    );
    run
}

fn push_accessible_text_value(builder: &mut gpui::A11ySubtreeBuilder, value: &str) {
    let run_id = builder.synthetic_node_id(0_u8);
    builder.push_child(run_id, accessible_text_run(value));
}

fn push_accessible_text_input(
    builder: &mut gpui::A11ySubtreeBuilder,
    value: &str,
    selection_anchor: Option<usize>,
    cursor: usize,
) {
    let char_count = value.chars().count();
    let cursor = cursor.min(char_count);
    let anchor = selection_anchor.unwrap_or(cursor).min(char_count);
    let run_id = builder.synthetic_node_id(0_u8);
    builder.push_child(run_id, accessible_text_run(value));
    let text_position = |character_index| gpui::accesskit::TextPosition {
        node: run_id,
        character_index,
    };
    builder
        .parent_node()
        .set_text_selection(gpui::accesskit::TextSelection {
            anchor: text_position(anchor),
            focus: text_position(cursor),
        });
}

struct ProjectTextDisplayOptions<'a> {
    value: &'a str,
    edit: &'a ProjectTextEditState,
    focused: bool,
    placeholder: &'static str,
    field: ProjectTextField,
    focus: FocusHandle,
    enabled: bool,
    available_text_width: Pixels,
    max_visible_chars: usize,
}

fn project_text_display(
    window: &Window,
    cx: &mut Context<Workbench>,
    options: ProjectTextDisplayOptions<'_>,
) -> AnyElement {
    let ProjectTextDisplayOptions {
        value,
        edit,
        focused,
        placeholder,
        field,
        focus,
        enabled,
        available_text_width,
        max_visible_chars,
    } = options;
    if value.is_empty() && !focused {
        return div()
            .flex()
            .items_center()
            .h_full()
            .text_color(rgb(DIM))
            .child(placeholder)
            .into_any_element();
    }

    let characters: Vec<char> = value.chars().collect();
    let char_count = characters.len();
    let cursor = edit.cursor.min(char_count);
    let selection = edit.selection_range();
    let (start, end) = match field {
        ProjectTextField::Name => {
            let widths = project_text_character_widths(value, window);
            let ellipsis_width = project_text_character_widths("…", window)
                .first()
                .copied()
                .unwrap_or(0.0);
            let caret_width = if focused && selection.is_none() {
                5.0
            } else {
                0.0
            };
            let visible = project_text_visible_range(
                &widths,
                cursor,
                available_text_width.0 - 1.0,
                ellipsis_width,
                caret_width,
            );
            (visible.start, visible.end)
        }
        ProjectTextField::Path => {
            let start = if char_count > max_visible_chars {
                cursor
                    .saturating_sub(max_visible_chars.saturating_sub(4))
                    .min(char_count - max_visible_chars)
            } else {
                0
            };
            (start, (start + max_visible_chars).min(char_count))
        }
    };
    let mut children = Vec::<AnyElement>::new();
    if start > 0 {
        children.push(project_text_character(
            cx,
            field,
            focus.clone(),
            start,
            '…',
            false,
            enabled,
        ));
    }

    let append_caret = |cx: &mut Context<Workbench>, index: usize| {
        let focus_for_click = focus.clone();
        let caret = div()
            .flex_none()
            .w(px(5.0))
            .h(px(16.0))
            .flex()
            .items_center()
            .cursor(CursorStyle::IBeam)
            .child(div().w(px(1.5)).h(px(14.0)).bg(rgb(ACCENT)));
        if focused && selection.is_none() {
            let caret = if enabled {
                caret.on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, window, cx| {
                        this.move_project_text_to_index(field, index);
                        window.focus(&focus_for_click, cx);
                        cx.notify();
                    }),
                )
            } else {
                caret
            };
            Some(caret.into_any_element())
        } else {
            None
        }
    };
    for (index, character) in characters.iter().enumerate().take(end).skip(start) {
        if index == cursor {
            if let Some(caret) = append_caret(cx, index) {
                children.push(caret);
            }
        }
        let selected = selection
            .as_ref()
            .is_some_and(|range| range.contains(&index));
        children.push(project_text_character(
            cx,
            field,
            focus.clone(),
            index,
            *character,
            selected,
            enabled,
        ));
    }
    if end == cursor {
        if let Some(caret) = append_caret(cx, cursor) {
            children.push(caret);
        }
    }
    if end < char_count {
        children.push(project_text_character(
            cx, field, focus, end, '…', false, enabled,
        ));
    }

    div()
        .flex()
        .flex_row()
        .items_center()
        .h_full()
        .min_w(px(0.0))
        .overflow_hidden()
        .children(children)
        .into_any_element()
}

#[cfg(all(test, feature = "gpui-test-support"))]
mod project_text_display_measurement_tests {
    use super::{
        accessible_text_run, chart_y_axis_width, format_axis_ticks, project_panel_feedback,
        project_text_character_widths, project_text_input_content_width,
        project_text_visible_range,
    };
    use gpui::{
        div, px, size, AnyWindowHandle, AppContext, Context, IntoElement, Render, TestAppContext,
        Window,
    };

    struct TextMeasurementProbe;

    impl Render for TextMeasurementProbe {
        fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            div()
        }
    }

    fn rendered_excerpt_width(
        widths: &[f32],
        range: std::ops::Range<usize>,
        ellipsis_width: f32,
        caret_width: f32,
    ) -> f32 {
        widths[range.clone()].iter().sum::<f32>()
            + if range.start > 0 { ellipsis_width } else { 0.0 }
            + if range.end < widths.len() {
                ellipsis_width
            } else {
                0.0
            }
            + caret_width
    }

    #[gpui::test]
    fn compact_project_name_excerpt_and_caret_fit_measured_text_width() {
        let mut cx = TestAppContext::single();
        let window = AnyWindowHandle::from(
            cx.open_window(size(px(1_000.0), px(700.0)), |_, _| TextMeasurementProbe),
        );
        cx.update_window(window, |_, window, cx| window.draw(cx).clear(cx))
            .unwrap();

        cx.update_window(window, |_, window, _| {
            let name = "48 V discharge bench";
            let widths = project_text_character_widths(name, window);
            let ellipsis_width = project_text_character_widths("…", window)[0];
            let compact_content_width = project_text_input_content_width(164.0, true).0;
            assert_eq!(compact_content_width, 84.0);
            let narrow_width = compact_content_width - 1.0;
            let narrow = project_text_visible_range(&widths, 0, narrow_width, ellipsis_width, 0.0);
            let narrow_width_used =
                rendered_excerpt_width(&widths, narrow.clone(), ellipsis_width, 0.0);

            assert_eq!(narrow.start, 0);
            assert!(
                narrow.end < widths.len(),
                "the compact name needs an explicit ellipsis"
            );
            assert!(narrow_width_used <= narrow_width);

            let cursor_at_end = project_text_visible_range(
                &widths,
                widths.len(),
                narrow_width,
                ellipsis_width,
                5.0,
            );
            let cursor_width_used =
                rendered_excerpt_width(&widths, cursor_at_end.clone(), ellipsis_width, 5.0);
            assert_eq!(cursor_at_end.end, widths.len());
            assert!(cursor_at_end.start > 0, "End should reveal the name suffix");
            assert!(cursor_width_used <= narrow_width);

            let wide_content_width = project_text_input_content_width(226.0, true).0;
            assert_eq!(wide_content_width, 146.0);
            let wide_width = wide_content_width - 1.0;
            let full_name = project_text_visible_range(&widths, 0, wide_width, ellipsis_width, 0.0);
            assert_eq!(full_name, 0..widths.len());
            assert!(widths.iter().sum::<f32>() <= wide_width);

            let cursor_before_cutoff = 4;
            let before = project_text_visible_range(
                &widths,
                cursor_before_cutoff,
                narrow_width,
                ellipsis_width,
                5.0,
            );
            assert_eq!(before.start, 0);
            assert!(before.start < cursor_before_cutoff && cursor_before_cutoff < before.end);
            assert!(before.end < widths.len());
            assert!(rendered_excerpt_width(&widths, before, ellipsis_width, 5.0) <= narrow_width);

            let cursor_inside_cutoff = 10;
            let inside = project_text_visible_range(
                &widths,
                cursor_inside_cutoff,
                narrow_width,
                ellipsis_width,
                5.0,
            );
            assert!(inside.start > 0, "an interior caret needs leading context");
            assert!(inside.start < cursor_inside_cutoff);
            assert!(cursor_inside_cutoff < inside.end);
            assert!(
                inside.end < widths.len(),
                "the interior excerpt is truncated on the right"
            );
            assert!(rendered_excerpt_width(&widths, inside, ellipsis_width, 5.0) <= narrow_width);

            let cursor_after_cutoff = 16;
            let after = project_text_visible_range(
                &widths,
                cursor_after_cutoff,
                narrow_width,
                ellipsis_width,
                5.0,
            );
            assert!(after.start > 0);
            assert!(after.start < cursor_after_cutoff && cursor_after_cutoff < after.end);
            assert_eq!(after.end, widths.len());
            assert!(rendered_excerpt_width(&widths, after, ellipsis_width, 5.0) <= narrow_width);

            assert_eq!(accessible_text_run(name).value(), Some(name));
        })
        .unwrap();
    }

    #[gpui::test]
    fn compact_unsaved_project_notice_fits_one_line_without_losing_accessible_detail() {
        let mut cx = TestAppContext::single();
        let window = AnyWindowHandle::from(
            cx.open_window(size(px(1_000.0), px(700.0)), |_, _| TextMeasurementProbe),
        );
        cx.update_window(window, |_, window, cx| window.draw(cx).clear(cx))
            .unwrap();

        cx.update_window(window, |_, window, _| {
            let feedback = project_panel_feedback(
                true, false, false, None, true, false, false, None,
            )
            .expect("dirty compact project has a save notice");
            let measured_width = project_text_character_widths(&feedback.visible, window)
                .iter()
                .sum::<f32>();
            let available_width = 164.0 - 16.0 - 2.0;

            assert_eq!(feedback.visible, "Save changes.");
            assert_eq!(feedback.accessible, "Save to keep these design changes.");
            assert!(feedback.single_line);
            assert!(
                measured_width <= available_width,
                "the compact save notice should fit without clipping: {measured_width} px > {available_width} px"
            );
        })
        .unwrap();
    }

    #[gpui::test]
    fn narrow_range_chart_ticks_fit_a_measured_compact_axis_column() {
        let mut cx = TestAppContext::single();
        let window = AnyWindowHandle::from(
            cx.open_window(size(px(1_000.0), px(700.0)), |_, _| TextMeasurementProbe),
        );
        cx.update_window(window, |_, window, cx| window.draw(cx).clear(cx))
            .unwrap();

        cx.update_window(window, |_, window, _| {
            let labels = format_axis_ticks(&[25.006, 25.013, 25.020]);
            let axis_width = chart_y_axis_width(&labels, window);
            let widest_label = labels
                .iter()
                .map(|label| project_text_character_widths(label, window).iter().sum::<f32>())
                .fold(0.0_f32, f32::max);

            assert!(axis_width >= widest_label + 8.0);
            assert!(
                axis_width <= 56.0,
                "narrow-range labels should fit without consuming excessive chart width: {axis_width} px"
            );
        })
        .unwrap();
    }

    #[test]
    fn project_name_excerpt_respects_individual_glyph_widths() {
        let wide_glyphs = [7.0; 40];
        let narrow_glyphs = [2.0; 40];
        let available_width = 60.0;
        let ellipsis_width = 7.0;
        let wide_range =
            project_text_visible_range(&wide_glyphs, 0, available_width, ellipsis_width, 0.0);
        let narrow_range =
            project_text_visible_range(&narrow_glyphs, 0, available_width, ellipsis_width, 0.0);

        assert!(wide_range.len() < narrow_range.len());
        assert!(wide_range.end < wide_glyphs.len());
        assert!(narrow_range.end < narrow_glyphs.len());
        assert!(wide_range.len() as f32 * 7.0 + ellipsis_width <= available_width);
        assert!(narrow_range.len() as f32 * 2.0 + ellipsis_width <= available_width);
    }
}

fn project_text_character(
    cx: &mut Context<Workbench>,
    field: ProjectTextField,
    focus: FocusHandle,
    index: usize,
    character: char,
    selected: bool,
    enabled: bool,
) -> AnyElement {
    let text = div().flex_none().child(character.to_string());
    let text = if selected {
        text.bg(rgb(0x315b8a)).text_color(rgb(TEXT))
    } else {
        text
    };
    let text = if enabled {
        text.on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, _, window, cx| {
                this.move_project_text_to_index(field, index);
                window.focus(&focus, cx);
                cx.notify();
            }),
        )
    } else {
        text
    };
    text.cursor(CursorStyle::IBeam).into_any_element()
}

#[allow(clippy::too_many_arguments)]
fn project_action_button(
    cx: &mut Context<Workbench>,
    label: &'static str,
    accessible_label: &'static str,
    id: &'static str,
    description: &'static str,
    action: ProjectAction,
    focus: FocusHandle,
    tab_index: isize,
    enabled: bool,
    compact: bool,
) -> AnyElement {
    let focus_for_click = focus.clone();
    div()
        .flex_1()
        .min_w(px(0.0))
        .px(px(if compact { 4.0 } else { 8.0 }))
        .py(px(if compact { 4.0 } else { 8.0 }))
        .rounded_md()
        .border_1()
        .border_color(rgb(if enabled { ACCENT } else { BORDER }))
        .bg(rgb(if enabled { 0x163038 } else { PANEL_ALT }))
        .text_xs()
        .whitespace_nowrap()
        .text_color(rgb(if enabled { ACCENT } else { MUTED }))
        .id(id)
        .role(gpui::accesskit::Role::Button)
        .aria_label(accessible_label)
        .aria_description(description)
        .a11y_synthetic_children(move |builder| {
            set_project_control_accessibility_disabled(builder.parent_node(), !enabled);
        })
        .when(
            project_action_has_intrinsic_width(action, compact),
            |button| button.flex_none(),
        )
        .when(enabled, |button| {
            button
                .tab_index(tab_index)
                .track_focus(&focus)
                .focus_visible(|style| style.border_2().border_color(rgb(ACCENT)))
                .on_click(cx.listener(move |this, _, window, cx| {
                    match action {
                        ProjectAction::Save => this.save_project(),
                        ProjectAction::SaveAs => this.request_save_project_as(cx),
                        ProjectAction::Open => this.request_open_project_picker(cx),
                        ProjectAction::Replace => this.open_project_file(),
                        ProjectAction::Keep => {
                            this.project_notice = None;
                            keep_current_project_after_open_prompt(
                                &mut this.project_open_confirmation,
                                &mut this.project_open_canceled,
                            );
                        }
                        ProjectAction::TogglePath => {
                            this.project_path_expanded = !this.project_path_expanded;
                            if this.project_path_expanded {
                                this.move_project_text_to_end(ProjectTextField::Path);
                                window.focus(&this.project_path_focus, cx);
                            } else {
                                window.focus(&this.project_path_toggle_focus, cx);
                            }
                        }
                    }
                    cx.notify();
                }))
                .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                    window.focus(&focus_for_click, cx);
                })
        })
        .child(label)
        .into_any_element()
}

fn project_name(model: Option<&SimulationModel>) -> String {
    model.map_or_else(
        || "Discharge bench".to_owned(),
        |model| {
            format!(
                "{} V discharge bench",
                model.config().battery.nominal_voltage.get()
            )
        },
    )
}

fn project_design_is_dirty(
    model: Option<&SimulationModel>,
    geometry: Option<&ProjectGeometry>,
    name: &str,
    baseline_config: Option<&electrocad_simulation::SimulationConfig>,
    baseline_geometry: Option<&ProjectGeometry>,
    baseline_name: Option<&str>,
) -> bool {
    let Some(model) = model else {
        return false;
    };
    match (baseline_config, baseline_name) {
        (Some(baseline_config), Some(baseline_name)) => {
            baseline_config != model.config()
                || geometry != baseline_geometry
                || baseline_name != name
        }
        _ => true,
    }
}

fn project_open_requires_confirmation(design_dirty: bool, route_draft_dirty: bool) -> bool {
    design_dirty || route_draft_dirty
}

fn project_open_confirmation_message(design_dirty: bool, route_draft_dirty: bool) -> &'static str {
    match (design_dirty, route_draft_dirty) {
        (true, true) => {
            "Unsaved design changes and an unapplied route-coordinate draft will be discarded. Continue?"
        }
        (true, false) => "Unsaved design changes will be replaced. Continue?",
        (false, true) => {
            "The unapplied route-coordinate draft will be discarded. Open the selected project?"
        }
        (false, false) => "Open the selected project?",
    }
}

fn project_open_confirmation_action_description(
    design_dirty: bool,
    route_draft_dirty: bool,
) -> &'static str {
    match (design_dirty, route_draft_dirty) {
        (true, true) => {
            "Discard unsaved design changes and the unapplied route-coordinate draft, then open the selected project."
        }
        (true, false) => "Discard unsaved design changes and open the selected project.",
        (false, true) => {
            "Discard the unapplied route-coordinate draft and open the selected project."
        }
        (false, false) => "Open the selected project.",
    }
}

fn keep_current_project_after_open_prompt(confirmation: &mut bool, open_canceled: &mut bool) {
    *confirmation = false;
    *open_canceled = true;
}

#[cfg(test)]
mod project_file_tests {
    use super::*;
    use electrocad_project::ComponentInstanceId;

    fn geometry_fixture(x_offset_m: f64) -> ProjectGeometry {
        let point = |x, y, z| Point3::from_meters(x, y, z).unwrap();
        ProjectGeometry::new(
            Polyline3::new(vec![
                point(x_offset_m, 0.0, 0.0),
                point(x_offset_m + 3.0, 0.0, 0.0),
                point(x_offset_m + 3.0, 4.0, 0.0),
            ])
            .unwrap(),
            Polyline3::new(vec![
                point(x_offset_m, 0.0, 0.0),
                point(x_offset_m, 0.0, 5.0),
            ])
            .unwrap(),
        )
    }

    fn routed_project_fixture(x_offset_m: f64) -> Project {
        Project::new_with_geometry(
            "Routed study",
            demonstration_model().unwrap().config().clone(),
            geometry_fixture(x_offset_m),
        )
        .unwrap()
    }

    #[test]
    fn route_inspection_notice_is_persistent_for_its_exact_saved_point_context() {
        let notice = RouteInspectionNotice {
            project_revision: 7,
            role: DischargeRoleId::OutboundConductor,
            point_index: 1,
            message: "Local view unavailable: adjacent segment is below camera range".to_owned(),
        };

        assert_eq!(
            route_inspection_notice_for_point(
                Some(&notice),
                7,
                DischargeRoleId::OutboundConductor,
                Some(1),
            ),
            Some("Local view unavailable: adjacent segment is below camera range")
        );
        assert_eq!(
            route_inspection_notice_for_point(
                Some(&notice),
                7,
                DischargeRoleId::OutboundConductor,
                Some(0),
            ),
            None,
            "a different selected vertex must not inherit the diagnostic"
        );
        assert_eq!(
            route_inspection_notice_for_point(
                Some(&notice),
                7,
                DischargeRoleId::ReturnConductor,
                Some(1),
            ),
            None,
            "the same index on the other conductor is a different physical point"
        );
        assert_eq!(
            route_inspection_notice_for_point(
                Some(&notice),
                7,
                DischargeRoleId::OutboundConductor,
                None,
            ),
            None,
            "the diagnostic is hidden when no saved point is selected"
        );
        assert_eq!(
            route_inspection_notice_for_point(
                Some(&notice),
                8,
                DischargeRoleId::OutboundConductor,
                Some(1),
            ),
            None,
            "opening/replacing a project invalidates its prior inspection diagnostic"
        );
    }

    #[test]
    fn same_route_measurements_match_chord_and_centerline_reference_values_in_both_directions() {
        let point = |x, y, z| Point3::from_meters(x, y, z).unwrap();
        let route = Polyline3::new(vec![
            point(0.0, 0.0, 0.0),
            point(3.0, 4.0, 0.0),
            point(3.0, 4.0, 12.0),
        ])
        .unwrap();

        let (chord, centerline) = measure_route_vertices(&route, 0, 2).unwrap();
        let (reverse_chord, reverse_centerline) = measure_route_vertices(&route, 2, 0).unwrap();
        let (same_point_chord, same_point_centerline) =
            measure_route_vertices(&route, 1, 1).unwrap();

        // Reference: the 3-4-5 and 12 m segments total 17 m; their endpoint
        // chord is sqrt(3² + 4² + 12²) = 13 m. A same-vertex measurement is
        // exactly zero. Eight f64 epsilons accommodate the hypot and summation
        // rounding while remaining far below any displayed engineering unit.
        let close = |actual: f64, expected: f64| {
            let tolerance = 8.0 * f64::EPSILON * expected.abs().max(1.0);
            assert!(
                (actual - expected).abs() <= tolerance,
                "actual {actual}, expected {expected}, tolerance {tolerance}"
            );
        };
        close(chord.get(), 13.0);
        close(centerline.get(), 17.0);
        close(reverse_chord.get(), 13.0);
        close(reverse_centerline.get(), 17.0);
        assert_eq!(route_length_display(chord.get()), "13 m");
        assert_eq!(route_length_display(centerline.get()), "17 m");
        assert_eq!(
            full_precision_route_measurement_description(chord.get(), centerline.get()),
            format!(
                "Full-precision f64 SI values: 3D chord distance = {:.16e} m; centerline path distance = {:.16e} m.",
                13.0,
                17.0
            )
        );
        let round_trip = format!("{:.16e}", centerline.get()).parse::<f64>().unwrap();
        assert_eq!(round_trip, centerline.get());
        assert_eq!(same_point_chord.get(), 0.0);
        assert_eq!(same_point_centerline.get(), 0.0);
    }

    #[test]
    fn route_measurement_accessible_values_round_trip_nontrivial_si_f64() {
        let exact_meters = 5.162_277_660_168_379_f64;
        let exact_text = format!("{exact_meters:.16e}");
        assert_eq!(exact_text.parse::<f64>().unwrap(), exact_meters);

        let description = full_precision_route_measurement_description(exact_meters, 17.0);
        assert!(description.contains(&format!("chord distance = {exact_text} m")));
    }

    #[test]
    fn same_route_measurement_rejects_out_of_range_indices_and_bad_target_text() {
        let point = |x, y, z| Point3::from_meters(x, y, z).unwrap();
        let route = Polyline3::new(vec![point(0.0, 0.0, 0.0), point(1.0, 0.0, 0.0)]).unwrap();

        assert_eq!(
            measure_route_vertices(&route, 0, 2),
            Err(RouteMeasurementError::PointOutOfRange {
                index: 2,
                point_count: 2,
            })
        );
        assert_eq!(parse_route_point_number("2", 2), Ok(1));
        assert_eq!(parse_route_point_number(" 1 ", 2), Ok(0));
        for malformed in ["", "abc", "1.5", "184467440737095516160"] {
            assert!(
                parse_route_point_number(malformed, 2).is_err(),
                "malformed target {malformed:?} should be rejected"
            );
        }
        assert!(parse_route_point_number("0", 2).is_err());
        assert!(parse_route_point_number("3", 2).is_err());
    }

    #[test]
    fn same_route_measurement_rejects_an_out_of_range_source_index() {
        let point = |x, y, z| Point3::from_meters(x, y, z).unwrap();
        let route = Polyline3::new(vec![point(0.0, 0.0, 0.0), point(1.0, 0.0, 0.0)]).unwrap();

        assert_eq!(
            measure_route_vertices(&route, 2, 0),
            Err(RouteMeasurementError::PointOutOfRange {
                index: 2,
                point_count: 2,
            })
        );
    }

    #[test]
    fn route_measurement_status_persists_only_for_its_saved_source_context() {
        let notice = RouteMeasurementNotice {
            project_revision: 7,
            role: DischargeRoleId::OutboundConductor,
            source_point_index: 1,
            outcome: RouteMeasurementOutcome::Measured {
                target_point_index: 2,
                chord_distance: Meters::new(13.0).unwrap(),
                centerline_distance: Meters::new(17.0).unwrap(),
            },
        };

        assert_eq!(
            route_measurement_notice_for_point(
                Some(&notice),
                7,
                DischargeRoleId::OutboundConductor,
                Some(1),
            ),
            Some(&notice)
        );
        assert!(
            route_measurement_notice_for_point(
                Some(&notice),
                8,
                DischargeRoleId::OutboundConductor,
                Some(1),
            )
            .is_none(),
            "a saved geometry revision change hides the old measurement"
        );
        assert!(
            route_measurement_notice_for_point(
                Some(&notice),
                7,
                DischargeRoleId::ReturnConductor,
                Some(1),
            )
            .is_none(),
            "the other conductor is a different route"
        );
        assert!(
            route_measurement_notice_for_point(
                Some(&notice),
                7,
                DischargeRoleId::OutboundConductor,
                Some(0),
            )
            .is_none(),
            "selecting a different source point hides the prior measurement"
        );
    }

    #[test]
    fn route_measurement_controls_follow_the_pinned_local_inspection_action_in_tab_order() {
        assert_eq!(
            ROUTE_POINT_INSPECT_LOCAL_TAB_INDEX + 1,
            ROUTE_MEASUREMENT_TARGET_TAB_INDEX
        );
        assert_eq!(
            ROUTE_MEASUREMENT_TARGET_TAB_INDEX + 1,
            ROUTE_MEASUREMENT_RUN_TAB_INDEX
        );
        assert_eq!(
            ROUTE_MEASUREMENT_RUN_TAB_INDEX + 1,
            ROUTE_POINT_RETURN_TO_EDITOR_TAB_INDEX
        );
    }

    #[test]
    fn pending_route_role_decision_keeps_the_saved_summary_but_frees_pinned_tools() {
        assert_eq!(
            PinnedRouteContextMode::for_pending_navigation(None),
            PinnedRouteContextMode::Inspection
        );
        assert_eq!(
            PinnedRouteContextMode::for_pending_navigation(Some(RouteDraftNavigationTarget::Role(
                DischargeRoleId::ResistiveLoad
            ))),
            PinnedRouteContextMode::NavigationDecision
        );
        assert_eq!(
            route_draft_destination_label(RouteDraftNavigationTarget::Role(
                DischargeRoleId::ResistiveLoad,
            )),
            "Load"
        );
    }

    #[test]
    fn pinned_route_summary_uses_saved_si_point_and_names_its_role_and_index() {
        let geometry = geometry_fixture(0.0);
        let summary =
            saved_route_point_summary(DischargeRoleId::OutboundConductor, 1, Some(&geometry))
                .unwrap();

        assert_eq!(summary.point_index, 1);
        assert_eq!(summary.point_count, 3);
        assert_eq!(summary.coordinates_m, [3.0, 0.0, 0.0]);
        assert_eq!(
            saved_route_point_summary_lines(&summary),
            [
                "Saved · Outbound · P2/3".to_owned(),
                "x 3 m · y 0 m · z 0 m".to_owned(),
            ]
        );
        let accessible = saved_route_point_summary_accessible_description(&summary);
        assert!(accessible.contains("Outbound wire point 2 of 3"));
        assert!(accessible.contains("x 3, y 0, z 0"));
        assert!(accessible.contains("unapplied draft"));
        assert!(accessible.contains(ROUTE_OVERLAP_SELECTION_HINT));
    }

    #[test]
    fn pinned_route_summary_keeps_compact_role_and_point_count_together() {
        let summary = SavedRoutePointSummary {
            role: DischargeRoleId::OutboundConductor,
            point_index: 69,
            point_count: 70,
            coordinates_m: [1.0, 2.0, 3.0],
        };

        let [location, coordinates] = saved_route_point_summary_lines(&summary);
        assert_eq!(location, "Saved · Outbound · P70/70");
        assert!(!location.contains(" wire"));
        assert_eq!(coordinates, "x 1 m · y 2 m · z 3 m");
        let accessible = saved_route_point_summary_accessible_description(&summary);
        assert!(accessible.contains("Outbound wire point 70 of 70"));
        assert!(accessible.contains("x 1, y 2, z 3"));
        assert!(accessible.contains("clicks keep this route"));
        assert!(accessible.contains("Design hierarchy"));
    }

    #[test]
    fn pinned_route_summary_is_absent_without_a_saved_route_point() {
        let geometry = geometry_fixture(0.0);
        assert!(
            saved_route_point_summary(DischargeRoleId::ResistiveLoad, 0, Some(&geometry)).is_none()
        );
        assert!(
            saved_route_point_summary(DischargeRoleId::OutboundConductor, 3, Some(&geometry))
                .is_none()
        );
        assert!(saved_route_point_summary(DischargeRoleId::OutboundConductor, 0, None).is_none());
    }

    fn custom_component_ids() -> ProjectComponentIds {
        ProjectComponentIds::new(
            ComponentInstanceId::new("bench-battery-17").unwrap(),
            ComponentInstanceId::new("bench-outbound-23").unwrap(),
            ComponentInstanceId::new("bench-return-41").unwrap(),
            ComponentInstanceId::new("bench-load-8").unwrap(),
        )
        .unwrap()
    }

    struct RouteEditHarness {
        model: Option<SimulationModel>,
        geometry: Option<ProjectGeometry>,
        component_ids: ProjectComponentIds,
        wire_drafts: [WireDraft; 2],
        run: DeliveredRun,
        show_results: bool,
        absolute_tolerance_input: String,
        relative_tolerance_input: String,
        tolerance_applied: bool,
        visible_run_id: Option<u64>,
    }

    impl RouteEditHarness {
        fn new(project: &Project) -> Self {
            let (_, model, geometry, component_ids) = project.clone().into_all_parts();
            let wire_drafts = std::array::from_fn(|index| WireDraft {
                length_input: model.config().conductors[index].length.get().to_string(),
                ..Default::default()
            });
            Self {
                model: Some(model),
                geometry,
                component_ids,
                wire_drafts,
                run: DeliveredRun::default(),
                show_results: false,
                absolute_tolerance_input: String::new(),
                relative_tolerance_input: String::new(),
                tolerance_applied: false,
                visible_run_id: None,
            }
        }

        fn without_geometry(project: &Project) -> Self {
            Self {
                geometry: None,
                ..Self::new(project)
            }
        }

        fn apply(
            &mut self,
            project_name: &str,
            role: DischargeRoleId,
            point_index: usize,
            coordinates_m: [&str; 3],
            worker_active: bool,
        ) -> Result<ModelEditOutcome, String> {
            apply_route_point_edit_to_design(
                &mut self.model,
                &mut self.geometry,
                &self.component_ids,
                &mut self.wire_drafts,
                &mut self.run,
                &mut self.show_results,
                &mut self.absolute_tolerance_input,
                &mut self.relative_tolerance_input,
                &mut self.tolerance_applied,
                &mut self.visible_run_id,
                project_name,
                role,
                point_index,
                coordinates_m,
                worker_active,
            )
        }
    }

    #[test]
    fn rendered_project_controls_share_their_focus_handle_tab_indices() {
        assert_eq!(project_text_field_tab_index(ProjectTextField::Name), 1);
        assert_eq!(project_text_field_tab_index(ProjectTextField::Path), 2);
        assert_eq!(project_action_tab_index(ProjectAction::Save), 3);
        assert_eq!(project_action_tab_index(ProjectAction::SaveAs), 4);
        assert_eq!(project_action_tab_index(ProjectAction::Open), 5);
        assert_eq!(project_action_tab_index(ProjectAction::TogglePath), 6);
        assert_eq!(project_action_tab_index(ProjectAction::Replace), 7);
        assert_eq!(project_action_tab_index(ProjectAction::Keep), 8);
    }

    #[test]
    fn project_tab_group_precedes_the_commands_header_and_regular_controls() {
        let project_paths = (1..=8).map(|local_index| [0, local_index]);
        let commands_path = [0, COMMAND_PALETTE_BUTTON_TAB_INDEX];
        let first_regular_control_path = [1];

        assert!(project_paths.into_iter().all(|path| path < commands_path));
        assert!(commands_path.as_slice() < first_regular_control_path.as_slice());
    }

    #[test]
    fn compact_project_actions_use_short_visible_labels_and_full_accessible_names() {
        assert_eq!(
            project_action_labels(ProjectAction::Save, true, false),
            ProjectActionLabels {
                visible: "Save",
                accessible: "Save project",
            }
        );
        assert_eq!(
            project_action_labels(ProjectAction::SaveAs, true, false),
            ProjectActionLabels {
                visible: "Save As",
                accessible: "Save project as",
            }
        );
        assert_eq!(
            project_action_labels(ProjectAction::SaveAs, false, false),
            ProjectActionLabels {
                visible: "Save As",
                accessible: "Save project as",
            }
        );
        assert_eq!(
            project_action_labels(ProjectAction::Open, true, false),
            ProjectActionLabels {
                visible: "Open",
                accessible: "Open project",
            }
        );
        assert_eq!(
            project_action_labels(ProjectAction::TogglePath, true, false),
            ProjectActionLabels {
                visible: "Path",
                accessible: "Show project path",
            }
        );
        assert_eq!(
            project_action_labels(ProjectAction::TogglePath, true, true),
            ProjectActionLabels {
                visible: "Hide",
                accessible: "Hide project path",
            }
        );
        assert_eq!(
            project_action_labels(ProjectAction::Replace, true, false),
            ProjectActionLabels {
                visible: "Replace",
                accessible: "Replace project",
            }
        );
        assert_eq!(
            project_action_labels(ProjectAction::Keep, true, false),
            ProjectActionLabels {
                visible: "Keep",
                accessible: "Keep editing",
            }
        );
        assert_eq!(
            project_action_labels(ProjectAction::Keep, false, false),
            ProjectActionLabels {
                visible: "Keep editing",
                accessible: "Keep editing",
            }
        );
    }

    #[test]
    fn compact_project_status_preserves_full_accessible_name_and_short_visible_text() {
        assert_eq!(
            project_state_labels(true, true, false, true, false),
            ProjectStateLabels {
                visible: "Different",
                accessible: "Target differs from saved file",
            }
        );
        assert_eq!(
            project_state_labels(true, true, true, true, false),
            ProjectStateLabels {
                visible: "Unsaved",
                accessible: "Unsaved changes",
            }
        );
        assert_eq!(
            project_state_labels(false, true, false, true, false),
            ProjectStateLabels {
                visible: "Target differs from saved file",
                accessible: "Target differs from saved file",
            }
        );
    }

    #[test]
    fn project_status_distinguishes_new_edited_saved_and_reopened_designs() {
        let original_model = demonstration_model().unwrap();
        let original_name = project_name(Some(&original_model));
        let original_config = original_model.config().clone();
        let baseline_config = Some(original_config.clone());
        let baseline_name = Some(original_name.clone());
        let mut saved_path: Option<PathBuf> = None;

        let fresh_dirty = project_design_is_dirty(
            Some(&original_model),
            None,
            &original_name,
            baseline_config.as_ref(),
            None,
            baseline_name.as_deref(),
        );
        assert!(!fresh_dirty);
        assert_eq!(
            project_header_state_label(true, fresh_dirty, saved_path.is_some()),
            "NEW PROJECT"
        );
        assert_eq!(
            project_state_labels(true, true, fresh_dirty, saved_path.is_some(), true),
            ProjectStateLabels {
                visible: "New",
                accessible: "New project",
            }
        );
        assert_eq!(
            project_state_labels(false, true, fresh_dirty, saved_path.is_some(), true).accessible,
            "New project"
        );

        let mut edited_config = original_config.clone();
        edited_config.load_resistance = Ohms::new(12.0).unwrap();
        let edited_model = SimulationModel::new(edited_config.clone()).unwrap();
        let edited_dirty = project_design_is_dirty(
            Some(&edited_model),
            None,
            &original_name,
            baseline_config.as_ref(),
            None,
            baseline_name.as_deref(),
        );
        assert!(edited_dirty);
        assert_eq!(
            project_header_state_label(true, edited_dirty, saved_path.is_some()),
            "UNSAVED CHANGES"
        );
        assert_eq!(
            project_state_labels(true, true, edited_dirty, saved_path.is_some(), true),
            ProjectStateLabels {
                visible: "Unsaved",
                accessible: "Unsaved changes",
            }
        );

        let (path, directory) = temporary_project_path();
        let project = Project::new(original_name.clone(), edited_config.clone()).unwrap();
        save_project_file(&path, &project).unwrap();
        let saved_config = project.model().config().clone();
        let saved_name = project.name().to_owned();
        saved_path = Some(path.clone());
        assert!(!project_design_is_dirty(
            Some(&edited_model),
            None,
            &original_name,
            Some(&saved_config),
            None,
            Some(&saved_name),
        ));
        assert_eq!(
            project_header_state_label(true, false, saved_path.is_some()),
            "SAVED PROJECT"
        );
        assert_eq!(
            project_state_labels(true, true, false, saved_path.is_some(), true),
            ProjectStateLabels {
                visible: "Saved",
                accessible: "Saved",
            }
        );

        // A successful Open replaces the model and its edit baseline with the
        // decoded project, while the persisted path remains the source file.
        let reopened = load_project_file(&path).unwrap();
        let reopened_name = reopened.name().to_owned();
        let reopened_model = reopened.into_model();
        let reopened_baseline_config = reopened_model.config().clone();
        assert!(!project_design_is_dirty(
            Some(&reopened_model),
            None,
            &reopened_name,
            Some(&reopened_baseline_config),
            None,
            Some(&reopened_name),
        ));
        assert_eq!(
            project_header_state_label(true, false, saved_path.is_some()),
            "SAVED PROJECT"
        );
        assert_eq!(
            project_state_labels(true, true, false, saved_path.is_some(), true),
            ProjectStateLabels {
                visible: "Saved",
                accessible: "Saved",
            }
        );

        let mut post_open_edit = reopened_model.config().clone();
        post_open_edit.load_resistance = Ohms::new(13.0).unwrap();
        let post_open_model = SimulationModel::new(post_open_edit).unwrap();
        assert!(project_design_is_dirty(
            Some(&post_open_model),
            None,
            &reopened_name,
            Some(&reopened_baseline_config),
            None,
            Some(&reopened_name),
        ));
        assert_eq!(
            project_header_state_label(true, true, saved_path.is_some()),
            "UNSAVED CHANGES"
        );
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn project_status_reports_no_project_when_the_model_is_unavailable() {
        assert_eq!(
            project_header_state_label(false, false, false),
            "NO PROJECT"
        );
        assert_eq!(
            project_state_labels(true, false, false, false, false),
            ProjectStateLabels {
                visible: "No project",
                accessible: "No project",
            }
        );
    }

    #[test]
    fn compact_project_field_labels_and_path_toggle_keep_intrinsic_width() {
        assert_eq!(project_field_label(ProjectTextField::Name, true), "Name");
        assert_eq!(project_field_label(ProjectTextField::Path, true), "Path");
        assert_eq!(
            project_field_label(ProjectTextField::Path, false),
            "File path"
        );
        assert!(project_action_has_intrinsic_width(
            ProjectAction::TogglePath,
            true
        ));
        assert!(!project_action_has_intrinsic_width(
            ProjectAction::TogglePath,
            false
        ));
        assert!(!project_action_has_intrinsic_width(
            ProjectAction::Save,
            true
        ));
    }

    #[test]
    fn project_panel_shows_only_one_cancellation_feedback_message() {
        let feedback = project_panel_feedback(
            true,
            false,
            true,
            None,
            true,
            true,
            false,
            Some("Open canceled · current design preserved"),
        );

        assert_eq!(
            feedback,
            Some(ProjectPanelFeedback {
                visible: "Open canceled · current design preserved".to_owned(),
                accessible: "Open canceled · current design preserved".to_owned(),
                color: MUTED,
                single_line: false,
            })
        );
    }

    #[test]
    fn project_open_confirms_route_drafts_without_marking_saved_design_dirty() {
        let project = routed_project_fixture(0.0);
        let (_, model, geometry, _) = project.clone().into_all_parts();
        let mut draft = RoutePointDraft::default();
        draft.load_point(
            geometry.as_ref().unwrap().outbound(),
            DischargeRoleId::OutboundConductor,
            1,
        );
        draft.coordinates_m[0] = "3.25".to_owned();

        let saved_design_dirty = project_design_is_dirty(
            Some(&model),
            geometry.as_ref(),
            project.name(),
            Some(model.config()),
            geometry.as_ref(),
            Some(project.name()),
        );
        let route_draft_dirty = draft.differs_from_saved_point(geometry.as_ref());

        assert!(!saved_design_dirty);
        assert!(route_draft_dirty);
        assert!(project_open_requires_confirmation(
            saved_design_dirty,
            route_draft_dirty
        ));
        assert_eq!(
            project_open_confirmation_message(saved_design_dirty, route_draft_dirty),
            "The unapplied route-coordinate draft will be discarded. Open the selected project?"
        );
        assert_eq!(
            project_open_confirmation_action_description(saved_design_dirty, route_draft_dirty),
            "Discard the unapplied route-coordinate draft and open the selected project."
        );

        // A clean draft does not add a confirmation to an otherwise clean saved
        // project. Existing design edits still use the same replacement prompt.
        draft.load_point(
            geometry.as_ref().unwrap().outbound(),
            DischargeRoleId::OutboundConductor,
            1,
        );
        assert!(!draft.differs_from_saved_point(geometry.as_ref()));
        assert!(!project_open_requires_confirmation(
            saved_design_dirty,
            false
        ));

        let mut changed_config = model.config().clone();
        changed_config.load_resistance = Ohms::new(12.0).unwrap();
        let changed_model = SimulationModel::new(changed_config).unwrap();
        let design_dirty = project_design_is_dirty(
            Some(&changed_model),
            geometry.as_ref(),
            project.name(),
            Some(model.config()),
            geometry.as_ref(),
            Some(project.name()),
        );
        assert!(design_dirty);
        assert!(project_open_requires_confirmation(design_dirty, false));
        assert_eq!(
            project_open_confirmation_message(design_dirty, false),
            "Unsaved design changes will be replaced. Continue?"
        );
        assert_eq!(
            project_open_confirmation_message(design_dirty, true),
            "Unsaved design changes and an unapplied route-coordinate draft will be discarded. Continue?"
        );
    }

    #[test]
    fn keeping_current_project_after_open_prompt_preserves_model_selection_and_route_draft() {
        let project = routed_project_fixture(0.0);
        let (_, model, geometry, _) = project.into_all_parts();
        let geometry = geometry.unwrap();
        let model_before = model.config().clone();
        let geometry_before = geometry.clone();
        let role = DischargeRoleId::OutboundConductor;
        let selected = Cell::new(role);
        let mut draft = RoutePointDraft::default();
        draft.load_point(geometry.outbound(), role, 1);
        draft.coordinates_m[0] = "3.25".to_owned();
        let draft_before = draft.clone();
        let mut confirmation = true;
        let mut open_canceled = false;

        keep_current_project_after_open_prompt(&mut confirmation, &mut open_canceled);

        assert!(!confirmation);
        assert!(open_canceled);
        assert_eq!(model.config(), &model_before);
        assert_eq!(geometry, geometry_before);
        assert_eq!(selected.get(), role);
        assert_eq!(draft, draft_before);
        assert!(draft.differs_from_saved_point(Some(&geometry)));
    }

    #[test]
    fn project_panel_hides_feedback_during_confirmation_and_preserves_error_priority() {
        assert_eq!(
            project_panel_feedback(
                true,
                true,
                false,
                Some("Open failed"),
                true,
                false,
                false,
                None,
            ),
            None
        );
        assert_eq!(
            project_panel_feedback(
                true,
                false,
                false,
                Some("Open failed"),
                true,
                false,
                false,
                None,
            ),
            Some(ProjectPanelFeedback {
                visible: "Open failed".to_owned(),
                accessible: "Open failed".to_owned(),
                color: ORANGE,
                single_line: false,
            })
        );
        assert_eq!(
            project_panel_feedback(
                true,
                true,
                true,
                Some("Save failed"),
                true,
                true,
                false,
                None,
            ),
            None
        );
        assert_eq!(
            project_panel_feedback(
                true,
                false,
                true,
                Some("Save failed"),
                true,
                true,
                false,
                None,
            ),
            Some(ProjectPanelFeedback {
                visible: "Save failed".to_owned(),
                accessible: "Save failed".to_owned(),
                color: ORANGE,
                single_line: false,
            })
        );
    }

    #[test]
    fn compact_project_success_notice_shows_basename_and_keeps_full_path_accessible() {
        let full_notice = "Opened /tmp/study.json";
        let compact = project_panel_feedback(
            true,
            false,
            false,
            None,
            false,
            true,
            true,
            Some(full_notice),
        )
        .unwrap();
        assert_eq!(compact.visible, "Opened study.json");
        assert_eq!(compact.accessible, full_notice);
        assert!(compact.single_line);

        let wide = project_panel_feedback(
            false,
            false,
            false,
            None,
            false,
            true,
            true,
            Some(full_notice),
        )
        .unwrap();
        assert_eq!(wide.visible, full_notice);
        assert_eq!(wide.accessible, full_notice);
        assert!(!wide.single_line);

        let full_error = "Could not read /tmp/electrocad-projects/missing-design.json: No such file or directory (os error 2)";
        let compact_error = project_panel_feedback(
            true,
            false,
            false,
            Some(full_error),
            false,
            false,
            false,
            None,
        )
        .unwrap();
        assert_eq!(compact_error.visible, "Open failed · missing-design.json");
        assert_eq!(compact_error.accessible, full_error);
        assert!(compact_error.single_line);

        assert_eq!(
            compact_project_path_error(
                "Could not write temporary project file /tmp/.study.json.tmp-42-0: Permission denied"
            )
            .as_deref(),
            Some("Save failed · study.json")
        );

        let long_notice = compact_project_notice(
            "Saved /home/nick/projects/electrocad/release-candidate-electrical-study.json",
        )
        .unwrap();
        assert_eq!(long_notice.chars().count(), 28);
        assert!(long_notice.ends_with('…'));
    }

    fn keystroke(key: &str, control: bool, shift: bool) -> gpui::Keystroke {
        gpui::Keystroke {
            modifiers: gpui::Modifiers {
                control,
                shift,
                ..Default::default()
            },
            key: key.to_owned(),
            key_char: None,
        }
    }

    fn typed(character: &str) -> gpui::Keystroke {
        gpui::Keystroke {
            key: character.to_owned(),
            key_char: Some(character.to_owned()),
            ..Default::default()
        }
    }

    fn temporary_project_path() -> (PathBuf, PathBuf) {
        static NEXT_TEST_ID: AtomicU64 = AtomicU64::new(0);
        let directory = std::env::temp_dir().join(format!(
            "electrocad-workbench-project-test-{}-{}",
            std::process::id(),
            NEXT_TEST_ID.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&directory).unwrap();
        (directory.join("design.json"), directory)
    }

    #[test]
    fn project_file_round_trip_preserves_name_and_every_design_input() {
        let (path, directory) = temporary_project_path();
        let model = demonstration_model().unwrap();
        let project = Project::new("Thermal discharge study", model.config().clone()).unwrap();
        fs::write(&path, "old project contents").unwrap();

        save_project_file(&path, &project).unwrap();
        let loaded = load_workbench_project_file(&path).unwrap();

        assert_eq!(loaded.name(), "Thermal discharge study");
        assert_eq!(loaded.model().config(), model.config());
        assert_eq!(
            loaded.component_ids(),
            &ProjectComponentIds::fixed_model_defaults()
        );
        let json = fs::read_to_string(&path).unwrap();
        assert!(json.contains("\"schema_version\": 3"));
        assert!(!json.contains("simulation_state"));
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn invalid_or_missing_files_return_errors_without_a_partial_project() {
        let (path, directory) = temporary_project_path();
        fs::write(&path, "{ not a project }").unwrap();
        let active_project = routed_project_fixture(0.0);
        let mut active_design = (
            active_project.name().to_owned(),
            active_project.model().config().clone(),
            active_project.geometry().cloned(),
        );
        let active_design_before_open = active_design.clone();

        let error = commit_workbench_project_file(&path, |candidate| {
            let (name, model, geometry) = candidate.into_parts();
            active_design = (name, model.config().clone(), geometry);
        })
        .unwrap_err();

        assert!(error.contains("Could not open"));
        assert_eq!(active_design, active_design_before_open);
        let missing = directory.join("missing.json");
        assert!(load_project_file(&missing)
            .unwrap_err()
            .contains("Could not read"));
        assert!(load_project_file(FsPath::new("")).is_err());
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn workbench_opens_saves_v2_routes_and_keeps_v1_geometry_free() {
        let (path, directory) = temporary_project_path();
        let v2_with_routes = r#"{
          "format": "electrocad-project",
          "schema_version": 2,
          "project": {
            "name": "Routed design",
            "model": {
              "kind": "lumped_resistive_discharge",
              "revision": 1,
              "battery": {
                "nominal_voltage_v": 48.0,
                "capacity_ah": 20.0,
                "internal_resistance_ohm": 0.08,
                "cutoff_voltage_v": 40.0,
                "cutoff_soc": 0.05,
                "initial_soc": 1.0
              },
              "conductors": {
                "outbound": {
                  "material_profile_id": "copper_iacs_standard_annealed_v1",
                  "awg": 12,
                  "route": { "points": [
                    { "x_m": 0.0, "y_m": 0.0, "z_m": 0.0 },
                    { "x_m": 1.0, "y_m": 0.0, "z_m": 0.0 }
                  ]},
                  "initial_temperature_c": 25.0
                },
                "return_conductor": {
                  "material_profile_id": "copper_iacs_standard_annealed_v1",
                  "awg": 12,
                  "route": { "points": [
                    { "x_m": 0.0, "y_m": 0.0, "z_m": 0.0 },
                    { "x_m": 0.0, "y_m": 1.0, "z_m": 0.0 }
                  ]},
                  "initial_temperature_c": 25.0
                }
              },
              "load_resistance_ohm": 24.0,
              "ambient_temperature_c": 25.0,
              "convection_coefficient_w_m2_k": 10.0
            }
          }
        }"#;
        fs::write(&path, v2_with_routes).unwrap();

        let loaded = load_workbench_project_file(&path).unwrap();
        let loaded_geometry = loaded.geometry().cloned().unwrap();
        assert_eq!(
            loaded.component_ids(),
            &ProjectComponentIds::fixed_model_defaults(),
            "V2 migration assigns deterministic IDs by named role"
        );
        assert_eq!(loaded.model().config().conductors[0].length.get(), 1.0);
        assert_eq!(loaded.model().config().conductors[1].length.get(), 1.0);
        assert_eq!(
            loaded_geometry.outbound().segment_count(),
            1,
            "each conductor route remains a single SI segment"
        );

        let mut edited_model = Some(loaded.model().clone());
        let mut run = DeliveredRun::default();
        let mut show_results = false;
        let mut absolute_tolerance_input = String::new();
        let mut relative_tolerance_input = String::new();
        let mut tolerance_applied = false;
        let mut visible_run_id = None;
        apply_wire_edit_to_model(
            &mut edited_model,
            &mut run,
            &mut show_results,
            &mut absolute_tolerance_input,
            &mut relative_tolerance_input,
            &mut tolerance_applied,
            &mut visible_run_id,
            0,
            WireEdit::Awg,
            "10",
            false,
        )
        .unwrap();
        let edited_model = edited_model.unwrap();
        assert_eq!(edited_model.config().conductors[0].awg, 10);
        assert_eq!(edited_model.config().conductors[0].length.get(), 1.0);

        let workbench_design = project_from_workbench_design(
            loaded.name(),
            &edited_model,
            Some(loaded_geometry.clone()),
            loaded.component_ids(),
        )
        .unwrap();
        save_project_file(&path, &workbench_design).unwrap();
        let saved = load_workbench_project_file(&path).unwrap();
        assert_eq!(saved.geometry(), Some(&loaded_geometry));
        assert_eq!(saved.model().config().conductors[0].awg, 10);
        assert_eq!(saved.model().config().conductors[0].length.get(), 1.0);
        assert_eq!(
            saved.component_ids(),
            &ProjectComponentIds::fixed_model_defaults()
        );
        let saved_json = fs::read_to_string(&path).unwrap();
        assert!(saved_json.contains("\"schema_version\": 3"));
        assert!(!saved_json.contains("\"length_m\""));

        let v1 = Project::new(
            "Legacy project",
            demonstration_model().unwrap().config().clone(),
        )
        .unwrap();
        save_project_file(&path, &v1).unwrap();
        let loaded = load_workbench_project_file(&path).unwrap();
        assert_eq!(loaded.name(), "Legacy project");
        assert!(loaded.geometry().is_none());
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn routed_length_is_read_only_and_keyboard_navigation_skips_it() {
        let routed_length_error = wire_edit_block_reason(WireEdit::Length, true);
        assert!(routed_length_error
            .unwrap()
            .contains("Edit the route points in Geometry"));
        assert_eq!(wire_edit_block_reason(WireEdit::Length, false), None);
        assert_eq!(wire_edit_block_reason(WireEdit::Awg, true), None);
        assert!(!wire_field_edit_enabled(WireField::Length, true, true));
        assert!(wire_field_edit_enabled(WireField::Awg, true, true));
        assert!(!wire_field_edit_enabled(WireField::Length, false, false));

        let routed_length_apply_enabled = wire_field_edit_enabled(WireField::Length, true, true);
        let mut apply_node = gpui::accesskit::Node::new(gpui::accesskit::Role::Button);
        set_simulation_action_accessibility_disabled(&mut apply_node, !routed_length_apply_enabled);
        assert!(apply_node.is_disabled());

        assert_eq!(
            wire_focus_scroll_row_after_tab_with_routes(WireFocusStop::AwgApply, false, true),
            Some(WireFocusStop::InitialTemperatureInput.row())
        );
        assert_eq!(
            wire_focus_scroll_row_after_tab_with_routes(
                WireFocusStop::InitialTemperatureInput,
                true,
                true
            ),
            Some(WireFocusStop::AwgApply.row())
        );

        let summaries = project_geometry_route_summaries(Some(&geometry_fixture(0.0)));
        assert!(summaries[0].as_deref().unwrap().contains("2 segments, 7 m"));
        assert!(summaries[1].as_deref().unwrap().contains("1 segment, 5 m"));
        assert!(summaries[0]
            .as_deref()
            .unwrap()
            .contains("terminal locations, and conductor diameter are not modeled"));
    }

    #[test]
    fn route_point_edit_updates_geometry_and_derived_length_then_round_trips_v3() {
        let (path, directory) = temporary_project_path();
        let project = routed_project_fixture(0.0).with_component_ids(custom_component_ids());
        save_project_file(&path, &project).unwrap();
        let project = load_workbench_project_file(&path).unwrap();
        let baseline_config = project.model().config().clone();
        let baseline_geometry = project.geometry().unwrap().clone();
        let mut harness = RouteEditHarness::new(&project);
        harness.run.status = "Completed prior run".to_owned();
        harness.show_results = true;
        harness.absolute_tolerance_input = "1e-9".to_owned();
        harness.relative_tolerance_input = "1e-6".to_owned();
        harness.tolerance_applied = true;
        harness.visible_run_id = Some(7);

        let outcome = harness.apply(
            project.name(),
            DischargeRoleId::OutboundConductor,
            1,
            ["3", "0", "2"],
            false,
        );

        assert_eq!(outcome, Ok(ModelEditOutcome::Changed));
        let geometry = harness.geometry.as_ref().unwrap();
        let edited_point = geometry.outbound().points()[1];
        assert_eq!(edited_point, Point3::from_meters(3.0, 0.0, 2.0).unwrap());
        let expected_length = 13.0_f64.sqrt() + 20.0_f64.sqrt();
        assert!(
            (harness.model.as_ref().unwrap().config().conductors[0]
                .length
                .get()
                - expected_length)
                .abs()
                < 1.0e-12
        );
        assert_eq!(
            harness.wire_drafts[0].length_input,
            expected_length.to_string(),
            "the read-only inspector length follows the updated physical route"
        );
        assert_eq!(
            harness.model.as_ref().unwrap().config().conductors[1]
                .length
                .get(),
            5.0
        );
        assert_eq!(
            harness.wire_drafts[1].length_input, "5",
            "editing outbound geometry leaves the return draft aligned with its model"
        );
        assert_eq!(
            harness.run.status,
            "Route point updated · next run starts at t = 0 s"
        );
        assert!(!harness.show_results);
        assert!(harness.absolute_tolerance_input.is_empty());
        assert!(harness.relative_tolerance_input.is_empty());
        assert!(!harness.tolerance_applied);
        assert_eq!(harness.visible_run_id, None);
        assert!(project_design_is_dirty(
            harness.model.as_ref(),
            harness.geometry.as_ref(),
            project.name(),
            Some(&baseline_config),
            Some(&baseline_geometry),
            Some(project.name()),
        ));

        let saved_project = project_from_workbench_design(
            project.name(),
            harness.model.as_ref().unwrap(),
            harness.geometry.clone(),
            &harness.component_ids,
        )
        .unwrap();
        save_project_file(&path, &saved_project).unwrap();
        let reopened = load_workbench_project_file(&path).unwrap();
        assert_eq!(reopened.geometry(), harness.geometry.as_ref());
        assert_eq!(
            reopened.component_ids(),
            &custom_component_ids(),
            "V3 IDs survive load, route editing, and workbench reconstruction/save"
        );
        assert_eq!(
            reopened.model().config().conductors[0].length.get(),
            expected_length
        );
        let json = fs::read_to_string(&path).unwrap();
        assert!(json.contains("\"schema_version\": 3"));
        assert!(!json.contains("\"length_m\""));
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn unchanged_route_point_edit_preserves_design_results_and_dirty_state() {
        let project = routed_project_fixture(0.0);
        let mut harness = RouteEditHarness::new(&project);
        harness.run.status = "Completed prior run".to_owned();
        harness.show_results = true;
        harness.absolute_tolerance_input = "1e-9".to_owned();
        harness.relative_tolerance_input = "1e-6".to_owned();
        harness.tolerance_applied = true;
        harness.visible_run_id = Some(7);
        let model_before = harness.model.as_ref().unwrap().config().clone();
        let geometry_before = harness.geometry.clone();
        let wire_drafts_before = harness.wire_drafts.clone();

        assert_eq!(
            harness.apply(
                project.name(),
                DischargeRoleId::OutboundConductor,
                0,
                ["0", "0", "0"],
                false,
            ),
            Ok(ModelEditOutcome::Unchanged)
        );
        assert_eq!(harness.model.as_ref().unwrap().config(), &model_before);
        assert_eq!(harness.geometry, geometry_before);
        assert_eq!(harness.wire_drafts, wire_drafts_before);
        assert_eq!(harness.run.status, "Completed prior run");
        assert!(harness.show_results);
        assert_eq!(harness.absolute_tolerance_input, "1e-9");
        assert_eq!(harness.relative_tolerance_input, "1e-6");
        assert!(harness.tolerance_applied);
        assert_eq!(harness.visible_run_id, Some(7));
        assert!(!project_design_is_dirty(
            harness.model.as_ref(),
            harness.geometry.as_ref(),
            project.name(),
            Some(&model_before),
            geometry_before.as_ref(),
            Some(project.name()),
        ));
    }

    #[test]
    fn invalid_route_point_edits_are_atomic_and_worker_or_v1_edits_are_rejected() {
        let project = routed_project_fixture(0.0);
        for (coordinates, expected_error) in [
            (["NaN", "0", "0"], "finite SI metres"),
            (["0", "0", "0"], "zero length"),
            (["1e308", "0", "0"], "total length"),
        ] {
            let mut harness = RouteEditHarness::new(&project);
            harness.run.status = "Completed prior run".to_owned();
            harness.show_results = true;
            harness.absolute_tolerance_input = "1e-9".to_owned();
            harness.relative_tolerance_input = "1e-6".to_owned();
            harness.tolerance_applied = true;
            harness.visible_run_id = Some(7);
            let model_before = harness.model.as_ref().unwrap().config().clone();
            let geometry_before = harness.geometry.clone();
            let wire_drafts_before = harness.wire_drafts.clone();

            let error = harness
                .apply(
                    project.name(),
                    DischargeRoleId::OutboundConductor,
                    1,
                    coordinates,
                    false,
                )
                .unwrap_err();

            assert!(error.contains(expected_error), "{error}");
            assert_eq!(harness.model.as_ref().unwrap().config(), &model_before);
            assert_eq!(harness.geometry, geometry_before);
            assert_eq!(harness.wire_drafts, wire_drafts_before);
            assert_eq!(harness.run.status, "Completed prior run");
            assert!(harness.show_results);
            assert_eq!(harness.absolute_tolerance_input, "1e-9");
            assert_eq!(harness.relative_tolerance_input, "1e-6");
            assert!(harness.tolerance_applied);
            assert_eq!(harness.visible_run_id, Some(7));
        }

        let mut active = RouteEditHarness::new(&project);
        assert!(active
            .apply(
                project.name(),
                DischargeRoleId::OutboundConductor,
                1,
                ["3", "0", "2"],
                true,
            )
            .unwrap_err()
            .contains("while simulation is running"));

        let mut legacy = RouteEditHarness::without_geometry(&project);
        assert!(legacy
            .apply(
                project.name(),
                DischargeRoleId::OutboundConductor,
                1,
                ["3", "0", "2"],
                false,
            )
            .unwrap_err()
            .contains("Open a V2 routed project"));

        let point = |x, y, z| Point3::from_meters(x, y, z).unwrap();
        let collapsed_display_project = Project::new_with_geometry(
            "Unrepresentable route",
            project.model().config().clone(),
            ProjectGeometry::new(
                Polyline3::new(vec![point(0.0, 0.0, 0.0), point(1.0e-50, 0.0, 0.0)]).unwrap(),
                Polyline3::new(vec![point(0.5e50, 1.0, 0.0), point(1.0e50, 1.0, 0.0)]).unwrap(),
            ),
        )
        .unwrap();
        let mut collapsed_display = RouteEditHarness::new(&collapsed_display_project);
        assert_eq!(
            collapsed_display
                .apply(
                    collapsed_display_project.name(),
                    DischargeRoleId::OutboundConductor,
                    1,
                    ["2e-50", "0", "0"],
                    false,
                )
                .unwrap(),
            ModelEditOutcome::Changed
        );
        assert_eq!(
            collapsed_display
                .geometry
                .as_ref()
                .unwrap()
                .outbound()
                .points()[1],
            point(2.0e-50, 0.0, 0.0)
        );
        assert_eq!(
            collapsed_display
                .model
                .as_ref()
                .unwrap()
                .config()
                .conductors[0]
                .length
                .get(),
            2.0e-50
        );
    }

    #[test]
    fn route_point_draft_tracks_role_and_keeps_invalid_draft_until_selection_changes() {
        let geometry = geometry_fixture(0.0);
        let mut draft = RoutePointDraft::default();
        draft.synchronize(Some(&geometry), DischargeRoleId::OutboundConductor);
        assert_eq!(draft.point_index, 0);
        assert_eq!(draft.coordinates_m, ["0", "0", "0"]);

        draft.coordinates_m[0] = "not a number".to_owned();
        draft.error = Some("Invalid route coordinate".to_owned());
        draft.synchronize(Some(&geometry), DischargeRoleId::OutboundConductor);
        assert_eq!(draft.coordinates_m[0], "not a number");
        assert_eq!(draft.error.as_deref(), Some("Invalid route coordinate"));

        draft.synchronize(Some(&geometry), DischargeRoleId::ReturnConductor);
        assert_eq!(draft.role, Some(DischargeRoleId::ReturnConductor));
        assert_eq!(draft.coordinates_m, ["0", "0", "0"]);
        assert_eq!(draft.error, None);
        draft.synchronize(None, DischargeRoleId::OutboundConductor);
        assert_eq!(draft, RoutePointDraft::default());
    }

    #[test]
    fn route_point_draft_reports_clean_valid_changed_and_invalid_coordinates() {
        let geometry = geometry_fixture(0.0);
        let role = DischargeRoleId::OutboundConductor;
        let mut draft = RoutePointDraft::default();
        draft.load_point(geometry.outbound(), role, 1);
        assert!(!draft.differs_from_saved_point(Some(&geometry)));

        draft.coordinates_m[0] = "3.25".to_owned();
        assert!(draft.differs_from_saved_point(Some(&geometry)));
        draft.coordinates_m[0] = "unfinished".to_owned();
        assert!(draft.differs_from_saved_point(Some(&geometry)));
        draft.coordinates_m[0] = "3".to_owned();
        assert!(!draft.differs_from_saved_point(Some(&geometry)));
    }

    #[test]
    fn changed_route_point_navigation_requires_confirmation_but_same_point_go_preserves_draft() {
        let geometry = geometry_fixture(0.0);
        let role = DischargeRoleId::OutboundConductor;
        let mut draft = RoutePointDraft::default();
        draft.load_point(geometry.outbound(), role, 0);
        draft.coordinates_m[0] = "0.5".to_owned();
        let changed_draft = draft.clone();
        let mut guard = RouteDraftNavigationGuard::default();

        assert_eq!(
            request_route_draft_navigation(
                &draft,
                Some(&geometry),
                &mut guard,
                RouteDraftNavigationTarget::Point {
                    role,
                    point_index: 1,
                },
            ),
            RouteDraftNavigationRequest::ConfirmationRequired
        );
        assert_eq!(draft, changed_draft);
        assert_eq!(
            guard.pending,
            Some(RouteDraftNavigationTarget::Point {
                role,
                point_index: 1,
            })
        );

        draft.point_number_input = "01".to_owned();
        draft.jump_error = Some("old jump error".to_owned());
        assert_eq!(
            request_route_point_jump(
                &mut draft,
                Some(&geometry),
                geometry.outbound(),
                role,
                &mut guard,
            ),
            Ok(RouteDraftNavigationRequest::Proceed)
        );
        assert_eq!(draft.point_index, 0);
        assert_eq!(draft.point_number_input, "1");
        assert_eq!(draft.coordinates_m[0], "0.5");
        assert_eq!(draft.jump_error, None);
        assert_eq!(draft.error, changed_draft.error);
        assert_eq!(guard.pending, None);
    }

    #[test]
    fn invalid_and_out_of_range_go_preserve_changed_route_draft_and_selection() {
        let geometry = geometry_fixture(0.0);
        let role = DischargeRoleId::OutboundConductor;
        let mut draft = RoutePointDraft::default();
        draft.load_point(geometry.outbound(), role, 1);
        draft.coordinates_m[0] = "unfinished".to_owned();
        let saved_coordinates = draft.coordinates_m.clone();
        let mut guard = RouteDraftNavigationGuard::default();

        for input in ["", "0", "4", "1.5", "bad"] {
            draft.point_number_input = input.to_owned();
            guard.pending = Some(RouteDraftNavigationTarget::Point {
                role,
                point_index: 0,
            });
            assert!(request_route_point_jump(
                &mut draft,
                Some(&geometry),
                geometry.outbound(),
                role,
                &mut guard,
            )
            .is_err());
            assert_eq!(draft.role, Some(role));
            assert_eq!(draft.point_index, 1);
            assert_eq!(draft.coordinates_m, saved_coordinates);
            assert!(draft.jump_error.is_some());
            assert_eq!(guard.pending, None);
        }
    }

    #[test]
    fn explicit_keep_and_discard_resolve_pending_route_navigation() {
        let geometry = geometry_fixture(0.0);
        let role = DischargeRoleId::OutboundConductor;
        let mut draft = RoutePointDraft::default();
        draft.load_point(geometry.outbound(), role, 0);
        draft.coordinates_m[0] = "0.5".to_owned();
        let changed_draft = draft.clone();
        let selected = Cell::new(role);
        let mut guard = RouteDraftNavigationGuard::default();
        let target = RouteDraftNavigationTarget::Point {
            role,
            point_index: 1,
        };

        assert_eq!(
            request_route_draft_navigation(&draft, Some(&geometry), &mut guard, target),
            RouteDraftNavigationRequest::ConfirmationRequired
        );
        assert_eq!(
            resolve_route_draft_navigation(&mut guard, false),
            RouteDraftNavigationResolution::KeepEditing
        );
        assert_eq!(draft, changed_draft);
        assert_eq!(selected.get(), role);

        assert_eq!(
            request_route_draft_navigation(&draft, Some(&geometry), &mut guard, target),
            RouteDraftNavigationRequest::ConfirmationRequired
        );
        let RouteDraftNavigationResolution::DiscardAndContinue(target) =
            resolve_route_draft_navigation(&mut guard, true)
        else {
            panic!("discard must return the deferred target");
        };
        apply_route_draft_navigation_target(&mut draft, Some(&geometry), &selected, target);
        assert_eq!(selected.get(), role);
        assert_eq!(draft.point_index, 1);
        assert_eq!(draft.coordinates_m, ["3", "0", "0"]);
        assert!(!draft.differs_from_saved_point(Some(&geometry)));
    }

    #[test]
    fn route_navigation_resolution_reveals_the_target_role_or_retained_coordinate() {
        let target_role = DischargeRoleId::ReturnConductor;
        assert_eq!(
            route_draft_navigation_reveal_target(
                RouteDraftNavigationResolution::DiscardAndContinue(
                    RouteDraftNavigationTarget::Role(target_role),
                )
            ),
            Some(RouteDraftNavigationRevealTarget::HierarchyRole(target_role))
        );
        assert_eq!(
            route_draft_navigation_reveal_target(
                RouteDraftNavigationResolution::DiscardAndContinue(
                    RouteDraftNavigationTarget::Point {
                        role: target_role,
                        point_index: 1,
                    },
                )
            ),
            Some(RouteDraftNavigationRevealTarget::RoutePointX)
        );
        assert_eq!(
            route_draft_navigation_reveal_target(RouteDraftNavigationResolution::KeepEditing),
            Some(RouteDraftNavigationRevealTarget::RoutePointX)
        );
        assert_eq!(
            route_draft_navigation_reveal_target(RouteDraftNavigationResolution::NothingPending),
            None
        );
    }

    #[test]
    fn selecting_another_role_requires_discard_and_loads_that_roles_saved_point() {
        let geometry = geometry_fixture(0.0);
        let mut draft = RoutePointDraft::default();
        draft.load_point(geometry.outbound(), DischargeRoleId::OutboundConductor, 0);
        draft.coordinates_m[0] = "0.5".to_owned();
        let selected = Cell::new(DischargeRoleId::OutboundConductor);
        let target_role = DischargeRoleId::ReturnConductor;
        let mut guard = RouteDraftNavigationGuard::default();

        assert_eq!(
            request_route_draft_navigation(
                &draft,
                Some(&geometry),
                &mut guard,
                RouteDraftNavigationTarget::Role(target_role),
            ),
            RouteDraftNavigationRequest::ConfirmationRequired
        );
        assert_eq!(selected.get(), DischargeRoleId::OutboundConductor);

        let RouteDraftNavigationResolution::DiscardAndContinue(target) =
            resolve_route_draft_navigation(&mut guard, true)
        else {
            panic!("role selection must remain pending until explicit discard");
        };
        apply_route_draft_navigation_target(&mut draft, Some(&geometry), &selected, target);
        assert_eq!(selected.get(), target_role);
        assert_eq!(draft.role, Some(target_role));
        assert_eq!(draft.point_index, 0);
        assert_eq!(draft.coordinates_m, ["0", "0", "0"]);
    }

    #[test]
    fn library_role_activation_selects_clean_targets_and_defers_dirty_route_drafts() {
        let geometry = geometry_fixture(0.0);
        let original_role = DischargeRoleId::OutboundConductor;
        let target_role = DischargeRoleId::ReturnConductor;
        let selected = Cell::new(original_role);
        let mut guard = RouteDraftNavigationGuard::default();
        let mut draft = RoutePointDraft::default();
        draft.load_point(geometry.outbound(), original_role, 1);

        assert!(request_role_selection_state(
            target_role,
            &selected,
            &mut draft,
            Some(&geometry),
            &mut guard,
        ));
        assert_eq!(selected.get(), target_role);
        assert_eq!(draft.role, Some(target_role));
        assert_eq!(draft.point_index, 1);
        assert_eq!(draft.coordinates_m, ["0", "0", "5"]);
        assert_eq!(guard.pending, None);

        let mut dirty_draft = RoutePointDraft::default();
        dirty_draft.load_point(geometry.outbound(), original_role, 0);
        dirty_draft.coordinates_m[0] = "0.5".to_owned();
        let before = dirty_draft.clone();
        let selected = Cell::new(original_role);
        assert!(!request_role_selection_state(
            target_role,
            &selected,
            &mut dirty_draft,
            Some(&geometry),
            &mut guard,
        ));
        assert_eq!(selected.get(), original_role);
        assert_eq!(dirty_draft, before);
        assert_eq!(
            guard.pending,
            Some(RouteDraftNavigationTarget::Role(target_role))
        );
    }

    #[test]
    fn deferred_viewport_role_checks_the_latest_route_draft_before_selection() {
        let geometry = geometry_fixture(0.0);
        let original_role = DischargeRoleId::OutboundConductor;
        let target_role = DischargeRoleId::ResistiveLoad;
        let selected = Cell::new(original_role);
        let pending_role = Cell::new(None);
        let pending_ui_update = Cell::new(false);
        let mut draft = RoutePointDraft::default();
        draft.load_point(geometry.outbound(), original_role, 0);

        // The event callback can be created while the draft is clean. A
        // pointer event queues only its intent; an edit that arrives before
        // Workbench renders must still be visible to the navigation guard.
        assert!(apply_viewport_pick(
            &selected,
            Some(target_role),
            &pending_ui_update,
            &pending_role,
        ));
        draft.coordinates_m[0] = "0.25".to_owned();

        let queued_role = pending_role.take().expect("viewport role is deferred");
        assert_eq!(queued_role, target_role);
        let mut guard = RouteDraftNavigationGuard::default();
        assert_eq!(
            request_route_draft_navigation(
                &draft,
                Some(&geometry),
                &mut guard,
                RouteDraftNavigationTarget::Role(queued_role),
            ),
            RouteDraftNavigationRequest::ConfirmationRequired
        );
        assert_eq!(
            guard.pending,
            Some(RouteDraftNavigationTarget::Role(target_role))
        );
        assert_eq!(selected.get(), original_role);
        assert_eq!(draft.coordinates_m[0], "0.25");
        assert!(draft.differs_from_saved_point(Some(&geometry)));
    }

    #[test]
    fn guarded_navigation_leaves_saved_geometry_results_and_project_dirty_state_unchanged() {
        let project = routed_project_fixture(0.0);
        let mut harness = RouteEditHarness::new(&project);
        harness.run.status = "Completed prior run".to_owned();
        harness.show_results = true;
        harness.visible_run_id = Some(17);
        let model_before = harness.model.as_ref().unwrap().config().clone();
        let geometry_before = harness.geometry.clone();
        let baseline_geometry = harness.geometry.clone();
        let role = DischargeRoleId::OutboundConductor;
        let mut draft = RoutePointDraft::default();
        draft.load_point(harness.geometry.as_ref().unwrap().outbound(), role, 0);
        draft.coordinates_m[0] = "0.5".to_owned();
        draft.point_number_input = "2".to_owned();
        let mut guard = RouteDraftNavigationGuard::default();

        assert_eq!(
            request_route_point_jump(
                &mut draft,
                harness.geometry.as_ref(),
                harness.geometry.as_ref().unwrap().outbound(),
                role,
                &mut guard,
            ),
            Ok(RouteDraftNavigationRequest::ConfirmationRequired)
        );
        assert_eq!(harness.model.as_ref().unwrap().config(), &model_before);
        assert_eq!(harness.geometry, geometry_before);
        assert_eq!(harness.run.status, "Completed prior run");
        assert!(harness.show_results);
        assert_eq!(harness.visible_run_id, Some(17));
        assert!(!project_design_is_dirty(
            harness.model.as_ref(),
            harness.geometry.as_ref(),
            project.name(),
            Some(&model_before),
            baseline_geometry.as_ref(),
            Some(project.name()),
        ));
    }

    #[test]
    fn route_point_number_jump_loads_first_middle_and_last_points_exactly() {
        let geometry = geometry_fixture(0.0);
        let route = geometry.outbound();
        let role = DischargeRoleId::OutboundConductor;
        let mut draft = RoutePointDraft::default();

        for (one_based_number, expected_index) in [(1, 0), (2, 1), (3, 2)] {
            draft.point_number_input = one_based_number.to_string();
            draft.coordinates_m = [
                "stale x".to_owned(),
                "stale y".to_owned(),
                "stale z".to_owned(),
            ];
            assert!(jump_route_point(&mut draft, route, role));

            let point = route.points()[expected_index];
            assert_eq!(draft.role, Some(role));
            assert_eq!(draft.point_index, expected_index);
            assert_eq!(draft.point_number_input, one_based_number.to_string());
            assert_eq!(
                draft.coordinates_m,
                [
                    point.x().get().to_string(),
                    point.y().get().to_string(),
                    point.z().get().to_string(),
                ]
            );
            assert_eq!(draft.jump_error, None);
        }
    }

    #[test]
    fn route_point_number_jump_to_current_point_preserves_coordinate_draft_and_error() {
        let geometry = geometry_fixture(0.0);
        let route = geometry.outbound();
        let role = DischargeRoleId::OutboundConductor;
        let mut draft = RoutePointDraft::default();
        draft.load_point(route, role, 1);
        draft.coordinates_m = [
            "3.1250000000000004".to_owned(),
            "unfinished".to_owned(),
            "-0.25".to_owned(),
        ];
        draft.error = Some("coordinate draft still needs Apply".to_owned());
        draft.point_number_input = "02".to_owned();
        draft.jump_error = Some("previous point number was invalid".to_owned());

        assert!(jump_route_point(&mut draft, route, role));

        assert_eq!(draft.role, Some(role));
        assert_eq!(draft.point_index, 1);
        assert_eq!(draft.point_number_input, "2");
        assert_eq!(
            draft.coordinates_m,
            ["3.1250000000000004", "unfinished", "-0.25",]
        );
        assert_eq!(
            draft.error.as_deref(),
            Some("coordinate draft still needs Apply")
        );
        assert_eq!(draft.jump_error, None);
    }

    #[test]
    fn route_point_number_jump_preserves_selection_and_coordinate_draft_on_invalid_input() {
        let geometry = geometry_fixture(0.0);
        let route = geometry.outbound();
        let role = DischargeRoleId::OutboundConductor;
        let mut draft = RoutePointDraft::default();
        draft.load_point(route, role, 1);
        draft.coordinates_m = [
            "3.1250000000000004".to_owned(),
            "unfinished".to_owned(),
            "-0.25".to_owned(),
        ];
        draft.error = Some("coordinate draft still needs Apply".to_owned());
        let original_index = draft.point_index;
        let original_coordinates = draft.coordinates_m.clone();
        let original_geometry_error = draft.error.clone();

        for invalid in ["", "0", "4", "-1", "1.5", "bad", "18446744073709551616"] {
            draft.point_number_input = invalid.to_owned();
            draft.jump_error = None;
            assert!(
                !jump_route_point(&mut draft, route, role),
                "{invalid:?} must not select a point"
            );
            assert_eq!(draft.point_index, original_index, "{invalid:?}");
            assert_eq!(draft.coordinates_m, original_coordinates, "{invalid:?}");
            assert_eq!(draft.error, original_geometry_error, "{invalid:?}");
            assert!(draft.jump_error.is_some(), "{invalid:?} must have feedback");
        }
    }

    #[test]
    fn route_point_number_jump_reaches_a_vertex_beyond_the_preview_limit() {
        let points: Vec<_> = (0..=ROUTE_POINT_TABLE_PREVIEW_LIMIT)
            .map(|index| Point3::from_meters(index as f64, (index % 3) as f64, 0.0).unwrap())
            .collect();
        let route = Polyline3::new(points).unwrap();
        let role = DischargeRoleId::OutboundConductor;
        let mut draft = RoutePointDraft {
            point_number_input: route.points().len().to_string(),
            ..Default::default()
        };

        assert!(jump_route_point(&mut draft, &route, role));
        assert_eq!(draft.point_index, ROUTE_POINT_TABLE_PREVIEW_LIMIT);
        assert_eq!(draft.point_number_input, "65");
        assert_eq!(draft.coordinates_m[0], "64");
        assert_eq!(draft.coordinates_m[1], "1");
    }

    #[test]
    fn viewport_selected_vertex_uses_saved_role_and_index_not_coordinate_drafts() {
        let geometry = geometry_fixture(0.0);
        let original_geometry = geometry.clone();
        let role = DischargeRoleId::OutboundConductor;
        let mut draft = RoutePointDraft::default();
        draft.load_point(geometry.outbound(), role, 1);
        draft.coordinates_m = ["unfinished".to_owned(), "99".to_owned(), "NaN".to_owned()];
        draft.error = Some("unapplied coordinate draft".to_owned());

        assert_eq!(
            selected_route_point_index(&draft, role, Some(&geometry)),
            Some(1)
        );
        assert_eq!(
            selected_route_point_index(&draft, DischargeRoleId::ReturnConductor, Some(&geometry)),
            None
        );
        assert_eq!(
            selected_route_point_index(&draft, DischargeRoleId::Battery, Some(&geometry)),
            None
        );

        draft.point_index = geometry.outbound().points().len();
        assert_eq!(
            selected_route_point_index(&draft, role, Some(&geometry)),
            None
        );
        assert_eq!(geometry, original_geometry);
    }

    #[test]
    fn selected_point_context_does_not_duplicate_the_last_preview_point() {
        let points: Vec<_> = (0..80)
            .map(|index| Point3::from_meters(index as f64, 0.0, 0.0).unwrap())
            .collect();
        let route = Polyline3::new(points).unwrap();

        assert!(route_point_context_row(&route, 63).is_none());
    }

    #[test]
    fn selected_point_context_shows_point_65_and_both_exact_adjacent_segments() {
        let points: Vec<_> = (0..80)
            .map(|index| Point3::from_meters(index as f64, 0.0, 0.0).unwrap())
            .collect();
        let route = Polyline3::new(points).unwrap();
        let context = route_point_context_row(&route, 64).unwrap();

        assert_eq!(context.point_index, 64);
        assert_eq!(context.coordinates_m, [64.0, 0.0, 0.0]);
        assert_eq!(context.adjacent_segments, vec![(63, 1.0), (64, 1.0)]);
        assert_eq!(
            route_point_context_accessible_description(&context),
            "Coordinates in SI metres: x 64, y 0, z 0. Adjacent segment lengths in SI metres: Segment 64 (P64 to P65) is 1 m; Segment 65 (P65 to P66) is 1 m"
        );
    }

    #[test]
    fn selected_final_point_context_keeps_full_f64_values_and_previous_segment() {
        let mut points: Vec<_> = (0..79)
            .map(|index| Point3::from_meters(index as f64, 0.0, 0.0).unwrap())
            .collect();
        points.push(Point3::from_meters(79.123_456_789_012_3, -0.25, 0.000_000_008).unwrap());
        let route = Polyline3::new(points).unwrap();
        let context = route_point_context_row(&route, 79).unwrap();
        let exact_previous_length_m = route.points()[78]
            .distance_to(route.points()[79])
            .unwrap()
            .get();

        assert_eq!(context.point_index, 79);
        assert_eq!(
            context.coordinates_m,
            [79.123_456_789_012_3, -0.25, 0.000_000_008]
        );
        assert_eq!(
            context.adjacent_segments,
            vec![(78, exact_previous_length_m)]
        );
        let accessible_description = route_point_context_accessible_description(&context);
        assert!(accessible_description.contains("x 79.1234567890123"));
        assert!(accessible_description.contains("y -0.25"));
        assert!(accessible_description.contains("z 0.000000008"));
        assert!(accessible_description.contains(&format!(
            "Segment 79 (P79 to P80) is {exact_previous_length_m} m"
        )));
    }

    #[test]
    fn route_point_number_input_accepts_digits_and_rejects_non_numeric_keys() {
        let mut input = String::new();
        assert!(update_route_point_number_input(
            &mut input,
            &gpui::Keystroke::parse("6").unwrap()
        ));
        assert!(update_route_point_number_input(
            &mut input,
            &gpui::Keystroke::parse("5").unwrap()
        ));
        assert_eq!(input, "65");
        assert!(!update_route_point_number_input(
            &mut input,
            &gpui::Keystroke::parse("x").unwrap()
        ));
        assert_eq!(input, "65");
    }

    #[test]
    fn route_point_and_segment_labels_use_consistent_one_based_numbers() {
        assert_eq!(route_point_display_label(0), "P1");
        assert_eq!(route_point_display_label(1), "P2");
        assert_eq!(
            route_segment_display_label(0, 0.75),
            "Segment 1 (P1 → P2) · 75 cm"
        );
        assert_eq!(
            route_segment_display_label(1, 1.25),
            "Segment 2 (P2 → P3) · 1.25 m"
        );
    }

    #[test]
    fn route_length_labels_are_compact_without_rewriting_si_values() {
        assert_eq!(route_length_display(5.162_277_660_168_379), "≈5.16228 m");
        assert_eq!(route_length_display(1.25), "1.25 m");
        assert_eq!(route_length_display(1.0e-4), "100 µm");
        assert_eq!(route_length_display(0.000_100_4), "100.4 µm");
        assert_eq!(route_length_display(0.000_100_412_345), "≈100.412 µm");
        assert_eq!(route_length_display(1.0e-7), "100 nm");
        assert_eq!(route_length_display(1.0e6), "1000 km");
        assert_eq!(route_length_display(1.0e7), "10000 km");
        assert_eq!(route_length_display(123_456.789), "≈123.457 km");
        assert_eq!(route_length_display(0.0), "0 m");
        assert_eq!(route_length_display(f64::NAN), "Invalid length");

        let exact_si_length = 5.162_277_660_168_379_f64;
        assert_eq!(exact_si_length.to_string(), "5.162277660168379");
        assert_eq!(route_length_display(exact_si_length), "≈5.16228 m");
        assert_eq!(exact_si_length, 5.162_277_660_168_379_f64);
    }

    #[test]
    fn route_point_navigation_transfers_focus_when_an_endpoint_control_disables() {
        assert_eq!(
            route_point_focus_after_navigation(RoutePointFocusStop::Next, 2, 3),
            Some(RoutePointFocusStop::X),
            "Next becomes disabled at the last point, so focus moves to the always-enabled X input"
        );
        assert_eq!(
            route_point_focus_after_navigation(RoutePointFocusStop::Previous, 0, 3),
            Some(RoutePointFocusStop::X),
            "Previous becomes disabled at the first point, so focus moves to the always-enabled X input"
        );
        assert_eq!(
            route_point_focus_after_navigation(RoutePointFocusStop::Next, 1, 2),
            Some(RoutePointFocusStop::X),
            "in a two-point route, Next reveals an X field that is already attached"
        );
        assert_eq!(
            route_point_focus_after_navigation(RoutePointFocusStop::Previous, 0, 2),
            Some(RoutePointFocusStop::X),
            "in a two-point route, Previous reveals an X field that is already attached"
        );
        assert_eq!(
            route_point_focus_after_navigation(RoutePointFocusStop::Next, 1, 3),
            None,
            "focus stays on Next while it remains enabled"
        );
        assert_eq!(
            route_point_focus_after_navigation(RoutePointFocusStop::Previous, 1, 3),
            None,
            "focus stays on Previous while it remains enabled"
        );
        assert_eq!(
            route_point_focus_after_navigation(RoutePointFocusStop::X, 0, 3),
            None,
            "coordinate and Apply focus are unaffected by selection navigation"
        );
    }

    #[test]
    fn save_failure_does_not_mark_the_design_file_written() {
        let (path, directory) = temporary_project_path();
        fs::remove_dir_all(&directory).unwrap();
        let project = Project::new(
            "Thermal discharge study",
            demonstration_model().unwrap().config().clone(),
        )
        .unwrap();

        let error = save_project_file(&path, &project).unwrap_err();

        assert!(error.contains("Could not write temporary project file"));
        assert!(!path.exists());
    }

    #[test]
    fn dirty_state_tracks_design_and_name_changes_against_saved_baseline() {
        let base = demonstration_model().unwrap();
        let same_config = base.config().clone();
        let mut changed_config = same_config.clone();
        changed_config.load_resistance = Ohms::new(12.0).unwrap();
        let changed_model = SimulationModel::new(changed_config).unwrap();

        assert!(project_design_is_dirty(
            Some(&base),
            None,
            "Study",
            None,
            None,
            None
        ));
        assert!(!project_design_is_dirty(
            Some(&base),
            None,
            "Study",
            Some(&same_config),
            None,
            Some("Study")
        ));
        assert!(project_design_is_dirty(
            Some(&changed_model),
            None,
            "Study",
            Some(&same_config),
            None,
            Some("Study")
        ));
        assert!(project_design_is_dirty(
            Some(&base),
            None,
            "Renamed study",
            Some(&same_config),
            None,
            Some("Study")
        ));

        let saved_routed = routed_project_fixture(0.0);
        let translated_routed = routed_project_fixture(10.0);
        assert_eq!(
            saved_routed.model().config(),
            translated_routed.model().config(),
            "translation preserves each route length and solver config"
        );
        let saved_geometry = saved_routed.geometry().unwrap();
        let translated_geometry = translated_routed.geometry().unwrap();
        assert!(!project_design_is_dirty(
            Some(saved_routed.model()),
            Some(saved_geometry),
            "Routed study",
            Some(saved_routed.model().config()),
            Some(saved_geometry),
            Some("Routed study")
        ));
        assert!(project_design_is_dirty(
            Some(translated_routed.model()),
            Some(translated_geometry),
            "Routed study",
            Some(saved_routed.model().config()),
            Some(saved_geometry),
            Some("Routed study")
        ));
    }

    #[test]
    fn project_text_cursor_inserts_at_home_and_end_and_deletes_at_the_caret() {
        let mut value = "study".to_owned();
        let mut edit = ProjectTextEditState::default();
        edit.move_to_end(&value);

        assert_eq!(
            edit.handle_key(&mut value, &keystroke("home", false, false), None),
            (true, false)
        );
        assert_eq!(edit.handle_key(&mut value, &typed("X"), None), (true, true));
        assert_eq!(value, "Xstudy");

        edit.handle_key(&mut value, &keystroke("end", false, false), None);
        edit.handle_key(&mut value, &typed("!"), None);
        assert_eq!(value, "Xstudy!");
        edit.handle_key(&mut value, &keystroke("backspace", false, false), None);
        assert_eq!(value, "Xstudy");
        edit.handle_key(&mut value, &keystroke("home", false, false), None);
        edit.handle_key(&mut value, &keystroke("delete", false, false), None);
        assert_eq!(value, "study");
    }

    #[test]
    fn project_text_selection_supports_shift_arrows_select_all_and_replacement() {
        let mut value = "project.json".to_owned();
        let mut edit = ProjectTextEditState::default();
        edit.move_to_end(&value);

        edit.handle_key(&mut value, &keystroke("left", false, true), None);
        assert_eq!(edit.selection_range(), Some(11..12));
        edit.handle_key(&mut value, &keystroke("a", true, false), None);
        assert_eq!(edit.selection_range(), Some(0..12));
        edit.handle_key(&mut value, &typed("D"), None);
        assert_eq!(value, "D");
        assert_eq!(edit.cursor, 1);

        edit.handle_key(&mut value, &keystroke("left", false, true), None);
        assert_eq!(edit.selection_range(), Some(0..1));
        edit.handle_key(&mut value, &typed("P"), None);
        assert_eq!(value, "P");
    }

    #[test]
    fn project_text_accessible_selection_preserves_direction_and_clamps_unicode_offsets() {
        let char_count = "é🙂x".chars().count();
        let mut edit = ProjectTextEditState::default();

        edit.set_selection(0, 2, char_count);
        assert_eq!(edit.selection_anchor, Some(0));
        assert_eq!(edit.cursor, 2);
        assert_eq!(edit.selection_range(), Some(0..2));

        edit.set_selection(3, 1, char_count);
        assert_eq!(edit.selection_anchor, Some(3));
        assert_eq!(edit.cursor, 1);
        assert_eq!(edit.selection_range(), Some(1..3));

        edit.set_selection(2, 2, char_count);
        assert_eq!(edit.selection_anchor, None);
        assert_eq!(edit.cursor, 2);
        assert_eq!(edit.selection_range(), None);

        edit.set_selection(usize::MAX, 1, char_count);
        assert_eq!(edit.selection_anchor, Some(3));
        assert_eq!(edit.cursor, 1);
        assert_eq!(edit.selection_range(), Some(1..3));

        edit.set_selection(usize::MAX, usize::MAX, char_count);
        assert_eq!(edit.selection_anchor, None);
        assert_eq!(edit.cursor, char_count);
        assert_eq!(edit.selection_range(), None);
    }

    #[test]
    fn project_text_paste_is_single_line_and_preserves_unicode_boundaries() {
        let mut value = "éa".to_owned();
        let mut edit = ProjectTextEditState::default();
        edit.move_to_end(&value);

        let result = edit.handle_key(&mut value, &keystroke("v", true, false), Some("路\n径"));

        assert_eq!(result, (true, true));
        assert_eq!(value, "éa路 径");
        assert_eq!(edit.cursor, 5);
        edit.handle_key(&mut value, &keystroke("left", false, false), None);
        edit.handle_key(&mut value, &keystroke("backspace", false, false), None);
        assert_eq!(value, "éa路径");
    }

    #[test]
    fn project_text_inserts_altgr_characters_without_treating_alt_shortcuts_as_text() {
        let mut value = String::new();
        let mut edit = ProjectTextEditState::default();
        let alt_text = gpui::Keystroke {
            modifiers: gpui::Modifiers {
                alt: true,
                ..Default::default()
            },
            key: "q".to_owned(),
            key_char: Some("@".to_owned()),
        };
        assert_eq!(edit.handle_key(&mut value, &alt_text, None), (true, true));
        assert_eq!(value, "@");

        let ctrl_alt_text = gpui::Keystroke {
            modifiers: gpui::Modifiers {
                control: true,
                alt: true,
                ..Default::default()
            },
            key: "q".to_owned(),
            key_char: Some("[".to_owned()),
        };
        assert_eq!(
            edit.handle_key(&mut value, &ctrl_alt_text, None),
            (true, true)
        );
        assert_eq!(value, "@[");

        let ctrl_alt_v_text = gpui::Keystroke {
            modifiers: gpui::Modifiers {
                control: true,
                alt: true,
                ..Default::default()
            },
            key: "v".to_owned(),
            key_char: Some("€".to_owned()),
        };
        assert!(!is_project_clipboard_shortcut(&ctrl_alt_v_text));
        assert_eq!(
            edit.handle_key(&mut value, &ctrl_alt_v_text, None),
            (true, true)
        );
        assert_eq!(value, "@[€");

        let normal_paste = keystroke("v", true, false);
        assert!(is_project_clipboard_shortcut(&normal_paste));

        let alt_shortcut = gpui::Keystroke {
            modifiers: gpui::Modifiers {
                alt: true,
                ..Default::default()
            },
            key: "f".to_owned(),
            key_char: None,
        };
        assert_eq!(
            edit.handle_key(&mut value, &alt_shortcut, None),
            (false, false)
        );
        assert_eq!(value, "@[€");
    }
}

fn wire_summary_values(model: &SimulationModel, wire_index: usize) -> Vec<(&'static str, String)> {
    let config = model.config();
    let wire = config.conductors[wire_index];
    let profile = wire.material.profile();
    let area = wire.cross_section_area().map(|area| area.get() * 1.0e6);
    vec![
        (
            "Profile temperature range",
            format!(
                "{:.0}–{:.0} °C",
                profile.valid_temperature_min_c, profile.valid_temperature_max_c
            ),
        ),
        (
            "Bare area",
            area.map_or_else(|_| "invalid".to_owned(), |area| format!("{area:.3} mm²")),
        ),
    ]
}

fn inspector_panel(
    cx: &mut Context<Workbench>,
    selected: DischargeRoleId,
    model: Option<&SimulationModel>,
    error: Option<&str>,
    width: f32,
    scroll_handle: &ScrollHandle,
    editors: InspectorEditors<'_>,
) -> AnyElement {
    let InspectorEditors {
        load: load_editor,
        battery: battery_editor,
        wire: wire_editor,
        route_point: route_point_editor_options,
        route_point_inspect_local_focus,
        route_point_return_to_editor_focus,
        route_inspection_notice,
        route_measurement_target_input,
        route_measurement_target_focus,
        route_measurement_run_focus,
        route_measurement_notice_scroll_target,
        route_measurement_notice,
        properties_scroll_focus,
        project_geometry,
    } = editors;
    let pinned_route_context_mode = PinnedRouteContextMode::for_pending_navigation(
        route_point_editor_options.pending_navigation,
    );
    let scroll_controls = properties_scroll_controls(cx, scroll_handle, properties_scroll_focus);
    let Some(model) = model else {
        return side_panel(
            cx,
            "Inspector",
            div()
                .text_xs()
                .text_color(rgb(ORANGE))
                .child(error.unwrap_or("Model unavailable").to_owned())
                .into_any_element(),
            width,
            scroll_handle,
            scroll_controls,
            None,
        );
    };
    let saved_point_summary = saved_route_point_summary(
        selected,
        route_point_editor_options.draft.point_index,
        project_geometry,
    );
    let route_point_number_focus_for_return = route_point_editor_options.point_number_focus.clone();
    let route_point_number_scroll_target_for_return =
        route_point_editor_options.scroll_targets[RoutePointFocusStop::PointNumber.index()].clone();
    let mut route_measurement_result = None;
    let pinned_saved_context = saved_point_summary.as_ref().map(|summary| {
        let focus_for_click = route_point_inspect_local_focus.clone();
        let role_name = summary.role.title();
        let point_number = summary.point_index + 1;
        let target_value = route_measurement_target_input.to_owned();
        let target_accessible_value = target_value.clone();
        let target_point_count = summary.point_count;
        let target_focus_for_click = route_measurement_target_focus.clone();
        let run_focus_for_click = route_measurement_run_focus.clone();
        let notice_scroll_target_for_input = route_measurement_notice_scroll_target.clone();
        let notice_scroll_target_for_button = route_measurement_notice_scroll_target.clone();
        let target_input = div()
            .flex_1()
            .min_w(px(0.0))
            .px_2()
            .py_1()
            .bg(rgb(PANEL_ALT))
            .border_1()
            .border_color(rgb(BORDER))
            .rounded_md()
            .text_xs()
            .text_color(rgb(TEXT))
            .id("route-measurement-target-input")
            .role(gpui::accesskit::Role::TextInput)
            .aria_label(format!("Target {} route point number", role_name))
            .aria_value(target_value.clone())
            .aria_description(format!(
                "Enter a one-based point from 1 to {target_point_count} on this same saved {role_name} route. Measure reports straight-line chord and centerline path distances with metric labels and full-precision SI meter values in the result description; it does not change the design or simulation."
            ))
            .a11y_synthetic_children(move |builder| {
                push_accessible_text_value(builder, &target_accessible_value);
            })
            .tab_index(ROUTE_MEASUREMENT_TARGET_TAB_INDEX)
            .track_focus(&route_measurement_target_focus)
            .focus_visible(|style| style.border_2().border_color(rgb(ACCENT)))
            .on_click(cx.listener(move |_, _, window, cx| {
                window.focus(&target_focus_for_click, cx);
            }))
            .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                if this.update_route_measurement_target(&event.keystroke) {
                    cx.notify();
                    window.prevent_default();
                } else if event.keystroke.key == "tab" {
                    if event.keystroke.modifiers.shift {
                        window.focus_prev(cx);
                    } else {
                        window.focus_next(cx);
                    }
                    window.prevent_default();
                } else if event.keystroke.key == "enter" {
                    if this.measure_selected_route_to_target(cx) {
                        reveal_inspector_target_after_frame(
                            notice_scroll_target_for_input.clone(),
                            window,
                            cx,
                        );
                    }
                    window.prevent_default();
                }
            }))
            .child(target_value);
        let measure_button = div()
            .px_2()
            .py_1()
            .rounded_md()
            .border_1()
            .border_color(rgb(ACCENT))
            .bg(rgb(0x163038))
            .text_xs()
            .text_color(rgb(ACCENT))
            .id("route-measurement-run")
            .tab_index(ROUTE_MEASUREMENT_RUN_TAB_INDEX)
            .track_focus(&route_measurement_run_focus)
            .focus_visible(|style| style.border_2().border_color(rgb(ACCENT)))
            .role(gpui::accesskit::Role::Button)
            .aria_label(format!("Measure {role_name} route distance"))
            .aria_description(format!(
                "Measure from saved point P{point_number} to the entered one-based point on the same saved {role_name} conductor route. Reports metric display labels and full-precision SI meter values for the 3D chord and centerline path. This is read-only."
            ))
            .on_click(cx.listener(move |this, _, window, cx| {
                window.focus(&run_focus_for_click, cx);
                if this.measure_selected_route_to_target(cx) {
                    reveal_inspector_target_after_frame(
                        notice_scroll_target_for_button.clone(),
                        window,
                        cx,
                    );
                }
            }))
            .on_key_down(cx.listener(|_, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "tab" {
                    if event.keystroke.modifiers.shift {
                        window.focus_prev(cx);
                    } else {
                        window.focus_next(cx);
                    }
                    window.prevent_default();
                }
            }))
            .child("Measure");
        let measurement_inputs = div()
            .w_full()
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(MUTED))
                    .child("Measure to point on same saved route"),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(target_input)
                    .child(measure_button),
            )
            .id("route-measurement-controls")
            .debug_selector(|| "route-measurement-controls".to_owned());
        let inspect = div()
            .flex_1()
            .min_w(px(0.0))
            .flex()
            .items_center()
            .justify_center()
            .px_2()
            .py_1()
            .bg(rgb(0x17202a))
            .border_1()
            .border_color(rgb(BORDER))
            .rounded_md()
            .text_xs()
            .text_color(rgb(ACCENT))
            .id("route-point-inspect-local")
            .debug_selector(|| "route-point-inspect-local".to_owned())
            .tab_index(ROUTE_POINT_INSPECT_LOCAL_TAB_INDEX)
            .track_focus(&route_point_inspect_local_focus)
            .focus_visible(|style| style.border_2().border_color(rgb(ACCENT)))
            .role(gpui::accesskit::Role::Button)
            .aria_label(format!("Inspect local route around {role_name} P{point_number}"))
            .aria_description(format!(
                "Center saved {role_name} point P{point_number} and zoom to show its adjacent saved route segment or segments with margin. This changes only the view; geometry, simulation state, and results remain unchanged. Fit scene restores the whole route."
            ))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.inspect_selected_route_point(cx);
                window.focus(&focus_for_click, cx);
            }))
            .on_key_down(cx.listener(move |_, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "tab" {
                    if event.keystroke.modifiers.shift {
                        window.focus_prev(cx);
                    } else {
                        window.focus_next(cx);
                    }
                    window.prevent_default();
                }
            }))
            .child("Inspect route");
        let return_to_editor_focus = route_point_return_to_editor_focus.clone();
        let number_focus_for_return = route_point_number_focus_for_return.clone();
        let number_scroll_target_for_return =
            route_point_number_scroll_target_for_return.clone();
        let return_to_editor = div()
            .flex_1()
            .min_w(px(0.0))
            .flex()
            .items_center()
            .justify_center()
            .px_2()
            .py_1()
            .bg(rgb(0x17202a))
            .border_1()
            .border_color(rgb(ACCENT))
            .rounded_md()
            .text_xs()
            .text_color(rgb(ACCENT))
            .id("route-point-return-to-editor")
            .debug_selector(|| "route-point-return-to-editor".to_owned())
            .tab_index(ROUTE_POINT_RETURN_TO_EDITOR_TAB_INDEX)
            .track_focus(&return_to_editor_focus)
            .focus_visible(|style| style.border_2().border_color(rgb(ACCENT)))
            .role(gpui::accesskit::Role::Button)
            .aria_label(format!("Edit {role_name} route"))
            .aria_description(format!(
                "Return Properties to the {role_name} route point editor and focus its one-based point number field. The saved route, any unapplied coordinates, and simulation results remain unchanged."
            ))
            .on_click(cx.listener(move |_, _, window, cx| {
                window.focus(&number_focus_for_return, cx);
                reveal_inspector_target_after_frame(
                    number_scroll_target_for_return.clone(),
                    window,
                    cx,
                );
            }))
            .on_key_down(cx.listener(|_, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "tab" {
                    if event.keystroke.modifiers.shift {
                        window.focus_prev(cx);
                    } else {
                        window.focus_next(cx);
                    }
                    window.prevent_default();
                }
            }))
            .child("Edit route");
        let route_context_actions = div()
            .w_full()
            .flex()
            .gap_1()
            .child(inspect)
            .child(return_to_editor);
        let mut pinned_context = div()
            .w_full()
            .flex()
            .flex_col()
            .gap_1()
            .child(saved_route_point_summary_element(summary));
        if pinned_route_context_mode == PinnedRouteContextMode::Inspection {
            pinned_context = pinned_context
                .child(route_context_actions)
                .child(measurement_inputs);
            route_measurement_result = route_measurement_notice.map(|notice| {
                route_measurement_notice_element(
                    notice,
                    summary,
                    route_measurement_notice_scroll_target.clone(),
                )
            });
            if let Some(message) = route_inspection_notice {
                let message = message.to_owned();
                pinned_context = pinned_context.child(
                    div()
                        .w_full()
                        .text_xs()
                        .text_color(rgb(ORANGE))
                        .id("route-point-inspection-notice")
                        .role(gpui::accesskit::Role::Status)
                        .aria_label(format!(
                            "Local route inspection status for {role_name} P{point_number}"
                        ))
                        .a11y_synthetic_children(|builder| {
                            set_polite_live_region(builder.parent_node());
                        })
                        .child(message),
                );
            }
        }
        pinned_context.into_any_element()
    });
    let config = model.config();
    let values = match selected {
        DischargeRoleId::Battery => battery_summary_values(model),
        DischargeRoleId::OutboundConductor | DischargeRoleId::ReturnConductor => {
            wire_summary_values(
                model,
                selected.conductor_index().expect("wire has an index"),
            )
        }
        DischargeRoleId::ResistiveLoad => vec![("Load type", "Resistive".to_owned())],
    };
    let property_rows = values
        .into_iter()
        .map(|(label, value)| property_row(label, value));

    let selected_title = selected.title();
    let header = div()
        .flex()
        .flex_col()
        .gap_1()
        .child(section_label("Selection"))
        .child(
            div()
                .text_base()
                .text_color(rgb(TEXT))
                .child(selected_title),
        )
        .child(
            div()
                .text_xs()
                .text_color(rgb(MUTED))
                .child(match selected {
                DischargeRoleId::Battery => {
                    "Voltage, cutoff, capacity, and internal resistance editable · other battery properties read-only"
                }
                DischargeRoleId::ResistiveLoad => "Load resistance editable · other properties read-only",
                DischargeRoleId::OutboundConductor | DischargeRoleId::ReturnConductor
                    if project_geometry.is_some() =>
                {
                    "Material, size, initial temperature, shared ambient, and convection editable · length derived from route · viewport shows centerlines only; component/terminal poses and diameter are absent"
                }
                DischargeRoleId::OutboundConductor | DischargeRoleId::ReturnConductor => {
                    "Material, size, length, initial temperature, shared ambient, and convection editable · derived values read-only"
                }
            }),
        );

    let mut content = div()
        .flex()
        .flex_col()
        .gap_3()
        .child(header)
        .child(separator())
        .child(section_label("Parameters"));
    for row in property_rows {
        content = content.child(row);
    }
    if selected == DischargeRoleId::ResistiveLoad {
        content = content.child(load_resistance_editor(cx, load_editor));
    } else if selected == DischargeRoleId::Battery {
        content = content
            .child(battery_parameter_editor(
                cx,
                BatteryParameterEditorOptions {
                    parameter: BatteryParameter::Capacity,
                    value: battery_editor.capacity_value,
                    error: battery_editor.capacity_error,
                    enabled: battery_editor.enabled,
                    input_focus: battery_editor.capacity_input_focus,
                    apply_focus: battery_editor.capacity_apply_focus,
                    scroll_target: battery_editor.scroll_targets
                        [BatteryParameter::Capacity.index()]
                    .clone(),
                    input_tab_index: 33,
                    apply_tab_index: 34,
                },
            ))
            .child(battery_parameter_editor(
                cx,
                BatteryParameterEditorOptions {
                    parameter: BatteryParameter::InternalResistance,
                    value: battery_editor.resistance_value,
                    error: battery_editor.resistance_error,
                    enabled: battery_editor.enabled,
                    input_focus: battery_editor.resistance_input_focus,
                    apply_focus: battery_editor.resistance_apply_focus,
                    scroll_target: battery_editor.scroll_targets
                        [BatteryParameter::InternalResistance.index()]
                    .clone(),
                    input_tab_index: 35,
                    apply_tab_index: 36,
                },
            ))
            .child(battery_parameter_editor(
                cx,
                BatteryParameterEditorOptions {
                    parameter: BatteryParameter::NominalVoltage,
                    value: battery_editor.nominal_voltage_value,
                    error: battery_editor.nominal_voltage_error,
                    enabled: battery_editor.enabled,
                    input_focus: battery_editor.nominal_voltage_input_focus,
                    apply_focus: battery_editor.nominal_voltage_apply_focus,
                    scroll_target: battery_editor.scroll_targets
                        [BatteryParameter::NominalVoltage.index()]
                    .clone(),
                    input_tab_index: 37,
                    apply_tab_index: 38,
                },
            ))
            .child(battery_parameter_editor(
                cx,
                BatteryParameterEditorOptions {
                    parameter: BatteryParameter::CutoffVoltage,
                    value: battery_editor.cutoff_voltage_value,
                    error: battery_editor.cutoff_voltage_error,
                    enabled: battery_editor.enabled,
                    input_focus: battery_editor.cutoff_voltage_input_focus,
                    apply_focus: battery_editor.cutoff_voltage_apply_focus,
                    scroll_target: battery_editor.scroll_targets
                        [BatteryParameter::CutoffVoltage.index()]
                    .clone(),
                    input_tab_index: 39,
                    apply_tab_index: 40,
                },
            ));
    } else if let Some(wire_index) = selected.conductor_index() {
        content = content.child(wire_parameter_editor(
            cx,
            selected,
            config.conductors[wire_index],
            wire_editor,
        ));
        content = content.child(route_point_editor(
            cx,
            selected,
            project_geometry,
            route_point_editor_options,
        ));
    }
    if let Some(route_measurement_result) = route_measurement_result {
        content = content.child(separator()).child(route_measurement_result);
    }
    content = content
        .child(separator())
        .child(section_label("Model assumptions"))
        .child(
            div()
                .text_xs()
                .text_color(rgb(BODY))
                .child("Flat-OCV battery equivalent circuit; no electrochemical or battery thermal state. Wire heat uses a lumped node with fixed-ambient convection."),
        )
        .child(
            div()
                .text_xs()
                .text_color(rgb(ORANGE))
                .child("Material profiles are source-backed but approximate; generic profiles do not represent a certified conductor lot."),
        );

    side_panel(
        cx,
        "Properties",
        content.into_any_element(),
        width,
        scroll_handle,
        scroll_controls,
        pinned_saved_context,
    )
}

fn battery_parameter_editor(
    cx: &mut Context<Workbench>,
    options: BatteryParameterEditorOptions<'_>,
) -> AnyElement {
    let BatteryParameterEditorOptions {
        parameter,
        value,
        error,
        enabled,
        input_focus,
        apply_focus,
        scroll_target,
        input_tab_index,
        apply_tab_index,
    } = options;
    let field_label = parameter.field_label();
    let displayed_value = if value.is_empty() {
        "Enter value".to_owned()
    } else {
        value.to_owned()
    };
    let accessible_value = value.to_owned();
    let input_focus_for_click = input_focus.clone();
    let input = div()
        .flex_1()
        .min_w(px(0.0))
        .px_2()
        .py_2()
        .bg(rgb(PANEL_ALT))
        .border_1()
        .border_color(rgb(if error.is_some() {
            ORANGE
        } else if enabled {
            BORDER
        } else {
            DIM
        }))
        .rounded_md()
        .text_xs()
        .text_color(rgb(if enabled { TEXT } else { MUTED }))
        .id(parameter.input_id())
        .role(gpui::accesskit::Role::TextInput)
        .aria_label(parameter.input_accessible_name(enabled))
        .aria_value(accessible_value.clone())
        .aria_description(error.unwrap_or(match parameter {
            BatteryParameter::Capacity => {
                "Enter a finite positive capacity in amp-hours for the flat-OCV battery model."
            }
            BatteryParameter::InternalResistance => {
                "Enter a finite positive internal resistance in ohms for the flat-OCV battery model."
            }
            BatteryParameter::NominalVoltage => {
                "Enter a finite positive nominal open-circuit voltage in volts for the flat-OCV battery model."
            }
            BatteryParameter::CutoffVoltage => {
                "Enter a finite non-negative terminal-voltage cutoff below the battery nominal voltage. Zero disables voltage cutoff."
            }
        }))
        .a11y_synthetic_children(move |builder| {
            push_accessible_text_value(builder, &accessible_value);
        })
        .when(enabled, |input| {
            input
                .tab_index(input_tab_index)
                .track_focus(&input_focus)
                .focus_visible(|style| style.border_2().border_color(rgb(ACCENT)))
                .on_click(cx.listener(move |_, _, window, cx| {
                    window.focus(&input_focus_for_click, cx);
                }))
                .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                    if this.update_battery_draft(parameter, &event.keystroke) {
                        cx.notify();
                        window.prevent_default();
                    } else if event.keystroke.key == "tab" {
                        if event.keystroke.modifiers.shift {
                            this.reveal_battery_target_on_tab(
                                BatteryFocusStop::new(
                                    parameter,
                                    BatteryFocusAction::Input,
                                ),
                                true,
                                cx,
                            );
                            window.focus_prev(cx);
                        } else {
                            this.reveal_battery_target_on_tab(
                                BatteryFocusStop::new(
                                    parameter,
                                    BatteryFocusAction::Input,
                                ),
                                false,
                                cx,
                            );
                            window.focus_next(cx);
                        }
                        window.prevent_default();
                    } else if event.keystroke.key == "enter" {
                        this.apply_battery_parameter(parameter, cx);
                        window.prevent_default();
                    }
                }))
        })
        .child(displayed_value);
    let apply = div()
        .px_2()
        .py_2()
        .rounded_md()
        .border_1()
        .border_color(rgb(if enabled { ACCENT } else { BORDER }))
        .bg(rgb(if enabled { 0x163038 } else { PANEL_ALT }))
        .text_xs()
        .text_color(rgb(if enabled { ACCENT } else { MUTED }))
        .id(parameter.apply_id())
        .role(gpui::accesskit::Role::Button)
        .aria_label(parameter.apply_accessible_name(enabled))
        .aria_description(format!(
            "Validate and apply the battery {} in {} to the design model.",
            field_label.to_lowercase(),
            parameter.unit()
        ))
        .when(enabled, |button| {
            button
                .tab_index(apply_tab_index)
                .track_focus(&apply_focus)
                .focus_visible(|style| style.border_2().border_color(rgb(ACCENT)))
                .on_click(
                    cx.listener(move |this, _, _, cx| this.apply_battery_parameter(parameter, cx)),
                )
                .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                    if event.keystroke.key == "tab" {
                        let reverse = event.keystroke.modifiers.shift;
                        this.reveal_battery_target_on_tab(
                            BatteryFocusStop::new(parameter, BatteryFocusAction::Apply),
                            reverse,
                            cx,
                        );
                        if reverse {
                            window.focus_prev(cx);
                        } else {
                            window.focus_next(cx);
                        }
                        window.prevent_default();
                    }
                }))
        })
        .child("Apply");
    let input_scroll_target = scroll_target.clone();
    let apply_scroll_target = scroll_target.clone();
    let row = div()
        .flex()
        .w_full()
        .items_center()
        .gap_2()
        .child(input)
        .child(
            div()
                .text_sm()
                .text_color(rgb(MUTED))
                .child(parameter.unit()),
        )
        .child(apply)
        .on_children_prepainted(move |children, _, _| {
            if let Some(bounds) = children.first() {
                input_scroll_target.remember_control_bounds(BatteryFocusAction::Input, *bounds);
            }
            if let Some(bounds) = children.get(2) {
                apply_scroll_target.remember_control_bounds(BatteryFocusAction::Apply, *bounds);
            }
        });
    let mut editor = div()
        .flex()
        .w_full()
        .min_w(px(0.0))
        .flex_col()
        .gap_1()
        .child(div().text_xs().text_color(rgb(MUTED)).child(field_label))
        .child(row);
    if let Some(error) = error {
        editor = editor.child(
            div()
                .text_xs()
                .text_color(rgb(ORANGE))
                .child(error.to_owned()),
        );
    }
    editor.into_any_element()
}

struct WireNumericEditorOptions<'a> {
    part: DischargeRoleId,
    wire_index: usize,
    field: WireField,
    value: &'a str,
    error: Option<&'a str>,
    route_summary: Option<String>,
    enabled: bool,
    input_focus: FocusHandle,
    apply_focus: FocusHandle,
    scroll_target: WireInspectorScrollTarget,
}

fn wire_parameter_editor(
    cx: &mut Context<Workbench>,
    part: DischargeRoleId,
    wire: electrocad_simulation::WireConfig,
    options: WireEditorOptions<'_>,
) -> AnyElement {
    let Some(wire_index) = part.conductor_index() else {
        return div().into_any_element();
    };
    let draft = &options.drafts[wire_index];
    let enabled = options.enabled;
    let material_name = |material| match material {
        Material::Copper => "Copper",
        Material::Aluminum => "Aluminum",
    };
    let material_button =
        |cx: &mut Context<Workbench>, material: Material, focus: FocusHandle, tab_index: isize| {
            let selected = wire.material == material;
            let available = if enabled {
                ""
            } else {
                ", unavailable while simulation is running"
            };
            let accessible_name = if selected {
                format!(
                    "{} selected for {}{available}",
                    material_name(material),
                    part.title()
                )
            } else {
                format!(
                    "Select {} for {}{available}",
                    material_name(material),
                    part.title()
                )
            };
            let focus_for_click = focus.clone();
            let sibling_focus_for_key = match material {
                Material::Copper => options.aluminum_focus.clone(),
                Material::Aluminum => options.copper_focus.clone(),
            };
            div()
                .flex_1()
                .min_w(px(0.0))
                .px_2()
                .py_2()
                .rounded_md()
                .border_1()
                .border_color(rgb(if selected { ACCENT } else { BORDER }))
                .bg(rgb(if selected { 0x163038 } else { PANEL_ALT }))
                .text_xs()
                .text_color(rgb(if selected { ACCENT } else { BODY }))
                .id(match material {
                    Material::Copper => "wire-material-copper",
                    Material::Aluminum => "wire-material-aluminum",
                })
                .role(gpui::accesskit::Role::RadioButton)
                .aria_label(accessible_name)
                .aria_selected(selected)
                .aria_description(format!(
                    "{} material profile for the lumped wire model.",
                    material.profile().profile_name
                ))
                .when(enabled, |button| {
                    button
                        .tab_index(tab_index)
                        .track_focus(&focus)
                        .focus_visible(|style| style.border_2().border_color(rgb(ACCENT)))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.apply_wire_edit(wire_index, WireEdit::Material(material), cx);
                        }))
                        .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                            let key = event.keystroke.key.as_str();
                            if key == "tab" {
                                let reverse = event.keystroke.modifiers.shift;
                                this.reveal_wire_target_on_tab(
                                    WireFocusStop::material(material),
                                    reverse,
                                    window,
                                    cx,
                                );
                                if reverse {
                                    window.focus_prev(cx);
                                } else {
                                    window.focus_next(cx);
                                }
                                window.prevent_default();
                            } else if wire_material_for_arrow(material, key).is_some() {
                                if material_to_focus_after_arrow(material, key, |next_material| {
                                    this.apply_wire_edit(
                                        wire_index,
                                        WireEdit::Material(next_material),
                                        cx,
                                    )
                                })
                                .is_some()
                                {
                                    window.focus(&sibling_focus_for_key, cx);
                                }
                                window.prevent_default();
                            }
                        }))
                        .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                            window.focus(&focus_for_click, cx);
                        })
                })
                .child(material_name(material))
        };
    let copper_scroll_target = options.material_scroll_target.clone();
    let aluminum_scroll_target = options.material_scroll_target.clone();
    let material_selector = div()
        .flex()
        .w_full()
        .gap_2()
        .on_children_prepainted(move |children, _, _| {
            if let Some(bounds) = children.first() {
                copper_scroll_target.remember_control_bounds(Material::Copper, *bounds);
            }
            if let Some(bounds) = children.get(1) {
                aluminum_scroll_target.remember_control_bounds(Material::Aluminum, *bounds);
            }
        })
        .id("wire-material-selector")
        .role(gpui::accesskit::Role::RadioGroup)
        .aria_label(format!("Material for {}", part.title()))
        .child(material_button(
            cx,
            Material::Copper,
            options.copper_focus.clone(),
            35,
        ))
        .child(material_button(
            cx,
            Material::Aluminum,
            options.aluminum_focus.clone(),
            36,
        ))
        .anchor_scroll(Some(options.scroll_anchors[0].clone()));
    let mut editor = div()
        .flex()
        .flex_col()
        .gap_3()
        .child(div().text_xs().text_color(rgb(MUTED)).child("Material"))
        .child(material_selector);
    if let Some(error) = draft.material_error.as_deref() {
        editor = editor.child(
            div()
                .text_xs()
                .text_color(rgb(ORANGE))
                .child(error.to_owned()),
        );
    }
    editor = editor
        .child(wire_numeric_editor(
            cx,
            WireNumericEditorOptions {
                part,
                wire_index,
                field: WireField::Awg,
                value: &draft.awg_input,
                error: draft.awg_error.as_deref(),
                route_summary: None,
                enabled,
                input_focus: options.awg_focus,
                apply_focus: options.awg_apply_focus,
                scroll_target: options.scroll_targets[1].clone(),
            },
        ))
        .child(wire_numeric_editor(
            cx,
            WireNumericEditorOptions {
                part,
                wire_index,
                field: WireField::Length,
                value: &draft.length_input,
                error: draft.length_error.as_deref(),
                route_summary: options.route_summaries[wire_index].clone(),
                enabled,
                input_focus: options.length_focus,
                apply_focus: options.length_apply_focus,
                scroll_target: options.scroll_targets[2].clone(),
            },
        ))
        .child(wire_numeric_editor(
            cx,
            WireNumericEditorOptions {
                part,
                wire_index,
                field: WireField::InitialTemperature,
                value: &draft.initial_temperature_input,
                error: draft.initial_temperature_error.as_deref(),
                route_summary: None,
                enabled,
                input_focus: options.initial_temperature_focus,
                apply_focus: options.initial_temperature_apply_focus,
                scroll_target: options.scroll_targets[3].clone(),
            },
        ))
        .child(wire_numeric_editor(
            cx,
            WireNumericEditorOptions {
                part,
                wire_index,
                field: WireField::AmbientTemperature,
                value: options.ambient_temperature_value,
                error: options.ambient_temperature_error,
                route_summary: None,
                enabled,
                input_focus: options.ambient_temperature_focus,
                apply_focus: options.ambient_temperature_apply_focus,
                scroll_target: options.scroll_targets[4].clone(),
            },
        ))
        .child(wire_numeric_editor(
            cx,
            WireNumericEditorOptions {
                part,
                wire_index,
                field: WireField::Convection,
                value: options.convection_value,
                error: options.convection_error,
                route_summary: None,
                enabled,
                input_focus: options.convection_focus,
                apply_focus: options.convection_apply_focus,
                scroll_target: options.scroll_targets[5].clone(),
            },
        ));
    editor.into_any_element()
}

fn wire_numeric_editor(
    cx: &mut Context<Workbench>,
    options: WireNumericEditorOptions<'_>,
) -> AnyElement {
    let WireNumericEditorOptions {
        part,
        wire_index,
        field,
        value,
        error,
        route_summary,
        enabled,
        input_focus,
        apply_focus,
        scroll_target,
    } = options;
    let route_length_read_only = field == WireField::Length && route_summary.is_some();
    let field_enabled = wire_field_edit_enabled(field, enabled, route_length_read_only);
    let unavailable_reason = if route_length_read_only {
        ", read-only because the conductor length is derived from its physical route"
    } else if !enabled {
        ", unavailable while simulation is running"
    } else {
        ""
    };
    let (label, unit, input_id, apply_id, input_tab_index, apply_tab_index, description) =
        match field {
            WireField::Awg => (
                "Conductor size",
                "AWG",
                "wire-awg-input",
                "wire-awg-apply",
                41,
                42,
                "Enter a whole AWG size from 0 through 40.",
            ),
            WireField::Length => (
                "Conductor length",
                "m",
                "wire-length-input",
                "wire-length-apply",
                43,
                44,
                "Enter a finite, positive conductor length in metres.",
            ),
            WireField::InitialTemperature => (
                "Initial temperature",
                "°C",
                "wire-initial-temperature-input",
                "wire-initial-temperature-apply",
                45,
                46,
                "Enter the selected conductor's initial temperature within its material profile range.",
            ),
            WireField::AmbientTemperature => (
                "Shared ambient temperature",
                "°C",
                "wire-ambient-temperature-input",
                "wire-ambient-temperature-apply",
                47,
                48,
                "One ambient temperature is shared by both conductors and must be within both material profile ranges.",
            ),
            WireField::Convection => (
                "Shared convection coefficient",
                "W/(m²·K)",
                "wire-convection-coefficient-input",
                "wire-convection-coefficient-apply",
                49,
                50,
                "One finite, non-negative coefficient is applied from the fixed shared ambient temperature to both lumped wire thermal nodes; zero means no convective exchange.",
            ),
        };
    let is_shared_field = matches!(field, WireField::AmbientTemperature | WireField::Convection);
    let input_accessible_name = if is_shared_field {
        format!("{label} in {unit}{unavailable_reason}")
    } else {
        format!(
            "{} {} in {}{}",
            part.title(),
            label.to_lowercase(),
            unit,
            unavailable_reason
        )
    };
    let displayed_value = if value.is_empty() {
        "Enter value".to_owned()
    } else if route_length_read_only {
        value
            .parse::<f64>()
            .map(route_length_display)
            .unwrap_or_else(|_| value.to_owned())
    } else {
        value.to_owned()
    };
    let accessible_value = value.to_owned();
    let input_focus_for_click = input_focus.clone();
    let input = div()
        .flex_1()
        .min_w(px(0.0))
        .px_2()
        .py_2()
        .bg(rgb(PANEL_ALT))
        .border_1()
        .border_color(rgb(if error.is_some() {
            ORANGE
        } else if field_enabled {
            BORDER
        } else {
            DIM
        }))
        .rounded_md()
        .text_xs()
        .text_color(rgb(if field_enabled { TEXT } else { MUTED }))
        .id(input_id)
        .role(gpui::accesskit::Role::TextInput)
        .aria_label(input_accessible_name)
        .aria_value(accessible_value.clone())
        .aria_description(error.or(route_summary.as_deref()).unwrap_or(description))
        .a11y_synthetic_children(move |builder| {
            push_accessible_text_value(builder, &accessible_value);
            set_simulation_action_accessibility_disabled(builder.parent_node(), !field_enabled);
        })
        .when(field_enabled, |input| {
            input
                .tab_index(input_tab_index)
                .track_focus(&input_focus)
                .focus_visible(|style| style.border_2().border_color(rgb(ACCENT)))
                .on_click(cx.listener(move |_, _, window, cx| {
                    window.focus(&input_focus_for_click, cx);
                }))
                .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                    if this.update_wire_draft(wire_index, field, &event.keystroke) {
                        cx.notify();
                        window.prevent_default();
                    } else if event.keystroke.key == "tab" {
                        let reverse = event.keystroke.modifiers.shift;
                        this.reveal_wire_target_on_tab(
                            WireFocusStop::field(field, false),
                            reverse,
                            window,
                            cx,
                        );
                        if reverse {
                            window.focus_prev(cx);
                        } else {
                            window.focus_next(cx);
                        }
                        window.prevent_default();
                    } else if event.keystroke.key == "enter" {
                        let edit = match field {
                            WireField::Awg => WireEdit::Awg,
                            WireField::Length => WireEdit::Length,
                            WireField::InitialTemperature => WireEdit::InitialTemperature,
                            WireField::AmbientTemperature => WireEdit::AmbientTemperature,
                            WireField::Convection => WireEdit::Convection,
                        };
                        this.apply_wire_edit(wire_index, edit, cx);
                        window.prevent_default();
                    }
                }))
        })
        .child(displayed_value);
    let apply = div()
        .px_2()
        .py_2()
        .rounded_md()
        .border_1()
        .border_color(rgb(if field_enabled { ACCENT } else { BORDER }))
        .bg(rgb(if field_enabled { 0x163038 } else { PANEL_ALT }))
        .text_xs()
        .text_color(rgb(if field_enabled { ACCENT } else { MUTED }))
        .id(apply_id)
        .role(gpui::accesskit::Role::Button)
        .aria_label(format!(
            "Apply {}{}{}",
            if is_shared_field {
                String::new()
            } else {
                format!("{} ", part.title())
            },
            label.to_lowercase(),
            unavailable_reason
        ))
        .aria_description(if route_length_read_only {
            route_summary.clone().unwrap_or_else(|| {
                "Conductor length is derived from its physical route and cannot be edited yet."
                    .to_owned()
            })
        } else {
            match field {
            WireField::AmbientTemperature => {
                "Validate and apply the shared ambient temperature to both conductors.".to_owned()
            }
            WireField::Convection => {
                "Validate and apply one convection coefficient to both lumped wire thermal nodes."
                    .to_owned()
            }
            _ => format!(
                "Validate and apply the {} for {} to the design model.",
                label.to_lowercase(),
                part.title()
            ),
            }
        })
        .a11y_synthetic_children(move |builder| {
            set_simulation_action_accessibility_disabled(builder.parent_node(), !field_enabled);
        })
        .when(field_enabled, |button| {
            button
                .tab_index(apply_tab_index)
                .track_focus(&apply_focus)
                .focus_visible(|style| style.border_2().border_color(rgb(ACCENT)))
                .on_click(cx.listener(move |this, _, _, cx| {
                    let edit = match field {
                        WireField::Awg => WireEdit::Awg,
                        WireField::Length => WireEdit::Length,
                        WireField::InitialTemperature => WireEdit::InitialTemperature,
                        WireField::AmbientTemperature => WireEdit::AmbientTemperature,
                        WireField::Convection => WireEdit::Convection,
                    };
                    this.apply_wire_edit(wire_index, edit, cx);
                }))
                .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                    if event.keystroke.key == "tab" {
                        let reverse = event.keystroke.modifiers.shift;
                        this.reveal_wire_target_on_tab(
                            WireFocusStop::field(field, true),
                            reverse,
                            window,
                            cx,
                        );
                        if reverse {
                            window.focus_prev(cx);
                        } else {
                            window.focus_next(cx);
                        }
                        window.prevent_default();
                    }
                }))
        })
        .child("Apply");
    let row = div()
        .flex()
        .w_full()
        .items_center()
        .gap_2()
        .child(input)
        .when(!route_length_read_only, |row| {
            row.child(div().text_sm().text_color(rgb(MUTED)).child(unit))
        })
        .child(apply)
        .id(format!("{input_id}-row"));
    let reveal_target = scroll_target.clone();
    let mut editor = div()
        .flex()
        .w_full()
        .min_w(px(0.0))
        .flex_col()
        .gap_1()
        .child(div().text_xs().text_color(rgb(MUTED)).child(label))
        .child(row)
        .on_children_prepainted(move |children, _, _| {
            if let (Some(label_bounds), Some(control_bounds)) = (children.first(), children.get(1))
            {
                reveal_target.remember_editor_bounds(labeled_editor_reveal_bounds(
                    *label_bounds,
                    *control_bounds,
                ));
            }
        })
        .id(format!("{input_id}-editor"));
    if let Some(error) = error {
        editor = editor.child(
            div()
                .text_xs()
                .text_color(rgb(ORANGE))
                .child(error.to_owned()),
        );
    }
    if field == WireField::Length {
        if let Some(summary) = route_summary {
            editor = editor.child(div().text_xs().text_color(rgb(DIM)).child(summary));
        }
    }
    if field == WireField::Convection {
        editor = editor.child(
            div()
                .text_xs()
                .text_color(rgb(DIM))
                .child("Applied to both lumped wire thermal nodes; zero means no convection."),
        );
    }
    editor.into_any_element()
}

fn route_point_editor(
    cx: &mut Context<Workbench>,
    role: DischargeRoleId,
    geometry: Option<&ProjectGeometry>,
    options: RoutePointEditorOptions<'_>,
) -> AnyElement {
    let Some(geometry) = geometry else {
        return div()
            .flex()
            .flex_col()
            .gap_1()
            .child(separator())
            .child(section_label("Geometry"))
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(MUTED))
                    .child("No saved conductor route. Open a V2 routed project to edit SI points."),
            )
            .into_any_element();
    };
    let Some(route) = route_for_role(geometry, role) else {
        return div()
            .flex()
            .flex_col()
            .gap_1()
            .child(separator())
            .child(section_label("Geometry"))
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(MUTED))
                    .child("Select Outbound or Return to edit its route points."),
            )
            .into_any_element();
    };
    let RoutePointEditorOptions {
        draft,
        pending_navigation,
        draft_action_focus,
        keep_editing_focus,
        draft_action_scroll_target,
        compact,
        enabled,
        point_number_focus,
        go_focus,
        previous_focus,
        next_focus,
        coordinate_focus,
        apply_focus,
        scroll_targets,
    } = options;
    let point_index = draft.point_index.min(route.points().len() - 1);
    let can_previous = point_index > 0;
    let can_next = point_index + 1 < route.points().len();
    let point_number = draft.point_number_input.clone();
    let accessible_point_number = point_number.clone();
    let point_number_error = draft.jump_error.as_deref();
    let draft_has_changes = draft.differs_from_saved_point(Some(geometry));
    let point_number_focus_for_click = point_number_focus.clone();
    let point_number_focus_for_track = point_number_focus.clone();
    let point_number_input = div()
        .flex_1()
        .min_w(px(0.0))
        .px_2()
        .py_1()
        .bg(rgb(PANEL_ALT))
        .border_1()
        .border_color(rgb(if point_number_error.is_some() {
            ORANGE
        } else if enabled {
            BORDER
        } else {
            DIM
        }))
        .rounded_md()
        .text_xs()
        .text_color(rgb(if enabled { TEXT } else { MUTED }))
        .id("route-point-number-input")
        .debug_selector(|| "route-point-number-input".to_owned())
        .role(gpui::accesskit::Role::TextInput)
        .aria_label(format!("{} route point number", role.title()))
        .aria_value(point_number.clone())
        .aria_description(point_number_error.unwrap_or(
            "Enter a one-based whole point number, then choose Go to select that saved vertex.",
        ))
        .a11y_synthetic_children(move |builder| {
            push_accessible_text_value(builder, &accessible_point_number);
            set_simulation_action_accessibility_disabled(builder.parent_node(), !enabled);
        })
        .when(enabled, |input| {
            input
                .tab_index(ROUTE_POINT_INDEX_INPUT_TAB_INDEX)
                .track_focus(&point_number_focus_for_track)
                .focus_visible(|style| style.border_2().border_color(rgb(ACCENT)))
                .on_click(cx.listener(move |_, _, window, cx| {
                    window.focus(&point_number_focus_for_click, cx);
                }))
                .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                    if this.update_route_point_number(&event.keystroke) {
                        cx.notify();
                        window.prevent_default();
                    } else if event.keystroke.key == "tab" {
                        let reverse = event.keystroke.modifiers.shift;
                        this.reveal_route_point_target_on_tab(
                            RoutePointFocusStop::PointNumber,
                            reverse,
                            window,
                            cx,
                        );
                        if reverse {
                            window.focus_prev(cx);
                        } else {
                            window.focus_next(cx);
                        }
                        window.prevent_default();
                    } else if event.keystroke.key == "enter" {
                        this.jump_route_point_from_control(window, cx);
                        window.prevent_default();
                    }
                }))
        })
        .child(point_number);
    let point_number_field = div()
        .flex_1()
        .min_w(px(0.0))
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div()
                .text_xs()
                .text_color(rgb(MUTED))
                .child(format!("Point number (1–{})", route.points().len())),
        )
        .child(point_number_input);
    let go_focus_for_track = go_focus.clone();
    let go_focus_for_click = go_focus.clone();
    let go_button = div()
        .px_2()
        .py_1()
        .rounded_md()
        .border_1()
        .border_color(rgb(if enabled { BORDER } else { DIM }))
        .bg(rgb(PANEL_ALT))
        .text_xs()
        .text_color(rgb(if enabled { BODY } else { DIM }))
        .id("route-point-go")
        .debug_selector(|| "route-point-go".to_owned())
        .role(gpui::accesskit::Role::Button)
        .aria_label(format!("Go to {} route point", role.title()))
        .aria_description(format!(
            "Select the one-based route point from 1 to {} and load its exact SI coordinates.",
            route.points().len()
        ))
        .a11y_synthetic_children(move |builder| {
            set_simulation_action_accessibility_disabled(builder.parent_node(), !enabled);
        })
        .when(enabled, |button| {
            button
                .tab_index(ROUTE_POINT_GO_TAB_INDEX)
                .track_focus(&go_focus_for_track)
                .focus_visible(|style| style.border_2().border_color(rgb(ACCENT)))
                .on_click(cx.listener(move |this, _, window, cx| {
                    window.focus(&go_focus_for_click, cx);
                    this.jump_route_point_from_control(window, cx);
                }))
                .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                    if let Some(reverse) = route_point_tab_navigation_direction(
                        &event.keystroke.key,
                        event.keystroke.modifiers.shift,
                    ) {
                        this.reveal_route_point_target_on_tab(
                            RoutePointFocusStop::Go,
                            reverse,
                            window,
                            cx,
                        );
                        if reverse {
                            window.focus_prev(cx);
                        } else {
                            window.focus_next(cx);
                        }
                        window.prevent_default();
                    }
                }))
        })
        .child("Go");
    let jump_error = point_number_error.map(|error| {
        div()
            .text_xs()
            .text_color(rgb(ORANGE))
            .child(error.to_owned())
    });
    let point_number_scroll_target =
        scroll_targets[RoutePointFocusStop::PointNumber.index()].clone();
    let go_scroll_target = scroll_targets[RoutePointFocusStop::Go.index()].clone();
    let point_jump_section = div()
        .flex()
        .flex_col()
        .gap_1()
        .w_full()
        .child(
            div()
                .flex()
                .items_end()
                .gap_2()
                .child(point_number_field)
                .child(go_button),
        )
        .children(jump_error)
        .on_children_prepainted(move |children, _, _| {
            let Some(first) = children.first() else {
                return;
            };
            let mut bounds = *first;
            for child in children.iter().skip(1) {
                bounds = union_editor_reveal_bounds(bounds, *child);
            }
            point_number_scroll_target.remember_editor_bounds(bounds);
            go_scroll_target.remember_editor_bounds(bounds);
        });
    let draft_status = draft_has_changes.then(|| {
        let status_message = route_point_draft_status_message(pending_navigation);
        let visible_status_message = if pending_navigation.is_some() {
            status_message.clone()
        } else {
            "Draft not applied".to_owned()
        };
        let status = div()
            .px_2()
            .py_1()
            .bg(rgb(0x30271e))
            .border_1()
            .border_color(rgb(0x805a32))
            .rounded_md()
            .text_xs()
            .text_color(rgb(0xf2c28c))
            .id("route-point-draft-status")
            .debug_selector(|| "route-point-draft-status".to_owned())
            .role(gpui::accesskit::Role::Status)
            .aria_label(status_message.clone())
            .child(visible_status_message)
            .when(pending_navigation.is_none(), |status| {
                status.flex_1().min_w(px(0.0))
            })
            .into_any_element();
        let actions = if pending_navigation.is_some() {
            let discard_focus = draft_action_focus.clone();
            let discard = div()
                .px_2()
                .py_1()
                .bg(rgb(0x3b2c20))
                .border_1()
                .border_color(rgb(0x9b6531))
                .rounded_md()
                .text_xs()
                .text_color(rgb(0xf2c28c))
                .id("route-point-discard-and-continue")
                .tab_index(ROUTE_POINT_DRAFT_ACTION_TAB_INDEX)
                .track_focus(&discard_focus)
                .focus_visible(|style| style.border_2().border_color(rgb(ACCENT)))
                .role(gpui::accesskit::Role::Button)
                .aria_label("Discard route-coordinate draft and continue")
                .aria_description("Discard the unapplied coordinates, load the requested saved point or role, and leave project geometry and results unchanged.")
                .on_click(cx.listener(|this, _, window, cx| {
                    this.resolve_route_draft_navigation(true, window, cx);
                }))
                .on_key_down(cx.listener(|_, event: &KeyDownEvent, window, cx| {
                    if event.keystroke.key == "tab" {
                        if event.keystroke.modifiers.shift {
                            window.focus_prev(cx);
                        } else {
                            window.focus_next(cx);
                        }
                        window.prevent_default();
                    }
                }))
                .child("Discard and continue");
            let keep_focus = keep_editing_focus.clone();
            let keep = div()
                .px_2()
                .py_1()
                .bg(rgb(PANEL_ALT))
                .border_1()
                .border_color(rgb(BORDER))
                .rounded_md()
                .text_xs()
                .text_color(rgb(BODY))
                .id("route-point-keep-editing")
                .tab_index(ROUTE_POINT_KEEP_EDITING_TAB_INDEX)
                .track_focus(&keep_focus)
                .focus_visible(|style| style.border_2().border_color(rgb(ACCENT)))
                .role(gpui::accesskit::Role::Button)
                .aria_label("Keep editing route-coordinate draft")
                .aria_description("Cancel the requested navigation and preserve the unapplied coordinates.")
                .on_click(cx.listener(|this, _, window, cx| {
                    this.resolve_route_draft_navigation(false, window, cx);
                }))
                .on_key_down(cx.listener(|_, event: &KeyDownEvent, window, cx| {
                    if event.keystroke.key == "tab" {
                        if event.keystroke.modifiers.shift {
                            window.focus_prev(cx);
                        } else {
                            window.focus_next(cx);
                        }
                        window.prevent_default();
                    }
                }))
                .child("Keep editing");
            match route_draft_actions_layout(compact) {
                RouteDraftActionsLayout::Stacked => div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .w_full()
                    .child(discard.w_full())
                    .child(keep.w_full())
                    .into_any_element(),
                RouteDraftActionsLayout::SideBySide => div()
                    .flex()
                    .gap_2()
                    .w_full()
                    .child(discard.flex_1().min_w(px(0.0)))
                    .child(keep.flex_1().min_w(px(0.0)))
                    .into_any_element(),
            }
        } else {
            let reset_focus = draft_action_focus.clone();
            div()
                .px_2()
                .py_1()
                .bg(rgb(PANEL_ALT))
                .border_1()
                .border_color(rgb(BORDER))
                .rounded_md()
                .text_xs()
                .text_color(rgb(BODY))
                .id("route-point-reset-draft")
                .tab_index(ROUTE_POINT_DRAFT_ACTION_TAB_INDEX)
                .track_focus(&reset_focus)
                .focus_visible(|style| style.border_2().border_color(rgb(ACCENT)))
                .role(gpui::accesskit::Role::Button)
                .aria_label("Reset route-coordinate draft to selected saved point")
                .aria_description("Discard the unapplied coordinates and reload the currently selected saved point without changing the project or results.")
                .on_click(cx.listener(|this, _, window, cx| {
                    this.reset_route_point_draft(cx);
                    window.focus(&this.route_point_coordinate_focus[0], cx);
                    reveal_inspector_target_after_frame(
                        this.route_point_scroll_targets[RoutePointFocusStop::X.index()].clone(),
                        window,
                        cx,
                    );
                }))
                .on_key_down(cx.listener(|_, event: &KeyDownEvent, window, cx| {
                    if event.keystroke.key == "tab" {
                        if event.keystroke.modifiers.shift {
                            window.focus_prev(cx);
                        } else {
                            window.focus_next(cx);
                        }
                        window.prevent_default();
                    }
                }))
                .child("Reset draft")
                .into_any_element()
        };
        let scroll_target = draft_action_scroll_target.clone();
        let container = if pending_navigation.is_some() {
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(status)
                .child(actions)
        } else {
            div().flex().items_center().gap_1().child(status).child(actions)
        };
        container.on_children_prepainted(move |children, _, _| {
            let Some(first) = children.first() else {
                return;
            };
            let mut bounds = *first;
            for child in children.iter().skip(1) {
                bounds = union_editor_reveal_bounds(bounds, *child);
            }
            scroll_target.remember_editor_bounds(bounds);
        })
    });
    let previous_name = format!(
        "Previous point before {} of {}",
        point_index + 1,
        route.points().len()
    );
    let next_name = format!(
        "Next point after {} of {}",
        point_index + 1,
        route.points().len()
    );
    let previous_scroll_target = scroll_targets[RoutePointFocusStop::Previous.index()].clone();
    let previous = div()
        .px_2()
        .py_1()
        .rounded_md()
        .border_1()
        .border_color(rgb(if can_previous { BORDER } else { DIM }))
        .bg(rgb(PANEL_ALT))
        .text_xs()
        .text_color(rgb(if can_previous { BODY } else { DIM }))
        .id("route-point-previous")
        .role(gpui::accesskit::Role::Button)
        .aria_label(previous_name)
        .a11y_synthetic_children(move |builder| {
            set_simulation_action_accessibility_disabled(builder.parent_node(), !can_previous);
        })
        .when(can_previous, |button| {
            button
                .tab_index(ROUTE_POINT_PREVIOUS_TAB_INDEX)
                .track_focus(&previous_focus)
                .focus_visible(|style| style.border_2().border_color(rgb(ACCENT)))
                .on_click(cx.listener(|this, _, window, cx| {
                    if this.move_route_point_selection_from_control(
                        -1,
                        RoutePointFocusStop::Previous,
                        window,
                        cx,
                    ) {
                        cx.notify();
                    }
                }))
                .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                    if let Some(reverse) = route_point_tab_navigation_direction(
                        &event.keystroke.key,
                        event.keystroke.modifiers.shift,
                    ) {
                        this.reveal_route_point_target_on_tab(
                            RoutePointFocusStop::Previous,
                            reverse,
                            window,
                            cx,
                        );
                        if reverse {
                            window.focus_prev(cx);
                        } else {
                            window.focus_next(cx);
                        }
                        window.prevent_default();
                    }
                }))
        })
        .child("Previous");
    let next_scroll_target = scroll_targets[RoutePointFocusStop::Next.index()].clone();
    let next = div()
        .px_2()
        .py_1()
        .rounded_md()
        .border_1()
        .border_color(rgb(if can_next { BORDER } else { DIM }))
        .bg(rgb(PANEL_ALT))
        .text_xs()
        .text_color(rgb(if can_next { BODY } else { DIM }))
        .id("route-point-next")
        .role(gpui::accesskit::Role::Button)
        .aria_label(next_name)
        .a11y_synthetic_children(move |builder| {
            set_simulation_action_accessibility_disabled(builder.parent_node(), !can_next);
        })
        .when(can_next, |button| {
            button
                .tab_index(ROUTE_POINT_NEXT_TAB_INDEX)
                .track_focus(&next_focus)
                .focus_visible(|style| style.border_2().border_color(rgb(ACCENT)))
                .on_click(cx.listener(|this, _, window, cx| {
                    if this.move_route_point_selection_from_control(
                        1,
                        RoutePointFocusStop::Next,
                        window,
                        cx,
                    ) {
                        cx.notify();
                    }
                }))
                .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                    if let Some(reverse) = route_point_tab_navigation_direction(
                        &event.keystroke.key,
                        event.keystroke.modifiers.shift,
                    ) {
                        this.reveal_route_point_target_on_tab(
                            RoutePointFocusStop::Next,
                            reverse,
                            window,
                            cx,
                        );
                        if reverse {
                            window.focus_prev(cx);
                        } else {
                            window.focus_next(cx);
                        }
                        window.prevent_default();
                    }
                }))
        })
        .child("Next");

    let point_rows = route
        .points()
        .iter()
        .take(ROUTE_POINT_TABLE_PREVIEW_LIMIT)
        .enumerate()
        .map(|(index, point)| {
            let selected_point = index == point_index;
            let segment_summary = route.points().get(index + 1).map(|next| {
                let length_m = point
                    .distance_to(*next)
                    .expect("validated route segment has a representable length")
                    .get();
                route_segment_display_label(index, length_m)
            });
            let row = div()
                .flex()
                .flex_col()
                .gap_1()
                .p_1()
                .rounded_md()
                .border_1()
                .border_color(rgb(if selected_point { ACCENT } else { BORDER }))
                .bg(rgb(if selected_point { 0x163038 } else { PANEL_ALT }))
                .text_xs()
                .text_color(rgb(if selected_point { TEXT } else { BODY }))
                .child(format!(
                    "{} · x {} m · y {} m · z {} m",
                    route_point_display_label(index),
                    point.x().get(),
                    point.y().get(),
                    point.z().get()
                ));
            match segment_summary {
                Some(segment) => row
                    .text_color(rgb(if selected_point { TEXT } else { MUTED }))
                    .child(segment),
                None => row,
            }
        });
    let context_row = route_point_context_row(route, point_index).map(|context| {
        let point_number = context.point_index + 1;
        let [x_m, y_m, z_m] = context.coordinates_m;
        let accessible_description = route_point_context_accessible_description(&context);
        let mut row = div()
            .flex()
            .flex_col()
            .gap_1()
            .p_1()
            .rounded_md()
            .border_1()
            .border_color(rgb(ACCENT))
            .bg(rgb(0x163038))
            .text_xs()
            .text_color(rgb(TEXT))
            .id("route-point-selected-context")
            .role(gpui::accesskit::Role::Group)
            .aria_label(format!("Selected route point context, P{point_number}"))
            .aria_description(accessible_description)
            .child(format!(
                "Selected point context · P{point_number} · x {x_m} m · y {y_m} m · z {z_m} m"
            ));
        for (segment_index, length_m) in context.adjacent_segments {
            row = row.child(route_segment_display_label(segment_index, length_m));
        }
        row
    });
    let preview_note = (route.points().len() > ROUTE_POINT_TABLE_PREVIEW_LIMIT).then(|| {
        div()
            .text_xs()
            .text_color(rgb(DIM))
            .child(format!(
                "Showing the first {ROUTE_POINT_TABLE_PREVIEW_LIMIT} points; Previous/Next can reach all {} points.",
                route.points().len()
            ))
    });
    let point_index_label = format!("Point {} of {}", point_index + 1, route.points().len());
    let coordinate_labels = ["X coordinate (m)", "Y coordinate (m)", "Z coordinate (m)"];
    let coordinate_accessible_labels = ["X", "Y", "Z"];
    let coordinate_inputs = (0..3).map(|axis| {
        let value = draft.coordinates_m[axis].clone();
        let accessible_value = value.clone();
        let focus = coordinate_focus[axis].clone();
        let focus_for_click = focus.clone();
        let error = draft.error.as_deref();
        let input_tab_index = ROUTE_POINT_COORDINATE_TAB_INDICES[axis];
        let focus_stop = RoutePointFocusStop::coordinate(axis);
        let scroll_target = scroll_targets[focus_stop.index()].clone();
        let label = coordinate_labels[axis];
        let axis_name = coordinate_accessible_labels[axis];
        let input = div()
            .flex_1()
            .min_w(px(0.0))
            .px_2()
            .py_1()
            .bg(rgb(PANEL_ALT))
            .border_1()
            .border_color(rgb(if error.is_some() {
                ORANGE
            } else if enabled {
                BORDER
            } else {
                DIM
            }))
            .rounded_md()
            .text_xs()
            .text_color(rgb(if enabled { TEXT } else { MUTED }))
            .id(format!(
                "route-point-{axis_name_lower}-input",
                axis_name_lower = axis_name.to_lowercase()
            ))
            .debug_selector(move || format!("route-point-{}-input", axis_name.to_lowercase()))
            .role(gpui::accesskit::Role::TextInput)
            .aria_label(format!(
                "{} point {} {axis_name} coordinate in metres",
                role.title(),
                point_index + 1
            ))
            .aria_value(value.clone())
            .aria_description(error.unwrap_or(
                "Coordinates are SI metres. Apply validates and measures the full edited route.",
            ))
            .a11y_synthetic_children(move |builder| {
                push_accessible_text_value(builder, &accessible_value);
                set_simulation_action_accessibility_disabled(builder.parent_node(), !enabled);
            })
            .when(enabled, |input| {
                input
                    .tab_index(input_tab_index)
                    .track_focus(&focus)
                    .focus_visible(|style| style.border_2().border_color(rgb(ACCENT)))
                    .on_click(cx.listener(move |_, _, window, cx| {
                        window.focus(&focus_for_click, cx);
                    }))
                    .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                        if this.update_route_point_coordinate(axis, &event.keystroke, window, cx) {
                            window.prevent_default();
                        } else if event.keystroke.key == "tab" {
                            let reverse = event.keystroke.modifiers.shift;
                            this.reveal_route_point_target_on_tab(focus_stop, reverse, window, cx);
                            if reverse {
                                window.focus_prev(cx);
                            } else {
                                window.focus_next(cx);
                            }
                            window.prevent_default();
                        } else if event.keystroke.key == "enter" {
                            this.apply_route_point_edit(window, cx);
                            window.prevent_default();
                        }
                    }))
            })
            .child(value);
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(div().text_xs().text_color(rgb(MUTED)).child(label))
            .child(input)
            .on_children_prepainted(move |children, _, _| {
                if let (Some(label_bounds), Some(control_bounds)) =
                    (children.first(), children.get(1))
                {
                    scroll_target.remember_editor_bounds(labeled_editor_reveal_bounds(
                        *label_bounds,
                        *control_bounds,
                    ));
                }
            })
    });
    let apply = div()
        .flex_1()
        .px_2()
        .py_2()
        .rounded_md()
        .border_1()
        .border_color(rgb(if enabled { ACCENT } else { BORDER }))
        .bg(rgb(if enabled { 0x163038 } else { PANEL_ALT }))
        .text_xs()
        .text_color(rgb(if enabled { ACCENT } else { MUTED }))
        .id("route-point-apply")
        .role(gpui::accesskit::Role::Button)
        .aria_label(format!("Apply {} point {} coordinates", role.title(), point_index + 1))
        .aria_description(
            "Validate all SI coordinates, rebuild route measurements, update the authoritative project geometry, and clear results only if the design changes.",
        )
        .a11y_synthetic_children(move |builder| {
            set_simulation_action_accessibility_disabled(builder.parent_node(), !enabled);
        })
        .when(enabled, |button| {
            button
                .tab_index(ROUTE_POINT_APPLY_TAB_INDEX)
                .track_focus(&apply_focus)
                .focus_visible(|style| style.border_2().border_color(rgb(ACCENT)))
                .on_click(cx.listener(|this, _, window, cx| {
                    this.apply_route_point_edit(window, cx);
                }))
                .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                    if let Some(reverse) = route_point_tab_navigation_direction(
                        &event.keystroke.key,
                        event.keystroke.modifiers.shift,
                    ) {
                        this.reveal_route_point_target_on_tab(
                            RoutePointFocusStop::Apply,
                            reverse,
                            window,
                            cx,
                        );
                        if reverse {
                            window.focus_prev(cx);
                        } else {
                            window.focus_next(cx);
                        }
                        window.prevent_default();
                    }
                }))
        })
        .child("Apply point");
    let previous_next_row = div()
        .flex()
        .gap_2()
        .child(previous)
        .child(next)
        .on_children_prepainted(move |children, _, _| {
            if let Some(bounds) = children.first() {
                previous_scroll_target.remember_editor_bounds(*bounds);
            }
            if let Some(bounds) = children.get(1) {
                next_scroll_target.remember_editor_bounds(*bounds);
            }
        });
    let validation_error = draft.error.as_deref().map(|error| {
        div()
            .text_xs()
            .text_color(rgb(ORANGE))
            .child(error.to_owned())
    });
    let apply_scroll_target = scroll_targets[RoutePointFocusStop::Apply.index()].clone();
    let apply_row = div()
        .flex()
        .flex_col()
        .gap_1()
        .w_full()
        .child(apply)
        .children(validation_error)
        .on_children_prepainted(move |children, _, _| {
            let Some(first) = children.first() else {
                return;
            };
            let mut bounds = *first;
            for child in children.iter().skip(1) {
                bounds = union_editor_reveal_bounds(bounds, *child);
            }
            apply_scroll_target.remember_editor_bounds(bounds);
        });
    // Keep a pending navigation decision beside the point selector it gates.
    // Ordinary draft feedback sits beside the coordinate fields instead, so
    // revealing the focused X field also reveals the status rather than
    // scrolling it behind the pinned inspector context.
    let (navigation_draft_status, coordinate_draft_status) = if pending_navigation.is_some() {
        (draft_status, None)
    } else {
        (None, draft_status)
    };
    let mut editor = div()
        .flex()
        .flex_col()
        .gap_2()
        .child(separator())
        .child(section_label("Geometry · SI metres"))
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .text_xs()
                .text_color(rgb(MUTED))
                .child(point_index_label)
                .child(format!(
                    "Total · {}",
                    route_length_display(route.total_length().get())
                )),
        )
        .children(context_row)
        .children(navigation_draft_status)
        .child(point_jump_section)
        .child(previous_next_row)
        .children(coordinate_draft_status)
        .children(coordinate_inputs)
        .child(apply_row);
    editor = editor.children(point_rows).children(preview_note);
    editor.into_any_element()
}

fn load_resistance_editor(
    cx: &mut Context<Workbench>,
    options: LoadEditorOptions<'_>,
) -> AnyElement {
    let LoadEditorOptions {
        value,
        error,
        enabled,
        input_focus,
        apply_focus,
    } = options;
    let displayed_value = if value.is_empty() {
        "Enter value".to_owned()
    } else {
        value.to_owned()
    };
    let accessible_value = value.to_owned();
    let input = div()
        .flex_1()
        .min_w(px(0.0))
        .px_2()
        .py_2()
        .bg(rgb(PANEL_ALT))
        .border_1()
        .border_color(rgb(if error.is_some() {
            ORANGE
        } else if enabled {
            BORDER
        } else {
            DIM
        }))
        .rounded_md()
        .text_xs()
        .text_color(rgb(if enabled { TEXT } else { MUTED }))
        .id("load-resistance-input")
        .role(gpui::accesskit::Role::TextInput)
        .aria_label(if enabled {
            "Load resistance in ohms"
        } else {
            "Load resistance in ohms, unavailable while simulation is running"
        })
        .aria_value(accessible_value.clone())
        .aria_description(error.unwrap_or(
            "Enter a finite positive resistance in ohms, then apply it to the design model.",
        ))
        .a11y_synthetic_children(move |builder| {
            push_accessible_text_value(builder, &accessible_value);
        })
        .when(enabled, |input| {
            input
                .tab_index(LOAD_RESISTANCE_TAB_INDEX)
                .track_focus(&input_focus)
                .focus_visible(|style| style.border_2().border_color(rgb(ACCENT)))
                .on_click(cx.listener(move |_, _, window, cx| {
                    window.focus(&input_focus, cx);
                }))
                .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                    if update_numeric_input(&mut this.load_resistance_input, &event.keystroke) {
                        this.load_resistance_error = None;
                        cx.notify();
                        window.prevent_default();
                    } else if event.keystroke.key == "tab" {
                        if event.keystroke.modifiers.shift {
                            window.focus_prev(cx);
                        } else {
                            window.focus_next(cx);
                        }
                        window.prevent_default();
                    } else if event.keystroke.key == "enter" {
                        this.apply_load_resistance(cx);
                        window.prevent_default();
                    }
                }))
        })
        .child(displayed_value);
    let apply = div()
        .px_2()
        .py_2()
        .rounded_md()
        .border_1()
        .border_color(rgb(if enabled { ACCENT } else { BORDER }))
        .bg(rgb(if enabled { 0x163038 } else { PANEL_ALT }))
        .text_xs()
        .text_color(rgb(if enabled { ACCENT } else { MUTED }))
        .id("load-resistance-apply")
        .role(gpui::accesskit::Role::Button)
        .aria_label(if enabled {
            "Apply load resistance"
        } else {
            "Apply load resistance, unavailable while simulation is running"
        })
        .aria_description("Validate and apply the load resistance in ohms.")
        .when(enabled, |button| {
            button
                .tab_index(LOAD_RESISTANCE_APPLY_TAB_INDEX)
                .track_focus(&apply_focus)
                .focus_visible(|style| style.border_2().border_color(rgb(ACCENT)))
                .on_click(cx.listener(|this, _, _, cx| this.apply_load_resistance(cx)))
        })
        .child("Apply");
    let row = div()
        .flex()
        .w_full()
        .items_center()
        .gap_2()
        .child(input)
        .child(div().text_sm().text_color(rgb(MUTED)).child("Ω"))
        .child(apply);
    let mut editor = div()
        .flex()
        .w_full()
        .min_w(px(0.0))
        .flex_col()
        .gap_1()
        .child(div().text_xs().text_color(rgb(MUTED)).child("Resistance"))
        .child(row);
    if let Some(error) = error {
        editor = editor.child(
            div()
                .text_xs()
                .text_color(rgb(ORANGE))
                .child(error.to_owned()),
        );
    }
    editor.into_any_element()
}

fn properties_scroll_controls(
    cx: &mut Context<Workbench>,
    scroll_handle: &ScrollHandle,
    focus: [FocusHandle; 2],
) -> AnyElement {
    let offset = scroll_handle.offset().y;
    let max_offset = scroll_handle.max_offset().y;
    div()
        .flex()
        .items_center()
        .gap(px(4.0))
        .child(div().text_xs().text_color(rgb(MUTED)).child("Scroll"))
        .child(properties_scroll_button(
            cx,
            PropertiesScrollDirection::Up,
            properties_scroll_can_step(offset, max_offset, PropertiesScrollDirection::Up),
            focus[0].clone(),
        ))
        .child(properties_scroll_button(
            cx,
            PropertiesScrollDirection::Down,
            properties_scroll_can_step(offset, max_offset, PropertiesScrollDirection::Down),
            focus[1].clone(),
        ))
        .into_any_element()
}

fn properties_scroll_button(
    cx: &mut Context<Workbench>,
    direction: PropertiesScrollDirection,
    can_scroll: bool,
    focus: FocusHandle,
) -> AnyElement {
    let accessible_name = direction.accessible_name();
    div()
        .w(px(PROPERTIES_SCROLL_CONTROL_SIZE_PX))
        .h(px(PROPERTIES_SCROLL_CONTROL_SIZE_PX))
        .flex()
        .items_center()
        .justify_center()
        .bg(rgb(PANEL_ALT))
        .border_1()
        .border_color(rgb(if can_scroll { BORDER } else { PANEL_ALT }))
        .rounded_md()
        .text_xs()
        .text_color(rgb(if can_scroll { ACCENT } else { DIM }))
        .id(match direction {
            PropertiesScrollDirection::Up => "properties-scroll-up",
            PropertiesScrollDirection::Down => "properties-scroll-down",
        })
        .tab_index(direction.tab_index())
        .tab_stop(can_scroll)
        .track_focus(&focus)
        .focus_visible(|style| style.border_2().border_color(rgb(ACCENT)))
        .role(gpui::accesskit::Role::Button)
        .aria_label(simulation_action_accessible_name(
            accessible_name,
            !can_scroll,
        ))
        .aria_description(format!(
            "Scroll the Properties panel by up to {PROPERTIES_SCROLL_STEP_PX:.0} pixels. This changes only the inspector scroll position, not the selected component, saved route, simulation results, or viewport camera."
        ))
        .a11y_synthetic_children(move |builder| {
            set_simulation_action_accessibility_disabled(builder.parent_node(), !can_scroll);
        })
        .on_click(cx.listener(move |this, _, _, cx| {
            this.scroll_properties_by(direction, cx);
        }))
        .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
            match properties_scroll_key_action(
                &event.keystroke.key,
                event.keystroke.modifiers.shift,
            ) {
                PropertiesScrollKeyAction::Activate => {
                    this.scroll_properties_by(direction, cx);
                    window.prevent_default();
                }
                PropertiesScrollKeyAction::FocusPrevious => {
                    if let Some(target) = this.properties_focus_target_after_tab(
                        match direction {
                            PropertiesScrollDirection::Up => PropertiesFocusTarget::Up,
                            PropertiesScrollDirection::Down => PropertiesFocusTarget::Down,
                        },
                        true,
                    ) {
                        this.focus_properties_target(target, window, cx);
                    }
                    window.prevent_default();
                }
                PropertiesScrollKeyAction::FocusNext => {
                    if let Some(target) = this.properties_focus_target_after_tab(
                        match direction {
                            PropertiesScrollDirection::Up => PropertiesFocusTarget::Up,
                            PropertiesScrollDirection::Down => PropertiesFocusTarget::Down,
                        },
                        false,
                    ) {
                        this.focus_properties_target(target, window, cx);
                    }
                    window.prevent_default();
                }
                PropertiesScrollKeyAction::None => {}
            }
        }))
        .child(direction.glyph())
        .into_any_element()
}

fn saved_route_point_summary_element(summary: &SavedRoutePointSummary) -> AnyElement {
    let [location, coordinates] = saved_route_point_summary_lines(summary);
    div()
        .w_full()
        .min_w(px(0.0))
        .flex()
        .flex_col()
        .gap(px(1.0))
        .px_2()
        .py_1()
        .bg(rgb(0x163038))
        .border_1()
        .border_color(rgb(ACCENT))
        .rounded_md()
        .text_xs()
        .id("inspector-saved-route-point")
        .role(gpui::accesskit::Role::Status)
        .aria_label(location.clone())
        .aria_description(saved_route_point_summary_accessible_description(summary))
        .child(div().text_color(rgb(ACCENT)).child(location))
        .child(div().text_color(rgb(TEXT)).child(coordinates))
        .child(
            div()
                .text_color(rgb(MUTED))
                .child(ROUTE_OVERLAP_SELECTION_HINT),
        )
        .into_any_element()
}

fn route_measurement_notice_element(
    notice: &RouteMeasurementNotice,
    summary: &SavedRoutePointSummary,
    scroll_target: WireInspectorScrollTarget,
) -> AnyElement {
    let source_number = summary.point_index + 1;
    let role_name = summary.role.title();
    let measurement_description = match &notice.outcome {
        RouteMeasurementOutcome::Measured {
            chord_distance,
            centerline_distance,
            ..
        } => full_precision_route_measurement_description(
            chord_distance.get(),
            centerline_distance.get(),
        ),
        RouteMeasurementOutcome::InvalidTarget { message, .. }
        | RouteMeasurementOutcome::Unavailable { message, .. } => message.clone(),
    };
    let (color, label, first_line, second_line) = match &notice.outcome {
        RouteMeasurementOutcome::Measured {
            target_point_index,
            chord_distance,
            centerline_distance,
        } => {
            let target_number = target_point_index + 1;
            (
                GOOD,
                format!(
                    "{role_name} same-route measurement from P{source_number} to P{target_number}"
                ),
                format!(
                    "Chord distance (3D straight line): {}",
                    route_length_display(chord_distance.get())
                ),
                format!(
                    "Centerline path distance: {}",
                    route_length_display(centerline_distance.get())
                ),
            )
        }
        RouteMeasurementOutcome::InvalidTarget { input, message } => {
            let shown_input = if input.is_empty() {
                "empty".to_owned()
            } else {
                format!("“{input}”")
            };
            (
                ORANGE,
                format!("{role_name} same-route measurement from P{source_number} is unavailable"),
                format!("Target {shown_input} is invalid"),
                message.clone(),
            )
        }
        RouteMeasurementOutcome::Unavailable {
            target_point_index,
            message,
        } => (
            ORANGE,
            format!(
                "{role_name} same-route measurement from P{source_number} to P{} is unavailable",
                target_point_index + 1
            ),
            "No representable finite distance is available for this saved route.".to_owned(),
            message.clone(),
        ),
    };
    let reveal_target = scroll_target.clone();
    let first_line = div()
        .id("route-measurement-primary-result")
        .debug_selector(|| "route-measurement-primary-result".to_owned())
        .child(first_line);
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap_1()
        .p_1()
        .rounded_md()
        .border_1()
        .border_color(rgb(color))
        .text_xs()
        .text_color(rgb(color))
        .child(label.clone())
        .child(first_line)
        .child(second_line)
        .on_children_prepainted(move |children, _, _| {
            let Some(primary_result) = children.get(1) else {
                return;
            };
            reveal_target.remember_editor_bounds(*primary_result);
        })
        .id("route-measurement-status")
        .debug_selector(|| "route-measurement-status".to_owned())
        .role(gpui::accesskit::Role::Status)
        .aria_label(label.clone())
        .aria_description(measurement_description)
        .a11y_synthetic_children(|builder| {
            set_polite_live_region(builder.parent_node());
        })
        .into_any_element()
}

fn full_precision_route_measurement_description(chord_m: f64, centerline_m: f64) -> String {
    format!(
        "Full-precision f64 SI values: 3D chord distance = {chord_m:.16e} m; centerline path distance = {centerline_m:.16e} m."
    )
}

fn side_panel(
    cx: &mut Context<Workbench>,
    title: &'static str,
    content: AnyElement,
    width: f32,
    scroll_handle: &ScrollHandle,
    scroll_controls: AnyElement,
    pinned_context: Option<AnyElement>,
) -> AnyElement {
    div()
        .w(px(width))
        .min_w(px(0.0))
        .min_h(px(0.0))
        .flex_none()
        .flex()
        .flex_col()
        .gap_3()
        .p_3()
        .bg(rgb(PANEL))
        .border_1()
        .border_color(rgb(BORDER))
        .rounded_md()
        .child(
            div()
                .flex_none()
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(MUTED))
                                .child(title.to_uppercase()),
                        )
                        .child(scroll_controls),
                )
                .children(pinned_context),
        )
        .child(
            div()
                .flex_1()
                .min_h(px(0.0))
                .id("inspector-scroll")
                .overflow_y_scroll()
                .track_scroll(scroll_handle)
                .on_scroll_wheel(cx.listener(|_, _, _, cx| cx.stop_propagation()))
                .child(content),
        )
        .into_any_element()
}

fn property_row(label: &'static str, value: String) -> AnyElement {
    div()
        .flex()
        .w_full()
        .min_w(px(0.0))
        .flex_col()
        .gap_1()
        .child(div().text_xs().text_color(rgb(MUTED)).child(label))
        .child(
            div()
                .w_full()
                .min_w(px(0.0))
                .text_sm()
                .text_color(rgb(TEXT))
                .child(value),
        )
        .into_any_element()
}

fn viewport_error_overlay(message: &str) -> AnyElement {
    div()
        .absolute()
        .left(px(16.0))
        .right(px(16.0))
        // Keep diagnostics below the wrapped viewport badge and above the
        // orientation/snap widget at the bottom.
        .top(px(56.0))
        .p_3()
        .bg(rgb(0x35241f))
        .border_1()
        .border_color(rgb(0x744532))
        .rounded_md()
        .text_xs()
        .text_color(rgb(ORANGE))
        .debug_selector(|| "viewport-error-overlay".into())
        .occlude()
        .child(format!("Viewport unavailable: {message}"))
        .into_any_element()
}

#[allow(unused_variables)]
#[allow(clippy::too_many_arguments)] // These are independent GPUI handles/state slots used by this panel.
fn viewport_panel(
    cx: &mut Context<Workbench>,
    scene: viewport::SharedViewport,
    viewport_error: Arc<std::sync::Mutex<Option<String>>>,
    viewport_fault: Arc<ViewportFaultInjector>,
    selected: Rc<Cell<DischargeRoleId>>,
    pending_role: Rc<Cell<Option<DischargeRoleId>>>,
    selected_point_index: Option<usize>,
    camera: Rc<Cell<viewport::CameraState>>,
    project_geometry: Option<ProjectGeometry>,
    pointer_state: Rc<RefCell<ViewportPointerState>>,
    pending_ui_update: Rc<Cell<bool>>,
    viewport_canvas_bounds: Rc<Cell<Option<viewport::CanvasBounds>>>,
    options: ViewportOptions,
) -> AnyElement {
    let metric_scale_overlay = project_geometry
        .as_ref()
        .and_then(|geometry| {
            let bounds = viewport_canvas_bounds.get()?;
            camera.get().metric_reference_scale(geometry, bounds)
        })
        .map(|scale| {
            let accessible_name = format!(
                "Reference scale: {} at the camera target plane. Perspective scale changes with depth.",
                scale.label
            );
            div()
                .absolute()
                .left(px(16.0))
                .bottom(px(16.0))
                .flex()
                .flex_col()
                .gap_1()
                .px_2()
                .py_1()
                .bg(rgb(0x17202a))
                .border_1()
                .border_color(rgb(BORDER))
                .rounded_md()
                .text_xs()
                .text_color(rgb(TEXT))
                .id("metric-reference-scale")
                .role(gpui::accesskit::Role::Group)
                .aria_label(accessible_name)
                .occlude()
                .child(
                    div()
                        .text_color(rgb(MUTED))
                        .child("REFERENCE SCALE · TARGET PLANE"),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(scale.label)
                        .child(
                            div()
                                .relative()
                                .w(px(scale.width_logical_px))
                                .h(px(7.0))
                                .child(
                                    div()
                                        .absolute()
                                        .left_0()
                                        .right_0()
                                        .top(px(3.0))
                                        .h(px(1.5))
                                        .bg(rgb(TEXT)),
                                )
                                .child(
                                    div()
                                        .absolute()
                                        .left_0()
                                        .top_0()
                                        .w(px(1.5))
                                        .h(px(7.0))
                                        .bg(rgb(TEXT)),
                                )
                                .child(
                                    div()
                                        .absolute()
                                        .right_0()
                                        .top_0()
                                        .w(px(1.5))
                                        .h(px(7.0))
                                        .bg(rgb(TEXT)),
                                ),
                        ),
                )
                .into_any_element()
        });

    let focus_point_index = selected_point_index.filter(|point_index| {
        project_geometry
            .as_ref()
            .and_then(|geometry| route_for_role(geometry, selected.get()))
            .is_some_and(|route| *point_index < route.points().len())
    });
    let error_slot = viewport_error.clone();
    let scene_slot = scene.clone();
    let selected_for_draw = selected.clone();
    let camera_for_draw = camera.clone();
    let geometry_for_draw = project_geometry.clone();
    let canvas_bounds_for_draw = viewport_canvas_bounds.clone();
    let canvas = gpu_canvas(move |gpu| {
        let bounds = gpu.bounds();
        canvas_bounds_for_draw.set(Some(viewport::CanvasBounds::new(
            bounds.origin.x.0,
            bounds.origin.y.0,
            bounds.size.width.0,
            bounds.size.height.0,
        )));
        let scale = gpu.scale_factor();
        let width = (bounds.size.width.0 * scale).round().max(1.0) as u32;
        let height = (bounds.size.height.0 * scale).round().max(1.0) as u32;
        #[cfg(debug_assertions)]
        if viewport_fault.should_hold_failure_visible() {
            return;
        }
        let mut slot = scene_slot.borrow_mut();
        if slot.is_none() {
            #[cfg(debug_assertions)]
            if viewport_fault.take_initialization_failure() {
                *error_slot.lock().unwrap() = Some(format!(
                    "Injected one-shot initialization failure at {width}×{height} px ({VIEWPORT_FAULT_ENV}=init-once)"
                ));
                return;
            }
            match viewport::Viewport::new(gpu, width, height) {
                Ok(viewport) => *slot = Some(viewport),
                Err(error) => {
                    *error_slot.lock().unwrap() = Some(format!(
                        "Viewport initialization failed at {width}×{height} px: {error:#}"
                    ));
                    return;
                }
            }
        }
        if let Some(viewport) = slot.as_mut() {
            #[cfg(debug_assertions)]
            if viewport_fault.take_draw_failure() {
                *error_slot.lock().unwrap() = Some(format!(
                    "Injected one-shot draw failure at {width}×{height} px ({VIEWPORT_FAULT_ENV}=draw-once)"
                ));
                return;
            }
            if let Err(error) = viewport.draw(
                gpu,
                width,
                height,
                selected_for_draw.get(),
                selected_point_index,
                camera_for_draw.get(),
                geometry_for_draw.as_ref(),
            ) {
                *error_slot.lock().unwrap() = Some(format!(
                    "Viewport draw failed at {width}×{height} px: {error:#}"
                ));
            } else {
                *error_slot.lock().unwrap() = None;
            }
        }
    })
    .size_full();

    let camera_for_input = camera.clone();
    let selected_for_pick = selected.clone();
    let pending_role_for_pick = pending_role.clone();
    let geometry_for_pick = project_geometry.clone();
    let canvas_bounds_for_pick = viewport_canvas_bounds.clone();
    let error_for_pick = viewport_error.clone();
    let pending_ui_update_for_input = pending_ui_update.clone();
    let pointer_state_for_input = pointer_state.clone();
    let release_target_is_viewport_for_input = Rc::new(Cell::new(None));
    let release_target_for_hitbox = release_target_is_viewport_for_input.clone();
    let viewport_release_hitbox = gpui::canvas(
        |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
        move |_bounds, viewport_hitbox, window, _| {
            let target_for_event = release_target_for_hitbox.clone();
            window.on_mouse_event(move |event: &MouseUpEvent, phase, window, _| {
                if phase == DispatchPhase::Capture && event.button == MouseButton::Left {
                    // Capture runs before surface_input delivers PointerUp. This hitbox is
                    // inserted beneath the viewport controls; an occluding control makes
                    // it un-hovered at release without disturbing drag ownership.
                    target_for_event
                        .set(Some(viewport_hitbox.is_hovered_at(event.position, window)));
                }
            });
        },
    )
    .absolute()
    .size_full();
    let release_target_for_input = release_target_is_viewport_for_input.clone();
    let camera_for_reset = camera.clone();
    let geometry_for_reset = project_geometry.clone();
    let camera_for_fit = camera.clone();
    let camera_for_gizmo = camera.clone();
    let focus_point_focus_for_click = options.focus_point_focus.clone();
    let focus_point_button = focus_point_index.map(|point_index| {
        div()
            .px_2()
            .py_1()
            .bg(rgb(0x17202a))
            .border_1()
            .border_color(rgb(BORDER))
            .rounded_md()
            .text_xs()
            .text_color(rgb(ACCENT))
            .id("route-point-focus")
            .tab_index(ROUTE_POINT_FOCUS_BUTTON_TAB_INDEX)
            .track_focus(&options.focus_point_focus)
            .focus_visible(|style| style.border_2().border_color(rgb(ACCENT)))
            .role(gpui::accesskit::Role::Button)
            .aria_label(format!("Focus selected route point P{}", point_index + 1))
            .aria_description(format!(
                "Center the 3D viewport on saved route point P{}. Camera orientation and zoom stay unchanged; design geometry and simulation results are not modified.",
                point_index + 1
            ))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.focus_selected_route_point(cx);
                // Focusing the camera notifies the workbench and rebuilds this overlay.
                // Restore this tracked handle after the update so keyboard activation
                // keeps a stable focus ring and the next Tab follows the declared order.
                window.focus(&focus_point_focus_for_click, cx);
            }))
            .on_key_down(cx.listener(|_, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "tab" {
                    if event.keystroke.modifiers.shift {
                        window.focus_prev(cx);
                    } else {
                        window.focus_next(cx);
                    }
                    window.prevent_default();
                }
            }))
            .child("Focus point")
            .into_any_element()
    });
    #[cfg(debug_assertions)]
    let scene_for_frame_diagnostics = scene.clone();
    // GPUI exposes element focus-out, but no reliable window-deactivation/capture-cancel event
    // here. If the OS cancels a drag without PointerUp, diagnostics can remain active until the
    // next viewport interaction; pointer-up outside the surface is handled by gpui_interop.
    let canvas = surface_input(canvas, move |input| {
        if !viewport_surface_input_allowed(error_for_pick.lock().unwrap().is_some()) {
            pointer_state_for_input.borrow_mut().cancel_all();
            #[cfg(debug_assertions)]
            if let Some(viewport) = scene_for_frame_diagnostics.borrow_mut().as_mut() {
                viewport.end_frame_diagnostics_interaction();
            }
            return;
        }

        match input.event {
            SurfaceEvent::PointerDown {
                position, button, ..
            } => {
                #[cfg(debug_assertions)]
                if let Some(viewport) = scene_for_frame_diagnostics.borrow_mut().as_mut() {
                    viewport.begin_frame_diagnostics_interaction();
                }
                if let Some(position) = logical_surface_point(input, position) {
                    if button == SurfaceButton::Left {
                        release_target_for_input.set(None);
                    }
                    pointer_state_for_input
                        .borrow_mut()
                        .pointer_down(button, position);
                }
            }
            SurfaceEvent::PointerMove {
                position, pressed, ..
            } => {
                if pressed == Some(SurfaceButton::Left) {
                    if let Some(position) = logical_surface_point(input, position) {
                        if let Some(motion) = pointer_state_for_input
                            .borrow_mut()
                            .pointer_move(pressed, position)
                        {
                            apply_pointer_motion(
                                &camera_for_input,
                                motion,
                                &pending_ui_update_for_input,
                            );
                        }
                    }
                }
            }
            SurfaceEvent::PointerUp {
                position, button, ..
            } => {
                #[cfg(debug_assertions)]
                if let Some(viewport) = scene_for_frame_diagnostics.borrow_mut().as_mut() {
                    viewport.end_frame_diagnostics_interaction();
                }
                let Some(position) = logical_surface_point(input, position) else {
                    pointer_state_for_input.borrow_mut().cancel(button);
                    return;
                };
                let release = pointer_state_for_input
                    .borrow_mut()
                    .pointer_up(button, position);
                let release_over_viewport = if button == SurfaceButton::Left {
                    viewport_pick_allowed_at_release_target(release_target_for_input.replace(None))
                } else {
                    false
                };
                apply_viewport_release_motion(
                    &camera_for_input,
                    release,
                    &pending_ui_update_for_input,
                );
                if release_over_viewport {
                    if let Some((local_x, local_y)) = release.click_position {
                        let viewport_error_present = error_for_pick.lock().unwrap().is_some();
                        let picked = pick_role_if_viewport_ready(viewport_error_present, || {
                            let bounds = canvas_bounds_for_pick.get()?;
                            let (window_x, window_y) =
                                bounds.window_point_from_local(local_x, local_y)?;
                            if let Some(geometry) = geometry_for_pick.as_ref() {
                                viewport::pick_route_role_at_window_point(
                                    camera_for_input.get(),
                                    bounds,
                                    window_x,
                                    window_y,
                                    geometry,
                                    selected_for_pick.get(),
                                )
                            } else {
                                viewport::pick_role_at_window_point(
                                    camera_for_input.get(),
                                    bounds,
                                    window_x,
                                    window_y,
                                    selected_for_pick.get(),
                                )
                            }
                        });
                        apply_viewport_pick(
                            &selected_for_pick,
                            picked,
                            &pending_ui_update_for_input,
                            &pending_role_for_pick,
                        );
                    }
                }
            }
            SurfaceEvent::Scroll { delta, .. } => {
                let delta_y = match delta {
                    SurfaceScroll::Lines { y, .. } => y,
                    SurfaceScroll::Pixels { y, .. } => y / input.scale / 40.0,
                };
                apply_viewport_zoom(&camera_for_input, delta_y, &pending_ui_update_for_input);
            }
            SurfaceEvent::PointerEnter { .. } | SurfaceEvent::PointerLeave { .. } => {}
        }
    })
    .into_any_element();

    // GPUI's drag continuation only starts for a left-button gesture. Register
    // a window-level move listener so middle/right pan continues on every
    // pointer move, including outside the canvas and over its occluding controls.
    let pan_state_for_window = pointer_state.clone();
    let pan_camera_for_window = camera.clone();
    let pan_bounds_for_window = viewport_canvas_bounds.clone();
    let pending_ui_update_for_window = pending_ui_update.clone();
    let workbench_for_viewport_update: WeakEntity<Workbench> = cx.weak_entity();
    let pan_event_bridge = gpui::canvas(
        |_, _, _| (),
        move |_, _, window, _| {
            let pointer_state = pan_state_for_window.clone();
            let camera = pan_camera_for_window.clone();
            let bounds = pan_bounds_for_window.clone();
            let pending_ui_update = pending_ui_update_for_window.clone();
            let workbench = workbench_for_viewport_update.clone();
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, _window, app| {
                match phase {
                    DispatchPhase::Capture => {
                        let motion = pan_motion_from_window_move(
                            &pointer_state,
                            bounds.get(),
                            event.pressed_button,
                            (event.position.x.0, event.position.y.0),
                        );
                        if let Some(motion) = motion {
                            apply_pointer_motion(&camera, motion, &pending_ui_update);
                        }
                    }
                    DispatchPhase::Bubble => {
                        // SurfaceInput forwards left-drag orbit during capture, and the
                        // middle/right pan bridge above can move outside the viewport. The
                        // window bubble runs after all capture handlers, so both paths flush
                        // only after their shared camera state has changed.
                        flush_viewport_ui_update(&pending_ui_update, || {
                            let _ = workbench.update(app, |_, cx| cx.notify());
                        });
                    }
                }
            });
            let pending_ui_update = pending_ui_update_for_window.clone();
            let workbench = workbench_for_viewport_update.clone();
            window.on_mouse_event(move |_: &MouseUpEvent, phase, _window, app| {
                if phase == DispatchPhase::Bubble {
                    // SurfaceInput reports selection and final orbit/pan deltas during
                    // Capture, including releases outside the viewport hitbox. Run this
                    // public window listener after all captures and cover every button.
                    flush_viewport_ui_update(&pending_ui_update, || {
                        let _ = workbench.update(app, |_, cx| cx.notify());
                    });
                }
            });
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .right_0()
    .bottom_0();

    let viewport = div()
        .relative()
        .flex_1()
        .min_w(px(options.min_width))
        .min_h(px(0.0))
        .overflow_hidden()
        .bg(rgb(0x0b121a))
        .border_1()
        .border_color(rgb(BORDER))
        .rounded_md()
        .on_scroll_wheel(cx.listener({
            let pending_ui_update = pending_ui_update.clone();
            move |_, _: &ScrollWheelEvent, _, cx| {
                // The SurfaceInput child's wheel handler has updated camera state before
                // this parent bubble listener runs.
                flush_viewport_ui_update(&pending_ui_update, || cx.notify());
            }
        }))
        .child(viewport_release_hitbox)
        .child(canvas)
        .child(pan_event_bridge);

    let viewport = viewport.when_some(metric_scale_overlay, |viewport, overlay| {
        viewport.child(overlay)
    });

    let error = viewport_error
        .lock()
        .unwrap()
        .clone()
        .map(|message| viewport_error_overlay(&message));

    let viewport = viewport
        .child(
            div()
                .absolute()
                .top(px(12.0))
                .left(px(12.0))
                // Reserve the Fit/Reset group at the upper right. The route
                // disclaimer can wrap here instead of running beneath controls.
                .right(px(if focus_point_button.is_some() {
                    250.0
                } else {
                    176.0
                }))
                .max_w(px(500.0))
                .px_2()
                .py_1()
                .bg(rgb(0x17202a))
                .border_1()
                .border_color(rgb(BORDER))
                .rounded_md()
                .text_xs()
                .text_color(rgb(ACCENT))
                .occlude()
                .child(if project_geometry.is_some() {
                    ROUTE_ONLY_VIEWPORT_BADGE
                } else if options.compact {
                    "3D PREVIEW · NOT TO SCALE"
                } else {
                    "3D LAYOUT PREVIEW · NOT TO SCALE · NO FIELD DATA"
                }),
        )
        .child(
            div()
                .absolute()
                .bottom(px(viewport_gesture_hint_bottom_px(
                    project_geometry.is_some(),
                )))
                .left(px(12.0))
                .px_2()
                .py_1()
                .bg(rgb(0x17202a))
                .border_1()
                .border_color(rgb(BORDER))
                .rounded_md()
                .text_xs()
                .text_color(rgb(MUTED))
                .occlude()
                .child(if options.compact {
                    "Click: select · drag: orbit"
                } else {
                    "Click: select · left drag: orbit · middle/right drag: pan · wheel: zoom"
                }),
        )
        .child(
            div()
                .absolute()
                .top(px(12.0))
                .right(px(12.0))
                .flex()
                .gap_2()
                .occlude()
                .child(
                    div()
                        .px_2()
                        .py_1()
                        .bg(rgb(0x17202a))
                        .border_1()
                        .border_color(rgb(BORDER))
                        .rounded_md()
                        .text_xs()
                        .text_color(rgb(ACCENT))
                        .id("fit-camera")
                        .tab_index(11)
                        .track_focus(&options.fit_focus)
                        .focus_visible(|style| style.border_2().border_color(rgb(ACCENT)))
                        .role(gpui::accesskit::Role::Button)
                        .aria_label("Fit scene to viewport")
                        .on_click(cx.listener(move |_, _, _, cx| {
                            let mut view_camera = camera_for_fit.get();
                            view_camera.fit_scene();
                            camera_for_fit.set(view_camera);
                            cx.notify();
                        }))
                        .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                            if event.keystroke.key == "tab" {
                                if event.keystroke.modifiers.shift {
                                    if let Some(target) = this.properties_focus_target_after_tab(
                                        PropertiesFocusTarget::Fit,
                                        true,
                                    ) {
                                        this.focus_properties_target(target, window, cx);
                                    }
                                } else {
                                    window.focus_next(cx);
                                }
                                window.prevent_default();
                            }
                        }))
                        .child("Fit scene"),
                )
                .child(
                    div()
                        .px_2()
                        .py_1()
                        .bg(rgb(0x17202a))
                        .border_1()
                        .border_color(rgb(BORDER))
                        .rounded_md()
                        .text_xs()
                        .text_color(rgb(ACCENT))
                        .id("reset-camera")
                        .tab_index(12)
                        .track_focus(&options.reset_focus)
                        .focus_visible(|style| style.border_2().border_color(rgb(ACCENT)))
                        .role(gpui::accesskit::Role::Button)
                        .aria_label("Reset camera to default view")
                        .on_click(cx.listener(move |_, _, _, cx| {
                            camera_for_reset.set(
                                geometry_for_reset
                                    .as_ref()
                                    .and_then(|geometry| {
                                        viewport::CameraState::for_project_geometry(geometry).ok()
                                    })
                                    .unwrap_or_default(),
                            );
                            cx.notify();
                        }))
                        .on_key_down(cx.listener(move |_, event: &KeyDownEvent, window, cx| {
                            if event.keystroke.key == "tab" {
                                if event.keystroke.modifiers.shift {
                                    window.focus_prev(cx);
                                } else {
                                    window.focus_next(cx);
                                }
                                window.prevent_default();
                            }
                        }))
                        .child("Reset view"),
                )
                .children(focus_point_button),
        )
        .child(view_gizmo(
            cx,
            camera_for_gizmo,
            options.view_controls_expanded,
            options.view_controls_toggle_focus.clone(),
            options.gizmo_focus.clone(),
        ))
        .children(error);

    div()
        .flex_1()
        .min_w(px(0.0))
        .min_h(px(0.0))
        .flex()
        .flex_col()
        .gap_2()
        .child(
            div()
                .h(px(34.0))
                .flex_none()
                .flex()
                .items_center()
                .justify_between()
                .px_2()
                .child(
                    div()
                        .text_sm()
                        .text_color(rgb(TEXT))
                        .child(if options.compact {
                            "3D preview"
                        } else {
                            "Circuit layout"
                        }),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(MUTED))
                        .child(viewport_header_scale_label(
                            project_geometry.is_some(),
                            options.compact,
                        )),
                ),
        )
        .child(viewport)
        .into_any_element()
}

fn view_controls_toggle(
    cx: &mut Context<Workbench>,
    focus: FocusHandle,
    expanded: bool,
) -> AnyElement {
    let accessible_name = if expanded {
        "Collapse camera view controls"
    } else {
        "Show camera view controls"
    };
    let accessible_description = if expanded {
        "Hides the camera axes and six axis snap buttons."
    } else {
        "Shows the camera axes and six axis snap buttons."
    };
    let label = if expanded { "Hide" } else { "View controls" };
    let width = if expanded {
        36.0
    } else {
        viewport::VIEW_CONTROLS_TOGGLE_WIDTH_PX
    };
    let height = if expanded {
        20.0
    } else {
        viewport::VIEW_CONTROLS_TOGGLE_HEIGHT_PX
    };
    let is_expanded = expanded;

    div()
        .absolute()
        .when(expanded, |button| button.top(px(2.0)).right(px(6.0)))
        .when(!expanded, |button| {
            button
                .bottom(px(viewport::VIEW_GIZMO_MARGIN_PX))
                .right(px(viewport::VIEW_GIZMO_MARGIN_PX))
        })
        .w(px(width))
        .h(px(height))
        .flex()
        .items_center()
        .justify_center()
        .bg(rgb(0x17202a))
        .border_1()
        .border_color(rgb(BORDER))
        .rounded_md()
        .text_xs()
        .text_color(rgb(ACCENT))
        .id("toggle-view-controls")
        .tab_index(VIEW_CONTROLS_TOGGLE_TAB_INDEX)
        .track_focus(&focus)
        .focus_visible(|style| style.border_2().border_color(rgb(ACCENT)))
        .role(gpui::accesskit::Role::Button)
        .aria_label(accessible_name)
        .aria_description(accessible_description)
        .aria_expanded(expanded)
        .occlude()
        .on_click(cx.listener(move |this, _, _, cx| {
            this.view_controls_expanded = !is_expanded;
            cx.notify();
        }))
        .on_key_down(cx.listener(|_, event: &KeyDownEvent, window, cx| {
            if event.keystroke.key == "tab" {
                if event.keystroke.modifiers.shift {
                    window.focus_prev(cx);
                } else {
                    window.focus_next(cx);
                }
                window.prevent_default();
            }
        }))
        .child(label)
        .into_any_element()
}

fn view_gizmo(
    cx: &mut Context<Workbench>,
    camera: Rc<Cell<viewport::CameraState>>,
    expanded: bool,
    toggle_focus: FocusHandle,
    focus_handles: [FocusHandle; 6],
) -> AnyElement {
    if !expanded {
        return view_controls_toggle(cx, toggle_focus, false);
    }

    let indicators = camera.get().orientation_indicators();
    let toggle = view_controls_toggle(cx, toggle_focus, true);
    let (center_x, center_y) = viewport::VIEW_GIZMO_TRIAD_CENTER_PX;
    let triad_stems = canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let origin = point(
                bounds.origin.x + px(center_x),
                bounds.origin.y + px(center_y),
            );
            for indicator in indicators {
                let side = indicator.side;
                let (x, y) = (indicator.x, indicator.y);
                if indicator.depth_cue.is_some() {
                    continue;
                }
                let length = x.hypot(y);
                let direction = (x / length, y / length);
                let perpendicular = (-direction.1, direction.0);
                let endpoint = (x, y);
                let arrow_length = 5.0_f32.min(length * 0.55);
                let arrow_base = (
                    endpoint.0 - direction.0 * arrow_length,
                    endpoint.1 - direction.1 * arrow_length,
                );

                // A two-pixel quadrilateral reaches from the visible origin to
                // the arrowhead base; all geometry stays in fixed widget pixels.
                let stem_half_width = 1.2;
                let stem_points = [
                    (
                        0.0 + perpendicular.0 * stem_half_width,
                        0.0 + perpendicular.1 * stem_half_width,
                    ),
                    (
                        arrow_base.0 + perpendicular.0 * stem_half_width,
                        arrow_base.1 + perpendicular.1 * stem_half_width,
                    ),
                    (
                        arrow_base.0 - perpendicular.0 * stem_half_width,
                        arrow_base.1 - perpendicular.1 * stem_half_width,
                    ),
                    (
                        0.0 - perpendicular.0 * stem_half_width,
                        0.0 - perpendicular.1 * stem_half_width,
                    ),
                ];
                let stem_points =
                    stem_points.map(|(dx, dy)| point(origin.x + px(dx), origin.y + px(dy)));
                window.paint_path(filled_polygon(&stem_points), rgb(side.axis_color()));

                // A triangular arrowhead marks the projected positive direction.
                let arrow_half_width = 3.2;
                let arrow_points = [
                    endpoint,
                    (
                        arrow_base.0 + perpendicular.0 * arrow_half_width,
                        arrow_base.1 + perpendicular.1 * arrow_half_width,
                    ),
                    (
                        arrow_base.0 - perpendicular.0 * arrow_half_width,
                        arrow_base.1 - perpendicular.1 * arrow_half_width,
                    ),
                ]
                .map(|(dx, dy)| point(origin.x + px(dx), origin.y + px(dy)));
                window.paint_path(filled_polygon(&arrow_points), rgb(side.axis_color()));
            }
        },
    )
    .absolute()
    .left(px(0.0))
    .top(px(0.0))
    .w_full()
    .h_full();
    let depth_cue_element = indicators.iter().find_map(|indicator| {
        let cue = indicator.depth_cue?;
        let diameter = viewport::VIEW_GIZMO_DEPTH_CUE_DIAMETER_PX;
        let marker = div()
            .absolute()
            .left(px(center_x - diameter * 0.5))
            .top(px(center_y - diameter * 0.5))
            .w(px(diameter))
            .h(px(diameter))
            .rounded_full();
        let marker = match cue {
            viewport::AxisDepthCue::TowardCamera => marker
                .bg(rgb(indicator.side.axis_color()))
                .border_1()
                .border_color(rgb(0x0c1118)),
            viewport::AxisDepthCue::AwayFromCamera => marker
                .bg(rgb(0x17202a))
                .border_2()
                .border_color(rgb(indicator.side.axis_color())),
        };
        Some(marker.id("orientation-depth-cue").into_any_element())
    });

    let legend = [
        viewport::AxisSide::PositiveX,
        viewport::AxisSide::PositiveY,
        viewport::AxisSide::PositiveZ,
    ]
    .into_iter()
    .enumerate()
    .map(|(index, side)| {
        let (legend_x, legend_y) = viewport::VIEW_GIZMO_LEGEND_ORIGIN_PX;
        div()
            .absolute()
            .left(px(legend_x))
            .top(px(
                legend_y + index as f32 * viewport::VIEW_GIZMO_LEGEND_ROW_PITCH_PX
            ))
            .w(px(44.0))
            .h(px(12.0))
            .flex()
            .items_center()
            .gap_1()
            .text_xs()
            .text_color(rgb(side.axis_color()))
            .child(
                div()
                    .w(px(6.0))
                    .h(px(6.0))
                    .bg(rgb(side.axis_color()))
                    .rounded_md(),
            )
            .child(side.label())
            .into_any_element()
    });

    let snap_buttons = viewport::AxisSide::ALL
        .into_iter()
        .enumerate()
        .map(|(index, side)| {
            let camera_for_click = camera.clone();
            let focus = focus_handles[index].clone();
            let (column, row) = side.control_grid();
            let (origin_x, origin_y) = viewport::VIEW_SNAP_CONTROL_ORIGIN_PX;
            let (pitch_x, pitch_y) = viewport::VIEW_SNAP_CONTROL_PITCH_PX;
            let (button_width, button_height) = viewport::VIEW_SNAP_CONTROL_SIZE_PX;
            div()
                .absolute()
                .left(px(origin_x + column as f32 * pitch_x))
                .top(px(origin_y + row as f32 * pitch_y))
                .w(px(button_width))
                .h(px(button_height))
                .flex()
                .items_center()
                .justify_center()
                .bg(rgb(0x111923))
                .border_1()
                .border_color(rgb(side.axis_color()))
                .rounded_md()
                .text_xs()
                .text_color(rgb(side.axis_color()))
                .id(format!("view-snap-{}", index))
                .tab_index(index as isize + VIEW_SNAP_FIRST_TAB_INDEX)
                .track_focus(&focus)
                .focus_visible(|style| style.border_2().border_color(rgb(TEXT)))
                .role(gpui::accesskit::Role::Button)
                .aria_label(side.accessible_name())
                .aria_description(
                    "Snaps the view to this axis side. This is a view control, not a physical scale or project coordinate frame.",
                )
                .on_click(cx.listener(move |_, _, _, cx| {
                    let mut view_camera = camera_for_click.get();
                    view_camera.snap_to_axis(side);
                    camera_for_click.set(view_camera);
                    cx.notify();
                }))
                .on_key_down(cx.listener(move |_, event: &KeyDownEvent, window, cx| {
                    if event.keystroke.key == "tab" {
                        if event.keystroke.modifiers.shift {
                            window.focus_prev(cx);
                        } else {
                            window.focus_next(cx);
                        }
                        window.prevent_default();
                    }
                }))
                .child(side.label())
                .into_any_element()
        });

    div()
        .absolute()
        .bottom(px(viewport::VIEW_GIZMO_MARGIN_PX))
        .right(px(viewport::VIEW_GIZMO_MARGIN_PX))
        .w(px(viewport::VIEW_GIZMO_WIDTH_PX))
        .h(px(viewport::VIEW_GIZMO_HEIGHT_PX))
        .bg(rgb(0x17202a))
        .border_1()
        .border_color(rgb(BORDER))
        .rounded_md()
        .occlude()
        .child(
            div()
                .absolute()
                .left(px(8.0))
                .top(px(3.0))
                .text_xs()
                .text_color(rgb(MUTED))
                .child("VIEW"),
        )
        .child(toggle)
        .child(
            div()
                .absolute()
                .left(px(viewport::VIEW_GIZMO_CAMERA_HEADING_ORIGIN_PX.0))
                .top(px(viewport::VIEW_GIZMO_CAMERA_HEADING_ORIGIN_PX.1))
                .w(px(viewport::VIEW_GIZMO_CAMERA_HEADING_WIDTH_PX))
                .text_xs()
                .text_color(rgb(MUTED))
                .child("CAMERA AXES"),
        )
        .child(triad_stems)
        .children(depth_cue_element)
        .children(legend)
        // Draw the shared origin after the depth marker and all stems/arrows.
        .child(
            div()
                .absolute()
                .left(px(center_x - viewport::VIEW_GIZMO_ORIGIN_DIAMETER_PX * 0.5))
                .top(px(center_y - viewport::VIEW_GIZMO_ORIGIN_DIAMETER_PX * 0.5))
                .w(px(viewport::VIEW_GIZMO_ORIGIN_DIAMETER_PX))
                .h(px(viewport::VIEW_GIZMO_ORIGIN_DIAMETER_PX))
                .border_1()
                .border_color(rgb(TEXT))
                .rounded_full()
                .id("orientation-origin"),
        )
        .child(
            div()
                .absolute()
                .left(px(viewport::VIEW_GIZMO_SNAP_HEADING_ORIGIN_PX.0))
                .top(px(viewport::VIEW_GIZMO_SNAP_HEADING_ORIGIN_PX.1))
                .w(px(72.0))
                .text_xs()
                .text_color(rgb(MUTED))
                .child("SNAP VIEW"),
        )
        .children(snap_buttons)
        .into_any_element()
}

fn filled_polygon(points: &[gpui::Point<Pixels>]) -> Path<Pixels> {
    assert!(
        points.len() >= 3,
        "filled polygons need at least three points"
    );
    let mut path = Path::new(points[0]);
    for point in &points[1..] {
        path.line_to(*point);
    }
    path
}

const OPTIONAL_TOLERANCE_PLACEHOLDER: &str = "Optional";

fn tolerance_input_display(value: &str) -> &str {
    if value.is_empty() {
        OPTIONAL_TOLERANCE_PLACEHOLDER
    } else {
        value
    }
}

#[derive(Clone, Copy)]
enum ToleranceField {
    Absolute,
    Relative,
}

fn tolerance_field_tab_index(field: ToleranceField) -> isize {
    match field {
        ToleranceField::Absolute => 27,
        ToleranceField::Relative => 28,
    }
}

#[derive(Clone, Debug)]
struct PlotLine {
    label: String,
    color: u32,
    pattern: PlotLinePattern,
    values: Vec<f64>,
}

type CachedChartSampleIndices = Arc<[Option<usize>]>;
type WidthCachedChartSamples = Option<(u32, CachedChartSampleIndices)>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PlotChartKind {
    Current,
    Voltage,
    Temperature,
}

#[derive(Debug)]
struct PlotLineSampleCache {
    // Only the most recent width is retained. A resize invalidates this entry,
    // while repeated focus redraws at the same size reuse the envelope indices.
    last_width: Mutex<WidthCachedChartSamples>,
}

impl Default for PlotLineSampleCache {
    fn default() -> Self {
        Self {
            last_width: Mutex::new(None),
        }
    }
}

impl PlotLineSampleCache {
    fn indices_for(
        &self,
        times: &[f64],
        values: &[f64],
        range: PlotRange,
        width: f32,
    ) -> (CachedChartSampleIndices, bool) {
        let width_key = width.to_bits();
        let mut last_width = self
            .last_width
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some((cached_width, indices)) = &*last_width {
            if *cached_width == width_key {
                return (Arc::clone(indices), true);
            }
        }

        let indices: CachedChartSampleIndices =
            chart_sample_indices(times, values, range, width).into();
        *last_width = Some((width_key, Arc::clone(&indices)));
        (indices, false)
    }
}

#[derive(Debug)]
struct PlotChartData {
    lines: Vec<PlotLine>,
    range: Option<PlotRange>,
    sample_caches: Vec<PlotLineSampleCache>,
}

impl PlotChartData {
    fn new(reports: &[StepReport], lines: Vec<PlotLine>) -> Self {
        let range = PlotRange::from_reports(reports, &lines);
        let sample_caches = (0..lines.len())
            .map(|_| PlotLineSampleCache::default())
            .collect();
        Self {
            lines,
            range,
            sample_caches,
        }
    }
}

#[derive(Debug)]
struct ResultPlotData {
    times: Arc<[f64]>,
    current: PlotChartData,
    voltage: PlotChartData,
    temperature: PlotChartData,
}

impl ResultPlotData {
    fn from_reports(reports: &[StepReport], temperature_labels: [String; 2]) -> Self {
        let times: Arc<[f64]> = reports
            .iter()
            .map(|report| report.time.get())
            .collect::<Vec<_>>()
            .into();
        let current = PlotChartData::new(
            reports,
            vec![PlotLine {
                label: "Circuit current".to_owned(),
                color: ACCENT,
                pattern: PlotLinePattern::Solid,
                values: reports.iter().map(|report| report.current.get()).collect(),
            }],
        );
        let voltage = PlotChartData::new(
            reports,
            vec![
                PlotLine {
                    label: "Battery terminal".to_owned(),
                    color: BLUE,
                    pattern: PlotLinePattern::Solid,
                    values: reports
                        .iter()
                        .map(|report| report.battery_terminal_voltage.get())
                        .collect(),
                },
                PlotLine {
                    label: "Load".to_owned(),
                    color: PURPLE,
                    pattern: PlotLinePattern::Dashed,
                    values: reports
                        .iter()
                        .map(|report| report.load_voltage.get())
                        .collect(),
                },
            ],
        );
        let temperature = PlotChartData::new(
            reports,
            wire_temperature_plot_lines(reports, temperature_labels),
        );
        Self {
            times,
            current,
            voltage,
            temperature,
        }
    }

    fn chart(&self, kind: PlotChartKind) -> &PlotChartData {
        match kind {
            PlotChartKind::Current => &self.current,
            PlotChartKind::Voltage => &self.voltage,
            PlotChartKind::Temperature => &self.temperature,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PlotLinePattern {
    Solid,
    Dashed,
}

type ChartPoint = (f32, f32);
type ChartSegment = (ChartPoint, ChartPoint);

#[derive(Clone, Copy, Debug, PartialEq)]
struct PlotRange {
    min_time_s: f64,
    max_time_s: f64,
    min_value: f64,
    max_value: f64,
}

impl PlotRange {
    fn from_reports(reports: &[StepReport], lines: &[PlotLine]) -> Option<Self> {
        let first = reports.first()?;
        let last = reports.last()?;
        let mut min_value = f64::INFINITY;
        let mut max_value = f64::NEG_INFINITY;
        for line in lines {
            for value in &line.values {
                if value.is_finite() {
                    min_value = min_value.min(*value);
                    max_value = max_value.max(*value);
                }
            }
        }
        if !min_value.is_finite() || !max_value.is_finite() {
            return None;
        }
        let value_scale = min_value.abs().max(max_value.abs()).max(1.0);
        if (max_value - min_value).abs() <= value_scale * 1.0e-4 {
            let pad = value_scale * 0.05;
            min_value -= pad;
            max_value += pad;
        } else {
            let pad = (max_value - min_value) * 0.05;
            min_value -= pad;
            max_value += pad;
        }
        let mut min_time_s = first.time.get();
        let mut max_time_s = last.time.get();
        if !min_time_s.is_finite() || !max_time_s.is_finite() || min_time_s > max_time_s {
            return None;
        }
        if min_time_s == max_time_s {
            min_time_s -= 0.5;
            max_time_s += 0.5;
        }
        Some(Self {
            min_time_s,
            max_time_s,
            min_value,
            max_value,
        })
    }

    fn map(self, time_s: f64, value: f64, width: f32, height: f32) -> Option<(f32, f32)> {
        if !time_s.is_finite() || !value.is_finite() || width <= 0.0 || height <= 0.0 {
            return None;
        }
        let x_fraction = (time_s - self.min_time_s) / (self.max_time_s - self.min_time_s);
        let y_fraction = (value - self.min_value) / (self.max_value - self.min_value);
        Some((
            (x_fraction as f32) * width,
            (1.0 - y_fraction as f32) * height,
        ))
    }
}

fn axis_ticks(minimum: f64, maximum: f64, intervals: usize) -> Vec<f64> {
    if !minimum.is_finite() || !maximum.is_finite() || maximum <= minimum || intervals == 0 {
        return Vec::new();
    }
    (0..=intervals)
        .map(|index| {
            let fraction = index as f64 / intervals as f64;
            minimum + (maximum - minimum) * fraction
        })
        .collect()
}

fn format_axis_tick(value: f64) -> String {
    if !value.is_finite() {
        return "—".to_owned();
    }
    if value.abs() >= 10_000.0 || (value != 0.0 && value.abs() < 0.01) {
        return format!("{value:.1e}");
    }
    let mut label = format!("{value:.2}");
    while label.ends_with('0') {
        label.pop();
    }
    if label.ends_with('.') {
        label.pop();
    }
    if label == "-0" {
        "0".to_owned()
    } else {
        label
    }
}

fn format_axis_ticks(values: &[f64]) -> Vec<String> {
    let format = axis_tick_format(values);
    values
        .iter()
        .copied()
        .map(|value| format_axis_value(value, format))
        .collect()
}

#[derive(Clone, Copy)]
enum AxisTickFormat {
    Compact,
    Precision(usize),
    RoundTripScientific,
}

fn axis_tick_format(values: &[f64]) -> AxisTickFormat {
    let labels: Vec<_> = values.iter().copied().map(format_axis_tick).collect();
    if axis_tick_labels_are_unique(&labels) {
        return AxisTickFormat::Compact;
    }

    // Keep the familiar compact labels when they are already distinguishable.
    // If rounding hides a real difference, increase the precision for the whole
    // axis so tick labels continue to use a consistent scale.
    for precision in 2..=15 {
        let labels: Vec<_> = values
            .iter()
            .copied()
            .map(|value| format_axis_tick_with_precision(value, precision))
            .collect();
        if axis_tick_labels_are_unique(&labels) {
            return AxisTickFormat::Precision(precision);
        }
    }

    // Seventeen significant decimal digits distinguish finite f64 values. Use
    // scientific notation for this rare fallback to keep large magnitudes
    // readable even when their absolute decimal precision is very small.
    AxisTickFormat::RoundTripScientific
}

fn format_axis_value(value: f64, format: AxisTickFormat) -> String {
    match format {
        AxisTickFormat::Compact => format_axis_tick(value),
        AxisTickFormat::Precision(precision) => format_axis_tick_with_precision(value, precision),
        AxisTickFormat::RoundTripScientific => {
            if !value.is_finite() {
                "—".to_owned()
            } else if value == 0.0 {
                "0".to_owned()
            } else {
                format!("{value:.16e}")
            }
        }
    }
}

fn format_axis_range(minimum: f64, maximum: f64) -> String {
    let ticks = axis_ticks(minimum, maximum, 2);
    let format = axis_tick_format(&ticks);
    format!(
        "{}–{}",
        format_axis_value(minimum, format),
        format_axis_value(maximum, format)
    )
}

fn axis_tick_labels_are_unique(labels: &[String]) -> bool {
    labels
        .iter()
        .enumerate()
        .all(|(index, label)| labels[..index].iter().all(|previous| previous != label))
}

fn format_axis_tick_with_precision(value: f64, precision: usize) -> String {
    if !value.is_finite() {
        return "—".to_owned();
    }
    if value == 0.0 {
        return "0".to_owned();
    }

    let mut label = if value.abs() >= 10_000.0 || value.abs() < 0.01 {
        format!("{value:.precision$e}")
    } else {
        format!("{value:.precision$}")
    };

    // Trim redundant zeros from the mantissa while leaving the exponent intact.
    let exponent_index = label.find('e').unwrap_or(label.len());
    let exponent = label.split_off(exponent_index);
    while label.ends_with('0') {
        label.pop();
    }
    if label.ends_with('.') {
        label.pop();
    }
    label.push_str(&exponent);
    if label == "-0" {
        "0".to_owned()
    } else {
        label
    }
}

fn chart_y_axis_width(labels: &[String], window: &Window) -> f32 {
    const MIN_WIDTH: f32 = 40.0;
    const HORIZONTAL_PADDING: f32 = 8.0;

    let mut text_style = window.text_style();
    text_style.font_size = rems(0.75).into();
    let font_size = text_style.font_size.to_pixels(window.rem_size());
    let widest_label = labels
        .iter()
        .map(|label| {
            let run = text_style.to_run(label.len());
            window
                .text_system()
                .shape_line(label.clone().into(), font_size, &[run], None)
                .width
                .0
        })
        .fold(0.0_f32, f32::max);
    MIN_WIDTH.max(widest_label + HORIZONTAL_PADDING)
}

fn wire_temperature_plot_lines(reports: &[StepReport], labels: [String; 2]) -> Vec<PlotLine> {
    [
        (0, BLUE, PlotLinePattern::Solid),
        (1, ORANGE, PlotLinePattern::Dashed),
    ]
    .into_iter()
    .enumerate()
    .map(|(index, (conductor_index, color, pattern))| PlotLine {
        label: labels[index].clone(),
        color,
        pattern,
        values: reports
            .iter()
            .map(|report| report.conductor_temperatures[conductor_index].get())
            .collect(),
    })
    .collect()
}

// Short histories use every sample. Longer histories retain the first, minimum,
// maximum and last actual sample in each occupied horizontal pixel column.
const DIRECT_SAMPLE_LIMIT: usize = 512;
// Each independent straight segment tessellates into a quad. Limit each GPUI
// path separately, including after dashed strokes have been split.
const SEGMENTS_PER_PATH: usize = 128;

#[derive(Clone, Copy)]
struct ColumnSample {
    index: usize,
    run: usize,
}

struct ChartColumn {
    x: usize,
    first: ColumnSample,
    minimum: ColumnSample,
    maximum: ColumnSample,
    last: ColumnSample,
}

impl ChartColumn {
    fn emit(self, indices: &mut Vec<Option<usize>>, previous_run: &mut Option<usize>) {
        let mut samples = [self.first, self.minimum, self.maximum, self.last];
        samples.sort_unstable_by_key(|sample| sample.index);
        let mut previous_index = None;
        for sample in samples {
            if previous_index == Some(sample.index) {
                continue;
            }
            if previous_run.is_some_and(|run| run != sample.run) {
                indices.push(None);
            }
            indices.push(Some(sample.index));
            previous_index = Some(sample.index);
            *previous_run = Some(sample.run);
        }
    }
}

fn chart_sample_indices(
    times: &[f64],
    values: &[f64],
    range: PlotRange,
    width: f32,
) -> Vec<Option<usize>> {
    let samples = times.iter().zip(values).enumerate();
    if times.len() <= DIRECT_SAMPLE_LIMIT {
        return samples
            .map(|(i, (time, value))| (time.is_finite() && value.is_finite()).then_some(i))
            .collect();
    }

    let mut indices = Vec::new();
    let mut previous_run = None;
    let mut column: Option<ChartColumn> = None;
    let mut run = 0;
    for (index, (&time, &value)) in samples {
        if !value.is_finite() || !time.is_finite() {
            // Even multiple disjoint runs inside one column must never be joined.
            run = index + 1;
            continue;
        }
        let fraction = (time - range.min_time_s) / (range.max_time_s - range.min_time_s);
        let x = ((fraction * f64::from(width)) as usize).min(width.ceil() as usize - 1);
        let sample = ColumnSample { index, run };
        if let Some(active) = column.as_mut().filter(|column| column.x == x) {
            if value < values[active.minimum.index] {
                active.minimum = sample;
            }
            if value > values[active.maximum.index] {
                active.maximum = sample;
            }
            active.last = sample;
        } else {
            let next = ChartColumn {
                x,
                first: sample,
                minimum: sample,
                maximum: sample,
                last: sample,
            };
            if let Some(completed) = column.replace(next) {
                completed.emit(&mut indices, &mut previous_run);
            }
        }
    }
    if let Some(last) = column {
        last.emit(&mut indices, &mut previous_run);
    }
    indices
}

fn chart_path(segments: &[ChartSegment], width: f32) -> anyhow::Result<Path<Pixels>> {
    let mut builder = gpui::PathBuilder::stroke(px(width));
    for &((x1, y1), (x2, y2)) in segments {
        builder.move_to(point(px(x1), px(y1)));
        builder.line_to(point(px(x2), px(y2)));
    }
    builder.build()
}

fn chart_line_segments(
    points: &[Option<ChartPoint>],
    pattern: PlotLinePattern,
) -> Vec<ChartSegment> {
    let mut segments = Vec::new();
    let mut previous = None;
    let mut dash_phase = 0.0_f32;
    for point in points {
        let Some(point) = *point else {
            previous = None;
            dash_phase = 0.0;
            continue;
        };
        if let Some(start) = previous {
            append_chart_segment(&mut segments, start, point, pattern, &mut dash_phase);
        }
        previous = Some(point);
    }
    segments
}

fn append_chart_segment(
    output: &mut Vec<ChartSegment>,
    start: ChartPoint,
    end: ChartPoint,
    pattern: PlotLinePattern,
    dash_phase: &mut f32,
) {
    if pattern == PlotLinePattern::Solid {
        output.push((start, end));
        return;
    }

    const DASH_PX: f32 = 8.0;
    const GAP_PX: f32 = 5.0;
    const PERIOD_PX: f32 = DASH_PX + GAP_PX;
    const MIN_PROGRESS_PX: f32 = 1.0e-4;

    let delta_x = end.0 - start.0;
    let delta_y = end.1 - start.1;
    let length = delta_x.hypot(delta_y);
    if !length.is_finite() || length <= 0.0 {
        return;
    }
    let mut along = 0.0_f32;
    while along < length {
        let phase = dash_phase.rem_euclid(PERIOD_PX);
        let drawing = phase < DASH_PX;
        let next_boundary = if drawing { DASH_PX } else { PERIOD_PX };
        let remaining_pattern = next_boundary - phase;
        let remaining_line = length - along;
        let mut step = remaining_pattern.min(remaining_line);
        if step < MIN_PROGRESS_PX {
            step = MIN_PROGRESS_PX.min(remaining_line);
        }
        if drawing {
            let point_at = |distance: f32| {
                let fraction = distance / length;
                (start.0 + delta_x * fraction, start.1 + delta_y * fraction)
            };
            output.push((point_at(along), point_at(along + step)));
        }
        along += step;
        *dash_phase = (*dash_phase + step).rem_euclid(PERIOD_PX);
    }
}

fn display_for_snapshot(
    result: Option<&ResultSnapshot>,
    applied: bool,
    absolute: &str,
    relative: &str,
) -> ToleranceDisplay {
    match result {
        Some(result) if applied => assess_energy_tolerance(result.ledger, absolute, relative),
        _ => ToleranceDisplay::NoLimit,
    }
}

fn assess_energy_tolerance(
    ledger: EnergyLedger,
    absolute_input: &str,
    relative_input: &str,
) -> ToleranceDisplay {
    let absolute_input = absolute_input.trim();
    let relative_input = relative_input.trim();
    if absolute_input.is_empty() && relative_input.is_empty() {
        return ToleranceDisplay::NoLimit;
    }
    if absolute_input.is_empty() || relative_input.is_empty() {
        return ToleranceDisplay::Invalid(
            "Enter both the absolute tolerance and the relative fraction.".to_owned(),
        );
    }
    let absolute_j = match absolute_input.parse::<f64>() {
        Ok(value) if value.is_finite() && value >= 0.0 => value,
        _ => {
            return ToleranceDisplay::Invalid(
                "Absolute tolerance must be a finite, nonnegative number of joules.".to_owned(),
            );
        }
    };
    let relative_fraction = match relative_input.parse::<f64>() {
        Ok(value) if value.is_finite() && value >= 0.0 => value,
        _ => {
            return ToleranceDisplay::Invalid(
                "Relative tolerance must be a finite, nonnegative fraction.".to_owned(),
            );
        }
    };
    let absolute = match Joules::new(absolute_j) {
        Ok(value) => value,
        Err(error) => return ToleranceDisplay::Invalid(error.to_string()),
    };
    let tolerance = match EnergyTolerance::new(absolute, relative_fraction) {
        Ok(value) => value,
        Err(error) => return ToleranceDisplay::Invalid(error.to_string()),
    };
    match ledger.assess(tolerance) {
        Ok(assessment) => ToleranceDisplay::Assessed(assessment),
        Err(error) => ToleranceDisplay::Invalid(format!("Energy assessment failed: {error}")),
    }
}

fn view_tab(
    cx: &mut Context<Workbench>,
    label: &'static str,
    selected: bool,
    show_results: bool,
    focus: FocusHandle,
) -> AnyElement {
    div()
        .px_3()
        .py_1()
        .bg(rgb(if selected { 0x23303c } else { PANEL }))
        .border_1()
        .border_color(rgb(if selected { ACCENT } else { BORDER }))
        .rounded_md()
        .text_xs()
        .text_color(rgb(if selected { TEXT } else { MUTED }))
        .id(label)
        .tab_index(view_tab_index(show_results))
        .track_focus(&focus)
        .focus_visible(|style| style.border_2().border_color(rgb(ACCENT)))
        .role(gpui::accesskit::Role::Button)
        .aria_label(format!("Show {label} view"))
        .aria_selected(selected)
        .aria_description(if show_results {
            "In Results view, Home scrolls to the plot header and End scrolls to the final energy ledger and tolerance controls. Shift+Tab twice reveals Apply; continue Shift+Tab to Relative and Absolute. Tab from Cancel, or Single Step when Cancel is unavailable, reveals Absolute."
        } else {
            "Show the 3D viewport."
        })
        .on_click(cx.listener(move |this, _, _, cx| {
            this.show_results = show_results;
            cx.notify();
        }))
        .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
            match results_scroll_key_action_for_view(
                &event.keystroke.key,
                show_results,
                this.show_results,
            ) {
                ResultsScrollKeyAction::ToTop => {
                    this.scroll_results_to_edge(ResultsScrollEdge::Top, cx);
                    window.prevent_default();
                    return;
                }
                ResultsScrollKeyAction::ToBottom => {
                    this.scroll_results_to_edge(ResultsScrollEdge::Bottom, cx);
                    window.prevent_default();
                }
                ResultsScrollKeyAction::None => {}
            }
            if event.keystroke.key == "tab" {
                let reverse = event.keystroke.modifiers.shift;
                let source = if show_results {
                    ResultsFocusStop::ResultsTab
                } else {
                    ResultsFocusStop::ViewportTab
                };
                if let Some(edge) =
                    results_focus_reveal_edge_before_tab(this.show_results, source, reverse, false)
                {
                    this.scroll_results_to_edge(edge, cx);
                }
                if show_results && !reverse {
                    this.reveal_wire_focus_entry(window, cx);
                }
                if reverse {
                    window.focus_prev(cx);
                } else {
                    window.focus_next(cx);
                }
                window.prevent_default();
            }
        }))
        .child(label)
        .into_any_element()
}

fn view_tab_index(show_results: bool) -> isize {
    if show_results {
        31
    } else {
        30
    }
}

// These are independent view inputs, and a tiny options abstraction would only
// obscure the direct mapping from Workbench state to the results screen.
#[allow(clippy::too_many_arguments)]
fn results_panel(
    window: &Window,
    cx: &mut Context<Workbench>,
    result: &ResultSnapshot,
    absolute_input: &str,
    relative_input: &str,
    tolerance_display: &ToleranceDisplay,
    model: Option<&SimulationModel>,
    absolute_focus: FocusHandle,
    relative_focus: FocusHandle,
    assess_focus: FocusHandle,
    selected_sample_index: usize,
    chart_focus: [FocusHandle; 3],
    chart_details_focus: [FocusHandle; 3],
    chart_scroll_anchors: [ScrollAnchor; 3],
    chart_details_open: [bool; 3],
    previous_sample_focus: FocusHandle,
    next_sample_focus: FocusHandle,
    sample_details_focus: FocusHandle,
    sample_details_open: bool,
    sample_scroll_anchor: ScrollAnchor,
    scroll_handle: &ScrollHandle,
) -> AnyElement {
    let outbound_label = model.map_or_else(
        || "Outbound wire · conductor 1".to_owned(),
        |model| wire_series_label(model, 0),
    );
    let return_label = model.map_or_else(
        || "Return wire · conductor 2".to_owned(),
        |model| wire_series_label(model, 1),
    );
    let plot_data = result
        .plot_data
        .get_or_init(|| {
            Arc::new(ResultPlotData::from_reports(
                &result.reports,
                [outbound_label, return_label],
            ))
        })
        .clone();
    let current_chart = plot_panel(
        window,
        cx,
        "Current",
        "A",
        &result.reports,
        Arc::clone(&plot_data),
        PlotChartKind::Current,
        "",
        ChartFocusTarget {
            focus: chart_focus[0].clone(),
            details_focus: chart_details_focus[0].clone(),
            scroll_anchor: chart_scroll_anchors[0].clone(),
            tab_index: RESULTS_CHART_TAB_INDICES[0],
            details_tab_index: RESULTS_CHART_DETAILS_TAB_INDICES[0],
            details_open: chart_details_open[0],
            details_index: 0,
        },
    );
    let voltage_chart = plot_panel(
        window,
        cx,
        "Terminal/load",
        "V",
        &result.reports,
        Arc::clone(&plot_data),
        PlotChartKind::Voltage,
        "",
        ChartFocusTarget {
            focus: chart_focus[1].clone(),
            details_focus: chart_details_focus[1].clone(),
            scroll_anchor: chart_scroll_anchors[1].clone(),
            tab_index: RESULTS_CHART_TAB_INDICES[1],
            details_tab_index: RESULTS_CHART_DETAILS_TAB_INDICES[1],
            details_open: chart_details_open[1],
            details_index: 1,
        },
    );
    let temperature_chart = plot_panel(
        window,
        cx,
        "Wire temp",
        "°C",
        &result.reports,
        Arc::clone(&plot_data),
        PlotChartKind::Temperature,
        "Conductor temperatures are post-step values at each report time.",
        ChartFocusTarget {
            focus: chart_focus[2].clone(),
            details_focus: chart_details_focus[2].clone(),
            scroll_anchor: chart_scroll_anchors[2].clone(),
            tab_index: RESULTS_CHART_TAB_INDICES[2],
            details_tab_index: RESULTS_CHART_DETAILS_TAB_INDICES[2],
            details_open: chart_details_open[2],
            details_index: 2,
        },
    );
    let charts = div()
        .w_full()
        .flex_none()
        .flex()
        .flex_row()
        .gap_2()
        .child(current_chart.chart)
        .child(voltage_chart.chart)
        .child(temperature_chart.chart);
    let chart_details = chart_details_region([
        current_chart.details,
        voltage_chart.details,
        temperature_chart.details,
    ]);

    let conductor_labels = [
        model.map_or_else(
            || "Outbound wire · conductor 1".to_owned(),
            |model| wire_series_label(model, 0),
        ),
        model.map_or_else(
            || "Return wire · conductor 2".to_owned(),
            |model| wire_series_label(model, 1),
        ),
    ];
    let sample_inspector = result_sample_inspector(
        cx,
        result,
        selected_sample_index,
        result_sample_navigation_tab_stops(true, selected_sample_index, result.reports.len()),
        conductor_labels,
        previous_sample_focus,
        next_sample_focus,
        sample_details_focus,
        sample_details_open,
        sample_scroll_anchor,
    );

    let ledger = energy_ledger_panel(result);
    let tolerance = tolerance_panel(
        cx,
        absolute_input,
        relative_input,
        tolerance_display,
        result.residual_j,
        absolute_focus,
        relative_focus,
        assess_focus,
    );
    let position = results_scroll_position(scroll_handle.offset().y, scroll_handle.max_offset().y);
    let scroll_controls = results_scroll_controls(cx, scroll_handle, position);
    let scroll_content =
        div()
            .flex_1()
            .min_w(px(0.0))
            .min_h(px(0.0))
            .id("results-scroll-content")
            .debug_selector(|| "results-scroll-content".to_owned())
            .overflow_y_scroll()
            .track_scroll(scroll_handle)
            .on_scroll_wheel(cx.listener(|_, _, _, cx| {
                cx.notify();
                cx.stop_propagation();
            }))
            .flex()
            .flex_col()
            .gap_3()
            .pb_2()
            .child(
                div()
                    .flex_none()
                    .text_xs()
                    .text_color(rgb(MUTED))
                    .child(result.header()),
            )
            .when(result.reports.len() > DIRECT_SAMPLE_LIMIT, |panel| {
                panel.child(div().flex_none().text_xs().text_color(rgb(BODY)).child(
                    "Charts show a min/max envelope of actual samples. All reports retained.",
                ))
            })
            .child(charts)
            .child(chart_details)
            .child(div().flex_none().text_xs().text_color(rgb(MUTED)).child(
                "Y* is the displayed axis range after plot padding: 5% of data span, or 5% of max magnitude floored at 1 unit for near-constant data.",
            ))
            .child(sample_inspector)
            .child(ledger)
            .child(tolerance);
    div()
        .flex_1()
        .min_w(px(0.0))
        .min_h(px(0.0))
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div()
                .w_full()
                .flex_none()
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .text_xs()
                        .text_color(rgb(MUTED))
                        .child(RESULTS_SCROLL_VISIBLE_HINT),
                )
                .child(scroll_controls),
        )
        .child(scroll_content)
        .into_any_element()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ResultSampleDirection {
    Previous,
    Next,
}

fn normalized_result_sample_index(selected: usize, report_count: usize) -> Option<usize> {
    (report_count > 0).then(|| selected.min(report_count - 1))
}

fn result_sample_navigation_tab_stops(
    show_results: bool,
    selected: usize,
    report_count: usize,
) -> [bool; 2] {
    if !show_results {
        return [false, false];
    }
    let selected = normalized_result_sample_index(selected, report_count);
    [
        result_sample_index(
            selected.unwrap_or(0),
            report_count,
            ResultSampleDirection::Previous,
        )
        .is_some_and(|index| Some(index) != selected),
        result_sample_index(
            selected.unwrap_or(0),
            report_count,
            ResultSampleDirection::Next,
        )
        .is_some_and(|index| Some(index) != selected),
    ]
}

fn result_sample_navigation_accessible_name(
    direction: ResultSampleDirection,
    enabled: bool,
) -> String {
    let label = match direction {
        ResultSampleDirection::Previous => "Previous retained simulation sample",
        ResultSampleDirection::Next => "Next retained simulation sample",
    };
    simulation_action_accessible_name(label, !enabled)
}

fn result_sample_index(
    selected: usize,
    report_count: usize,
    direction: ResultSampleDirection,
) -> Option<usize> {
    let selected = normalized_result_sample_index(selected, report_count)?;
    Some(match direction {
        ResultSampleDirection::Previous => selected.saturating_sub(1),
        ResultSampleDirection::Next => selected.saturating_add(1).min(report_count - 1),
    })
}

fn result_sample_navigation_transition(
    selected: usize,
    report_count: usize,
    direction: ResultSampleDirection,
) -> Option<(usize, bool)> {
    let next = result_sample_index(selected, report_count, direction)?;
    (next != selected).then_some((next, false))
}

fn result_sample_focus_target_after_navigation(
    selected: usize,
    report_count: usize,
    direction: ResultSampleDirection,
    activated_control_is_focused: bool,
) -> Option<ResultSampleDirection> {
    if !activated_control_is_focused {
        return None;
    }

    let (next, _) = result_sample_navigation_transition(selected, report_count, direction)?;
    match direction {
        ResultSampleDirection::Previous if next == 0 => Some(ResultSampleDirection::Next),
        ResultSampleDirection::Next if next == report_count.saturating_sub(1) => {
            Some(ResultSampleDirection::Previous)
        }
        _ => None,
    }
}

fn toggle_result_sample_details_state(details_open: bool) -> bool {
    !details_open
}

fn result_sample_live_description() -> &'static str {
    "Visible values are rounded; Show exact sample values reveals full precision."
}

fn result_sample_exact_details_label(details_open: bool, exact_details: &str) -> String {
    if details_open {
        exact_details.to_owned()
    } else {
        String::new()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct ResultSampleCopy {
    position: String,
    electrical_values: String,
    conductor_temperatures: String,
    accessible_summary: String,
}

fn result_sample_copy(
    selected_index: usize,
    reports: &[StepReport],
    conductor_labels: [&str; 2],
) -> Option<ResultSampleCopy> {
    let report = reports.get(normalized_result_sample_index(
        selected_index,
        reports.len(),
    )?)?;
    let position = format!(
        "Sample {} of {} · t = {} s",
        selected_index.min(reports.len() - 1) + 1,
        reports.len(),
        format_retained_sample_value(report.time.get())
    );
    let exact_electrical_values = format!(
        "Circuit current: {} A · Battery terminal voltage: {} V · Load voltage: {} V",
        format_retained_sample_value(report.current.get()),
        format_retained_sample_value(report.battery_terminal_voltage.get()),
        format_retained_sample_value(report.load_voltage.get())
    );
    let exact_conductor_temperatures = format!(
        "{}: {} °C (end-of-step) · {}: {} °C (end-of-step)",
        conductor_labels[0],
        format_retained_sample_value(report.conductor_temperatures[0].get()),
        conductor_labels[1],
        format_retained_sample_value(report.conductor_temperatures[1].get())
    );
    let accessible_summary = format!(
        "{position}. {exact_electrical_values}. End-of-step conductor temperatures: {exact_conductor_temperatures}."
    );
    let electrical_values = format!(
        "Circuit current: {} A · Battery terminal voltage: {} V · Load voltage: {} V",
        format_compact_sample_value(report.current.get()),
        format_compact_sample_value(report.battery_terminal_voltage.get()),
        format_compact_sample_value(report.load_voltage.get())
    );
    let conductor_temperatures = format!(
        "{}: {} °C (end-of-step) · {}: {} °C (end-of-step)",
        conductor_labels[0],
        format_compact_sample_value(report.conductor_temperatures[0].get()),
        conductor_labels[1],
        format_compact_sample_value(report.conductor_temperatures[1].get())
    );
    Some(ResultSampleCopy {
        position,
        electrical_values,
        conductor_temperatures,
        accessible_summary,
    })
}

fn format_compact_sample_value(value: f64) -> String {
    const SIGNIFICANT_DIGITS: usize = 8;

    if !value.is_finite() {
        return "Invalid".to_owned();
    }
    if value == 0.0 {
        return "0".to_owned();
    }

    let exponent = value.abs().log10().floor() as i32;
    if !(-3..SIGNIFICANT_DIGITS as i32).contains(&exponent) {
        let scientific = format!("{:.*e}", SIGNIFICANT_DIGITS - 1, value);
        let Some((mantissa, exponent)) = scientific.split_once('e') else {
            return scientific;
        };
        let mut mantissa = mantissa.to_owned();
        while mantissa.ends_with('0') {
            mantissa.pop();
        }
        if mantissa.ends_with('.') {
            mantissa.pop();
        }
        return format!("{mantissa}e{exponent}");
    }

    let decimal_places = (SIGNIFICANT_DIGITS as i32 - 1 - exponent) as usize;
    let mut formatted = format!("{value:.decimal_places$}");
    if formatted.contains('.') {
        while formatted.ends_with('0') {
            formatted.pop();
        }
        if formatted.ends_with('.') {
            formatted.pop();
        }
    }
    if formatted == "-0" {
        "0".to_owned()
    } else {
        formatted
    }
}

fn format_retained_sample_value(value: f64) -> String {
    if !value.is_finite() {
        return "Invalid".to_owned();
    }
    if value == 0.0 {
        return "0".to_owned();
    }
    value.to_string()
}

#[allow(clippy::too_many_arguments)]
fn result_sample_inspector(
    cx: &mut Context<Workbench>,
    result: &ResultSnapshot,
    selected_index: usize,
    navigation_tab_stops: [bool; 2],
    conductor_labels: [String; 2],
    previous_focus: FocusHandle,
    next_focus: FocusHandle,
    details_focus: FocusHandle,
    details_open: bool,
    scroll_anchor: ScrollAnchor,
) -> AnyElement {
    let selected_index =
        normalized_result_sample_index(selected_index, result.reports.len()).unwrap_or(0);
    let copy = result_sample_copy(
        selected_index,
        &result.reports,
        [&conductor_labels[0], &conductor_labels[1]],
    );
    let [previous_enabled, next_enabled] = navigation_tab_stops;
    let position = copy.as_ref().map_or_else(
        || "No retained report samples".to_owned(),
        |copy| copy.position.clone(),
    );
    let exact_details = copy.as_ref().map_or_else(
        || "No retained report samples are available to inspect.".to_owned(),
        |copy| copy.accessible_summary.clone(),
    );
    let values = copy.as_ref().map_or_else(
        || "No sample values".to_owned(),
        |copy| copy.electrical_values.clone(),
    );
    let temperatures = copy.as_ref().map_or_else(
        || "No conductor temperatures".to_owned(),
        |copy| copy.conductor_temperatures.clone(),
    );
    let details_enabled = copy.is_some();
    let details_description = if details_enabled {
        "Show the exact shortest round-trip f64 current, battery terminal voltage, load voltage, and end-of-step conductor temperatures from this retained sample."
    } else {
        "No retained report sample is available to inspect."
    };
    let workbench = cx.entity().downgrade();
    let details_focus = details_focus.tab_stop(details_enabled);
    let details_focus_for_a11y = details_focus.clone();
    let workbench_for_a11y = workbench.clone();
    let details_scroll_anchor_for_click = scroll_anchor.clone();
    let details_scroll_anchor_for_a11y = scroll_anchor.clone();
    let details_button = div()
        .px_2()
        .py_1()
        .bg(rgb(PANEL_ALT))
        .border_1()
        .border_color(rgb(if details_enabled { BORDER } else { PANEL_ALT }))
        .rounded_md()
        .text_xs()
        .text_color(rgb(if details_enabled { ACCENT } else { DIM }))
        .id("results-sample-details-toggle")
        .debug_selector(|| "results-sample-details-toggle".to_owned())
        .tab_index(RESULTS_SAMPLE_DETAILS_TAB_INDEX)
        .tab_stop(details_enabled)
        .track_focus(&details_focus)
        .focus_visible(|style| style.border_2().border_color(rgb(ACCENT)))
        .role(gpui::accesskit::Role::Button)
        .aria_label(result_sample_details_toggle_name(
            details_open,
            details_enabled,
        ))
        .aria_description(details_description)
        .aria_expanded(details_open)
        .a11y_synthetic_children(move |builder| {
            set_simulation_action_accessibility_disabled(builder.parent_node(), !details_enabled);
        })
        .on_click(cx.listener(move |this, _, window, cx| {
            if !details_enabled {
                return;
            }
            if this.toggle_results_sample_details(cx) {
                let anchor = details_scroll_anchor_for_click.clone();
                cx.on_next_frame(window, move |_, window, cx| {
                    scroll_results_content_anchor(&anchor, window, cx);
                });
            }
        }))
        .on_a11y_action(gpui::accesskit::Action::Click, move |_, window, app| {
            if !details_enabled {
                return;
            }
            let anchor = details_scroll_anchor_for_a11y.clone();
            let _ = workbench_for_a11y.update(app, |this, cx| {
                window.focus(&details_focus_for_a11y, cx);
                if this.toggle_results_sample_details(cx) {
                    cx.on_next_frame(window, move |_, window, cx| {
                        scroll_results_content_anchor(&anchor, window, cx);
                    });
                }
            });
        })
        .child(if details_open {
            "Hide exact values"
        } else {
            "Show exact values"
        });
    let exact_details_label = result_sample_exact_details_label(details_open, &exact_details);
    // Keep the same AccessKit live-region object mounted across collapse and
    // reopen. Clearing its name/body prevents exact values from being exposed
    // until requested; removing this element makes repeated Orca announcements
    // target a defunct AT-SPI object.
    let exact_details_paragraph = div()
        .w_full()
        .when(details_open, |paragraph| {
            paragraph
                .p_2()
                .bg(rgb(PANEL_ALT))
                .rounded_md()
        })
        .when(!details_open, |paragraph| {
            paragraph.h(px(0.0)).overflow_hidden()
        })
        .text_xs()
        .text_color(rgb(BODY))
        .id("results-sample-exact-values")
        .debug_selector(|| "results-sample-exact-values".to_owned())
        .role(gpui::accesskit::Role::Paragraph)
        .aria_label(exact_details_label)
        .aria_description(if details_open {
            "Exact shortest round-trip f64 values from the selected retained StepReport; conductor temperatures are end-of-step."
        } else {
            ""
        })
        .a11y_synthetic_children(|builder| {
            set_polite_live_region(builder.parent_node());
        })
        .child(if details_open {
            exact_details
        } else {
            String::new()
        });
    div()
        .w_full()
        .flex_none()
        .flex()
        .flex_col()
        .gap_1()
        .p_2()
        .bg(rgb(PANEL))
        .border_1()
        .border_color(rgb(BORDER))
        .rounded_md()
        .id("results-sample-inspector")
        .anchor_scroll(Some(scroll_anchor.clone()))
        .role(gpui::accesskit::Role::Group)
        .aria_label(position.clone())
        .aria_description(result_sample_live_description())
        .a11y_synthetic_children(|builder| {
            builder
                .parent_node()
                .set_live(gpui::accesskit::Live::Polite);
        })
        .child(
            div()
                .w_full()
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .text_xs()
                        .text_color(rgb(TEXT))
                        .child(position),
                )
                .child(
                    div()
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap_1()
                        .child(result_sample_navigation_button(
                            cx,
                            ResultSampleDirection::Previous,
                            previous_enabled,
                            previous_focus,
                            workbench.clone(),
                            scroll_anchor.clone(),
                        ))
                        .child(result_sample_navigation_button(
                            cx,
                            ResultSampleDirection::Next,
                            next_enabled,
                            next_focus,
                            workbench,
                            scroll_anchor,
                        )),
                ),
        )
        .child(div().w_full().text_xs().text_color(rgb(BODY)).child(values))
        .child(
            div()
                .w_full()
                .text_xs()
                .text_color(rgb(BODY))
                .child(temperatures),
        )
        .child(details_button)
        .child(exact_details_paragraph)
        .into_any_element()
}

fn result_sample_details_toggle_name(expanded: bool, enabled: bool) -> String {
    if !enabled {
        "Show exact sample values, unavailable".to_owned()
    } else if expanded {
        "Hide exact sample values".to_owned()
    } else {
        "Show exact sample values".to_owned()
    }
}

fn result_sample_navigation_button(
    cx: &mut Context<Workbench>,
    direction: ResultSampleDirection,
    enabled: bool,
    focus: FocusHandle,
    workbench: WeakEntity<Workbench>,
    scroll_anchor: ScrollAnchor,
) -> AnyElement {
    // `track_focus` registers this handle, not the Div's separate tab_stop
    // setting. Update the tracked handle every render so disabled bounds are
    // omitted from GPUI's sequential focus map while remaining in the a11y tree.
    let focus = focus.tab_stop(enabled);
    let (tab_index, id, visible_label) = match direction {
        ResultSampleDirection::Previous => (
            RESULTS_PREVIOUS_SAMPLE_TAB_INDEX,
            "results-sample-previous",
            "Previous",
        ),
        ResultSampleDirection::Next => {
            (RESULTS_NEXT_SAMPLE_TAB_INDEX, "results-sample-next", "Next")
        }
    };
    let focus_for_click = focus.clone();
    let focus_for_a11y = focus.clone();
    let workbench_for_a11y = workbench.clone();
    let scroll_anchor_for_a11y = scroll_anchor.clone();
    div()
        .px_2()
        .py_1()
        .bg(rgb(PANEL_ALT))
        .border_1()
        .border_color(rgb(if enabled { BORDER } else { PANEL_ALT }))
        .rounded_md()
        .text_xs()
        .text_color(rgb(if enabled { ACCENT } else { DIM }))
        .id(id)
        .tab_index(tab_index)
        .tab_stop(enabled)
        .track_focus(&focus)
        .focus_visible(|style| style.border_2().border_color(rgb(ACCENT)))
        .role(gpui::accesskit::Role::Button)
        .aria_label(result_sample_navigation_accessible_name(direction, enabled))
        .aria_description("Moves only the selected report sample.")
        .a11y_synthetic_children(move |builder| {
            set_simulation_action_accessibility_disabled(builder.parent_node(), !enabled);
        })
        .on_click(cx.listener(move |this, _, window, cx| {
            if !enabled {
                return;
            }
            this.move_result_sample_with_focus_recovery(direction, &focus_for_click, window, cx);
        }))
        // A matching AccessKit Click listener replaces GPUI's fallback mouse
        // dispatch, so this path can reveal offscreen content and move once.
        .on_a11y_action(gpui::accesskit::Action::Click, move |_, window, app| {
            if !enabled {
                return;
            }
            let _ = workbench_for_a11y.update(app, |this, cx| {
                window.focus(&focus_for_a11y, cx);
                scroll_results_content_anchor(&scroll_anchor_for_a11y, window, cx);
                this.move_result_sample_with_focus_recovery(direction, &focus_for_a11y, window, cx);
            });
        })
        .child(visible_label)
        .into_any_element()
}

fn results_scroll_controls(
    cx: &mut Context<Workbench>,
    scroll_handle: &ScrollHandle,
    position: ResultsScrollPosition,
) -> AnyElement {
    let offset = scroll_handle.offset().y;
    let max_offset = scroll_handle.max_offset().y;
    div()
        .flex()
        .items_center()
        .gap(px(4.0))
        .child(
            div()
                .text_xs()
                .text_color(rgb(MUTED))
                .id("results-scroll-position")
                .role(gpui::accesskit::Role::Group)
                .aria_label(results_scroll_position_accessible_name(position))
                .child(position.label()),
        )
        .child(results_scroll_button(
            cx,
            ResultsScrollDirection::Up,
            results_scroll_can_step(offset, max_offset, ResultsScrollDirection::Up),
        ))
        .child(results_scroll_button(
            cx,
            ResultsScrollDirection::Down,
            results_scroll_can_step(offset, max_offset, ResultsScrollDirection::Down),
        ))
        .into_any_element()
}

fn results_scroll_button(
    cx: &mut Context<Workbench>,
    direction: ResultsScrollDirection,
    can_scroll: bool,
) -> AnyElement {
    let accessible_name = direction.accessible_name();
    div()
        .w(px(RESULTS_SCROLL_CONTROL_SIZE_PX))
        .h(px(RESULTS_SCROLL_CONTROL_SIZE_PX))
        .flex()
        .items_center()
        .justify_center()
        .bg(rgb(PANEL_ALT))
        .border_1()
        .border_color(rgb(if can_scroll { BORDER } else { PANEL_ALT }))
        .rounded_md()
        .text_xs()
        .text_color(rgb(if can_scroll { ACCENT } else { DIM }))
        .id(match direction {
            ResultsScrollDirection::Up => "results-scroll-up",
            ResultsScrollDirection::Down => "results-scroll-down",
        })
        .tab_index(-1)
        .tab_stop(false)
        .role(gpui::accesskit::Role::Button)
        .aria_label(simulation_action_accessible_name(
            accessible_name,
            !can_scroll,
        ))
        .aria_description(format!(
            "Scroll the Results panel by up to {RESULTS_SCROLL_STEP_PX:.0} pixels. This changes only Results scroll position, not simulation data or the viewport camera."
        ))
        .a11y_synthetic_children(move |builder| {
            set_simulation_action_accessibility_disabled(builder.parent_node(), !can_scroll);
        })
        .on_click(cx.listener(move |this, _, _, cx| {
            this.scroll_results_by(direction, cx);
        }))
        .child(direction.glyph())
        .into_any_element()
}

fn wire_series_label(model: &SimulationModel, index: usize) -> String {
    let wire = model.config().conductors[index];
    let position = if index == 0 { "Outbound" } else { "Return" };
    format!(
        "{position} · {} AWG{}",
        match wire.material {
            Material::Copper => "Cu",
            Material::Aluminum => "Al",
        },
        wire.awg
    )
}

struct ChartFocusTarget {
    focus: FocusHandle,
    details_focus: FocusHandle,
    scroll_anchor: ScrollAnchor,
    tab_index: isize,
    details_tab_index: isize,
    details_open: bool,
    details_index: usize,
}

struct PlotPanel {
    chart: AnyElement,
    details: AnyElement,
}

fn chart_details_region(details: [AnyElement; 3]) -> AnyElement {
    div()
        .w_full()
        .flex_none()
        .flex()
        .flex_col()
        .id("results-chart-details-region")
        .debug_selector(|| "results-chart-details-region".to_owned())
        .children(details)
        .into_any_element()
}

fn chart_detail_paragraph_id(index: usize) -> String {
    format!("results-chart-details-{index}")
}

fn results_chart_focus_style(style: gpui::StyleRefinement) -> gpui::StyleRefinement {
    // Keep the base 1 px border width stable so focusing a chart cannot resize
    // its canvas and invalidate the width-keyed history envelope cache.
    style.border_color(rgb(ACCENT))
}

#[allow(clippy::too_many_arguments)]
fn plot_panel(
    window: &Window,
    cx: &mut Context<Workbench>,
    title: &'static str,
    unit: &'static str,
    reports: &[StepReport],
    plot_data: Arc<ResultPlotData>,
    chart_kind: PlotChartKind,
    series_semantics: &str,
    focus: ChartFocusTarget,
) -> PlotPanel {
    let chart_data = plot_data.chart(chart_kind);
    let lines = &chart_data.lines;
    let range = chart_data.range;
    let accessible_description =
        plot_accessible_description(title, unit, reports, lines, range, series_semantics);
    let accessible_name = plot_accessible_name(title, unit, reports, lines, range);
    let details_open = focus.details_open;
    let details_index = focus.details_index;
    let workbench_for_a11y = cx.entity().downgrade();
    let range_label = range.map_or_else(
        || "No finite samples".to_owned(),
        |range| format_axis_range(range.min_value, range.max_value),
    );
    let time_label = reports.first().zip(reports.last()).map_or_else(
        || "Time: — s".to_owned(),
        |(first, last)| {
            format!(
                "Time: {}–{} s",
                format_retained_sample_value(first.time.get()),
                format_retained_sample_value(last.time.get())
            )
        },
    );
    let y_ticks = range
        .map(|range| axis_ticks(range.min_value, range.max_value, 2))
        .unwrap_or_default();
    let x_ticks = range
        .map(|range| axis_ticks(range.min_time_s, range.max_time_s, 1))
        .unwrap_or_default();
    let y_tick_label_values: Vec<_> = format_axis_ticks(&y_ticks).into_iter().rev().collect();
    let y_axis_width = chart_y_axis_width(&y_tick_label_values, window);
    let y_tick_labels: Vec<_> = y_tick_label_values
        .iter()
        .map(|label| {
            div()
                .flex_none()
                .text_xs()
                .text_color(rgb(MUTED))
                .child(label.clone())
                .into_any_element()
        })
        .collect();
    let x_tick_labels: Vec<_> = x_ticks
        .iter()
        .map(|value| {
            div()
                .flex_none()
                .text_xs()
                .text_color(rgb(MUTED))
                .child(format_axis_tick(*value))
                .into_any_element()
        })
        .collect();
    let line_legend: Vec<_> = lines
        .iter()
        .map(|line| {
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_1()
                .child(legend_line_swatch(line.color, line.pattern))
                .child(
                    div()
                        .min_w(px(0.0))
                        .overflow_hidden()
                        .text_xs()
                        .text_color(rgb(BODY))
                        .child(line.label.clone()),
                )
                .into_any_element()
        })
        .collect();
    let plot_data_for_draw = Arc::clone(&plot_data);
    let graph = canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let Some(range) = range else { return };
            let inset_x = 7.0;
            let inset_y = 6.0;
            let width = (bounds.size.width.0 - inset_x * 2.0).max(1.0);
            let height = (bounds.size.height.0 - inset_y * 2.0).max(1.0);
            let origin_x = bounds.origin.x.0 + inset_x;
            let origin_y = bounds.origin.y.0 + inset_y;
            for division in 0..=2 {
                let y = height * division as f32 / 2.0;
                paint_chart_line(
                    window,
                    origin_x,
                    origin_y + y,
                    origin_x + width,
                    origin_y + y,
                    DIM,
                    1.0,
                );
            }
            for division in 0..=1 {
                let x = width * division as f32;
                paint_chart_line(
                    window,
                    origin_x + x,
                    origin_y,
                    origin_x + x,
                    origin_y + height,
                    DIM,
                    1.0,
                );
            }
            let chart_data = plot_data_for_draw.chart(chart_kind);
            for (line_index, line) in chart_data.lines.iter().enumerate() {
                let (sample_indices, _cache_hit) = chart_data.sample_caches[line_index]
                    .indices_for(&plot_data_for_draw.times, &line.values, range, width);
                let points: Vec<_> = sample_indices
                    .iter()
                    .copied()
                    .map(|sample| {
                        sample.and_then(|i| {
                            range
                                .map(plot_data_for_draw.times[i], line.values[i], width, height)
                                .map(|(x, y)| (origin_x + x, origin_y + y))
                        })
                    })
                    .collect();
                for run in points.split(Option::is_none) {
                    if let [Some((x, y))] = run {
                        // Concentric markers keep coincident isolated samples visible.
                        let radius = if line.pattern == PlotLinePattern::Dashed {
                            2.0
                        } else {
                            4.0
                        };
                        window.paint_quad(
                            gpui::fill(
                                Bounds::new(
                                    point(px(x - radius), px(y - radius)),
                                    size(px(2.0 * radius), px(2.0 * radius)),
                                ),
                                rgb(line.color),
                            )
                            .corner_radii(px(radius)),
                        );
                    }
                }
                let segments = chart_line_segments(&points, line.pattern);
                let line_width = if line.pattern == PlotLinePattern::Dashed {
                    2.0
                } else {
                    1.5
                };
                for batch in segments.chunks(SEGMENTS_PER_PATH) {
                    if let Ok(path) = chart_path(batch, line_width) {
                        window.paint_path(path, rgb(line.color));
                    }
                }
            }
        },
    )
    .flex_1()
    .min_w(px(0.0))
    .h(px(100.0));

    let graph_row = div()
        .w_full()
        .h(px(100.0))
        .flex_none()
        .flex()
        .flex_row()
        .gap_1()
        .child(
            div()
                .w(px(y_axis_width))
                .h(px(100.0))
                .flex_none()
                .flex()
                .flex_col()
                .justify_between()
                .items_end()
                .pr_1()
                .children(y_tick_labels),
        )
        .child(graph);
    let time_axis = div()
        .w_full()
        .flex_none()
        .flex()
        .flex_row()
        .child(div().w(px(y_axis_width + 4.0)).flex_none())
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .flex()
                .flex_row()
                .justify_between()
                .children(x_tick_labels),
        );

    let details_button = div()
        .px_2()
        .py_1()
        .bg(rgb(PANEL_ALT))
        .border_1()
        .border_color(rgb(BORDER))
        .rounded_md()
        .text_xs()
        .text_color(rgb(ACCENT))
        .id(format!("results-chart-details-toggle-{details_index}"))
        .debug_selector(move || format!("results-chart-details-toggle-{details_index}"))
        .tab_index(focus.details_tab_index)
        .track_focus(&focus.details_focus)
        .focus_visible(|style| style.border_2().border_color(rgb(ACCENT)))
        .role(gpui::accesskit::Role::Button)
        .aria_label(chart_details_toggle_name(title, details_open))
        .aria_expanded(details_open);
    let details_focus_for_a11y = focus.details_focus.clone();
    let details_scroll_anchor_for_click = focus.scroll_anchor.clone();
    let details_scroll_anchor_for_a11y = focus.scroll_anchor.clone();
    let details_button = details_button
        .on_click(cx.listener(move |this, _, window, cx| {
            if this.toggle_results_chart_details(details_index, cx) {
                let anchor = details_scroll_anchor_for_click.clone();
                cx.on_next_frame(window, move |_, window, cx| {
                    scroll_results_content_anchor(&anchor, window, cx);
                });
            }
        }))
        .on_a11y_action(gpui::accesskit::Action::Click, move |_, window, app| {
            let anchor = details_scroll_anchor_for_a11y.clone();
            let _ = workbench_for_a11y.update(app, |this, cx| {
                window.focus(&details_focus_for_a11y, cx);
                if this.toggle_results_chart_details(details_index, cx) {
                    cx.on_next_frame(window, move |_, window, cx| {
                        scroll_results_content_anchor(&anchor, window, cx);
                    });
                }
            });
        })
        .child(if details_open {
            "Hide details"
        } else {
            "Show details"
        });
    // Keep this live-region node mounted across collapse and reopen. Replacing
    // it makes Orca's subsequent announcement target a defunct AT-SPI object.
    let details_accessible_text =
        chart_details_accessible_text(details_open, &accessible_description);
    let details_text = div()
        .w_full()
        .when(details_open, |paragraph| {
            paragraph.p_2().bg(rgb(PANEL_ALT)).rounded_md()
        })
        .when(!details_open, |paragraph| {
            paragraph.h(px(0.0)).overflow_hidden()
        })
        .text_xs()
        .text_color(rgb(BODY))
        .id(chart_detail_paragraph_id(details_index))
        .debug_selector(move || chart_detail_paragraph_id(details_index))
        .role(gpui::accesskit::Role::Paragraph)
        .aria_label(details_accessible_text.clone())
        .a11y_synthetic_children(|builder| {
            set_polite_live_region(builder.parent_node());
        })
        .child(details_accessible_text);

    let chart = div()
        .flex_1()
        .min_w(px(0.0))
        .flex()
        .flex_col()
        .gap_1()
        .p_2()
        .bg(rgb(PANEL))
        .border_1()
        .border_color(rgb(BORDER))
        .rounded_md()
        .id(match title {
            "Current" => "results-current-chart",
            "Terminal/load" => "results-voltage-chart",
            "Wire temp" => "results-temperature-chart",
            _ => "results-chart",
        })
        .anchor_scroll(Some(focus.scroll_anchor))
        .tab_index(focus.tab_index)
        .tab_stop(true)
        .track_focus(&focus.focus)
        .focus_visible(results_chart_focus_style)
        .role(gpui::accesskit::Role::Group)
        .aria_label(accessible_name)
        .child(
            div()
                .flex_none()
                .text_xs()
                .text_color(rgb(TEXT))
                .child(format!("{title} · {unit}")),
        )
        .child(
            div()
                .flex_none()
                .text_xs()
                .text_color(rgb(MUTED))
                .child(format!("Y* {range_label} {unit}")),
        )
        .child(graph_row)
        .child(time_axis)
        .children(line_legend)
        .child(
            div()
                .flex_none()
                .text_xs()
                .text_color(rgb(MUTED))
                .child(time_label),
        )
        .child(details_button)
        .into_any_element();

    PlotPanel {
        chart,
        details: details_text.into_any_element(),
    }
}

fn chart_details_accessible_text(details_open: bool, description: &str) -> String {
    if details_open {
        description.to_owned()
    } else {
        String::new()
    }
}

fn close_chart_details(details_open: &mut [bool; 3]) {
    details_open.fill(false);
}

fn plot_accessible_name(
    title: &str,
    unit: &str,
    reports: &[StepReport],
    lines: &[PlotLine],
    range: Option<PlotRange>,
) -> String {
    let report_count = reports.len();
    let report_label = if report_count == 1 {
        "report"
    } else {
        "reports"
    };
    let series = if lines.is_empty() {
        "No plotted series".to_owned()
    } else {
        lines
            .iter()
            .map(|line| line.label.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    };
    let time_range = reports.first().zip(reports.last()).map_or_else(
        || "time range unavailable".to_owned(),
        |(first, last)| {
            format!(
                "{}–{} s",
                format_axis_tick(first.time.get()),
                format_axis_tick(last.time.get())
            )
        },
    );
    let displayed_y_range = range.map_or_else(
        || format!("displayed Y range unavailable {unit}"),
        |range| {
            format!(
                "displayed Y range: {} {unit}",
                format_axis_range(range.min_value, range.max_value)
            )
        },
    );
    format!(
        "{title} chart, {series}, {report_count} {report_label}, {time_range}, {displayed_y_range}"
    )
}

fn chart_details_toggle_name(title: &str, expanded: bool) -> String {
    if expanded {
        format!("Hide exact data details for {title} chart")
    } else {
        format!("Show exact data details for {title} chart")
    }
}

fn plot_accessible_description(
    title: &str,
    unit: &str,
    reports: &[StepReport],
    lines: &[PlotLine],
    range: Option<PlotRange>,
    series_semantics: &str,
) -> String {
    let report_count = reports.len();
    let report_label = if report_count == 1 {
        "report sample"
    } else {
        "report samples"
    };
    let series = if lines.is_empty() {
        "No series are available".to_owned()
    } else {
        format!(
            "Series: {}.",
            lines
                .iter()
                .map(|line| line.label.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        )
    };
    let data_time = reports.first().zip(reports.last()).map_or_else(
        || "Data time range: unavailable".to_owned(),
        |(first, last)| {
            format!(
                "Data time range: {}–{} s.",
                format_retained_sample_value(first.time.get()),
                format_retained_sample_value(last.time.get())
            )
        },
    );
    let displayed_axes = range.map_or_else(
        || "No finite plotted samples; displayed axis ranges are unavailable.".to_owned(),
        |range| {
            format!(
                "Displayed time axis: {}–{} s. Displayed Y axis range: {}–{} {unit}. The X axis expands by 0.5 s on each side whenever data time bounds coincide. The displayed Y range uses 5% of the data span for varying values; near-constant values use 5% of max magnitude floored at 1 {unit}.",
                format_retained_sample_value(range.min_time_s),
                format_retained_sample_value(range.max_time_s),
                format_retained_sample_value(range.min_value),
                format_retained_sample_value(range.max_value),
            )
        },
    );
    let rendering = if report_count == 0 {
        "No report samples are retained; no curve is rendered."
    } else if report_count > DIRECT_SAMPLE_LIMIT {
        "The rendered curve uses a min/max envelope of actual report samples; every report remains retained for sample inspection."
    } else {
        "The rendered curve uses every retained report sample."
    };
    let semantics = if series_semantics.is_empty() {
        String::new()
    } else {
        format!(" {series_semantics}")
    };
    format!(
        "{title} chart. {report_count} {report_label}. {series} {data_time} {displayed_axes} {rendering}{semantics}"
    )
}

#[cfg(test)]
mod results_accessibility_tests {
    use super::{
        axis_ticks, chart_detail_paragraph_id, chart_details_accessible_text,
        chart_details_toggle_name, chart_sample_indices, close_chart_details, format_axis_range,
        format_axis_ticks, format_compact_sample_value, format_retained_sample_value,
        plot_accessible_description, plot_accessible_name, result_sample_copy,
        result_sample_details_toggle_name, result_sample_exact_details_label,
        result_sample_focus_target_after_navigation, result_sample_index,
        result_sample_live_description, result_sample_navigation_accessible_name,
        result_sample_navigation_tab_stops, result_sample_navigation_transition,
        results_chart_focus_style, set_simulation_action_accessibility_disabled,
        toggle_result_sample_details_state, view_tab_index, PlotLine, PlotLinePattern,
        PlotLineSampleCache, PlotRange, ResultPlotData, ResultSampleDirection, ACCENT,
        DIRECT_SAMPLE_LIMIT, LOAD_RESISTANCE_TAB_INDEX, RESULTS_CHART_DETAILS_TAB_INDICES,
        RESULTS_CHART_TAB_INDICES, RESULTS_NEXT_SAMPLE_TAB_INDEX,
        RESULTS_PREVIOUS_SAMPLE_TAB_INDEX, RESULTS_SAMPLE_DETAILS_TAB_INDEX,
    };
    use electrocad_simulation::{EnergyAccountingScope, EnergyLedger, StepReport};
    use electrocad_units::{Amps, Celsius, Joules, Ohms, Seconds, Volts, Watts};
    use gpui::{rgb, StyleRefinement, Styled};

    fn report(time_s: f64, current_a: f64, terminal_v: f64, load_v: f64) -> StepReport {
        StepReport {
            time: Seconds::new(time_s).unwrap(),
            elapsed: Seconds::new(1.0).unwrap(),
            state_of_charge: 0.9,
            battery_open_circuit_voltage: Volts::new(48.0).unwrap(),
            battery_terminal_voltage: Volts::new(terminal_v).unwrap(),
            current: Amps::new(current_a).unwrap(),
            load_voltage: Volts::new(load_v).unwrap(),
            load_power: Watts::new(current_a * load_v).unwrap(),
            conductor_average_temperatures: [
                Celsius::new(24.0).unwrap(),
                Celsius::new(24.5).unwrap(),
            ],
            conductor_resistances: [Ohms::new(0.1).unwrap(), Ohms::new(0.1).unwrap()],
            conductor_voltage_drops: [Volts::new(0.1).unwrap(), Volts::new(0.1).unwrap()],
            conductor_temperatures: [Celsius::new(25.0).unwrap(), Celsius::new(26.0).unwrap()],
            conductor_powers: [Watts::new(1.0).unwrap(), Watts::new(1.0).unwrap()],
            energy: EnergyLedger::default(),
            energy_accounting_scope: EnergyAccountingScope::BatteryReservoirAndConductors,
            energy_residual: Joules::ZERO,
            stop_event: None,
        }
    }

    #[test]
    fn chart_description_reports_data_and_displayed_ranges_for_a_single_sample() {
        let reports = vec![report(1.0, 2.0, 47.0, 46.0)];
        let lines = vec![PlotLine {
            label: "Circuit current".to_owned(),
            color: 0,
            pattern: PlotLinePattern::Solid,
            values: vec![2.0],
        }];
        let range = PlotRange::from_reports(&reports, &lines);
        let description = plot_accessible_description("Current", "A", &reports, &lines, range, "");

        assert!(description.contains("1 report sample"));
        assert!(description.contains("Series: Circuit current."));
        assert!(description.contains("Data time range: 1–1 s."));
        assert!(description.contains("Displayed time axis: 0.5–1.5 s."));
        assert!(description.contains("Displayed Y axis range: 1.9–2.1 A."));
        assert!(description.contains("5% of max magnitude floored at 1 A"));
        assert!(description.contains("every retained report sample"));
    }

    #[test]
    fn chart_range_summary_uses_the_precision_required_by_axis_ticks() {
        let minimum = 25.006_628_987_945_888;
        let maximum = 25.022_681_073_795_944;
        let ticks = axis_ticks(minimum, maximum, 2);

        assert_eq!(format_axis_ticks(&ticks), ["25.007", "25.015", "25.023"]);
        assert_eq!(format_axis_range(minimum, maximum), "25.007–25.023");

        let reports = vec![report(1.0, 2.0, 47.0, 46.0), report(2.0, 2.0, 47.0, 46.0)];
        let lines = vec![PlotLine {
            label: "Outbound wire".to_owned(),
            color: 0,
            pattern: PlotLinePattern::Solid,
            values: vec![minimum, maximum],
        }];
        let range = Some(PlotRange {
            min_time_s: 1.0,
            max_time_s: 2.0,
            min_value: minimum,
            max_value: maximum,
        });
        let accessible_name =
            plot_accessible_name("Wire temperature", "°C", &reports, &lines, range);

        assert!(accessible_name.contains("displayed Y range: 25.007–25.023 °C"));
        let exact_details =
            plot_accessible_description("Wire temperature", "°C", &reports, &lines, range, "");
        assert!(exact_details.contains(&format!(
            "Displayed Y axis range: {}–{} °C.",
            format_retained_sample_value(minimum),
            format_retained_sample_value(maximum)
        )));
    }

    #[test]
    fn chart_focus_style_changes_color_without_overriding_border_width() {
        let focused = results_chart_focus_style(StyleRefinement::default());
        let expected = StyleRefinement::default().border_color(rgb(ACCENT));

        assert_eq!(focused, expected);
    }

    #[test]
    fn chart_range_summary_keeps_compact_labels_when_tick_labels_are_unique() {
        assert_eq!(
            format_axis_ticks(&axis_ticks(1.9, 2.1, 2)),
            ["1.9", "2", "2.1"]
        );
        assert_eq!(format_axis_range(1.9, 2.1), "1.9–2.1");
    }

    #[test]
    fn chart_range_summary_preserves_sign_and_scientific_axis_precision() {
        assert_eq!(
            format_axis_range(-25.022_681_073_795_944, -25.006_628_987_945_888),
            "-25.023–-25.007"
        );
        assert_eq!(
            format_axis_range(1.0001e-6, 1.0009e-6),
            "1.0001e-6–1.0009e-6"
        );
    }

    #[test]
    fn result_plot_data_preserves_report_values_ranges_and_shared_times() {
        let reports = vec![
            report(1.0, 2.0, 47.0, 46.0),
            report(2.0, 3.0, 45.0, 44.0),
            report(3.0, 4.0, 43.0, 42.0),
        ];
        let plot = ResultPlotData::from_reports(
            &reports,
            ["Outbound wire".to_owned(), "Return wire".to_owned()],
        );

        assert_eq!(plot.times.as_ref(), [1.0, 2.0, 3.0]);
        assert_eq!(plot.current.lines[0].values, [2.0, 3.0, 4.0]);
        assert_eq!(
            plot.voltage.lines[0].values,
            reports
                .iter()
                .map(|sample| sample.battery_terminal_voltage.get())
                .collect::<Vec<_>>()
        );
        assert_eq!(
            plot.voltage.lines[1].values,
            reports
                .iter()
                .map(|sample| sample.load_voltage.get())
                .collect::<Vec<_>>()
        );
        assert_eq!(
            plot.temperature.lines[0].values,
            reports
                .iter()
                .map(|sample| sample.conductor_temperatures[0].get())
                .collect::<Vec<_>>()
        );
        assert_eq!(
            plot.temperature.lines[1].values,
            reports
                .iter()
                .map(|sample| sample.conductor_temperatures[1].get())
                .collect::<Vec<_>>()
        );
        for chart in [&plot.current, &plot.voltage, &plot.temperature] {
            assert_eq!(chart.range, PlotRange::from_reports(&reports, &chart.lines));
        }
    }

    #[test]
    fn chart_sample_cache_reuses_exact_envelope_and_recomputes_after_resize() {
        let reports: Vec<_> = (0..=DIRECT_SAMPLE_LIMIT)
            .map(|index| report(index as f64, 2.0, 47.0, 46.0))
            .collect();
        let times: Vec<_> = reports.iter().map(|sample| sample.time.get()).collect();
        let values: Vec<_> = (0..=DIRECT_SAMPLE_LIMIT)
            .map(|index| ((index as f64) * 0.07).sin())
            .collect();
        let line = PlotLine {
            label: "Cached signal".to_owned(),
            color: 0,
            pattern: PlotLinePattern::Solid,
            values: values.clone(),
        };
        let range = PlotRange::from_reports(&reports, &[line]).unwrap();
        let cache = PlotLineSampleCache::default();
        let expected_at_initial_width = chart_sample_indices(&times, &values, range, 48.0);

        let (first, first_was_hit) = cache.indices_for(&times, &values, range, 48.0);
        assert!(!first_was_hit);
        assert_eq!(first.as_ref(), expected_at_initial_width.as_slice());

        let (second, second_was_hit) = cache.indices_for(&times, &values, range, 48.0);
        assert!(second_was_hit);
        assert!(std::sync::Arc::ptr_eq(&first, &second));

        let expected_after_resize = chart_sample_indices(&times, &values, range, 49.0);
        let (resized, resize_was_hit) = cache.indices_for(&times, &values, range, 49.0);
        assert!(!resize_was_hit);
        assert_eq!(resized.as_ref(), expected_after_resize.as_slice());

        let (returned, returning_width_was_hit) = cache.indices_for(&times, &values, range, 48.0);
        assert!(!returning_width_was_hit);
        assert_eq!(returned.as_ref(), expected_at_initial_width.as_slice());
    }

    #[test]
    fn chart_focus_name_is_compact_and_full_details_remain_on_demand() {
        let reports: Vec<_> = (0..=DIRECT_SAMPLE_LIMIT)
            .map(|index| report(index as f64 + 1.0, 2.0, 47.0, 46.0))
            .collect();
        let values: Vec<_> = (0..=DIRECT_SAMPLE_LIMIT)
            .map(|index| 1.0 + index as f64 / DIRECT_SAMPLE_LIMIT as f64)
            .collect();
        let lines = vec![PlotLine {
            label: "Circuit current".to_owned(),
            color: 0,
            pattern: PlotLinePattern::Solid,
            values,
        }];
        let range = PlotRange::from_reports(&reports, &lines);
        let focus_name = plot_accessible_name("Current", "A", &reports, &lines, range);
        let details = plot_accessible_description("Current", "A", &reports, &lines, range, "");

        assert_eq!(
            focus_name,
            "Current chart, Circuit current, 513 reports, 1–513 s, displayed Y range: 0.95–2.05 A"
        );
        assert!(!focus_name.contains("min/max envelope"));
        assert!(!focus_name.contains("X axis expands"));
        assert!(details.contains("Series: Circuit current."));
        assert!(details.contains("Data time range: 1–513 s."));
        assert!(details.contains("Displayed Y axis range: 0.95–2.05 A."));
        assert!(details.contains("5% of the data span"));
        assert!(details.contains("min/max envelope of actual report samples"));
        assert_eq!(chart_details_accessible_text(false, &details), "");
        assert_eq!(chart_details_accessible_text(true, &details), details);
        assert_eq!(chart_details_accessible_text(false, &details), "");
        assert_eq!(
            chart_details_toggle_name("Current", false),
            "Show exact data details for Current chart"
        );
        assert_eq!(
            chart_details_toggle_name("Current", true),
            "Hide exact data details for Current chart"
        );
    }

    #[test]
    fn chart_disclosures_close_when_results_are_replaced_or_reset() {
        let mut details_open = [true, false, true];

        close_chart_details(&mut details_open);

        assert_eq!(details_open, [false; 3]);
    }

    #[test]
    fn chart_detail_paragraph_ids_remain_stable_and_chart_specific() {
        assert_eq!(chart_detail_paragraph_id(0), "results-chart-details-0");
        assert_eq!(chart_detail_paragraph_id(1), "results-chart-details-1");
        assert_eq!(chart_detail_paragraph_id(2), "results-chart-details-2");
        assert_ne!(chart_detail_paragraph_id(0), chart_detail_paragraph_id(1));
        assert_ne!(chart_detail_paragraph_id(1), chart_detail_paragraph_id(2));
    }

    #[test]
    fn chart_accessible_description_preserves_submillisecond_data_time_and_expansion_rule() {
        let time_s = 0.000_001_23;
        let reports = vec![report(time_s, 2.0, 47.0, 46.0)];
        let lines = vec![PlotLine {
            label: "Circuit current".to_owned(),
            color: 0,
            pattern: PlotLinePattern::Solid,
            values: vec![2.0],
        }];
        let description = plot_accessible_description(
            "Current",
            "A",
            &reports,
            &lines,
            PlotRange::from_reports(&reports, &lines),
            "",
        );

        let time = format_retained_sample_value(time_s);
        assert!(description.contains(&format!("Data time range: {time}–{time} s.")));
        assert!(description.contains(
            "The X axis expands by 0.5 s on each side whenever data time bounds coincide."
        ));
        assert!(description.contains("Displayed time axis:"));
    }

    #[test]
    fn empty_chart_description_reports_no_samples_and_no_rendered_curve() {
        let lines = vec![PlotLine {
            label: "Circuit current".to_owned(),
            color: 0,
            pattern: PlotLinePattern::Solid,
            values: Vec::new(),
        }];
        let description = plot_accessible_description("Current", "A", &[], &lines, None, "");

        assert!(description.contains("0 report samples"));
        assert!(description.contains("Data time range: unavailable"));
        assert!(description.contains("displayed axis ranges are unavailable"));
        assert!(description.contains("No report samples are retained; no curve is rendered."));
        assert!(!description.contains("every retained report sample"));
    }

    #[test]
    fn chart_description_uses_a_shared_range_for_multiple_series_and_explains_envelopes() {
        let reports = vec![report(0.0, 1.0, 47.0, 46.0), report(2.0, 2.0, 45.0, 44.0)];
        let lines = vec![
            PlotLine {
                label: "Outbound".to_owned(),
                color: 0,
                pattern: PlotLinePattern::Solid,
                values: vec![25.0, 26.0],
            },
            PlotLine {
                label: "Return".to_owned(),
                color: 0,
                pattern: PlotLinePattern::Dashed,
                values: vec![-10.0, 35.0],
            },
        ];
        let range = PlotRange::from_reports(&reports, &lines).unwrap();
        assert_eq!(range.min_value, -12.25);
        assert_eq!(range.max_value, 37.25);
        let summary = plot_accessible_description(
            "Wire temp",
            "°C",
            &reports,
            &lines,
            Some(range),
            "Conductor temperatures are post-step values.",
        );
        assert!(summary.contains("Series: Outbound, Return."));
        assert!(summary.contains("Displayed Y axis range: -12.25–37.25 °C."));
        assert!(summary.contains("Conductor temperatures are post-step values."));

        let many_reports: Vec<_> = (0..=DIRECT_SAMPLE_LIMIT)
            .map(|index| report(index as f64, 1.0, 47.0, 46.0))
            .collect();
        let many_lines = vec![PlotLine {
            label: "Outbound".to_owned(),
            color: 0,
            pattern: PlotLinePattern::Solid,
            values: vec![25.0; many_reports.len()],
        }];
        let many_range = PlotRange::from_reports(&many_reports, &many_lines);
        let envelope = plot_accessible_description(
            "Wire temp",
            "°C",
            &many_reports,
            &many_lines,
            many_range,
            "",
        );
        assert!(envelope.contains("513 report samples"));
        assert!(envelope.contains("min/max envelope of actual report samples"));
        assert!(envelope.contains("every report remains retained"));
    }

    #[test]
    fn chart_range_padding_uses_the_near_constant_one_unit_floor() {
        let reports = vec![report(0.0, 0.0, 47.0, 46.0), report(1.0, 0.0, 47.0, 46.0)];
        let lines = vec![PlotLine {
            label: "Current".to_owned(),
            color: 0,
            pattern: PlotLinePattern::Solid,
            values: vec![0.0, 0.0],
        }];
        let range = PlotRange::from_reports(&reports, &lines).unwrap();
        assert_eq!(range.min_value, -0.05);
        assert_eq!(range.max_value, 0.05);
    }

    #[test]
    fn result_sample_selection_saturates_at_bounds_and_clamps_stale_indices() {
        assert_eq!(result_sample_index(0, 0, ResultSampleDirection::Next), None);
        assert_eq!(
            result_sample_index(0, 1, ResultSampleDirection::Previous),
            Some(0)
        );
        assert_eq!(
            result_sample_index(0, 1, ResultSampleDirection::Next),
            Some(0)
        );
        assert_eq!(
            result_sample_index(0, 3, ResultSampleDirection::Previous),
            Some(0)
        );
        assert_eq!(
            result_sample_index(0, 3, ResultSampleDirection::Next),
            Some(1)
        );
        assert_eq!(
            result_sample_index(2, 3, ResultSampleDirection::Next),
            Some(2)
        );
        assert_eq!(
            result_sample_index(usize::MAX, 3, ResultSampleDirection::Previous),
            Some(1)
        );
    }

    #[test]
    fn one_accessible_sample_activation_moves_exactly_one_report() {
        let after_one_activation =
            result_sample_index(1801, 3600, ResultSampleDirection::Next).unwrap();
        assert_eq!(after_one_activation, 1802);
        assert_eq!(
            result_sample_navigation_tab_stops(true, after_one_activation, 3600),
            [true, true],
            "one Next action enables both neighboring sample controls"
        );
    }

    #[test]
    fn result_sample_controls_follow_results_and_precede_design_controls() {
        assert_eq!(
            view_tab_index(true) + 1,
            RESULTS_CHART_TAB_INDICES[0],
            "the first chart follows the Results tab"
        );
        assert_eq!(
            RESULTS_CHART_TAB_INDICES,
            [
                RESULTS_CHART_TAB_INDICES[0],
                RESULTS_CHART_TAB_INDICES[0] + 1,
                RESULTS_CHART_TAB_INDICES[0] + 2,
            ],
            "Current, Terminal/load, and Wire temp are consecutive chart stops"
        );
        assert_eq!(
            RESULTS_CHART_TAB_INDICES[2] + 1,
            RESULTS_CHART_DETAILS_TAB_INDICES[0],
            "the first exact-details disclosure follows the chart summaries"
        );
        assert_eq!(
            RESULTS_CHART_DETAILS_TAB_INDICES,
            [
                RESULTS_CHART_TAB_INDICES[2] + 1,
                RESULTS_CHART_TAB_INDICES[2] + 2,
                RESULTS_CHART_TAB_INDICES[2] + 3,
            ],
            "the three exact-details disclosures follow the chart groups"
        );
        assert_eq!(
            RESULTS_CHART_DETAILS_TAB_INDICES[2] + 1,
            RESULTS_PREVIOUS_SAMPLE_TAB_INDEX,
            "sample navigation follows all exact-details disclosures"
        );
        assert_eq!(
            RESULTS_PREVIOUS_SAMPLE_TAB_INDEX + 1,
            RESULTS_NEXT_SAMPLE_TAB_INDEX
        );
        assert_eq!(
            RESULTS_NEXT_SAMPLE_TAB_INDEX + 1,
            RESULTS_SAMPLE_DETAILS_TAB_INDEX,
            "exact sample disclosure follows both navigation controls"
        );
        assert_eq!(
            RESULTS_SAMPLE_DETAILS_TAB_INDEX + 1,
            LOAD_RESISTANCE_TAB_INDEX,
            "design controls follow the sample disclosure"
        );
        assert_eq!(
            result_sample_navigation_tab_stops(true, 2, 3),
            [true, false],
            "the default last sample exposes Previous and skips unavailable Next"
        );
        assert_eq!(
            result_sample_navigation_tab_stops(true, 0, 3),
            [false, true],
            "the first sample skips unavailable Previous and exposes Next"
        );
        assert_eq!(
            result_sample_navigation_tab_stops(true, 0, 1),
            [false, false],
            "one sample has no redundant navigation stops"
        );
        assert_eq!(
            result_sample_navigation_tab_stops(false, 2, 3),
            [false, false],
            "the non-Results view has no sample navigation tab stops"
        );
    }

    #[test]
    fn unavailable_previous_at_first_sample_keeps_explanation_and_leaves_tab_order() {
        let [previous_tab_stop, next_tab_stop] = result_sample_navigation_tab_stops(true, 0, 3);

        assert!(!previous_tab_stop);
        assert!(next_tab_stop);
        assert_eq!(
            result_sample_navigation_accessible_name(ResultSampleDirection::Previous, false),
            "Previous retained simulation sample, unavailable"
        );
        assert_eq!(
            result_sample_navigation_accessible_name(ResultSampleDirection::Next, true),
            "Next retained simulation sample"
        );

        let mut previous = gpui::accesskit::Node::new(gpui::accesskit::Role::Button);
        set_simulation_action_accessibility_disabled(&mut previous, true);
        assert!(previous.is_disabled());

        let [previous_tab_stop, next_tab_stop] = result_sample_navigation_tab_stops(true, 2, 3);
        assert!(previous_tab_stop);
        assert!(!next_tab_stop);
        assert_eq!(
            result_sample_navigation_accessible_name(ResultSampleDirection::Previous, true),
            "Previous retained simulation sample"
        );
        assert_eq!(
            result_sample_navigation_accessible_name(ResultSampleDirection::Next, false),
            "Next retained simulation sample, unavailable"
        );
    }

    #[test]
    fn focused_previous_reaching_first_sample_moves_focus_to_next() {
        assert_eq!(
            result_sample_focus_target_after_navigation(
                1,
                2,
                ResultSampleDirection::Previous,
                true,
            ),
            Some(ResultSampleDirection::Next),
            "a focused Previous action should move focus to the enabled control"
        );
        assert_eq!(
            result_sample_focus_target_after_navigation(
                1,
                2,
                ResultSampleDirection::Previous,
                false,
            ),
            None,
            "an action whose control does not own focus does not redirect focus"
        );
        assert_eq!(
            result_sample_focus_target_after_navigation(
                2,
                3,
                ResultSampleDirection::Previous,
                true,
            ),
            None,
            "moving to a non-boundary sample preserves focus on Previous"
        );
        assert_eq!(
            result_sample_focus_target_after_navigation(
                0,
                2,
                ResultSampleDirection::Previous,
                true,
            ),
            None,
            "an unavailable action cannot redirect focus"
        );
        assert_eq!(
            result_sample_focus_target_after_navigation(1, 2, ResultSampleDirection::Next, true,),
            None,
            "a non-boundary Next action preserves focus on Next"
        );
    }

    #[test]
    fn focused_next_reaching_last_sample_moves_focus_to_previous() {
        assert_eq!(
            result_sample_focus_target_after_navigation(0, 2, ResultSampleDirection::Next, true,),
            Some(ResultSampleDirection::Previous),
            "a focused Next action should move focus to the enabled control"
        );
        assert_eq!(
            result_sample_focus_target_after_navigation(0, 2, ResultSampleDirection::Next, false,),
            None,
            "an action whose control does not own focus does not redirect focus"
        );
        assert_eq!(
            result_sample_focus_target_after_navigation(0, 3, ResultSampleDirection::Next, true,),
            None,
            "moving to a non-final sample preserves focus on Next"
        );
        assert_eq!(
            result_sample_focus_target_after_navigation(1, 2, ResultSampleDirection::Next, true,),
            None,
            "an unavailable Next action cannot redirect focus"
        );
    }

    #[test]
    fn selected_sample_copy_uses_one_retained_report_and_names_post_step_temperatures() {
        let reports = vec![report(0.0, 1.0, 47.0, 46.0), report(1.0, 2.0, 45.0, 44.0)];
        let copy =
            result_sample_copy(1, &reports, ["Outbound · Cu AWG14", "Return · Al AWG14"]).unwrap();

        assert_eq!(copy.position, "Sample 2 of 2 · t = 1 s");
        assert!(copy.electrical_values.contains("Circuit current: 2 A"));
        assert!(copy
            .electrical_values
            .contains("Battery terminal voltage: 45 V"));
        assert!(copy.electrical_values.contains("Load voltage: 44 V"));
        assert!(copy
            .conductor_temperatures
            .contains("Outbound · Cu AWG14: 25 °C (end-of-step)"));
        assert!(copy
            .conductor_temperatures
            .contains("Return · Al AWG14: 26 °C (end-of-step)"));
        assert!(copy
            .accessible_summary
            .contains("End-of-step conductor temperatures"));

        let stale = result_sample_copy(usize::MAX, &reports, ["Outbound", "Return"]).unwrap();
        assert_eq!(stale.position, "Sample 2 of 2 · t = 1 s");
    }

    #[test]
    fn sample_values_use_compact_visible_precision_and_keep_exact_accessible_values() {
        let reports = vec![report(
            0.000_001_23,
            0.000_000_123,
            47.123_456_789,
            46.987_654_321,
        )];
        let copy = result_sample_copy(0, &reports, ["Outbound", "Return"]).unwrap();

        assert!(copy.position.contains("t = 0.00000123 s"));
        assert!(copy.electrical_values.contains("1.23e-7 A"));
        assert!(copy.electrical_values.contains("47.123457 V"));
        assert!(copy.electrical_values.contains("46.987654 V"));
        assert!(copy.conductor_temperatures.contains("25 °C"));
        assert!(copy.accessible_summary.contains("0.000000123 A"));
        assert!(copy.accessible_summary.contains("47.123456789 V"));
        assert!(copy.accessible_summary.contains("Outbound: 25 °C"));
        assert_eq!(format_retained_sample_value(-0.0), "0");
        assert_eq!(format_retained_sample_value(f64::NAN), "Invalid");
    }

    #[test]
    fn concise_sample_announcement_keeps_full_precision_in_the_disclosure_copy() {
        let reports = vec![report(
            0.000_001_23,
            0.000_000_123,
            47.123_456_789,
            46.987_654_321,
        )];
        let copy = result_sample_copy(0, &reports, ["Outbound", "Return"]).unwrap();
        let announcement = result_sample_live_description();

        assert!(copy
            .accessible_summary
            .contains("Circuit current: 0.000000123 A"));
        assert!(copy
            .accessible_summary
            .contains("Battery terminal voltage: 47.123456789 V"));
        assert!(copy.accessible_summary.contains("Outbound: 25 °C"));
        assert!(!announcement.contains("0.000000123"));
        assert!(!announcement.contains("47.123456789"));
        assert!(!announcement.contains("Outbound: 25 °C"));
        assert_eq!(
            announcement,
            "Visible values are rounded; Show exact sample values reveals full precision."
        );
        assert!(announcement.split_whitespace().count() <= 12);
    }

    #[test]
    fn exact_sample_details_label_is_empty_when_closed_and_full_when_open() {
        let exact = "Sample 7 of 3600. Circuit current: 1.234567890123 A.";

        assert_eq!(result_sample_exact_details_label(false, exact), "");
        assert_eq!(result_sample_exact_details_label(true, exact), exact);
        assert_eq!(result_sample_exact_details_label(false, exact), "");
    }

    #[test]
    fn sample_details_toggle_name_and_navigation_state_are_explicit() {
        assert_eq!(
            result_sample_details_toggle_name(false, true),
            "Show exact sample values"
        );
        assert_eq!(
            result_sample_details_toggle_name(true, true),
            "Hide exact sample values"
        );
        assert_eq!(
            result_sample_details_toggle_name(false, false),
            "Show exact sample values, unavailable"
        );

        assert!(toggle_result_sample_details_state(false));
        assert!(!toggle_result_sample_details_state(true));
        assert_eq!(
            result_sample_navigation_transition(1, 3, ResultSampleDirection::Next),
            Some((2, false)),
            "moving to a different report closes the exact-values disclosure"
        );
        assert_eq!(
            result_sample_navigation_transition(2, 3, ResultSampleDirection::Next),
            None,
            "an unavailable boundary action does not change sample selection"
        );
    }

    #[test]
    fn compact_sample_value_format_preserves_small_large_and_rounded_integer_values() {
        assert_eq!(
            format_compact_sample_value(1.991_955_538_419_545_4),
            "1.9919555"
        );
        assert_eq!(
            format_compact_sample_value(47.840_672_356_926_43),
            "47.840672"
        );
        assert_eq!(
            format_compact_sample_value(25.327_233_609_875_993),
            "25.327234"
        );
        assert_eq!(
            format_compact_sample_value(0.000_123_456_789),
            "1.2345679e-4"
        );
        assert_eq!(format_compact_sample_value(999_999_999.9), "1e9");
        assert_eq!(format_compact_sample_value(0.0), "0");
        assert_eq!(format_compact_sample_value(f64::INFINITY), "Invalid");
        assert_eq!(format_compact_sample_value(f64::NAN), "Invalid");
    }
}

fn legend_line_swatch(color: u32, pattern: PlotLinePattern) -> AnyElement {
    match pattern {
        PlotLinePattern::Solid => div()
            .w(px(12.0))
            .h(px(2.0))
            .bg(rgb(color))
            .into_any_element(),
        PlotLinePattern::Dashed => div()
            .flex()
            .flex_row()
            .gap(px(2.0))
            .children((0..3).map(|_| div().w(px(3.0)).h(px(2.0)).bg(rgb(color))))
            .into_any_element(),
    }
}

fn paint_chart_line(
    window: &mut Window,
    x1: f32,
    y1: f32,
    x2: f32,
    y2: f32,
    color: u32,
    width: f32,
) {
    let mut builder = gpui::PathBuilder::stroke(px(width));
    builder.move_to(point(px(x1), px(y1)));
    builder.line_to(point(px(x2), px(y2)));
    if let Ok(path) = builder.build() {
        window.paint_path(path, rgb(color));
    }
}

fn energy_ledger_panel(result: &ResultSnapshot) -> AnyElement {
    let ledger = result.ledger;
    let residual = ledger.residual().map(|value| value.get());
    let terms = [
        (
            "Battery chemical decrease",
            "Energy removed from the battery reservoir",
            ledger.battery_chemical_decrease.get(),
        ),
        (
            "Battery internal-resistance heat",
            "External battery thermal sink",
            ledger.battery_internal_heat.get(),
        ),
        (
            "Load energy",
            "Delivered across the boundary to the external resistor",
            ledger.load_energy.get(),
        ),
        (
            "Wire stored heat · aggregate",
            "Combined change in outbound + return wire thermal stores; no per-wire ledger split is exposed",
            ledger.wire_stored_heat.get(),
        ),
        (
            "Net wire-to-ambient convection · aggregate",
            "Signed combined convection from outbound + return wires to ambient; negative means ambient warms the wires",
            ledger.wire_heat_to_ambient.get(),
        ),
    ];
    let rows = terms
        .into_iter()
        .map(|(name, description, value)| energy_row(name, description, format!("{value:.6e} J")));
    let scope = match result.scope {
        EnergyAccountingScope::BatteryReservoirAndConductors => {
            "Stores inside the boundary: battery chemical reservoir and both wire thermal nodes. Load energy and battery internal-resistance heat leave. Net wire-to-ambient convection is signed; negative values mean heat enters from ambient."
        }
    };
    div()
        .flex_none()
        .flex()
        .flex_col()
        .gap_2()
        .p_3()
        .bg(rgb(PANEL))
        .border_1()
        .border_color(rgb(BORDER))
        .rounded_md()
        .child(section_label("Final energy ledger · joules"))
        .child(
            div()
                .text_xs()
                .text_color(rgb(MUTED))
                .child(scope),
        )
        .children(rows)
        .child(energy_row(
            "Numerical residual",
            "Battery chemical decrease − battery heat − load energy − wire stored heat − ambient heat",
            residual.map_or_else(|error| format!("Unavailable · {error}"), |value| {
                format!("{value:.6e} J")
            }),
        ))
        .into_any_element()
}

fn energy_row(label: &'static str, description: &'static str, value: String) -> AnyElement {
    div()
        .flex()
        .flex_row()
        .items_start()
        .gap_2()
        .py_1()
        .border_t_1()
        .border_color(rgb(BORDER))
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .flex()
                .flex_col()
                .gap_1()
                .child(div().text_xs().text_color(rgb(TEXT)).child(label))
                .child(div().text_xs().text_color(rgb(MUTED)).child(description)),
        )
        .child(
            div()
                .w(px(116.0))
                .flex_none()
                .text_xs()
                .text_color(rgb(BODY))
                .child(value),
        )
        .into_any_element()
}

#[allow(clippy::too_many_arguments)]
fn tolerance_panel(
    cx: &mut Context<Workbench>,
    absolute_input: &str,
    relative_input: &str,
    display: &ToleranceDisplay,
    residual_j: f64,
    absolute_focus: FocusHandle,
    relative_focus: FocusHandle,
    assess_focus: FocusHandle,
) -> AnyElement {
    let (status, status_color) = match display {
        ToleranceDisplay::NoLimit => (
            "NO LIMIT · choose and apply both tolerances".to_owned(),
            GOLD,
        ),
        ToleranceDisplay::Invalid(error) => (format!("INVALID · NO LIMIT · {error}"), ORANGE),
        ToleranceDisplay::Assessed(assessment) if assessment.within_tolerance => {
            ("WITHIN TOLERANCE".to_owned(), GOOD)
        }
        ToleranceDisplay::Assessed(_) => ("EXCEEDED TOLERANCE".to_owned(), ORANGE),
    };
    let result_details = match display {
        ToleranceDisplay::Assessed(assessment) => div()
            .flex_none()
            .flex()
            .flex_row()
            .flex_wrap()
            .gap_3()
            .text_xs()
            .text_color(rgb(BODY))
            .child(format!("Residual: {:.6e} J", assessment.residual.get()))
            .child(format!("Scale: {:.6e} J", assessment.scale.get()))
            .child(format!(
                "Allowed |residual|: {:.6e} J",
                assessment.allowed_residual.get()
            ))
            .into_any_element(),
        _ => div()
            .text_xs()
            .text_color(rgb(MUTED))
            .child(format!(
                "Raw residual: {residual_j:.6e} J · no pass/fail limit applied"
            ))
            .into_any_element(),
    };
    let apply = div()
        .px_3()
        .py_2()
        .bg(rgb(0x163038))
        .border_1()
        .border_color(rgb(ACCENT))
        .rounded_md()
        .text_xs()
        .text_color(rgb(ACCENT))
        .id("assess-energy-tolerance")
        .tab_index(ASSESS_ENERGY_TOLERANCE_TAB_INDEX)
        .track_focus(&assess_focus)
        .focus_visible(|style| style.border_2().border_color(rgb(ACCENT)))
        .role(gpui::accesskit::Role::Button)
        .aria_label("Apply energy residual tolerance and assess ledger")
        .on_click(cx.listener(move |this, _, _, cx| {
            this.tolerance_applied = true;
            cx.notify();
        }))
        .on_key_down(cx.listener(|_, event: &KeyDownEvent, window, cx| {
            if event.keystroke.key == "tab" {
                if event.keystroke.modifiers.shift {
                    window.focus_prev(cx);
                } else {
                    window.focus_next(cx);
                }
                window.prevent_default();
            }
        }))
        .child("Apply & assess");
    div()
        .flex_none()
        .flex()
        .flex_col()
        .gap_2()
        .p_3()
        .bg(rgb(PANEL))
        .border_1()
        .border_color(rgb(BORDER))
        .rounded_md()
        .child(section_label("Residual tolerance · explicit, no default"))
        .child(
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .items_end()
                .gap_2()
                .child(numeric_tolerance_field(
                    cx,
                    ToleranceField::Absolute,
                    "Absolute tolerance · J",
                    absolute_input,
                    absolute_focus,
                ))
                .child(numeric_tolerance_field(
                    cx,
                    ToleranceField::Relative,
                    "Relative tolerance · fraction",
                    relative_input,
                    relative_focus,
                ))
                .child(apply),
        )
        .child(
            div()
                .text_xs()
                .text_color(rgb(status_color))
                .child(status),
        )
        .child(result_details)
        .child(
            div()
                .text_xs()
                .text_color(rgb(DIM))
                .child("Allowed bound = absolute J + relative fraction × sum of absolute ledger terms. Assessment checks this ledger residual only; it is not a model-fidelity validation."),
        )
        .into_any_element()
}

fn numeric_tolerance_field(
    cx: &mut Context<Workbench>,
    field: ToleranceField,
    label: &'static str,
    value: &str,
    focus: FocusHandle,
) -> AnyElement {
    let input_text = value.to_owned();
    let numeric_value = accessible_numeric_value(&input_text);
    let display = tolerance_input_display(&input_text).to_owned();
    let text_cursor = input_text.chars().count();
    let workbench = cx.entity().downgrade();
    let mut input = div()
        .w_full()
        .px_2()
        .py_2()
        .bg(rgb(PANEL_ALT))
        .border_1()
        .border_color(rgb(BORDER))
        .rounded_md()
        .text_sm()
        .text_color(rgb(if input_text.is_empty() { DIM } else { TEXT }))
        .id(match field {
            ToleranceField::Absolute => "absolute-tolerance-input",
            ToleranceField::Relative => "relative-tolerance-input",
        })
        .tab_index(tolerance_field_tab_index(field))
        .track_focus(&focus)
        .focus_visible(|style| style.border_2().border_color(rgb(ACCENT)))
        .role(gpui::accesskit::Role::TextInput)
        .aria_label(label)
        .aria_value(input_text.clone())
        .aria_placeholder(OPTIONAL_TOLERANCE_PLACEHOLDER)
        .aria_min_numeric_value(0.0)
        .aria_description(
            "Enter a finite nonnegative number to set a tolerance limit. Leave blank for no tolerance limit.",
        )
        .a11y_synthetic_children(move |builder| {
            push_accessible_text_input(builder, &input_text, None, text_cursor);
        })
        .on_click(cx.listener(move |_, _, window, cx| {
            window.focus(&focus, cx);
        }))
        .on_a11y_action(gpui::accesskit::Action::SetValue, {
            let workbench = workbench.clone();
            move |action_data, _, cx| {
                let Some(gpui::accesskit::ActionData::NumericValue(value)) = action_data else {
                    return;
                };
                let Some(value) = accessible_nonnegative_numeric_draft(*value) else {
                    return;
                };
                let _ = workbench.update(cx, |this, cx| {
                    let input = match field {
                        ToleranceField::Absolute => &mut this.absolute_tolerance_input,
                        ToleranceField::Relative => &mut this.relative_tolerance_input,
                    };
                    *input = value;
                    this.tolerance_applied = false;
                    cx.notify();
                });
            }
        });
    if let Some(value) = numeric_value {
        input = input.aria_numeric_value(value);
    }
    let input = input.on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
        let input = match field {
            ToleranceField::Absolute => &mut this.absolute_tolerance_input,
            ToleranceField::Relative => &mut this.relative_tolerance_input,
        };
        if update_numeric_input(input, &event.keystroke) {
            this.tolerance_applied = false;
            cx.notify();
            window.prevent_default();
        } else if event.keystroke.key == "tab" {
            if event.keystroke.modifiers.shift {
                window.focus_prev(cx);
            } else {
                window.focus_next(cx);
            }
            window.prevent_default();
        } else if event.keystroke.key == "enter" {
            this.tolerance_applied = true;
            cx.notify();
            window.prevent_default();
        }
    }));
    div()
        .w(px(168.0))
        .flex_none()
        .flex()
        .flex_col()
        .gap_1()
        .child(div().text_xs().text_color(rgb(MUTED)).child(label))
        .child(input.child(display))
        .into_any_element()
}

fn update_numeric_input(input: &mut String, keystroke: &gpui::Keystroke) -> bool {
    match keystroke.key.as_str() {
        "backspace" => {
            input.pop();
            true
        }
        "delete" => {
            input.clear();
            true
        }
        "a" if keystroke.modifiers.control || keystroke.modifiers.platform => {
            input.clear();
            true
        }
        key if key.len() == 1
            && (key.as_bytes()[0].is_ascii_digit()
                || matches!(key, "." | "-" | "+" | "e" | "E")) =>
        {
            input.push_str(key);
            true
        }
        _ => false,
    }
}

fn accessible_numeric_value(input: &str) -> Option<f64> {
    input.parse::<f64>().ok().filter(|value| value.is_finite())
}

fn accessible_nonnegative_numeric_draft(value: f64) -> Option<String> {
    (value.is_finite() && value >= 0.0).then(|| value.to_string())
}

fn apply_target_time_keystroke(
    input: &mut String,
    keystroke: &gpui::Keystroke,
    session: Option<&RunSession>,
) -> Option<String> {
    if !update_numeric_input(input, keystroke) {
        return None;
    }
    Some(target_time_validation_status(input, session))
}

fn target_time_validation_status(input: &str, session: Option<&RunSession>) -> String {
    let current_time_s = session.map_or(0.0, |session| session.state.time().get());
    match parse_absolute_target(input, current_time_s) {
        Ok(_) => "Target edited · choose Run Until".to_owned(),
        Err(error) => format!("Run Until unavailable · {error}"),
    }
}

#[allow(clippy::too_many_arguments)]
fn simulation_bar(
    cx: &mut Context<Workbench>,
    command: Option<WorkerCommand>,
    status: &str,
    start_announcement: Option<(u64, &'static str)>,
    terminal_announcement: Option<&str>,
    result: Option<&ResultSnapshot>,
    model_error: Option<&str>,
    run_focus: FocusHandle,
    target_time_input: &str,
    target_focus: FocusHandle,
    run_until_focus: FocusHandle,
    pause_focus: FocusHandle,
    resume_focus: FocusHandle,
    single_step_focus: FocusHandle,
    cancel_focus: FocusHandle,
    session: Option<&RunSession>,
    tolerance_display: &ToleranceDisplay,
    layout: SimulationBarLayout,
) -> AnyElement {
    let compact = layout.compact;
    let dense = layout.dense;
    let running = command.is_some();
    let run_disabled = running || model_error.is_some();
    let current_time_s = session.map_or(0.0, |session| session.state.time().get());
    let session_stopped = session.is_some_and(|session| session.state.stop_event().is_some());
    let can_resume = !running
        && session.is_some_and(|session| {
            session.state.stop_event().is_none() && !session.target_complete()
        });
    let target_complete = session.is_some_and(RunSession::target_complete);
    let can_step = !running && model_error.is_none() && !session_stopped;
    let can_run_until = !running && model_error.is_none() && !session_stopped;
    let cancel_unavailable_reason = cancel_action_unavailable_reason(
        command,
        session.is_some(),
        session.is_some_and(|session| session.state.stop_event().is_some()),
        session.is_some_and(RunSession::target_complete),
    );
    let can_cancel = cancel_unavailable_reason.is_none();
    let cancel_description = cancel_unavailable_reason.unwrap_or(
        "Discard the active or paused session while preserving its last results for inspection.",
    );
    let target_parse = parse_absolute_target(target_time_input, current_time_s);
    let target_input = absolute_time_field(
        cx,
        target_time_input,
        target_focus,
        can_run_until,
        target_parse.as_ref().err().copied(),
    );
    let controls = div()
        .flex()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap_2()
        .child(simulation_action_button(
            cx,
            "Run 1 hour",
            "run-one-hour",
            "Run the read-only demonstration model for one simulated hour from its initial state.",
            run_disabled,
            run_focus,
            SimulationAction::RunOneHour,
        ))
        .child(target_input)
        .child(simulation_action_button(
            cx,
            "Run Until",
            "run-until-time",
            "Run toward the finite absolute simulation time entered in seconds.",
            !can_run_until || target_parse.is_err(),
            run_until_focus,
            SimulationAction::RunUntil,
        ))
        .child(simulation_action_button(
            cx,
            "Pause",
            "pause-simulation",
            "Pause after the current fixed simulation step completes.",
            command != Some(WorkerCommand::Continue),
            pause_focus,
            SimulationAction::Pause,
        ))
        .child(simulation_action_button(
            cx,
            "Resume",
            "resume-simulation",
            "Continue the paused simulation from its retained physical state and toward its stored target.",
            !can_resume,
            resume_focus,
            SimulationAction::Resume,
        ))
        .child(simulation_action_button(
            cx,
            "Single Step",
            "single-step-simulation",
            single_step_accessible_description(target_complete),
            !can_step,
            single_step_focus,
            SimulationAction::SingleStep,
        ))
        .child(simulation_action_button(
            cx,
            "Cancel",
            "cancel-simulation",
            cancel_description,
            !can_cancel,
            cancel_focus,
            SimulationAction::Cancel,
        ));

    let residual_label = match tolerance_display {
        ToleranceDisplay::NoLimit => "RESIDUAL · NO LIMIT",
        ToleranceDisplay::Invalid(_) => "RESIDUAL · INVALID TOLERANCE",
        ToleranceDisplay::Assessed(assessment) if assessment.within_tolerance => {
            "RESIDUAL · WITHIN LIMIT"
        }
        ToleranceDisplay::Assessed(_) => "RESIDUAL · EXCEEDED LIMIT",
    };
    let metrics = result.map_or_else(
        || {
            vec![
                ("CURRENT", "— A".to_owned()),
                ("TERMINAL", "— V".to_owned()),
                ("STATE OF CHARGE", "— %".to_owned()),
                ("WIRE TEMP", "— °C".to_owned()),
                (residual_label, "— J".to_owned()),
            ]
        },
        |result| {
            vec![
                ("CURRENT", format!("{:.3} A", result.current_a)),
                ("TERMINAL", format!("{:.3} V", result.terminal_v)),
                ("STATE OF CHARGE", format!("{:.2}%", result.soc * 100.0)),
                (
                    "WIRE TEMP",
                    format!(
                        "{:.2} / {:.2} °C",
                        result.wire_temperatures_c[0], result.wire_temperatures_c[1]
                    ),
                ),
                (residual_label, format!("{:.3e} J", result.residual_j)),
            ]
        },
    );

    let metric_tiles = metrics.into_iter().map(|(label, value)| {
        let label = if dense {
            match label {
                "TERMINAL" => "TERM V",
                "STATE OF CHARGE" => "SOC",
                "WIRE TEMP" => "WIRE TEMP",
                other => other,
            }
        } else {
            label
        };
        div()
            .flex_1()
            .min_w(px(if dense { 72.0 } else { 94.0 }))
            .flex()
            .flex_col()
            .gap_1()
            .px_2()
            .py_1()
            .bg(rgb(PANEL_ALT))
            .rounded_md()
            .child(div().text_xs().text_color(rgb(MUTED)).child(label))
            .child(div().text_sm().text_color(rgb(TEXT)).child(value))
            .into_any_element()
    });

    let tolerance_info = match tolerance_display {
        ToleranceDisplay::NoLimit => "Residual tolerance: NO LIMIT".to_owned(),
        ToleranceDisplay::Invalid(_) => "Tolerance invalid · NO LIMIT".to_owned(),
        ToleranceDisplay::Assessed(assessment) if assessment.within_tolerance => {
            "Residual within explicit tolerance".to_owned()
        }
        ToleranceDisplay::Assessed(_) => "Residual exceeds explicit tolerance".to_owned(),
    };
    let boundary_info = simulation_boundary_info(compact, &tolerance_info);
    let summary_layout = simulation_summary_layout(compact);
    let mut summary = div().min_w(px(summary_layout.min_width_px));
    if summary_layout.fills_available_width {
        summary = summary.flex_1();
    }
    summary = summary.text_xs().text_color(rgb(MUTED));
    summary = if summary_layout.compact {
        summary
            .flex()
            .flex_col()
            .gap_1()
            .child("1 s maximum step")
            .child(div().w_full().min_w(px(0.0)).child(boundary_info.clone()))
    } else {
        summary.child(format!("1 s max step · {boundary_info}"))
    };
    let summary = summary.into_any_element();

    div()
        .h(px(184.0))
        .flex_none()
        .flex()
        .flex_col()
        .gap_2()
        .px(px(12.0))
        .pt(px(8.0))
        .pb(px(12.0))
        .bg(rgb(0x10151d))
        .border_t_1()
        .border_color(rgb(BORDER))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .child(section_label("Simulation"))
                .child(
                    div()
                        .id("simulation-run-status")
                        .flex_1()
                        .min_w(px(0.0))
                        .overflow_hidden()
                        .text_xs()
                        .text_color(rgb(if running { GOLD } else { MUTED }))
                        .role(SIMULATION_RUN_STATUS_ROLE)
                        .aria_label(status.to_owned())
                        .child(status.to_owned()),
                )
                .when_some(start_announcement, |row, (generation, message)| {
                    row.child(
                        div()
                            .id(simulation_run_start_announcement_id(generation))
                            .absolute()
                            .left(px(-1.0))
                            .top(px(0.0))
                            .w(px(1.0))
                            .h(px(1.0))
                            .overflow_hidden()
                            .role(SIMULATION_LIVE_ANNOUNCEMENT_ROLE)
                            .aria_label(message.to_owned())
                            .a11y_synthetic_children(|builder| {
                                set_polite_live_region(builder.parent_node());
                            }),
                    )
                })
                .child(
                    div()
                        .id("simulation-run-announcement")
                        .absolute()
                        .left(px(-1.0))
                        .top(px(0.0))
                        .w(px(1.0))
                        .h(px(1.0))
                        .overflow_hidden()
                        .role(SIMULATION_LIVE_ANNOUNCEMENT_ROLE)
                        .aria_label(terminal_announcement.unwrap_or_default().to_owned())
                        .a11y_synthetic_children(|builder| {
                            set_polite_live_region(builder.parent_node());
                        }),
                )
                .child(summary),
        )
        .child(controls)
        .child(div().flex().flex_row().gap_2().children(metric_tiles))
        .into_any_element()
}

fn simulation_action_button(
    cx: &mut Context<Workbench>,
    label: &'static str,
    id: &'static str,
    description: &'static str,
    disabled: bool,
    focus: FocusHandle,
    action: SimulationAction,
) -> AnyElement {
    let focus_for_click = focus.clone();
    div()
        .px_2()
        .py_2()
        .rounded_md()
        .border_1()
        .border_color(rgb(if disabled { BORDER } else { ACCENT }))
        .bg(rgb(if disabled { PANEL_ALT } else { 0x163038 }))
        .text_xs()
        .text_color(rgb(if disabled { MUTED } else { ACCENT }))
        .id(id)
        .role(gpui::accesskit::Role::Button)
        .aria_label(simulation_action_accessible_name(label, disabled))
        .aria_description(description)
        .a11y_synthetic_children(move |builder| {
            set_simulation_action_accessibility_disabled(builder.parent_node(), disabled);
        })
        .when(!disabled, |button| {
            button
                .tab_index(simulation_action_tab_index(action))
                .track_focus(&focus)
                .focus_visible(|style| style.border_2().border_color(rgb(ACCENT)))
                .on_click(cx.listener(move |this, _, window, cx| {
                    if action == SimulationAction::RunUntil {
                        this.run_until_from_focused_control(&focus_for_click, window, cx);
                    } else {
                        this.simulation_action(action, cx);
                    }
                }))
                .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                    if event.keystroke.key == "tab" {
                        let reverse = event.keystroke.modifiers.shift;
                        let source = match action {
                            SimulationAction::SingleStep => {
                                Some(ResultsFocusStop::SingleStepAction)
                            }
                            SimulationAction::Cancel => Some(ResultsFocusStop::CancelAction),
                            _ => None,
                        };
                        if let Some(source) = source {
                            let cancel_available = this.cancel_action_available();
                            if let Some(edge) = results_focus_reveal_edge_before_tab(
                                this.show_results,
                                source,
                                reverse,
                                cancel_available,
                            ) {
                                this.scroll_results_to_edge(edge, cx);
                            }
                        }
                        if action == SimulationAction::SingleStep
                            && !reverse
                            && this.run.result.is_none()
                            && this.run.session.is_none()
                        {
                            this.reveal_wire_focus_entry(window, cx);
                        }
                        if reverse {
                            window.focus_prev(cx);
                        } else {
                            window.focus_next(cx);
                        }
                        window.prevent_default();
                    }
                }))
        })
        .child(label)
        .into_any_element()
}

fn simulation_action_accessible_name(label: &str, disabled: bool) -> String {
    if disabled {
        format!("{label}, unavailable")
    } else {
        label.to_owned()
    }
}

fn set_simulation_action_accessibility_disabled(node: &mut gpui::accesskit::Node, disabled: bool) {
    if disabled {
        node.set_disabled();
    } else {
        node.clear_disabled();
    }
}

fn simulation_action_tab_index(action: SimulationAction) -> isize {
    match action {
        SimulationAction::RunOneHour => FIRST_RUN_ACTION_TAB_INDEX,
        SimulationAction::RunUntil => FIRST_RUN_ACTION_TAB_INDEX + 2,
        SimulationAction::Pause => FIRST_RUN_ACTION_TAB_INDEX + 3,
        SimulationAction::Resume => FIRST_RUN_ACTION_TAB_INDEX + 4,
        SimulationAction::SingleStep => FIRST_RUN_ACTION_TAB_INDEX + 5,
        SimulationAction::Cancel => FIRST_RUN_ACTION_TAB_INDEX + 6,
    }
}

fn absolute_time_field(
    cx: &mut Context<Workbench>,
    value: &str,
    focus: FocusHandle,
    enabled: bool,
    validation_error: Option<&str>,
) -> AnyElement {
    const MIN_INPUT_WIDTH_PX: f32 = 84.0;
    const MAX_INPUT_WIDTH_PX: f32 = 216.0;
    let input_text = value.to_owned();
    let numeric_value = accessible_numeric_value(&input_text);
    let text_cursor = input_text.chars().count();
    let workbench = cx.entity().downgrade();
    let display = if value.is_empty() {
        "seconds".to_owned()
    } else {
        absolute_time_input_display(value)
    };
    let input_width = absolute_time_input_width_px(value, MIN_INPUT_WIDTH_PX, MAX_INPUT_WIDTH_PX);
    let mut input = div()
        .w(px(input_width))
        .flex_none()
        .whitespace_nowrap()
        .overflow_hidden()
        .px_2()
        .py_2()
        .bg(rgb(PANEL_ALT))
        .border_1()
        .border_color(rgb(if validation_error.is_some() { ORANGE } else { BORDER }))
        .rounded_md()
        .text_xs()
        .text_color(rgb(if value.is_empty() { DIM } else { TEXT }))
        .id("absolute-time-input")
        .role(gpui::accesskit::Role::TextInput)
        .aria_label(if enabled {
            "Absolute simulation target time in seconds"
        } else {
            "Absolute simulation target time in seconds, unavailable"
        })
        .aria_value(input_text.clone())
        .aria_min_numeric_value(0.0)
        .aria_description(validation_error.unwrap_or("Enter a finite absolute simulation time in seconds, later than the current simulation time.").to_owned())
        .a11y_synthetic_children(move |builder| {
            push_accessible_text_input(builder, &input_text, None, text_cursor);
        });
    if let Some(value) = numeric_value {
        input = input.aria_numeric_value(value);
    }
    if enabled {
        let focus_for_key = focus.clone();
        input = input
            .tab_index(TARGET_TIME_TAB_INDEX)
            .track_focus(&focus)
            .focus_visible(|style| style.border_2().border_color(rgb(ACCENT)))
            .on_click(cx.listener(move |_, _, window, cx| window.focus(&focus, cx)))
            .on_a11y_action(gpui::accesskit::Action::SetValue, {
                let workbench = workbench.clone();
                move |action_data, _, cx| {
                    let Some(gpui::accesskit::ActionData::NumericValue(value)) = action_data else {
                        return;
                    };
                    let Some(value) = accessible_nonnegative_numeric_draft(*value) else {
                        return;
                    };
                    let _ = workbench.update(cx, |this, cx| {
                        this.target_time_input = value;
                        this.run.status = target_time_validation_status(
                            &this.target_time_input,
                            this.run.session.as_ref(),
                        );
                        cx.notify();
                    });
                }
            })
            .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                if let Some(status) = apply_target_time_keystroke(
                    &mut this.target_time_input,
                    &event.keystroke,
                    this.run.session.as_ref(),
                ) {
                    this.run.status = status;
                    cx.notify();
                    window.prevent_default();
                } else if event.keystroke.key == "tab" {
                    if event.keystroke.modifiers.shift {
                        window.focus_prev(cx);
                    } else {
                        window.focus_next(cx);
                    }
                    window.prevent_default();
                } else if event.keystroke.key == "enter" {
                    this.run_until_from_focused_control(&focus_for_key, window, cx);
                    window.prevent_default();
                }
            }));
    }
    div()
        .flex()
        .flex_none()
        .flex_row()
        .items_center()
        .gap_1()
        .child(div().text_xs().text_color(rgb(MUTED)).child("t ≤"))
        .child(input.child(display))
        .child(div().text_xs().text_color(rgb(MUTED)).child("s"))
        .into_any_element()
}

fn absolute_time_input_width_px(value: &str, min_width_px: f32, max_width_px: f32) -> f32 {
    const CHARACTER_WIDTH_ESTIMATE_PX: f32 = 8.0;
    const HORIZONTAL_CHROME_PX: f32 = 20.0;
    let character_count = value.chars().count();
    (character_count as f32 * CHARACTER_WIDTH_ESTIMATE_PX + HORIZONTAL_CHROME_PX)
        .clamp(min_width_px, max_width_px)
}

fn absolute_time_input_display(value: &str) -> String {
    const MAX_DISPLAY_CHARACTERS: usize = 24;
    const PREFIX_CHARACTERS: usize = 10;
    const SUFFIX_CHARACTERS: usize = MAX_DISPLAY_CHARACTERS - PREFIX_CHARACTERS - 1;
    let characters: Vec<_> = value.chars().collect();
    if characters.len() <= MAX_DISPLAY_CHARACTERS {
        return value.to_owned();
    }
    let prefix: String = characters[..PREFIX_CHARACTERS].iter().collect();
    let suffix: String = characters[characters.len() - SUFFIX_CHARACTERS..]
        .iter()
        .collect();
    format!("{prefix}…{suffix}")
}

#[cfg(test)]
mod absolute_time_field_layout_tests {
    use super::{absolute_time_input_display, absolute_time_input_width_px};

    const MIN_WIDTH_PX: f32 = 84.0;
    const MAX_WIDTH_PX: f32 = 216.0;

    #[test]
    fn input_width_expands_for_long_targets_and_counts_numeric_syntax() {
        let ordinary = absolute_time_input_width_px("3600", MIN_WIDTH_PX, MAX_WIDTH_PX);
        let ten_digits = absolute_time_input_width_px("1000000000", MIN_WIDTH_PX, MAX_WIDTH_PX);
        let signed_decimal_exponent =
            absolute_time_input_width_px("-1.2345e+100", MIN_WIDTH_PX, MAX_WIDTH_PX);

        assert_eq!(ordinary, MIN_WIDTH_PX);
        assert!(ten_digits > ordinary);
        assert!(signed_decimal_exponent > ten_digits);
        assert!(ten_digits >= 100.0);
    }

    #[test]
    fn input_width_is_capped_for_malformed_long_drafts() {
        let long_draft = "9".repeat(1_000);

        assert_eq!(
            absolute_time_input_width_px(&long_draft, MIN_WIDTH_PX, MAX_WIDTH_PX),
            MAX_WIDTH_PX
        );
    }

    #[test]
    fn display_preserves_normal_values_and_marks_abbreviated_long_values() {
        let normal = "1000000000";
        let long = "1234567890123456789012345";

        assert_eq!(absolute_time_input_display(normal), normal);
        assert_eq!(
            absolute_time_input_display(long),
            "1234567890…3456789012345"
        );
        assert_eq!(absolute_time_input_display(long).chars().count(), 24);
    }
}

fn hierarchy_scroll_button(
    cx: &mut Context<Workbench>,
    direction: HierarchyScrollDirection,
    can_scroll: bool,
) -> AnyElement {
    let accessible_name = direction.accessible_name();
    div()
        .w(px(HIERARCHY_SCROLL_CONTROL_SIZE_PX))
        .h(px(HIERARCHY_SCROLL_CONTROL_SIZE_PX))
        .flex()
        .items_center()
        .justify_center()
        .bg(rgb(PANEL_ALT))
        .border_1()
        .border_color(rgb(if can_scroll { BORDER } else { PANEL_ALT }))
        .rounded_md()
        .text_xs()
        .text_color(rgb(if can_scroll { ACCENT } else { DIM }))
        .id(direction.element_id())
        .tab_index(HIERARCHY_SCROLL_CONTROL_TAB_INDEX)
        .tab_stop(HIERARCHY_SCROLL_CONTROL_IS_TAB_STOP)
        .role(gpui::accesskit::Role::Button)
        .aria_label(simulation_action_accessible_name(
            accessible_name,
            !can_scroll,
        ))
        .aria_description(format!(
            "Scroll the physical component hierarchy by up to {HIERARCHY_SCROLL_STEP_PX:.0} pixels. This does not change component selection or the viewport camera."
        ))
        .a11y_synthetic_children(move |builder| {
            set_simulation_action_accessibility_disabled(builder.parent_node(), !can_scroll);
        })
        .on_click(cx.listener(move |this, _, _, cx| {
            this.scroll_hierarchy_by(direction, cx);
        }))
        .child(direction.glyph())
        .into_any_element()
}

fn section_label(label: &'static str) -> AnyElement {
    div()
        .text_xs()
        .text_color(rgb(DIM))
        .child(label.to_uppercase())
        .into_any_element()
}

fn separator() -> AnyElement {
    div()
        .w_full()
        .h(px(1.0))
        .flex_none()
        .bg(rgb(BORDER))
        .into_any_element()
}

#[cfg(test)]
mod simulation_action_accessibility_tests {
    use super::{
        accessible_numeric_value, accessible_text_run, compact_project_path_error,
        project_panel_feedback, set_polite_live_region, set_project_control_accessibility_disabled,
        set_simulation_action_accessibility_disabled, simulation_action_accessible_name,
        simulation_live_announcement, simulation_run_start_announcement_id,
        simulation_start_announcement, terminal_announcement_is_current, tolerance_input_display,
        SimulationAction, OPTIONAL_TOLERANCE_PLACEHOLDER, ORANGE,
        SIMULATION_LIVE_ANNOUNCEMENT_ROLE, SIMULATION_RUN_STATUS_ROLE, TERMINAL_ANNOUNCEMENT_DELAY,
    };
    use gpui::accesskit::{Live, Node, Role};

    #[test]
    fn simulation_actions_expose_unavailability_in_accessible_name() {
        assert_eq!(
            simulation_action_accessible_name("Run 1 hour", false),
            "Run 1 hour"
        );
        assert_eq!(
            simulation_action_accessible_name("Run 1 hour", true),
            "Run 1 hour, unavailable"
        );
    }

    #[test]
    fn simulation_actions_set_and_clear_accesskit_disabled_state() {
        let mut node = Node::new(Role::Button);

        set_simulation_action_accessibility_disabled(&mut node, false);
        assert!(!node.is_disabled());

        set_simulation_action_accessibility_disabled(&mut node, true);
        assert!(node.is_disabled());

        set_simulation_action_accessibility_disabled(&mut node, false);
        assert!(!node.is_disabled());
    }

    #[test]
    fn project_feedback_is_a_polite_live_status_with_its_full_accessible_name() {
        let full_error = "Open failed · /tmp/no-such-electrocad-round44-project.json: missing file";
        let mut node = Node::new(Role::Status);
        node.set_label(full_error.to_owned());

        set_polite_live_region(&mut node);

        assert_eq!(node.role(), Role::Status);
        assert_eq!(node.label(), Some(full_error));
        assert_eq!(node.live(), Some(Live::Polite));
    }

    #[test]
    fn detailed_simulation_status_is_not_a_live_region() {
        let node = Node::new(SIMULATION_RUN_STATUS_ROLE);

        assert_eq!(node.role(), Role::Group);
        assert_eq!(node.live(), None);
    }

    #[test]
    fn simulation_live_announcement_changes_only_for_terminal_states() {
        for progress in [
            "Running asynchronously toward t = 3600.000 s",
            "Advancing one fixed step from t = 25.000 s",
            "Pausing after the current fixed step…",
            "Canceling after the current fixed step…",
        ] {
            assert_eq!(simulation_live_announcement(progress, true), None);
        }

        assert_eq!(
            simulation_live_announcement("Complete · reached t = 3600.000 s", false),
            Some("Simulation complete. Results are available.")
        );
        assert_eq!(
            simulation_live_announcement(
                "Complete within clock resolution · target 4e20 s · last sample 3.6e3 s",
                false
            ),
            Some("Simulation complete. Results are available.")
        );
        assert_eq!(
            simulation_live_announcement("Single step complete · t = 1.000 s", false),
            Some("Single simulation step complete.")
        );
        assert_eq!(
            simulation_live_announcement("Paused at t = 1.000 s · Resume target = 3.000 s", false),
            Some("Simulation paused.")
        );
        assert_eq!(
            simulation_live_announcement("Stopped · battery cutoff reached", false),
            Some("Simulation stopped at a battery cutoff.")
        );
        assert_eq!(
            simulation_live_announcement("Canceled at t = 1.000 s · session discarded", false),
            Some("Simulation canceled.")
        );
        assert_eq!(
            simulation_live_announcement(
                "Canceled at t = 1.000 s · session discarded · simulation error: solver did not converge",
                false
            ),
            Some("Simulation canceled after a solver error. See the visible status and diagnostics.")
        );
        assert_eq!(
            simulation_live_announcement(
                "Canceled at t = 1.000 s · session discarded · battery voltage cutoff at t = 1 s (40 V)",
                false
            ),
            Some("Simulation canceled at battery cutoff.")
        );
        assert_eq!(
            simulation_live_announcement("Simulation error · solver did not converge", false),
            Some("Simulation error. See the visible run status and solver diagnostics.")
        );

        assert_eq!(simulation_live_announcement("Project saved", false), None);
        assert_eq!(simulation_live_announcement("", false), None);
    }

    #[test]
    fn simulation_completion_announcement_uses_a_polite_status_role() {
        let announcement = simulation_live_announcement("Complete · reached t = 3600.000 s", false)
            .expect("completion has a concise announcement");
        let mut node = Node::new(SIMULATION_LIVE_ANNOUNCEMENT_ROLE);
        node.set_label(announcement.to_owned());
        set_polite_live_region(&mut node);

        assert_eq!(node.role(), Role::Status);
        assert_eq!(node.label(), Some(announcement));
        assert_eq!(node.live(), Some(Live::Polite));
    }

    #[test]
    fn simulation_start_actions_have_concise_action_specific_announcements() {
        assert_eq!(
            simulation_start_announcement(SimulationAction::RunOneHour),
            Some("Simulation started.")
        );
        assert_eq!(
            simulation_start_announcement(SimulationAction::RunUntil),
            Some("Simulation started.")
        );
        assert_eq!(
            simulation_start_announcement(SimulationAction::Resume),
            Some("Simulation resumed.")
        );
        assert_eq!(
            simulation_start_announcement(SimulationAction::SingleStep),
            Some("Single simulation step started.")
        );
        assert_eq!(simulation_start_announcement(SimulationAction::Pause), None);
        assert_eq!(
            simulation_start_announcement(SimulationAction::Cancel),
            None
        );
    }

    #[test]
    fn fast_run_start_and_terminal_speech_use_separate_polite_live_regions() {
        let start = simulation_start_announcement(SimulationAction::RunOneHour)
            .expect("a launched run has a start announcement");
        let completion = simulation_live_announcement("Complete · reached t = 0.001 s", false)
            .expect("fast completion still has a terminal announcement");
        let mut start_node = Node::new(SIMULATION_LIVE_ANNOUNCEMENT_ROLE);
        start_node.set_label(start.to_owned());
        set_polite_live_region(&mut start_node);
        let mut completion_node = Node::new(SIMULATION_LIVE_ANNOUNCEMENT_ROLE);
        completion_node.set_label(completion.to_owned());
        set_polite_live_region(&mut completion_node);

        assert_ne!(start, completion);
        assert_eq!(start_node.role(), Role::Status);
        assert_eq!(completion_node.role(), Role::Status);
        assert_eq!(start_node.label(), Some(start));
        assert_eq!(completion_node.label(), Some(completion));
        assert_eq!(start_node.live(), Some(Live::Polite));
        assert_eq!(completion_node.live(), Some(Live::Polite));
        assert_eq!(
            simulation_run_start_announcement_id(4),
            "simulation-run-start-announcement-4"
        );
        assert_ne!(
            simulation_run_start_announcement_id(4),
            simulation_run_start_announcement_id(5),
            "each worker generation gets a new start-status node so repeated starts are announced"
        );
        assert_ne!(
            simulation_run_start_announcement_id(4),
            "simulation-run-announcement",
            "start and terminal statuses are separate live-region nodes"
        );
    }

    #[test]
    fn terminal_announcement_waits_one_second_for_result_accessibility_updates_to_settle() {
        assert_eq!(
            TERMINAL_ANNOUNCEMENT_DELAY,
            std::time::Duration::from_secs(1)
        );
    }

    #[test]
    fn delayed_terminal_announcement_is_discarded_after_state_changes() {
        let status = "Complete · reached t = 3600.000 s";

        assert!(terminal_announcement_is_current(
            7, 7, status, status, false
        ));
        assert!(!terminal_announcement_is_current(
            7, 8, status, status, false
        ));
        assert!(!terminal_announcement_is_current(
            7,
            7,
            status,
            "Running asynchronously toward t = 7200.000 s",
            false
        ));
        assert!(!terminal_announcement_is_current(
            7, 7, status, status, true
        ));
    }

    #[test]
    fn custom_numeric_editor_drafts_are_exposed_as_accessible_text_runs() {
        let node = accessible_text_run("12.5 µm");

        assert_eq!(node.role(), Role::TextRun);
        assert_eq!(node.value(), Some("12.5 µm"));
        assert_eq!(node.character_lengths(), &[1, 1, 1, 1, 1, 2, 1]);
    }

    #[test]
    fn blank_tolerance_is_optional_and_has_no_numeric_value() {
        assert_eq!(tolerance_input_display(""), "Optional");
        assert_eq!(OPTIONAL_TOLERANCE_PLACEHOLDER, "Optional");
        assert_eq!(accessible_numeric_value(""), None);

        assert_eq!(tolerance_input_display("0.001"), "0.001");
        assert_eq!(accessible_numeric_value("0.001"), Some(0.001));
    }

    #[test]
    fn project_name_and_path_inputs_and_actions_export_disabled_state() {
        for role in [Role::TextInput, Role::Button] {
            let mut node = Node::new(role);
            set_project_control_accessibility_disabled(&mut node, true);
            assert!(node.is_disabled(), "{role:?} should be disabled");

            set_project_control_accessibility_disabled(&mut node, false);
            assert!(!node.is_disabled(), "{role:?} should be enabled");
        }
    }

    #[test]
    fn long_project_errors_are_visibly_ellipsized_but_keep_the_full_accessible_error() {
        let full_error =
            "Could not read /tmp/no-such-electrocad-round44-project.json: missing file";
        let feedback = project_panel_feedback(
            true,
            false,
            false,
            Some(full_error),
            false,
            false,
            false,
            None,
        )
        .unwrap();

        assert_eq!(feedback.color, ORANGE);
        assert_eq!(feedback.accessible, full_error);
        assert!(feedback.visible.starts_with("Open failed · "));
        assert!(feedback.visible.ends_with('…'));
        assert_eq!(feedback.visible.chars().count(), 34);
        assert_eq!(feedback.visible, "Open failed · no-such-electrocad-…");
        assert!(feedback.single_line);
        assert_eq!(
            compact_project_path_error("Could not read /tmp/missing.json: missing file").as_deref(),
            Some("Open failed · missing.json")
        );

        assert_eq!(
            compact_project_path_error(
                "Could not replace /tmp/very-long-electrocad-project-name.json: Permission denied"
            )
            .as_deref(),
            Some("Save failed · very-long-electroca…")
        );
    }
}

#[cfg(test)]
mod simulation_summary_layout_tests {
    use super::*;

    #[test]
    fn compact_and_wide_summary_both_yield_width_to_the_status_row() {
        for compact in [true, false] {
            let layout = simulation_summary_layout(compact);
            assert_eq!(layout.compact, compact);
            assert!(layout.fills_available_width);
            assert_eq!(layout.min_width_px, 0.0);
        }
    }

    #[test]
    fn energy_boundary_summary_retains_full_boundary_and_tolerance_copy() {
        let tolerance = "Residual tolerance: NO LIMIT";
        assert_eq!(
            simulation_boundary_info(false, tolerance),
            "Energy boundary: battery chemical reservoir + both wire thermal nodes stored; load delivery + battery internal-resistance heat leave. Net wire-to-ambient convection is signed; negative values mean energy enters from ambient. Residual tolerance: NO LIMIT."
        );
        assert_eq!(
            simulation_boundary_info(true, tolerance),
            "Boundary: battery + wire stores; signed ambient flow; load + battery heat out. Residual tolerance: NO LIMIT."
        );
    }
}

#[cfg(test)]
mod battery_summary_values_tests {
    use super::*;

    #[test]
    fn editable_battery_parameters_are_not_duplicated_as_summary_rows() {
        let model = demonstration_model().unwrap();
        let values = battery_summary_values(&model);
        let labels: Vec<_> = values.iter().map(|(label, _)| *label).collect();

        assert_eq!(labels, ["SOC cutoff"]);
        assert!(!labels.contains(&"Open-circuit voltage"));
        assert!(!labels.contains(&"Voltage cutoff"));
        assert!(!labels.contains(&"Capacity"));
        assert!(!labels.contains(&"Internal resistance"));
    }

    #[test]
    fn project_name_reflects_the_current_battery_nominal_voltage() {
        let mut config = demonstration_model().unwrap().config().clone();
        config.battery.nominal_voltage = Volts::new(51.2).unwrap();
        let model = SimulationModel::new(config).unwrap();
        assert_eq!(project_name(Some(&model)), "51.2 V discharge bench");
        assert_eq!(project_name(None), "Discharge bench");
        assert_eq!(
            DischargeRoleId::Battery.subtitle(Some(&model)),
            "51.2 V · 20 Ah"
        );
    }
}

#[cfg(test)]
mod wire_summary_values_tests {
    use super::*;

    #[test]
    fn editable_wire_parameters_are_not_duplicated_as_summary_rows() {
        let mut config = demonstration_model().unwrap().config().clone();
        config.conductors[1] = electrocad_simulation::WireConfig::from_awg(
            Material::Aluminum,
            14,
            Meters::new(3.0).unwrap(),
        );
        let model = SimulationModel::new(config).unwrap();

        for wire_index in 0..2 {
            let values = wire_summary_values(&model, wire_index);
            let labels: Vec<_> = values.iter().map(|(label, _)| *label).collect();
            assert_eq!(labels, ["Profile temperature range", "Bare area"]);
            assert!(!labels.contains(&"Shared ambient temperature"));
            assert!(!labels.contains(&"Convection"));
        }
    }

    #[test]
    fn semantic_wire_roles_select_their_named_config_slots() {
        let mut config = demonstration_model().unwrap().config().clone();
        config.conductors[0] = electrocad_simulation::WireConfig::from_awg(
            Material::Copper,
            10,
            Meters::new(4.0).unwrap(),
        );
        config.conductors[1] = electrocad_simulation::WireConfig::from_awg(
            Material::Aluminum,
            14,
            Meters::new(7.0).unwrap(),
        );
        let model = SimulationModel::new(config).unwrap();

        assert_eq!(
            DischargeRoleId::OutboundConductor.conductor_index(),
            Some(0)
        );
        assert_eq!(DischargeRoleId::ReturnConductor.conductor_index(), Some(1));
        assert_eq!(
            DischargeRoleId::OutboundConductor.subtitle(Some(&model)),
            "Cu · AWG 10 · 4.00 m"
        );
        assert_eq!(
            DischargeRoleId::ReturnConductor.subtitle(Some(&model)),
            "Al · AWG 14 · 7.00 m"
        );
    }
}

#[cfg(all(test, feature = "gpui-test-support"))]
mod route_inspector_visibility_layout_tests {
    use super::{
        demonstration_model, route_point_draft_status_message, step, DeliveredRun, DischargeRoleId,
        Point3, Polyline3, ProjectGeometry, ResultSnapshot, RouteMeasurementNotice,
        RouteMeasurementOutcome, RoutePointFocusStop, RunSession, Workbench, WorkerFinish,
    };
    use electrocad_units::Seconds;
    use gpui::{point, px, size, Bounds, Modifiers, Pixels, TestAppContext, VisualTestContext};

    fn route_geometry() -> ProjectGeometry {
        let point = |x: f64, y: f64| Point3::from_meters(x, y, 0.0).unwrap();
        let outbound = Polyline3::new(
            (0..70)
                .map(|index| point(index as f64, 0.0))
                .collect::<Vec<_>>(),
        )
        .unwrap();
        let return_route = Polyline3::new(vec![point(0.0, 1.0), point(69.0, 1.0)]).unwrap();
        ProjectGeometry::new(outbound, return_route)
    }

    fn completed_result() -> ResultSnapshot {
        let model = demonstration_model().expect("built-in model is valid");
        let mut state = model.initial_state();
        let report = step(&model, &mut state, Seconds::new(1.0).unwrap())
            .expect("one deterministic step succeeds");
        let session = RunSession {
            model,
            state,
            reports: vec![report],
            target_time_s: 1.0,
        };
        ResultSnapshot::from_session(&session, WorkerFinish::ReachedTarget, false)
            .expect("the fixture retains one report")
    }

    fn draw(visual: &mut VisualTestContext) {
        visual.update(|window, cx| window.draw(cx).clear(cx));
        visual.run_until_parked();
    }

    fn draw_settled(visual: &mut VisualTestContext) {
        for _ in 0..3 {
            draw(visual);
        }
    }

    fn assert_visible_in_properties(
        visual: &mut VisualTestContext,
        selector: &'static str,
        inspector: Bounds<Pixels>,
    ) {
        let bounds = visual
            .debug_bounds(selector)
            .unwrap_or_else(|| panic!("{selector} should have painted bounds"));
        let viewport_top = inspector.top().0;
        let viewport_bottom = inspector.bottom().0;
        assert!(
            bounds.top().0 >= viewport_top - 1.0 && bounds.bottom().0 <= viewport_bottom + 1.0,
            "{selector} should fit fully inside the Properties scroll viewport: {bounds:?} vs {inspector:?}"
        );
    }

    fn assert_intersects_properties(
        visual: &mut VisualTestContext,
        selector: &'static str,
        inspector: Bounds<Pixels>,
    ) {
        let bounds = visual
            .debug_bounds(selector)
            .unwrap_or_else(|| panic!("{selector} should have painted bounds"));
        let visible_height =
            bounds.bottom().0.min(inspector.bottom().0) - bounds.top().0.max(inspector.top().0);
        assert!(
            visible_height > 0.0,
            "{selector} should intersect the Properties scroll viewport: {bounds:?} vs {inspector:?}"
        );
    }

    fn prepare_route_inspector(visual: &mut VisualTestContext, view: &gpui::Entity<Workbench>) {
        let geometry = route_geometry();
        let result = completed_result();
        visual.update(|_, cx| {
            view.update(cx, |workbench, cx| {
                workbench.project_geometry = Some(geometry.clone());
                workbench.selected.set(DischargeRoleId::OutboundConductor);
                workbench.route_point_draft.load_point(
                    geometry.outbound(),
                    DischargeRoleId::OutboundConductor,
                    0,
                );
                workbench.route_measurement_target_input = "2".to_owned();
                workbench.run = DeliveredRun {
                    result: Some(result),
                    status: "Complete · reached t = 1.000 s".to_owned(),
                    ..Default::default()
                };
                workbench.show_results = true;
                assert!(workbench.measure_selected_route_to_target(cx));
                cx.notify();
            })
        });
    }

    fn go_to_point(
        visual: &mut VisualTestContext,
        view: &gpui::Entity<Workbench>,
        point_number: usize,
    ) {
        visual.update(|window, cx| {
            view.update(cx, |workbench, cx| {
                workbench.route_point_draft.point_number_input = point_number.to_string();
                workbench.jump_route_point_from_control(window, cx);
            })
        });
        draw_settled(visual);
    }

    fn assert_visible_in_window(
        visual: &mut VisualTestContext,
        selector: &'static str,
        width: f32,
        height: f32,
    ) -> Bounds<Pixels> {
        let bounds = visual
            .debug_bounds(selector)
            .unwrap_or_else(|| panic!("{selector} should have painted bounds"));
        assert!(
            bounds.left().0 >= -1.0
                && bounds.right().0 <= width + 1.0
                && bounds.top().0 >= -1.0
                && bounds.bottom().0 <= height + 1.0,
            "{selector} should remain visible in the workbench window: {bounds:?} vs {width}×{height}"
        );
        bounds
    }

    fn assert_pinned_bounds_stable(before: Bounds<Pixels>, after: Bounds<Pixels>, label: &str) {
        assert!(
            (before.left().0 - after.left().0).abs() <= 1.0
                && (before.right().0 - after.right().0).abs() <= 1.0
                && (before.top().0 - after.top().0).abs() <= 1.0
                && (before.bottom().0 - after.bottom().0).abs() <= 1.0,
            "{label} should remain pinned while Properties scrolls: {before:?} vs {after:?}"
        );
    }

    fn reveal_measurement_notice(visual: &mut VisualTestContext, view: &gpui::Entity<Workbench>) {
        let changed = visual.update(|_, cx| {
            view.update(cx, |workbench, cx| {
                let changed = workbench
                    .route_measurement_notice_scroll_target
                    .scroll_editor_into_view();
                if changed {
                    cx.notify();
                }
                changed
            })
        });
        assert!(changed, "measurement result can be scrolled into view");
        draw_settled(visual);
    }

    fn check_route_editor_visibility(width: f32, height: f32) {
        let mut app = TestAppContext::single();
        let (view, visual) = app.add_window_view(Workbench::new);
        visual.simulate_resize(size(px(width), px(height)));
        draw(visual);
        prepare_route_inspector(visual, &view);
        draw_settled(visual);
        let measurement_controls_bounds =
            assert_visible_in_window(visual, "route-measurement-controls", width, height);
        let return_to_editor_bounds =
            assert_visible_in_window(visual, "route-point-return-to-editor", width, height);
        let inspect_route_bounds =
            assert_visible_in_window(visual, "route-point-inspect-local", width, height);
        assert_pinned_bounds_stable(
            inspect_route_bounds,
            Bounds::from_corners(
                point(inspect_route_bounds.left(), return_to_editor_bounds.top()),
                point(
                    inspect_route_bounds.right(),
                    return_to_editor_bounds.bottom(),
                ),
            ),
            "Inspect/Edit actions share a compact pinned row",
        );

        // Reproduce Go to P2 and back to P1 while the saved P1→P2 measurement
        // remains intact. Go must hand focus to the editable X draft.
        go_to_point(visual, &view, 2);
        go_to_point(visual, &view, 1);
        let (properties_bounds, focused, project_point, report_count) =
            visual.update(|window, cx| {
                let workbench = view.read(cx);
                (
                    workbench.inspector_scroll.bounds(),
                    workbench.route_point_coordinate_focus[0].is_focused(window),
                    workbench
                        .project_geometry
                        .as_ref()
                        .expect("routed fixture is installed")
                        .outbound()
                        .points()[0]
                        .x()
                        .get(),
                    workbench
                        .run
                        .result
                        .as_ref()
                        .map(|result| result.reports.len())
                        .unwrap_or_default(),
                )
            });
        assert!(focused, "Go to P1 focuses the X coordinate field");
        let controls_after_navigation =
            assert_visible_in_window(visual, "route-measurement-controls", width, height);
        let return_after_navigation =
            assert_visible_in_window(visual, "route-point-return-to-editor", width, height);
        assert_pinned_bounds_stable(
            measurement_controls_bounds,
            controls_after_navigation,
            "Measure controls after Go P2→P1",
        );
        assert_pinned_bounds_stable(
            return_to_editor_bounds,
            return_after_navigation,
            "Edit route after Go P2→P1",
        );
        assert_eq!(project_point, 0.0, "the saved route stays unchanged");
        assert_eq!(report_count, 1, "the completed result remains available");
        let x_bounds = visual
            .debug_bounds("route-point-x-input")
            .expect("the focused X input has painted bounds");
        assert_visible_in_bounds(x_bounds, properties_bounds, "X after Go to P1");

        // The first changed value places unapplied-draft feedback immediately
        // before the coordinate rows. The test harness does not run GPUI
        // next-frame callbacks; after painting the new layout it verifies that
        // the same scroll target moves X back into view. A native viewport is
        // required to judge full-message visibility at production sizes.
        visual.simulate_input(".1");
        draw_settled(visual);
        let draft_reveal_changed = visual.update(|_, cx| {
            view.update(cx, |workbench, cx| {
                let changed = workbench.route_point_scroll_targets[RoutePointFocusStop::X.index()]
                    .scroll_editor_into_view();
                if changed {
                    cx.notify();
                }
                changed
            })
        });
        assert!(
            draft_reveal_changed,
            "draft feedback moves the focus target beyond the visible edge"
        );
        draw_settled(visual);
        let (properties_bounds, focused, coordinate, project_point, report_count) =
            visual.update(|window, cx| {
                let workbench = view.read(cx);
                (
                    workbench.inspector_scroll.bounds(),
                    workbench.route_point_coordinate_focus[0].is_focused(window),
                    workbench.route_point_draft.coordinates_m[0].clone(),
                    workbench
                        .project_geometry
                        .as_ref()
                        .expect("routed fixture is installed")
                        .outbound()
                        .points()[0]
                        .x()
                        .get(),
                    workbench
                        .run
                        .result
                        .as_ref()
                        .map(|result| result.reports.len())
                        .unwrap_or_default(),
                )
            });
        assert!(focused, "typing keeps focus on the X coordinate field");
        let controls_after_draft =
            assert_visible_in_window(visual, "route-measurement-controls", width, height);
        let return_after_draft =
            assert_visible_in_window(visual, "route-point-return-to-editor", width, height);
        assert_pinned_bounds_stable(
            measurement_controls_bounds,
            controls_after_draft,
            "Measure controls after draft feedback",
        );
        assert_pinned_bounds_stable(
            return_to_editor_bounds,
            return_after_draft,
            "Edit route after draft feedback",
        );
        assert_eq!(coordinate, "0.1");
        assert_eq!(
            project_point, 0.0,
            "draft edits do not change saved geometry"
        );
        assert_eq!(
            report_count, 1,
            "draft edits do not clear simulation results"
        );
        assert!(
            visual.debug_bounds("route-point-draft-status").is_some(),
            "the test exercises the layout-changing draft feedback"
        );
        let draft_status_bounds =
            assert_visible_in_window(visual, "route-point-draft-status", width, height);
        assert_eq!(
            route_point_draft_status_message(None),
            "Unapplied route-coordinate draft. These values are not saved or simulated; the selected saved point, project geometry, and results stay unchanged until Apply.",
            "the live status label retains its complete saved-state and result explanation"
        );
        assert!(draft_status_bounds.size.height.0 > 0.0);
        let x_bounds = visual
            .debug_bounds("route-point-x-input")
            .expect("the focused X input has painted bounds after the draft update");
        assert_intersects_properties(visual, "route-point-draft-status", properties_bounds);
        assert!(
            draft_status_bounds.bottom().0 <= x_bounds.top().0 + 1.0,
            "the unapplied-draft status remains above the focused X editor: {draft_status_bounds:?} vs {x_bounds:?}"
        );
        assert!(
            x_bounds.top().0 >= properties_bounds.top().0 - 1.0
                && x_bounds.bottom().0 <= properties_bounds.bottom().0 + 1.0,
            "X after draft feedback should fit in Properties: {x_bounds:?} vs {properties_bounds:?}"
        );

        // The short controls stay pinned and discoverable. The result lives in
        // scrollable Properties content and can be brought into view on demand.
        reveal_measurement_notice(visual, &view);
        let properties_bounds = visual.update(|_, cx| view.read(cx).inspector_scroll.bounds());
        assert_visible_in_properties(
            visual,
            "route-measurement-primary-result",
            properties_bounds,
        );
        assert_intersects_properties(visual, "route-measurement-status", properties_bounds);
        assert_eq!(
            visual.update(|_, cx| {
                let workbench = view.read(cx);
                let Some(RouteMeasurementNotice {
                    outcome:
                        RouteMeasurementOutcome::Measured {
                            target_point_index, ..
                        },
                    ..
                }) = workbench.route_measurement_notice.as_ref()
                else {
                    panic!("the read-only route measurement remains available")
                };
                *target_point_index
            }),
            1
        );

        let edit_route = visual
            .debug_bounds("route-point-return-to-editor")
            .expect("the return-to-editor action remains pinned after result reveal");
        visual.simulate_click(
            point(
                px(edit_route.origin.x.0 + edit_route.size.width.0 / 2.0),
                px(edit_route.origin.y.0 + edit_route.size.height.0 / 2.0),
            ),
            Modifiers::none(),
        );
        draw_settled(visual);
        assert!(
            visual
                .update(|window, cx| { view.read(cx).route_point_number_focus.is_focused(window) }),
            "Edit route focuses the existing point-number field"
        );
        let editor_reveal_changed = visual.update(|_, cx| {
            view.update(cx, |workbench, cx| {
                let changed = workbench.route_point_scroll_targets
                    [RoutePointFocusStop::PointNumber.index()]
                .scroll_editor_into_view();
                if changed {
                    cx.notify();
                }
                changed
            })
        });
        assert!(
            editor_reveal_changed,
            "the existing point-number target can return Properties to route editing"
        );
        draw_settled(visual);
        let (properties_bounds, route_number_focused, saved_point, draft_coordinate, report_count) =
            visual.update(|window, cx| {
                let workbench = view.read(cx);
                (
                    workbench.inspector_scroll.bounds(),
                    workbench.route_point_number_focus.is_focused(window),
                    workbench
                        .project_geometry
                        .as_ref()
                        .expect("the saved routed fixture remains loaded")
                        .outbound()
                        .points()[0]
                        .x()
                        .get(),
                    workbench.route_point_draft.coordinates_m[0].clone(),
                    workbench
                        .run
                        .result
                        .as_ref()
                        .map(|result| result.reports.len())
                        .unwrap_or_default(),
                )
            });
        assert!(
            route_number_focused,
            "focus remains on the visible route editor"
        );
        assert_visible_in_properties(visual, "route-point-number-input", properties_bounds);
        assert_visible_in_properties(visual, "route-point-go", properties_bounds);
        assert!(
            visual.debug_bounds("route-point-draft-status").is_some(),
            "the complete unapplied-draft status remains mounted after returning to the editor"
        );
        assert_eq!(saved_point, 0.0, "returning does not change saved geometry");
        assert_eq!(draft_coordinate, "0.1", "returning preserves the draft");
        assert_eq!(report_count, 1, "returning preserves the completed run");
        let controls_after_editor_reveal =
            assert_visible_in_window(visual, "route-measurement-controls", width, height);
        let return_after_editor_reveal =
            assert_visible_in_window(visual, "route-point-return-to-editor", width, height);
        assert_pinned_bounds_stable(
            measurement_controls_bounds,
            controls_after_editor_reveal,
            "Measure controls after returning to the route editor",
        );
        assert_pinned_bounds_stable(
            return_to_editor_bounds,
            return_after_editor_reveal,
            "Edit route after returning to the route editor",
        );
    }

    fn assert_visible_in_bounds(target: Bounds<Pixels>, viewport: Bounds<Pixels>, label: &str) {
        assert!(
            target.top().0 >= viewport.top().0 - 1.0
                && target.bottom().0 <= viewport.bottom().0 + 1.0,
            "{label} should fit in the Properties scroll viewport: {target:?} vs {viewport:?}"
        );
    }

    #[gpui::test]
    fn route_measurement_and_coordinate_editor_stay_reachable_at_compact_and_wide_sizes() {
        for (width, height) in [(1_000.0, 700.0), (1_256.0, 756.0)] {
            check_route_editor_visibility(width, height);
        }
    }
}

#[cfg(all(test, feature = "gpui-test-support"))]
mod chart_details_layout_tests {
    use super::{chart_detail_paragraph_id, chart_details_region};
    use gpui::{
        div, px, size, AnyWindowHandle, AppContext, Context, InteractiveElement, IntoElement,
        ParentElement, Render, Styled, TestAppContext, VisualTestContext, Window,
    };

    struct ChartDetailsLayoutProbe;

    impl Render for ChartDetailsLayoutProbe {
        fn render(
            &mut self,
            _window: &mut Window,
            _cx: &mut Context<Self>,
        ) -> impl gpui::IntoElement {
            let chart_cards = div()
                .w_full()
                .flex()
                .flex_row()
                .gap_2()
                .children((0..3).map(|index| {
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .h(px(100.0))
                        .id(format!("chart-card-{index}"))
                        .debug_selector(|| format!("chart-card-{index}"))
                        .into_any_element()
                }));
            let details = std::array::from_fn(|index| {
                div()
                    .w_full()
                    .h(px(24.0))
                    .id(chart_detail_paragraph_id(index))
                    .debug_selector(|| format!("results-chart-details-{index}"))
                    .into_any_element()
            });

            div()
                .size_full()
                .flex()
                .flex_col()
                .child(chart_cards)
                .child(chart_details_region(details))
        }
    }

    #[gpui::test]
    fn chart_details_region_spans_results_width_below_narrow_chart_cards() {
        let mut cx = TestAppContext::single();
        let window = AnyWindowHandle::from(
            cx.open_window(size(px(900.0), px(420.0)), |_, _| ChartDetailsLayoutProbe),
        );
        cx.update_window(window, |_, window, cx| window.draw(cx).clear(cx))
            .unwrap();
        let mut visual = VisualTestContext::from_window(window, &cx);
        let first_card = visual
            .debug_bounds("chart-card-0")
            .expect("first chart card has painted bounds");
        let region = visual
            .debug_bounds("results-chart-details-region")
            .expect("full-width details section has painted bounds");
        let first_detail = visual
            .debug_bounds("results-chart-details-0")
            .expect("stable detail Paragraph has painted bounds");

        assert!(
            first_detail.size.width >= region.size.width - px(1.0),
            "detail Paragraph should use the full section width: {first_detail:?} vs {region:?}"
        );
        assert!(
            first_detail.size.width > first_card.size.width * 2.5,
            "detail Paragraph should be much wider than an individual chart card"
        );
        assert!(
            first_detail.origin.y >= first_card.origin.y + first_card.size.height,
            "full-width detail section should follow the chart row"
        );
    }
}

#[cfg(all(test, feature = "gpui-test-support"))]
mod results_disclosure_focus_layout_tests {
    use super::{
        demonstration_model, plot_accessible_description, result_sample_copy, step,
        wire_series_label, wire_temperature_plot_lines, DeliveredRun, PlotRange, ResultSnapshot,
        RunSession, Workbench, WorkerFinish,
    };
    use electrocad_units::Seconds;
    use gpui::{point, px, size, FocusHandle, Modifiers, TestAppContext, VisualTestContext};
    use std::sync::Arc;

    #[derive(Clone, Copy)]
    enum Disclosure {
        Sample,
        WireTemperatureChart,
    }

    impl Disclosure {
        fn selector(self) -> &'static str {
            match self {
                Self::Sample => "results-sample-details-toggle",
                Self::WireTemperatureChart => "results-chart-details-toggle-2",
            }
        }

        fn paragraph_selector(self) -> &'static str {
            match self {
                Self::Sample => "results-sample-exact-values",
                Self::WireTemperatureChart => "results-chart-details-2",
            }
        }

        fn open(self, workbench: &Workbench) -> bool {
            match self {
                Self::Sample => workbench.results_sample_details_open,
                Self::WireTemperatureChart => workbench.results_chart_details_open[2],
            }
        }

        fn focus(self, workbench: &Workbench) -> &FocusHandle {
            match self {
                Self::Sample => &workbench.results_sample_details_focus,
                Self::WireTemperatureChart => &workbench.results_chart_details_focus[2],
            }
        }
    }

    fn completed_result() -> ResultSnapshot {
        let model = demonstration_model().expect("built-in model is valid");
        let mut state = model.initial_state();
        let report = step(&model, &mut state, Seconds::new(1.0).unwrap())
            .expect("one deterministic step succeeds");
        let session = RunSession {
            model,
            state,
            reports: vec![report],
            target_time_s: 1.0,
        };
        ResultSnapshot::from_session(&session, WorkerFinish::ReachedTarget, false)
            .expect("the fixture retains one report")
    }

    #[test]
    fn replacing_result_snapshot_creates_a_fresh_plot_cache_scope() {
        let first = completed_result();
        let replacement = completed_result();

        assert!(!Arc::ptr_eq(&first.plot_data, &replacement.plot_data));
        assert_eq!(first.reports.len(), 1);
        assert_eq!(replacement.reports.len(), 1);
    }

    fn expected_paragraph_text(result: &ResultSnapshot, disclosure: Disclosure) -> String {
        let model = demonstration_model().expect("built-in model is valid");
        let labels = [wire_series_label(&model, 0), wire_series_label(&model, 1)];
        match disclosure {
            Disclosure::Sample => {
                result_sample_copy(0, &result.reports, [&labels[0], &labels[1]])
                    .expect("fixture retains a sample")
                    .accessible_summary
            }
            Disclosure::WireTemperatureChart => {
                let lines = wire_temperature_plot_lines(&result.reports, labels);
                let range = PlotRange::from_reports(&result.reports, &lines);
                plot_accessible_description(
                    "Wire temp",
                    "°C",
                    &result.reports,
                    &lines,
                    range,
                    "Conductor temperatures are post-step values at each report time.",
                )
            }
        }
    }

    fn draw(visual: &mut VisualTestContext) {
        visual.update(|window, cx| window.draw(cx).clear(cx));
        visual.run_until_parked();
    }

    fn reveal_control(
        visual: &mut VisualTestContext,
        view: &gpui::Entity<Workbench>,
        disclosure: Disclosure,
    ) {
        let button = visual
            .debug_bounds(disclosure.selector())
            .expect("disclosure button has painted bounds");
        let (viewport, offset, maximum) = visual.update(|_, cx| {
            let workbench = view.read(cx);
            (
                workbench.results_scroll.bounds(),
                workbench.results_scroll.offset(),
                workbench.results_scroll.max_offset(),
            )
        });
        let top = button.origin.y.0;
        let bottom = top + button.size.height.0;
        let viewport_top = viewport.origin.y.0;
        let viewport_bottom = viewport_top + viewport.size.height.0;
        let desired_offset = if bottom > viewport_bottom - 4.0 {
            offset.y.0 - (bottom - (viewport_bottom - 4.0))
        } else if top < viewport_top + 4.0 {
            offset.y.0 + ((viewport_top + 4.0) - top)
        } else {
            offset.y.0
        }
        .clamp(-maximum.y.0, 0.0);
        visual.update(|_, cx| {
            view.update(cx, |workbench, cx| {
                workbench
                    .results_scroll
                    .set_offset(gpui::point(offset.x, px(desired_offset)));
                cx.notify();
            })
        });
        draw(visual);
    }

    fn check_disclosure_at_size(width: f32, height: f32, disclosure: Disclosure) {
        let mut app = TestAppContext::single();
        let (view, visual) = app.add_window_view(Workbench::new);
        visual.simulate_resize(size(px(width), px(height)));
        draw(visual);

        let result = completed_result();
        let expected_paragraph = expected_paragraph_text(&result, disclosure);
        visual.update(|_, cx| {
            view.update(cx, |workbench, cx| {
                workbench.run = DeliveredRun {
                    result: Some(result),
                    status: "Complete · reached t = 1.000 s".to_owned(),
                    ..Default::default()
                };
                workbench.show_results = true;
                cx.notify();
            })
        });
        draw(visual);

        assert!(
            !visual.update(|_, cx| disclosure.open(view.read(cx))),
            "each viewport-size case starts from a fresh, collapsed Results state"
        );
        reveal_control(visual, &view, disclosure);

        visual.update(|window, cx| {
            view.update(cx, |workbench, cx| {
                window.focus(disclosure.focus(workbench), cx);
            })
        });
        visual.run_until_parked();
        draw(visual);
        assert!(
            visual.update(|window, cx| { disclosure.focus(view.read(cx)).is_focused(window) }),
            "test setup focuses the disclosure toggle"
        );

        for (state, expected_open) in [("open", true), ("close", false)] {
            let button = visual
                .debug_bounds(disclosure.selector())
                .expect("disclosure button has painted bounds");
            visual.simulate_click(
                point(
                    px(button.origin.x.0 + button.size.width.0 / 2.0),
                    px(button.origin.y.0 + button.size.height.0 / 2.0),
                ),
                Modifiers::none(),
            );
            draw(visual);
            draw(visual);
            draw(visual);
            let (is_open, focused, scroll_bounds) = visual.update(|window, cx| {
                let workbench = view.read(cx);
                (
                    disclosure.open(workbench),
                    disclosure.focus(workbench).is_focused(window),
                    workbench.results_scroll.bounds(),
                )
            });
            assert_eq!(is_open, expected_open, "{state}: disclosure state");
            assert!(focused, "{state}: focus remains on the disclosure control");
            let button = visual
                .debug_bounds(disclosure.selector())
                .expect("disclosure button has painted bounds");
            let left = button.origin.x.0;
            let top = button.origin.y.0;
            let right = left + button.size.width.0;
            let bottom = top + button.size.height.0;
            let viewport_left = scroll_bounds.origin.x.0;
            let viewport_top = scroll_bounds.origin.y.0;
            let viewport_right = viewport_left + scroll_bounds.size.width.0;
            let viewport_bottom = viewport_top + scroll_bounds.size.height.0;
            assert!(
                left >= viewport_left - 1.0
                    && right <= viewport_right + 1.0
                    && top >= viewport_top - 1.0
                    && bottom <= viewport_bottom + 1.0,
                "{state}: focused toggle {button:?} must be fully visible inside Results viewport {scroll_bounds:?} at {width}×{height}"
            );
            let paragraph = visual
                .debug_bounds(disclosure.paragraph_selector())
                .expect("stable detail Paragraph remains mounted");
            if expected_open {
                assert!(
                    paragraph.size.height.0 > 0.0,
                    "open detail paragraph must remain rendered: {paragraph:?}"
                );
                // GPUI exposes the rendered AccessKit tree when the test platform
                // has accessibility updates enabled. In that case, verify the
                // complete paragraph label is available to assistive technology.
                if let Some(tree) = visual.update(|window, _| window.debug_a11y_tree_json()) {
                    assert!(
                        tree.contains(&expected_paragraph),
                        "open disclosure must expose its complete paragraph in the AccessKit tree"
                    );
                }
            }
        }
    }

    #[gpui::test]
    fn exact_sample_and_wire_temperature_disclosures_keep_focus_visible_at_compact_and_wide_sizes()
    {
        for (width, height) in [(1_000.0, 700.0), (1_256.0, 756.0)] {
            for disclosure in [Disclosure::Sample, Disclosure::WireTemperatureChart] {
                check_disclosure_at_size(width, height, disclosure);
            }
        }
    }
}

#[cfg(all(test, feature = "gpui-test-support"))]
mod viewport_error_overlay_hit_test {
    use super::{
        logical_surface_point, viewport_error_overlay, viewport_pick_allowed_at_release_target,
        viewport_surface_input_allowed, ViewportPointerMotion, ViewportPointerState,
    };
    use gpui::{
        div, gpu_canvas, point, px, rgb, size, AnyWindowHandle, AppContext, Bounds, Context,
        DispatchPhase, HitboxBehavior, InputEvent, InteractiveElement, Modifiers, MouseButton,
        MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement, Pixels, Render,
        StatefulInteractiveElement, Styled, TestAppContext, VisualTestContext, Window,
    };
    use gpui_interop::{surface_input, SurfaceEvent};
    use std::cell::Cell;
    use std::rc::Rc;

    struct SurfaceInputView {
        raw_input_events: Rc<Cell<usize>>,
        raw_pointer_down_events: Rc<Cell<usize>>,
        raw_pointer_up_events: Rc<Cell<usize>>,
        raw_pointer_enter_events: Rc<Cell<usize>>,
        handled_input_events: Rc<Cell<usize>>,
        canvas_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
        error_visible: bool,
    }

    impl Render for SurfaceInputView {
        fn render(
            &mut self,
            _window: &mut Window,
            _cx: &mut Context<Self>,
        ) -> impl gpui::IntoElement {
            let bounds = self.canvas_bounds.clone();
            let raw_input_events = self.raw_input_events.clone();
            let raw_pointer_down_events = self.raw_pointer_down_events.clone();
            let raw_pointer_up_events = self.raw_pointer_up_events.clone();
            let raw_pointer_enter_events = self.raw_pointer_enter_events.clone();
            let handled_input_events = self.handled_input_events.clone();
            let error_visible = self.error_visible;
            let canvas = surface_input(
                gpu_canvas(move |gpu| bounds.set(Some(gpu.bounds())))
                    .absolute()
                    .size_full(),
                move |input| {
                    raw_input_events.set(raw_input_events.get() + 1);
                    if matches!(input.event, SurfaceEvent::PointerDown { .. }) {
                        raw_pointer_down_events.set(raw_pointer_down_events.get() + 1);
                    }
                    if matches!(input.event, SurfaceEvent::PointerUp { .. }) {
                        raw_pointer_up_events.set(raw_pointer_up_events.get() + 1);
                    }
                    if matches!(input.event, SurfaceEvent::PointerEnter { .. }) {
                        raw_pointer_enter_events.set(raw_pointer_enter_events.get() + 1);
                    }
                    if viewport_surface_input_allowed(error_visible) {
                        handled_input_events.set(handled_input_events.get() + 1);
                    }
                },
            );
            let root = div().relative().size_full().child(canvas);
            if self.error_visible {
                root.child(viewport_error_overlay("injected test failure"))
            } else {
                root
            }
        }
    }

    fn draw(cx: &mut TestAppContext, window: AnyWindowHandle) {
        cx.update_window(window, |_, window, cx| window.draw(cx).clear(cx))
            .unwrap();
    }

    fn click(cx: &mut TestAppContext, window: AnyWindowHandle, position: gpui::Point<Pixels>) {
        cx.update_window(window, |_, window, cx| {
            window.dispatch_event(
                MouseDownEvent {
                    position,
                    modifiers: Default::default(),
                    button: MouseButton::Left,
                    click_count: 1,
                    first_mouse: false,
                }
                .to_platform_input(),
                cx,
            );
            window.dispatch_event(
                MouseUpEvent {
                    position,
                    modifiers: Default::default(),
                    button: MouseButton::Left,
                    click_count: 1,
                }
                .to_platform_input(),
                cx,
            );
        })
        .unwrap();
    }

    fn move_pointer(
        cx: &mut TestAppContext,
        window: AnyWindowHandle,
        position: gpui::Point<Pixels>,
    ) {
        cx.update_window(window, |_, window, cx| {
            window.dispatch_event(
                MouseMoveEvent {
                    position,
                    pressed_button: None,
                    modifiers: Default::default(),
                }
                .to_platform_input(),
                cx,
            );
        })
        .unwrap();
    }

    #[gpui::test]
    fn unavailable_viewport_ignores_surface_input_over_its_error_overlay() {
        let mut cx = TestAppContext::single();
        let raw_events = Rc::new(Cell::new(0));
        let raw_pointer_down_events = Rc::new(Cell::new(0));
        let raw_pointer_up_events = Rc::new(Cell::new(0));
        let raw_pointer_enter_events = Rc::new(Cell::new(0));
        let handled_events = Rc::new(Cell::new(0));
        let canvas_bounds = Rc::new(Cell::new(None));
        let error_window = AnyWindowHandle::from(cx.open_window(size(px(400.0), px(300.0)), {
            let raw_input_events = raw_events.clone();
            let raw_pointer_down_events = raw_pointer_down_events.clone();
            let raw_pointer_up_events = raw_pointer_up_events.clone();
            let raw_pointer_enter_events = raw_pointer_enter_events.clone();
            let handled_input_events = handled_events.clone();
            let canvas_bounds = canvas_bounds.clone();
            move |_, _| SurfaceInputView {
                raw_input_events,
                raw_pointer_down_events,
                raw_pointer_up_events,
                raw_pointer_enter_events,
                handled_input_events,
                canvas_bounds,
                error_visible: true,
            }
        }));
        draw(&mut cx, error_window);
        assert!(
            canvas_bounds.get().is_some(),
            "surface input canvas painted"
        );
        let overlay_bounds = VisualTestContext::from_window(error_window, &cx)
            .debug_bounds("viewport-error-overlay")
            .expect("error overlay has painted bounds");
        let error_overlay_point = point(
            overlay_bounds.origin.x + px(overlay_bounds.size.width.as_f32() / 2.0),
            overlay_bounds.origin.y + px(overlay_bounds.size.height.as_f32() / 2.0),
        );
        click(&mut cx, error_window, error_overlay_point);
        assert_eq!(
            handled_events.get(),
            0,
            "the unavailable viewport must ignore pointer input while its error is visible"
        );
        assert!(
            raw_events.get() > 0,
            "gpui_interop reports the unprimed PointerEnter callback"
        );
        assert_eq!(raw_pointer_down_events.get(), 0);
        assert_eq!(raw_pointer_up_events.get(), 0);
        assert!(
            raw_pointer_enter_events.get() > 0,
            "the no-move probe reports a surface enter, not a click"
        );

        // A normal physical click is preceded by pointer motion, which gives GPUI
        // a current hit-test before the button events. Over the occluding banner,
        // that path must not send a surface PointerDown at all.
        move_pointer(&mut cx, error_window, error_overlay_point);
        click(&mut cx, error_window, error_overlay_point);
        assert_eq!(
            raw_pointer_down_events.get(),
            0,
            "hover-primed overlay clicks must not deliver PointerDown to the surface"
        );
        assert_eq!(raw_pointer_up_events.get(), 0);
        assert_eq!(handled_events.get(), 0);

        let control_raw_events = Rc::new(Cell::new(0));
        let control_raw_pointer_down_events = Rc::new(Cell::new(0));
        let control_raw_pointer_up_events = Rc::new(Cell::new(0));
        let control_raw_pointer_enter_events = Rc::new(Cell::new(0));
        let control_handled_events = Rc::new(Cell::new(0));
        let control_bounds = Rc::new(Cell::new(None));
        let control_window = AnyWindowHandle::from(cx.open_window(size(px(400.0), px(300.0)), {
            let raw_input_events = control_raw_events.clone();
            let raw_pointer_down_events = control_raw_pointer_down_events.clone();
            let raw_pointer_up_events = control_raw_pointer_up_events.clone();
            let raw_pointer_enter_events = control_raw_pointer_enter_events.clone();
            let handled_input_events = control_handled_events.clone();
            let canvas_bounds = control_bounds.clone();
            move |_, _| SurfaceInputView {
                raw_input_events,
                raw_pointer_down_events,
                raw_pointer_up_events,
                raw_pointer_enter_events,
                handled_input_events,
                canvas_bounds,
                error_visible: false,
            }
        }));
        draw(&mut cx, control_window);
        let bounds = control_bounds.get().expect("surface input canvas painted");
        let canvas_point = point(
            bounds.origin.x + px(bounds.size.width.as_f32() / 2.0),
            bounds.origin.y + px(70.0),
        );
        move_pointer(&mut cx, control_window, canvas_point);
        click(&mut cx, control_window, canvas_point);
        assert!(
            control_raw_events.get() > 0
                && control_raw_pointer_down_events.get() > 0
                && control_raw_pointer_up_events.get() > 0
                && control_handled_events.get() > 0,
            "surface input should reach the application when the viewport is available"
        );
    }

    struct InteractiveOverlayProbe {
        canvas_pick_events: Rc<Cell<usize>>,
        canvas_orbit_events: Rc<Cell<usize>>,
        canvas_pointer_up_events: Rc<Cell<usize>>,
        canvas_leave_events: Rc<Cell<usize>>,
        surface_hitbox_hovered_at_up: Rc<Cell<Option<bool>>>,
        surface_up_target_history: Rc<std::cell::RefCell<Vec<bool>>>,
        overlay_mouse_up_events: Rc<Cell<usize>>,
        overlay_action_events: Rc<Cell<usize>>,
        pointer_state: Rc<std::cell::RefCell<ViewportPointerState>>,
    }

    impl Render for InteractiveOverlayProbe {
        fn render(
            &mut self,
            _window: &mut Window,
            _cx: &mut Context<Self>,
        ) -> impl gpui::IntoElement {
            let canvas_pick_events = self.canvas_pick_events.clone();
            let canvas_orbit_events = self.canvas_orbit_events.clone();
            let canvas_pointer_up_events = self.canvas_pointer_up_events.clone();
            let canvas_leave_events = self.canvas_leave_events.clone();
            let surface_hitbox_hovered_at_up = self.surface_hitbox_hovered_at_up.clone();
            let surface_up_target_history = self.surface_up_target_history.clone();
            let pointer_state = self.pointer_state.clone();
            let canvas = surface_input(div().absolute().size_full(), move |input| {
                match input.event {
                    SurfaceEvent::PointerDown {
                        position, button, ..
                    } => {
                        if let Some(position) = logical_surface_point(input, position) {
                            pointer_state.borrow_mut().pointer_down(button, position);
                        }
                    }
                    SurfaceEvent::PointerMove {
                        position, pressed, ..
                    } => {
                        if let Some(position) = logical_surface_point(input, position) {
                            if matches!(
                                pointer_state.borrow_mut().pointer_move(pressed, position),
                                Some(ViewportPointerMotion::Orbit(_, _))
                            ) {
                                canvas_orbit_events.set(canvas_orbit_events.get() + 1);
                            }
                        }
                    }
                    SurfaceEvent::PointerUp {
                        position, button, ..
                    } => {
                        canvas_pointer_up_events.set(canvas_pointer_up_events.get() + 1);
                        let is_surface_target = surface_hitbox_hovered_at_up
                            .get()
                            .expect("capture-phase hitbox check precedes surface PointerUp");
                        surface_up_target_history
                            .borrow_mut()
                            .push(is_surface_target);
                        if let Some(position) = logical_surface_point(input, position) {
                            let release = pointer_state.borrow_mut().pointer_up(button, position);
                            if release.click_position.is_some()
                                && viewport_pick_allowed_at_release_target(
                                    surface_hitbox_hovered_at_up.get(),
                                )
                            {
                                // Mirror the app's release-time hitbox gate before its picker.
                                canvas_pick_events.set(canvas_pick_events.get() + 1);
                            }
                            if matches!(release.motion, Some(ViewportPointerMotion::Orbit(_, _))) {
                                canvas_orbit_events.set(canvas_orbit_events.get() + 1);
                            }
                        }
                    }
                    SurfaceEvent::PointerEnter { .. } | SurfaceEvent::Scroll { .. } => {}
                    SurfaceEvent::PointerLeave { .. } => {
                        canvas_leave_events.set(canvas_leave_events.get() + 1);
                    }
                }
            });
            let release_target = self.surface_hitbox_hovered_at_up.clone();
            let viewport_hit_test = gpui::canvas(
                |bounds, window, _cx| window.insert_hitbox(bounds, HitboxBehavior::Normal),
                move |_bounds, surface_hitbox, window, _cx| {
                    let capture_hitbox = surface_hitbox.clone();
                    let target_at_release = release_target.clone();
                    window.on_mouse_event(move |event: &MouseUpEvent, phase, window, _cx| {
                        if phase == DispatchPhase::Capture {
                            target_at_release
                                .set(Some(capture_hitbox.is_hovered_at(event.position, window)));
                        }
                    });
                },
            )
            .absolute()
            .size_full();
            let overlay_action_events = self.overlay_action_events.clone();
            let overlay_mouse_up_events = self.overlay_mouse_up_events.clone();
            let overlay = div()
                .absolute()
                .left(px(40.0))
                .top(px(32.0))
                .w(px(120.0))
                .h(px(72.0))
                .bg(rgb(0x35241f))
                .occlude()
                .id("interactive-overlay")
                .on_click(move |_, _, _| overlay_action_events.set(overlay_action_events.get() + 1))
                .on_mouse_up(MouseButton::Left, move |_, _, _| {
                    overlay_mouse_up_events.set(overlay_mouse_up_events.get() + 1)
                })
                .child("Interactive overlay over scene target");
            div()
                .relative()
                .size_full()
                .child(viewport_hit_test)
                .child(canvas)
                .child(overlay)
        }
    }

    #[gpui::test]
    fn interactive_overlay_handles_its_click_without_canvas_pick_through() {
        let mut cx = TestAppContext::single();
        let canvas_pick_events = Rc::new(Cell::new(0));
        let canvas_orbit_events = Rc::new(Cell::new(0));
        let canvas_pointer_up_events = Rc::new(Cell::new(0));
        let canvas_leave_events = Rc::new(Cell::new(0));
        let surface_hitbox_hovered_at_up = Rc::new(Cell::new(None));
        let surface_up_target_history = Rc::new(std::cell::RefCell::new(Vec::new()));
        let overlay_mouse_up_events = Rc::new(Cell::new(0));
        let overlay_action_events = Rc::new(Cell::new(0));
        let pointer_state = Rc::new(std::cell::RefCell::new(ViewportPointerState::default()));
        let window = AnyWindowHandle::from(cx.open_window(size(px(400.0), px(300.0)), {
            let canvas_pick_events = canvas_pick_events.clone();
            let canvas_orbit_events = canvas_orbit_events.clone();
            let canvas_pointer_up_events = canvas_pointer_up_events.clone();
            let canvas_leave_events = canvas_leave_events.clone();
            let surface_hitbox_hovered_at_up = surface_hitbox_hovered_at_up.clone();
            let surface_up_target_history = surface_up_target_history.clone();
            let overlay_mouse_up_events = overlay_mouse_up_events.clone();
            let overlay_action_events = overlay_action_events.clone();
            let pointer_state = pointer_state.clone();
            move |_, _| InteractiveOverlayProbe {
                canvas_pick_events,
                canvas_orbit_events,
                canvas_pointer_up_events,
                canvas_leave_events,
                surface_hitbox_hovered_at_up,
                surface_up_target_history,
                overlay_mouse_up_events,
                overlay_action_events,
                pointer_state,
            }
        }));
        draw(&mut cx, window);
        let mut visual = VisualTestContext::from_window(window, &cx);

        // This point is both inside the interactive overlay and over the test's
        // underlying canvas target region.
        let over_target = point(px(80.0), px(68.0));
        visual.simulate_mouse_move(over_target, None::<MouseButton>, Modifiers::none());
        visual.simulate_click(over_target, Modifiers::none());
        assert_eq!(
            overlay_action_events.get(),
            1,
            "overlay action receives click"
        );
        assert_eq!(
            canvas_pick_events.get(),
            0,
            "the underlying canvas release-time pick path receives no pick"
        );

        let blank_canvas = point(px(300.0), px(220.0));
        visual.simulate_mouse_move(blank_canvas, None::<MouseButton>, Modifiers::none());
        visual.simulate_mouse_down(blank_canvas, MouseButton::Left, Modifiers::none());
        surface_hitbox_hovered_at_up.set(None);
        visual.simulate_mouse_up(blank_canvas, MouseButton::Left, Modifiers::none());
        assert_eq!(overlay_action_events.get(), 1);
        assert_eq!(
            canvas_pick_events.get(),
            1,
            "a blank-canvas click still reaches the application's pick path"
        );
        assert_eq!(surface_up_target_history.borrow().last(), Some(&true));

        // GPUI may report PointerLeave as pressed hover becomes false, even
        // though a small movement remains inside the surface. That event must
        // not cancel a normal sub-threshold click.
        let leave_events_before = canvas_leave_events.get();
        let moved_click_start = point(px(300.0), px(220.0));
        let moved_click_end = point(px(301.0), px(220.0));
        visual.simulate_mouse_down(moved_click_start, MouseButton::Left, Modifiers::none());
        visual.simulate_mouse_move(moved_click_end, MouseButton::Left, Modifiers::none());
        surface_hitbox_hovered_at_up.set(None);
        visual.simulate_mouse_up(moved_click_end, MouseButton::Left, Modifiers::none());
        assert_eq!(
            canvas_pick_events.get(),
            2,
            "a canvas click with a small in-surface movement remains pick eligible"
        );
        assert!(
            canvas_leave_events.get() > leave_events_before,
            "GPUI reports PointerLeave while the pressed pointer moves within the canvas"
        );
        assert_eq!(surface_up_target_history.borrow().last(), Some(&true));
        assert!(
            pointer_state.borrow().left_gesture.is_none(),
            "the moved canvas click clears its owned gesture on release"
        );
        assert_eq!(overlay_action_events.get(), 1);

        // If a canvas-started press moves less than the orbit threshold onto an
        // overlay, GPUI captures its release for the surface. Record both routes
        // so this edge case is explicit instead of treating PointerLeave as a
        // reliable release-target signal.
        let canvas_up_before = canvas_pointer_up_events.get();
        let overlay_up_before = overlay_mouse_up_events.get();
        let near_overlay = point(px(162.0), px(68.0));
        let just_inside_overlay = point(px(159.0), px(68.0));
        visual.simulate_mouse_move(near_overlay, None::<MouseButton>, Modifiers::none());
        visual.simulate_mouse_down(near_overlay, MouseButton::Left, Modifiers::none());
        visual.simulate_mouse_move(just_inside_overlay, MouseButton::Left, Modifiers::none());
        surface_hitbox_hovered_at_up.set(None);
        visual.simulate_mouse_up(just_inside_overlay, MouseButton::Left, Modifiers::none());
        assert_eq!(canvas_pointer_up_events.get(), canvas_up_before + 1);
        assert_eq!(overlay_mouse_up_events.get(), overlay_up_before + 1);
        assert_eq!(surface_up_target_history.borrow().last(), Some(&false));
        assert_eq!(overlay_action_events.get(), 1);
        assert_eq!(
            canvas_pick_events.get(),
            2,
            "an occluding overlay release must not reach the canvas pick path"
        );
        assert!(pointer_state.borrow().left_gesture.is_none());

        // A real drag can continue across the same control and orbit the camera;
        // releasing it over the overlay must finish the gesture without a pick.
        let drag_start = point(px(220.0), px(68.0));
        let drag_over_overlay = point(px(100.0), px(68.0));
        visual.simulate_mouse_move(drag_start, None::<MouseButton>, Modifiers::none());
        visual.simulate_mouse_down(drag_start, MouseButton::Left, Modifiers::none());
        visual.simulate_mouse_move(drag_over_overlay, MouseButton::Left, Modifiers::none());
        surface_hitbox_hovered_at_up.set(None);
        visual.simulate_mouse_up(drag_over_overlay, MouseButton::Left, Modifiers::none());
        assert!(
            canvas_orbit_events.get() > 0,
            "canvas drag continues over overlay"
        );
        assert_eq!(canvas_pick_events.get(), 2, "drag release is not a pick");
        assert_eq!(surface_up_target_history.borrow().last(), Some(&false));
        assert!(pointer_state.borrow().left_gesture.is_none());

        // The full-viewport target hitbox is regenerated after resize. It still
        // distinguishes an unobscured canvas release from a release over the
        // fixed-size overlay.
        visual.simulate_resize(size(px(500.0), px(360.0)));
        draw(&mut visual, window);
        let resized_blank_canvas = point(px(300.0), px(300.0));
        visual.simulate_mouse_move(resized_blank_canvas, None::<MouseButton>, Modifiers::none());
        visual.simulate_mouse_down(resized_blank_canvas, MouseButton::Left, Modifiers::none());
        surface_hitbox_hovered_at_up.set(None);
        visual.simulate_mouse_up(resized_blank_canvas, MouseButton::Left, Modifiers::none());
        assert_eq!(canvas_pick_events.get(), 3);
        assert_eq!(surface_up_target_history.borrow().last(), Some(&true));

        let resized_near_overlay = point(px(162.0), px(68.0));
        let resized_overlay_release = point(px(159.0), px(68.0));
        visual.simulate_mouse_move(resized_near_overlay, None::<MouseButton>, Modifiers::none());
        visual.simulate_mouse_down(resized_near_overlay, MouseButton::Left, Modifiers::none());
        visual.simulate_mouse_move(
            resized_overlay_release,
            MouseButton::Left,
            Modifiers::none(),
        );
        surface_hitbox_hovered_at_up.set(None);
        visual.simulate_mouse_up(
            resized_overlay_release,
            MouseButton::Left,
            Modifiers::none(),
        );
        assert_eq!(canvas_pick_events.get(), 3);
        assert_eq!(surface_up_target_history.borrow().last(), Some(&false));
        assert_eq!(overlay_action_events.get(), 1);
    }
}

#[cfg(all(test, feature = "gpui-test-support"))]
mod project_picker_tests {
    use super::{load_project_file, save_picker_location, Workbench};
    use gpui::{AppContext, TestAppContext};
    use std::path::PathBuf;

    fn workbench(
        cx: &mut TestAppContext,
    ) -> (gpui::Entity<Workbench>, &mut gpui::VisualTestContext) {
        cx.add_window_view(Workbench::new)
    }

    fn temporary_project_path(label: &str) -> PathBuf {
        static NEXT_PATH: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        std::env::temp_dir().join(format!(
            "electrocad-{label}-{}-{}.json",
            std::process::id(),
            NEXT_PATH.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ))
    }

    fn temporary_missing_parent_project_path(label: &str) -> PathBuf {
        static NEXT_PATH: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        std::env::temp_dir()
            .join(format!(
                "electrocad-{label}-{}-{}",
                std::process::id(),
                NEXT_PATH.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            ))
            .join("project.json")
    }

    #[test]
    fn save_picker_suggests_current_filename_and_uses_a_valid_starting_directory() {
        let current_directory = std::env::current_dir().unwrap();
        let (directory, suggested_name) = save_picker_location("electrocad.json");
        assert_eq!(directory, current_directory);
        assert_eq!(suggested_name, "electrocad.json");
    }

    #[gpui::test]
    async fn open_picker_selection_updates_path_then_preserves_dirty_confirmation() {
        let mut app = TestAppContext::single();
        let (view, cx) = workbench(&mut app);
        let initial_path = "typed-project.json".to_owned();
        let selected_path = PathBuf::from("/selected/project.json");
        let existing_results_status = "Previously completed run remains".to_owned();
        cx.update_entity(&view, |workbench, cx| {
            workbench.project_path_input = initial_path.clone();
            workbench.project_name.push_str(" edited");
            workbench.run.status = existing_results_status.clone();
            workbench.request_open_project_picker(cx);
        });
        assert!(cx.did_prompt_for_paths());
        cx.simulate_path_prompt_response(|options| {
            assert!(options.files);
            assert!(!options.directories);
            assert!(!options.multiple);
            Some(vec![selected_path.clone()])
        });
        cx.run_until_parked();

        let (path, confirmation, dirty, open) = cx.read_entity(&view, |workbench, _| {
            (
                workbench.project_path_input.clone(),
                workbench.project_open_confirmation,
                workbench.project_is_dirty(),
                workbench.run.status.clone(),
            )
        });
        assert_eq!(path, selected_path.to_string_lossy());
        assert!(
            confirmation,
            "dirty designs still require the existing confirmation"
        );
        assert!(dirty, "choosing a path must not change the active design");
        assert_eq!(open, existing_results_status);
    }

    #[gpui::test]
    async fn canceling_open_picker_preserves_path_design_and_results() {
        let mut app = TestAppContext::single();
        let (view, cx) = workbench(&mut app);
        let initial_path = "unchanged-project.json".to_owned();
        cx.update_entity(&view, |workbench, cx| {
            workbench.project_path_input = initial_path.clone();
            workbench.project_name.push_str(" edited");
            workbench.run.status = "Existing results remain".to_owned();
            workbench.request_open_project_picker(cx);
        });
        assert!(cx.did_prompt_for_paths());
        cx.simulate_path_prompt_response(|_| None);
        cx.run_until_parked();

        let (path, name, status, canceled, dirty) = cx.read_entity(&view, |workbench, _| {
            (
                workbench.project_path_input.clone(),
                workbench.project_name.clone(),
                workbench.run.status.clone(),
                workbench.project_open_canceled,
                workbench.project_is_dirty(),
            )
        });
        assert_eq!(path, initial_path);
        assert!(name.ends_with(" edited"));
        assert_eq!(status, "Existing results remain");
        assert!(canceled);
        assert!(dirty);
    }

    #[gpui::test]
    async fn save_as_selection_writes_current_design_and_establishes_new_baseline() {
        let mut app = TestAppContext::single();
        let (view, cx) = workbench(&mut app);
        let selected_path = temporary_project_path("save-as");
        cx.update_entity(&view, |workbench, cx| {
            workbench.project_name.push_str(" changed");
            assert!(workbench.project_is_dirty());
            workbench.request_save_project_as(cx);
        });
        assert!(cx.did_prompt_for_new_path());
        cx.simulate_new_path_selection(|directory| {
            assert_eq!(directory, std::env::current_dir().unwrap());
            Some(selected_path.clone())
        });
        cx.run_until_parked();

        let (path_input, saved_path, dirty, error) = cx.read_entity(&view, |workbench, _| {
            (
                workbench.project_path_input.clone(),
                workbench.project_saved_path.clone(),
                workbench.project_is_dirty(),
                workbench.project_error.clone(),
            )
        });
        assert_eq!(path_input, selected_path.to_string_lossy());
        assert_eq!(saved_path.as_deref(), Some(selected_path.as_path()));
        assert!(
            !dirty,
            "successful Save As makes the current design the saved baseline"
        );
        assert_eq!(error, None);
        assert!(selected_path.is_file());
        let project = load_project_file(&selected_path).unwrap();
        assert!(project.name().ends_with(" changed"));
        std::fs::remove_file(selected_path).unwrap();
    }

    #[gpui::test]
    async fn canceling_save_as_keeps_path_design_and_saved_baseline() {
        let mut app = TestAppContext::single();
        let (view, cx) = workbench(&mut app);
        let existing_results_status = "Existing completed results remain".to_owned();
        let (initial_path, initial_saved_path) = cx.read_entity(&view, |workbench, _| {
            (
                workbench.project_path_input.clone(),
                workbench.project_saved_path.clone(),
            )
        });
        cx.update_entity(&view, |workbench, cx| {
            workbench.project_name.push_str(" unsaved");
            workbench.run.status = existing_results_status.clone();
            workbench.show_results = true;
            workbench.request_save_project_as(cx);
        });
        assert!(cx.did_prompt_for_new_path());
        cx.simulate_new_path_selection(|_| None);
        cx.run_until_parked();

        let (path, saved_path, name, dirty, status, show_results) =
            cx.read_entity(&view, |workbench, _| {
                (
                    workbench.project_path_input.clone(),
                    workbench.project_saved_path.clone(),
                    workbench.project_name.clone(),
                    workbench.project_is_dirty(),
                    workbench.run.status.clone(),
                    workbench.show_results,
                )
            });
        assert_eq!(path, initial_path);
        assert_eq!(saved_path, initial_saved_path);
        assert!(name.ends_with(" unsaved"));
        assert!(dirty, "cancel leaves unsaved design edits unsaved");
        assert_eq!(status, existing_results_status);
        assert!(
            show_results,
            "cancel leaves the current results view intact"
        );
    }

    #[gpui::test]
    async fn failed_save_as_preserves_project_baseline_and_results() {
        let mut app = TestAppContext::single();
        let (view, cx) = workbench(&mut app);
        let missing_path = temporary_missing_parent_project_path("save-as-missing-parent");
        let missing_parent = missing_path.parent().unwrap();
        let _ = std::fs::remove_dir_all(missing_parent);
        assert!(!missing_parent.exists());

        let initial_path = "existing-project.json".to_owned();
        let initial_saved_path = PathBuf::from("previously-saved-project.json");
        let existing_results_status = "Existing completed results remain".to_owned();
        cx.update_entity(&view, |workbench, cx| {
            workbench.project_path_input = initial_path.clone();
            workbench.project_saved_path = Some(initial_saved_path.clone());
            workbench.project_name.push_str(" unsaved");
            workbench.run.status = existing_results_status.clone();
            workbench.show_results = true;
            workbench.request_save_project_as(cx);
        });
        assert!(cx.did_prompt_for_new_path());

        let before = cx.read_entity(&view, |workbench, _| {
            (
                workbench.project_name.clone(),
                workbench.model.as_ref().map(|model| model.config().clone()),
                workbench.project_geometry.clone(),
                workbench.project_baseline_name.clone(),
                workbench.project_baseline_config.clone(),
                workbench.project_baseline_geometry.clone(),
                workbench.project_is_dirty(),
            )
        });
        cx.simulate_new_path_selection(|_| Some(missing_path.clone()));
        cx.run_until_parked();

        let (
            path,
            saved_path,
            name,
            config,
            geometry,
            baseline_name,
            baseline_config,
            baseline_geometry,
            dirty,
            error,
            status,
            show_results,
        ) = cx.read_entity(&view, |workbench, _| {
            (
                workbench.project_path_input.clone(),
                workbench.project_saved_path.clone(),
                workbench.project_name.clone(),
                workbench.model.as_ref().map(|model| model.config().clone()),
                workbench.project_geometry.clone(),
                workbench.project_baseline_name.clone(),
                workbench.project_baseline_config.clone(),
                workbench.project_baseline_geometry.clone(),
                workbench.project_is_dirty(),
                workbench.project_error.clone(),
                workbench.run.status.clone(),
                workbench.show_results,
            )
        });

        assert_eq!(path, initial_path);
        assert_eq!(saved_path.as_ref(), Some(&initial_saved_path));
        assert_eq!(name, before.0);
        assert_eq!(config, before.1);
        assert_eq!(geometry, before.2);
        assert_eq!(baseline_name, before.3);
        assert_eq!(baseline_config, before.4);
        assert_eq!(baseline_geometry, before.5);
        assert_eq!(dirty, before.6);
        assert!(dirty, "unsaved edits remain unsaved after a failed Save As");
        assert!(error
            .as_deref()
            .is_some_and(|message| message.contains("Could not write temporary project file")));
        assert_eq!(status, existing_results_status);
        assert!(
            show_results,
            "failed Save As keeps the current results view"
        );
        assert!(!missing_path.exists());
    }
}

#[cfg(test)]
mod library_catalog_tests {
    use super::*;

    #[test]
    fn role_link_selected_and_keyboard_focus_have_distinct_visual_states() {
        assert_eq!(
            role_link_appearance(false, false),
            RoleLinkAppearance {
                selected: false,
                focused: false,
            }
        );
        assert_eq!(
            role_link_appearance(true, false),
            RoleLinkAppearance {
                selected: true,
                focused: false,
            }
        );
        assert_eq!(
            role_link_appearance(false, true),
            RoleLinkAppearance {
                selected: false,
                focused: true,
            }
        );
        assert_eq!(
            role_link_appearance(true, true),
            RoleLinkAppearance {
                selected: true,
                focused: true,
            }
        );
    }

    #[test]
    fn library_role_anchors_follow_semantic_role_order() {
        assert_eq!(DischargeRoleId::Battery.order_index(), 0);
        assert_eq!(DischargeRoleId::OutboundConductor.order_index(), 1);
        assert_eq!(DischargeRoleId::ReturnConductor.order_index(), 2);
        assert_eq!(DischargeRoleId::ResistiveLoad.order_index(), 3);

        assert_eq!(
            [
                ComponentCatalogKind::Battery,
                ComponentCatalogKind::Conductor,
                ComponentCatalogKind::ResistiveLoad,
            ]
            .map(component_catalog_kind_index),
            [0, 1, 2]
        );
    }

    #[test]
    fn hierarchy_tab_reveal_targets_adjacent_roles_and_preserves_boundaries() {
        assert_eq!(
            hierarchy_focus_target_after_tab(DischargeRoleId::Battery, false),
            Some(DischargeRoleId::OutboundConductor)
        );
        assert_eq!(
            hierarchy_focus_target_after_tab(DischargeRoleId::OutboundConductor, false),
            Some(DischargeRoleId::ReturnConductor)
        );
        assert_eq!(
            hierarchy_focus_target_after_tab(DischargeRoleId::ReturnConductor, false),
            Some(DischargeRoleId::ResistiveLoad)
        );
        assert_eq!(
            hierarchy_focus_target_after_tab(DischargeRoleId::ResistiveLoad, false),
            None
        );

        assert_eq!(
            hierarchy_focus_target_after_tab(DischargeRoleId::Battery, true),
            None
        );
        assert_eq!(
            hierarchy_focus_target_after_tab(DischargeRoleId::OutboundConductor, true),
            Some(DischargeRoleId::Battery)
        );
        assert_eq!(
            hierarchy_focus_target_after_tab(DischargeRoleId::ReturnConductor, true),
            Some(DischargeRoleId::OutboundConductor)
        );
        assert_eq!(
            hierarchy_focus_target_after_tab(DischargeRoleId::ResistiveLoad, true),
            Some(DischargeRoleId::ReturnConductor)
        );
    }

    #[test]
    fn battery_shortcut_is_focusable_but_excluded_from_sequential_order() {
        // GPUI's Div::tab_index marks the element focusable and sets tab_stop=true;
        // the explicit false passed after it keeps the button out of TabStopMap
        // traversal. Pointer activation returns focus to the Battery TreeItem, so
        // the next Tab follows the normal hierarchy order.
        assert_eq!(HIERARCHY_BATTERY_SHORTCUT_TAB_INDEX, -1);
        const {
            assert!(!HIERARCHY_BATTERY_SHORTCUT_IS_TAB_STOP);
        }
        assert_eq!(HIERARCHY_BATTERY_SHORTCUT_TARGET, DischargeRoleId::Battery);
        assert_eq!(
            hierarchy_focus_target_after_tab(HIERARCHY_BATTERY_SHORTCUT_TARGET, false),
            Some(DischargeRoleId::OutboundConductor)
        );
        assert_eq!(
            ROLE_ORDER.map(|role| role.order_index() as isize + 3),
            [3, 4, 5, 6],
            "the hierarchy's four keyboard rows retain their established order"
        );
    }

    #[test]
    fn hierarchy_scroll_controls_move_by_a_bounded_step() {
        let top = px(0.0);
        let maximum = px(160.0);
        assert!(!hierarchy_scroll_can_step(
            top,
            maximum,
            HierarchyScrollDirection::Up
        ));
        assert!(hierarchy_scroll_can_step(
            top,
            maximum,
            HierarchyScrollDirection::Down
        ));
        assert_eq!(
            hierarchy_scroll_offset_after_step(top, maximum, HierarchyScrollDirection::Up),
            top
        );
        assert_eq!(
            hierarchy_scroll_offset_after_step(top, maximum, HierarchyScrollDirection::Down),
            px(-64.0)
        );

        let near_bottom = px(-150.0);
        assert_eq!(
            hierarchy_scroll_offset_after_step(
                near_bottom,
                maximum,
                HierarchyScrollDirection::Down
            ),
            px(-160.0)
        );
        assert_eq!(
            hierarchy_scroll_offset_after_step(px(-160.0), maximum, HierarchyScrollDirection::Up),
            px(-96.0)
        );
        assert!(!hierarchy_scroll_can_step(
            px(-160.0),
            maximum,
            HierarchyScrollDirection::Down
        ));
        assert_eq!(
            hierarchy_scroll_offset_after_step(px(-220.0), maximum, HierarchyScrollDirection::Up),
            px(-96.0),
            "stale offsets are normalized before stepping"
        );
        assert_eq!(
            hierarchy_scroll_offset_after_step(px(-40.0), px(0.0), HierarchyScrollDirection::Down),
            px(0.0),
            "a non-scrollable hierarchy stays at the top"
        );
    }

    #[test]
    fn properties_scroll_controls_move_by_bounded_offsets() {
        let top = px(0.0);
        let maximum = px(160.0);
        assert!(!properties_scroll_can_step(
            top,
            maximum,
            PropertiesScrollDirection::Up
        ));
        assert!(properties_scroll_can_step(
            top,
            maximum,
            PropertiesScrollDirection::Down
        ));
        assert_eq!(
            properties_scroll_offset_after_step(top, maximum, PropertiesScrollDirection::Down),
            px(-64.0)
        );

        let near_bottom = px(-150.0);
        assert_eq!(
            properties_scroll_offset_after_step(
                near_bottom,
                maximum,
                PropertiesScrollDirection::Down
            ),
            px(-160.0)
        );
        assert_eq!(
            properties_scroll_offset_after_step(px(-160.0), maximum, PropertiesScrollDirection::Up),
            px(-96.0)
        );
        assert!(!properties_scroll_can_step(
            px(-160.0),
            maximum,
            PropertiesScrollDirection::Down
        ));
        assert_eq!(
            properties_scroll_offset_after_step(px(-220.0), maximum, PropertiesScrollDirection::Up),
            px(-96.0),
            "stale offsets are normalized before stepping"
        );
        assert_eq!(
            properties_scroll_offset_after_step(
                px(-40.0),
                px(0.0),
                PropertiesScrollDirection::Down
            ),
            px(0.0),
            "a non-scrollable inspector stays at the top"
        );
    }

    #[test]
    fn properties_scroll_controls_are_keyboard_reachable_and_follow_commands() {
        assert_eq!(
            PropertiesScrollDirection::Up.accessible_name(),
            "Scroll Properties upward"
        );
        assert_eq!(
            PropertiesScrollDirection::Down.accessible_name(),
            "Scroll Properties downward"
        );
        assert_eq!(
            PROPERTIES_SCROLL_UP_TAB_INDEX,
            COMMAND_PALETTE_BUTTON_TAB_INDEX + 1
        );
        assert_eq!(
            PROPERTIES_SCROLL_DOWN_TAB_INDEX,
            PROPERTIES_SCROLL_UP_TAB_INDEX + 1
        );
        assert_eq!(
            VIEW_CONTROLS_TOGGLE_TAB_INDEX,
            PROPERTIES_SCROLL_DOWN_TAB_INDEX + 2
        );
        assert_eq!(PROPERTIES_SCROLL_CONTROL_SIZE_PX, 24.0);
    }

    #[test]
    fn properties_focus_tab_path_skips_disabled_arrows_at_top_middle_and_bottom() {
        let transition = properties_focus_target_after_tab;

        // At the top, the disabled Up arrow is skipped in both directions.
        assert_eq!(
            transition(PropertiesFocusTarget::Commands, false, false, true),
            Some(PropertiesFocusTarget::Down)
        );
        assert_eq!(
            transition(PropertiesFocusTarget::Down, false, false, true),
            Some(PropertiesFocusTarget::Fit)
        );
        assert_eq!(
            transition(PropertiesFocusTarget::Fit, true, false, true),
            Some(PropertiesFocusTarget::Down)
        );
        assert_eq!(
            transition(PropertiesFocusTarget::Down, true, false, true),
            Some(PropertiesFocusTarget::Commands)
        );

        // In the middle, both controls are traversed in their visual order.
        assert_eq!(
            transition(PropertiesFocusTarget::Commands, false, true, true),
            Some(PropertiesFocusTarget::Up)
        );
        assert_eq!(
            transition(PropertiesFocusTarget::Up, false, true, true),
            Some(PropertiesFocusTarget::Down)
        );
        assert_eq!(
            transition(PropertiesFocusTarget::Down, false, true, true),
            Some(PropertiesFocusTarget::Fit)
        );
        assert_eq!(
            transition(PropertiesFocusTarget::Fit, true, true, true),
            Some(PropertiesFocusTarget::Down)
        );
        assert_eq!(
            transition(PropertiesFocusTarget::Down, true, true, true),
            Some(PropertiesFocusTarget::Up)
        );
        assert_eq!(
            transition(PropertiesFocusTarget::Up, true, true, true),
            Some(PropertiesFocusTarget::Commands)
        );

        // At the bottom, the disabled Down arrow is skipped in both directions.
        assert_eq!(
            transition(PropertiesFocusTarget::Commands, false, true, false),
            Some(PropertiesFocusTarget::Up)
        );
        assert_eq!(
            transition(PropertiesFocusTarget::Up, false, true, false),
            Some(PropertiesFocusTarget::Fit)
        );
        assert_eq!(
            transition(PropertiesFocusTarget::Fit, true, true, false),
            Some(PropertiesFocusTarget::Up)
        );
        assert_eq!(
            transition(PropertiesFocusTarget::Up, true, true, false),
            Some(PropertiesFocusTarget::Commands)
        );

        // If the inspector does not overflow, the path connects Commands and Fit.
        assert_eq!(
            transition(PropertiesFocusTarget::Commands, false, false, false),
            Some(PropertiesFocusTarget::Fit)
        );
        assert_eq!(
            transition(PropertiesFocusTarget::Fit, true, false, false),
            Some(PropertiesFocusTarget::Commands)
        );
        assert_eq!(
            transition(PropertiesFocusTarget::Commands, true, true, true),
            None,
            "reverse traversal from Commands continues to the preceding project controls"
        );
        assert_eq!(
            transition(PropertiesFocusTarget::Fit, false, true, true),
            None,
            "forward traversal from Fit continues with the ordinary window order"
        );
    }

    #[test]
    fn properties_scroll_keys_activate_only_on_enter_or_space_and_preserve_tab_order() {
        assert_eq!(
            properties_scroll_key_action("enter", false),
            PropertiesScrollKeyAction::Activate
        );
        assert_eq!(
            properties_scroll_key_action("space", false),
            PropertiesScrollKeyAction::Activate
        );
        assert_eq!(
            properties_scroll_key_action(" ", false),
            PropertiesScrollKeyAction::Activate
        );
        assert_eq!(
            properties_scroll_key_action("tab", false),
            PropertiesScrollKeyAction::FocusNext
        );
        assert_eq!(
            properties_scroll_key_action("tab", true),
            PropertiesScrollKeyAction::FocusPrevious
        );
        assert_eq!(
            properties_scroll_key_action("arrowdown", false),
            PropertiesScrollKeyAction::None
        );
    }

    #[test]
    fn hierarchy_scroll_controls_are_named_pointer_shortcuts_outside_tab_order() {
        assert_eq!(
            HierarchyScrollDirection::Up.accessible_name(),
            "Scroll hierarchy upward"
        );
        assert_eq!(
            HierarchyScrollDirection::Down.accessible_name(),
            "Scroll hierarchy downward"
        );
        assert_eq!(HIERARCHY_SCROLL_CONTROL_TAB_INDEX, -1);
        assert_eq!(HIERARCHY_SCROLL_CONTROL_SIZE_PX, 24.0);
        const {
            assert!(!HIERARCHY_SCROLL_CONTROL_IS_TAB_STOP);
        }
    }

    #[test]
    fn hierarchy_row_style_keeps_selection_and_keyboard_focus_distinct() {
        assert_eq!(
            hierarchy_row_appearance(false, false),
            HierarchyRowAppearance {
                background: PANEL,
                border: PANEL,
                show_focus_marker: false,
            }
        );
        assert_eq!(
            hierarchy_row_appearance(true, false),
            HierarchyRowAppearance {
                background: PANEL_ALT,
                border: ACCENT,
                show_focus_marker: false,
            },
            "pointer selection retains its teal row treatment without a keyboard marker"
        );
        assert_eq!(
            hierarchy_row_appearance(false, true),
            HierarchyRowAppearance {
                background: HIERARCHY_FOCUS_BACKGROUND,
                border: BLUE,
                show_focus_marker: true,
            },
            "keyboard focus on another row uses its own tint, border, and marker"
        );
        assert_eq!(
            hierarchy_row_appearance(true, true),
            HierarchyRowAppearance {
                background: PANEL_ALT,
                border: ACCENT,
                show_focus_marker: true,
            },
            "a selected and focused row keeps selection styling while exposing the focus marker"
        );
    }

    #[test]
    fn sidebar_tab_focus_marker_matches_the_next_hierarchy_target() {
        assert_eq!(
            sidebar_tab_hierarchy_focus_target(LeftSidebarTab::Design, true, false),
            None,
            "Tab from Design goes to the Library tab, not the selected tree row"
        );
        assert_eq!(
            sidebar_tab_hierarchy_focus_target(LeftSidebarTab::Library, false, false),
            Some(DischargeRoleId::Battery),
            "Tab from Library enters the first hierarchy row while Design is active"
        );
        assert_eq!(
            sidebar_tab_hierarchy_focus_target(LeftSidebarTab::Library, false, true),
            None,
            "Shift+Tab from Library goes back to Design and clears tree focus"
        );
        assert_eq!(
            sidebar_tab_hierarchy_focus_target(LeftSidebarTab::Library, true, false),
            None,
            "Library view keeps its link traversal without a hierarchy focus marker"
        );
    }

    #[test]
    fn tab_focus_reveal_targets_the_next_library_stop_in_each_direction() {
        assert_eq!(
            library_focus_target_after_tab(LibraryFocusStop::Tab, false),
            Some(LibraryFocusStop::RoleLink(0))
        );
        assert_eq!(
            library_focus_target_after_tab(LibraryFocusStop::Tab, true),
            None
        );
        assert_eq!(
            library_focus_target_after_tab(LibraryFocusStop::RoleLink(0), false),
            Some(LibraryFocusStop::RoleLink(1))
        );
        assert_eq!(
            library_focus_target_after_tab(LibraryFocusStop::RoleLink(0), true),
            None
        );
        assert_eq!(
            library_focus_target_after_tab(LibraryFocusStop::RoleLink(2), false),
            Some(LibraryFocusStop::RoleLink(3))
        );
        assert_eq!(
            library_focus_target_after_tab(LibraryFocusStop::RoleLink(3), false),
            Some(LibraryFocusStop::ProfileAction(0))
        );
        assert_eq!(
            library_focus_target_after_tab(LibraryFocusStop::RoleLink(3), true),
            Some(LibraryFocusStop::RoleLink(2))
        );
        assert_eq!(
            library_focus_target_after_tab(LibraryFocusStop::ProfileAction(0), true),
            Some(LibraryFocusStop::RoleLink(3))
        );
        assert_eq!(
            library_focus_target_after_tab(LibraryFocusStop::ProfileAction(1), false),
            Some(LibraryFocusStop::ProfileAction(2))
        );
        assert_eq!(
            library_focus_target_after_tab(LibraryFocusStop::ProfileAction(3), false),
            None
        );
        assert_eq!(
            library_focus_target_after_tab(LibraryFocusStop::ProfileAction(3), true),
            Some(LibraryFocusStop::ProfileAction(2))
        );
        assert_eq!(
            library_focus_target_after_tab(LibraryFocusStop::RoleLink(4), true),
            None
        );
        assert_eq!(
            library_focus_target_after_tab(LibraryFocusStop::ProfileAction(4), true),
            None
        );
    }

    #[test]
    fn wire_tab_reveal_tracks_rows_and_preserves_both_inspector_boundaries() {
        for (index, stop) in WireFocusStop::ALL.into_iter().enumerate() {
            let next = WireFocusStop::ALL.get(index + 1).copied();
            assert_eq!(wire_focus_target_after_tab(stop, false), next);
            assert_eq!(
                wire_focus_scroll_row_after_tab(stop, false),
                next.filter(|target| target.row() != stop.row())
                    .map(WireFocusStop::row)
            );

            let previous = index
                .checked_sub(1)
                .map(|previous| WireFocusStop::ALL[previous]);
            assert_eq!(wire_focus_target_after_tab(stop, true), previous);
            assert_eq!(
                wire_focus_scroll_row_after_tab(stop, true),
                previous
                    .filter(|target| target.row() != stop.row())
                    .map(WireFocusStop::row)
            );
        }

        assert_eq!(
            wire_focus_scroll_row_after_tab(WireFocusStop::Aluminum, false),
            Some(1)
        );
        assert_eq!(
            wire_focus_scroll_row_after_tab(WireFocusStop::AwgApply, false),
            Some(2)
        );
        assert_eq!(
            wire_focus_scroll_row_after_tab(WireFocusStop::ConvectionApply, false),
            None
        );
        assert_eq!(
            wire_focus_scroll_row_after_tab(WireFocusStop::Copper, true),
            None
        );
    }

    #[test]
    fn route_point_tab_targets_cover_controls_and_wire_boundaries() {
        for (index, stop) in RoutePointFocusStop::ALL.into_iter().enumerate() {
            assert_eq!(
                route_point_focus_target_after_tab(stop, false, true, true),
                RoutePointFocusStop::ALL.get(index + 1).copied()
            );
            assert_eq!(
                route_point_focus_target_after_tab(stop, true, true, true),
                index
                    .checked_sub(1)
                    .map(|previous| RoutePointFocusStop::ALL[previous])
            );
        }

        assert_eq!(
            inspector_focus_target_after_tab(
                InspectorFocusStop::Wire(WireFocusStop::ConvectionApply),
                false,
                true,
                true,
                true,
            ),
            Some(InspectorFocusStop::Route(RoutePointFocusStop::PointNumber)),
            "Tab after convection Apply enters the route point-number field"
        );
        assert_eq!(
            inspector_focus_target_after_tab(
                InspectorFocusStop::Route(RoutePointFocusStop::PointNumber),
                true,
                true,
                true,
                true,
            ),
            Some(InspectorFocusStop::Wire(WireFocusStop::ConvectionApply)),
            "Shift+Tab from the point-number field returns to the last wire control"
        );
        assert_eq!(
            inspector_focus_target_after_tab(
                InspectorFocusStop::Wire(WireFocusStop::ConvectionApply),
                false,
                true,
                false,
                true,
            ),
            Some(InspectorFocusStop::Route(RoutePointFocusStop::PointNumber)),
            "Tab after convection Apply enters the jump control even at the first point"
        );
        assert_eq!(
            route_point_focus_target_after_tab(RoutePointFocusStop::Go, false, false, true),
            Some(RoutePointFocusStop::Next),
            "Tab skips the disabled Previous button at the first route point"
        );
        assert_eq!(
            route_point_focus_target_after_tab(RoutePointFocusStop::Next, true, false, true),
            Some(RoutePointFocusStop::Go),
            "Shift+Tab from Next returns to Go when Previous is disabled"
        );
        assert_eq!(
            inspector_focus_target_after_tab(
                InspectorFocusStop::Route(RoutePointFocusStop::Previous),
                false,
                true,
                true,
                false,
            ),
            Some(InspectorFocusStop::Route(RoutePointFocusStop::X)),
            "the disabled Next button is skipped at the last route point"
        );
    }

    #[test]
    fn route_point_button_keydown_only_handles_tab_navigation() {
        assert_eq!(
            route_point_tab_navigation_direction("tab", false),
            Some(false)
        );
        assert_eq!(
            route_point_tab_navigation_direction("tab", true),
            Some(true)
        );
        assert_eq!(route_point_tab_navigation_direction("enter", false), None);
        assert_eq!(route_point_tab_navigation_direction("space", false), None);
        assert_eq!(route_point_tab_navigation_direction("escape", false), None);
    }

    #[test]
    fn route_draft_actions_and_camera_inspection_buttons_follow_apply_in_tab_order() {
        assert_eq!(
            ROUTE_POINT_APPLY_TAB_INDEX + 1,
            ROUTE_POINT_DRAFT_ACTION_TAB_INDEX
        );
        assert_eq!(
            ROUTE_POINT_DRAFT_ACTION_TAB_INDEX + 1,
            ROUTE_POINT_KEEP_EDITING_TAB_INDEX
        );
        assert_eq!(
            ROUTE_POINT_KEEP_EDITING_TAB_INDEX + 1,
            ROUTE_POINT_FOCUS_BUTTON_TAB_INDEX
        );
        assert_eq!(
            ROUTE_POINT_FOCUS_BUTTON_TAB_INDEX + 1,
            COMMAND_PALETTE_FIELD_TAB_INDEX
        );
        assert_eq!(
            COMMAND_PALETTE_FIELD_TAB_INDEX + 1,
            ROUTE_POINT_INSPECT_LOCAL_TAB_INDEX
        );
    }

    #[test]
    fn route_draft_decision_actions_stack_at_compact_widths_to_keep_both_buttons_visible() {
        assert_eq!(
            route_draft_actions_layout(true),
            RouteDraftActionsLayout::Stacked,
            "the 1000 px layout must provide full-width Discard and Keep actions"
        );
        assert_eq!(
            route_draft_actions_layout(false),
            RouteDraftActionsLayout::SideBySide,
            "the wide layout keeps both actions on one row"
        );
    }

    #[test]
    fn route_point_tab_reveal_uses_the_clipped_next_coordinate_target() {
        let InspectorFocusStop::Route(target_stop) = inspector_focus_target_after_tab(
            InspectorFocusStop::Route(RoutePointFocusStop::Next),
            false,
            true,
            true,
            true,
        )
        .expect("X follows Next in route editor tab order") else {
            panic!("route editor tab should target another route control");
        };
        assert_eq!(target_stop, RoutePointFocusStop::X);

        let viewport = Bounds::from_corners(point(px(0.0), px(100.0)), point(px(300.0), px(400.0)));
        let clipped_x_control =
            Bounds::from_corners(point(px(12.0), px(380.0)), point(px(288.0), px(424.0)));
        assert_eq!(
            inspector_reveal_offset(
                viewport,
                clipped_x_control,
                point(px(0.0), px(-125.0)),
                point(px(0.0), px(500.0)),
            ),
            Some(point(px(0.0), px(-153.0))),
            "Tab reveals the clipped X input with only the required 4 px focus margin"
        );
    }

    #[test]
    fn material_profile_actions_map_to_matching_scroll_and_focus_handles() {
        assert_eq!(
            profile_action_focus_index(MaterialProfileAction::ToggleDetails(Material::Copper)),
            0
        );
        assert_eq!(
            profile_action_focus_index(MaterialProfileAction::CopyReferences(Material::Copper)),
            1
        );
        assert_eq!(
            profile_action_focus_index(MaterialProfileAction::ToggleDetails(Material::Aluminum)),
            2
        );
        assert_eq!(
            profile_action_focus_index(MaterialProfileAction::CopyReferences(Material::Aluminum)),
            3
        );
        assert_eq!(
            material_copy_feedback(Material::Copper),
            "Copper refs copied"
        );
    }

    #[test]
    fn sidebar_tab_keyboard_navigation_matches_horizontal_tab_semantics() {
        assert_eq!(
            sidebar_tab_after_key(LeftSidebarTab::Library, "left"),
            Some(LeftSidebarTab::Design)
        );
        assert_eq!(
            sidebar_tab_after_key(LeftSidebarTab::Design, "right"),
            Some(LeftSidebarTab::Library)
        );
        assert_eq!(
            sidebar_tab_after_key(LeftSidebarTab::Library, "home"),
            Some(LeftSidebarTab::Design)
        );
        assert_eq!(
            sidebar_tab_after_key(LeftSidebarTab::Design, "end"),
            Some(LeftSidebarTab::Library)
        );
        assert_eq!(
            sidebar_tab_after_key(LeftSidebarTab::Design, "enter"),
            Some(LeftSidebarTab::Design)
        );
        assert_eq!(
            sidebar_tab_after_key(LeftSidebarTab::Library, "space"),
            Some(LeftSidebarTab::Library)
        );
        assert_eq!(
            sidebar_tab_after_key(LeftSidebarTab::Design, "escape"),
            None
        );
    }

    #[test]
    fn component_catalog_entries_link_only_to_supported_fixed_roles() {
        assert_eq!(
            ComponentCatalogKind::Battery.roles(),
            &[DischargeRoleId::Battery]
        );
        assert_eq!(
            ComponentCatalogKind::Conductor.roles(),
            &[
                DischargeRoleId::OutboundConductor,
                DischargeRoleId::ReturnConductor,
            ]
        );
        assert_eq!(
            ComponentCatalogKind::ResistiveLoad.roles(),
            &[DischargeRoleId::ResistiveLoad]
        );
        assert_eq!(ComponentCatalogKind::ALL.len(), 3);
    }

    #[test]
    fn material_catalog_uses_profiles_and_conductor_assignments_without_mutation() {
        let mut config = demonstration_model().unwrap().config().clone();
        config.conductors[0] = electrocad_simulation::WireConfig::from_awg(
            Material::Copper,
            12,
            Meters::new(2.0).unwrap(),
        );
        config.conductors[1] = electrocad_simulation::WireConfig::from_awg(
            Material::Aluminum,
            14,
            Meters::new(3.0).unwrap(),
        );
        let model = SimulationModel::new(config).unwrap();
        let original_config = model.config().clone();

        let copper = material_catalog_summary(Material::Copper, Some(&model));
        let aluminum = material_catalog_summary(Material::Aluminum, Some(&model));

        assert!(std::ptr::eq(copper.profile, Material::Copper.profile()));
        assert!(std::ptr::eq(aluminum.profile, Material::Aluminum.profile()));
        assert_eq!(copper.used_by, [DischargeRoleId::OutboundConductor]);
        assert_eq!(aluminum.used_by, [DischargeRoleId::ReturnConductor]);
        assert_eq!(copper.profile.stable_id, "copper_iacs_standard_annealed_v1");
        assert_eq!(copper.profile.reference_temperature_c, 20.0);
        assert_eq!(copper.profile.valid_temperature_min_c, 0.0);
        assert_eq!(copper.profile.valid_temperature_max_c, 200.0);
        assert!(!copper.profile.provenance.is_empty());
        assert!(!copper.profile.uncertainty_note.is_empty());
        assert!(!copper.profile.sources.is_empty());
        assert_eq!(aluminum.profile.valid_temperature_min_c, 20.0);
        assert_eq!(aluminum.profile.valid_temperature_max_c, 100.0);
        assert_eq!(model.config(), &original_config);

        let unavailable = material_catalog_summary(Material::Copper, None);
        assert!(unavailable.used_by.is_empty());
        assert!(std::ptr::eq(
            unavailable.profile,
            Material::Copper.profile()
        ));
    }

    #[test]
    fn compact_profile_id_keeps_exact_identity_in_the_full_reference_text() {
        let profile = Material::Copper.profile();
        let compact = compact_profile_id(profile.stable_id);
        let references = material_profile_reference_text(profile);

        assert!(compact.contains('…'));
        assert!(!compact.contains(profile.stable_id));
        assert!(references.contains(profile.stable_id));
        assert!(references.contains(profile.profile_name));
        assert!(references.contains(profile.provenance));
        assert!(references.contains(profile.uncertainty_note));
        assert!(references.contains("0.0–200.0 °C"));
        for source in profile.sources {
            assert!(references.contains(source));
        }
    }

    #[test]
    fn compact_profile_id_handles_short_and_multibyte_ids() {
        assert_eq!(compact_profile_id("short-id"), "short-id");
        assert_eq!(
            compact_profile_id("αβγδεζηθικλμνξοπρστυφχψω"),
            "αβγδεζηθικλμν…στυφχψω"
        );
    }

    #[test]
    fn copied_aluminum_reference_contains_all_exact_citations_and_caveats() {
        let profile = Material::Aluminum.profile();
        let copied = material_profile_reference_text(profile);

        assert!(copied.contains("Stable ID: aluminum_1350_ec_h1x_maximum_v1"));
        assert!(copied.contains("20.0–100.0 °C"));
        assert!(copied.contains("sign-ambiguous"));
        assert!(copied.contains("currently returns 404"));
        for source in profile.sources {
            assert!(copied.contains(source));
        }
    }
}

#[cfg(all(test, feature = "gpui-test-support"))]
mod hierarchy_accessibility_action_tests {
    use super::{
        demonstration_model, step, DeliveredRun, DischargeRoleId, Point3, Polyline3,
        ProjectGeometry, ResultSnapshot, RolePresentation, RouteDraftNavigationTarget,
        RunSession, Workbench, WorkerFinish,
    };
    use electrocad_units::Seconds;
    use gpui::{
        point, px, size, AppContext, InputEvent, KeyDownEvent, KeyUpEvent, Keystroke, Modifiers,
        TestAppContext, VisualTestContext,
    };
    use std::sync::Arc;

    fn completed_result() -> ResultSnapshot {
        let model = demonstration_model().expect("built-in model is valid");
        let mut state = model.initial_state();
        let report = step(&model, &mut state, Seconds::new(1.0).unwrap())
            .expect("one deterministic step succeeds");
        let session = RunSession {
            model,
            state,
            reports: vec![report],
            target_time_s: 1.0,
        };
        ResultSnapshot::from_session(&session, WorkerFinish::ReachedTarget, false)
            .expect("the fixture retains one report")
    }

    fn geometry_fixture() -> ProjectGeometry {
        let point = |x: f64, y: f64| Point3::from_meters(x, y, 0.0).unwrap();
        ProjectGeometry::new(
            Polyline3::new(vec![point(0.0, 0.0), point(2.0, 0.0)]).unwrap(),
            Polyline3::new(vec![point(0.0, 1.0), point(2.0, 1.0)]).unwrap(),
        )
    }

    fn draw(visual: &mut VisualTestContext) {
        visual.update(|window, cx| window.draw(cx).clear(cx));
        visual.run_until_parked();
    }

    fn activate_key(visual: &mut VisualTestContext, key: &str) {
        let keystroke = Keystroke::parse(key).expect("activation key parses");
        visual.update(|window, cx| {
            window.dispatch_event(
                KeyDownEvent {
                    keystroke: keystroke.clone(),
                    is_held: false,
                    prefer_character_input: false,
                }
                .to_platform_input(),
                cx,
            );
            window.dispatch_event(KeyUpEvent { keystroke }.to_platform_input(), cx);
        });
        visual.run_until_parked();
    }

    fn install_completed_result(view: &gpui::Entity<Workbench>, visual: &mut VisualTestContext) {
        let result = completed_result();
        visual.update(|_, cx| {
            view.update(cx, |workbench, cx| {
                workbench.run = DeliveredRun {
                    result: Some(result),
                    status: "Complete · reached t = 1.000 s".to_owned(),
                    ..Default::default()
                };
                workbench.visible_run_id = Some(7);
                workbench.show_results = true;
                cx.notify();
            })
        });
        draw(visual);
    }

    fn result_plot_data(
        view: &gpui::Entity<Workbench>,
        visual: &VisualTestContext,
    ) -> Arc<super::OnceLock<Arc<super::ResultPlotData>>> {
        visual.read_entity(view, |workbench, _| {
            Arc::clone(
                &workbench
                    .run
                    .result
                    .as_ref()
                    .expect("completed result fixture is installed")
                    .plot_data,
            )
        })
    }

    #[gpui::test]
    fn accessible_hierarchy_activation_selects_and_focuses_without_changing_results() {
        let mut app = TestAppContext::single();
        let (view, visual) = app.add_window_view(Workbench::new);
        visual.simulate_resize(size(px(1_256.0), px(756.0)));
        draw(visual);
        install_completed_result(&view, visual);
        let expected_plot_data = result_plot_data(&view, visual);
        let role = DischargeRoleId::ResistiveLoad;
        let role_focus = visual.update(|_, cx| {
            view.read(cx).hierarchy_focus[role.order_index()].clone()
        });

        visual.update(|window, cx| {
            view.update(cx, |workbench, cx| {
                workbench.activate_hierarchy_role_accessibly(role, &role_focus, window, cx);
            })
        });
        draw(visual);

        let (selected, keyboard_focus, row_focused, visible_run_id, status, result_data) =
            visual.update(|window, cx| {
                let workbench = view.read(cx);
                let result = workbench
                    .run
                    .result
                    .as_ref()
                    .expect("selection preserves the completed result");
                (
                    workbench.selected.get(),
                    workbench.keyboard_focused_hierarchy_role,
                    role_focus.is_focused(window),
                    workbench.visible_run_id,
                    workbench.run.status.clone(),
                    Arc::clone(&result.plot_data),
                )
            });
        assert_eq!(selected, role);
        assert_eq!(keyboard_focus, Some(role));
        assert!(row_focused, "the accessible action leaves focus on its TreeItem");
        assert_eq!(visible_run_id, Some(7));
        assert_eq!(status, "Complete · reached t = 1.000 s");
        assert!(Arc::ptr_eq(&expected_plot_data, &result_data));

        if let Some(tree) = visual.update(|window, _| window.debug_a11y_tree_json()) {
            let load_label = tree
                .find("\"label\": \"Load: ")
                .expect("Load TreeItem remains in the accessibility tree");
            let load_node = tree[load_label..].lines().take(12).collect::<Vec<_>>().join("\n");
            assert!(
                load_node.contains("\"role\": \"TreeItem\"")
                    && load_node.contains("\"selected\": true"),
                "Load's AccessKit node exposes selected=true: {load_node}"
            );
        }

        // Activating the already selected row is idempotent and leaves the same
        // completed result and run ID installed.
        visual.update(|window, cx| {
            view.update(cx, |workbench, cx| {
                workbench.activate_hierarchy_role_accessibly(role, &role_focus, window, cx);
            })
        });
        draw(visual);
        let (selected_again, run_id_again, result_data_again) = visual.update(|_, cx| {
            let workbench = view.read(cx);
            (
                workbench.selected.get(),
                workbench.visible_run_id,
                Arc::clone(
                    &workbench
                        .run
                        .result
                        .as_ref()
                        .expect("idempotent activation retains results")
                        .plot_data,
                ),
            )
        });
        assert_eq!(selected_again, role);
        assert_eq!(run_id_again, Some(7));
        assert!(Arc::ptr_eq(&expected_plot_data, &result_data_again));
    }

    #[gpui::test]
    fn dirty_route_draft_activation_keeps_selection_and_focuses_confirmation() {
        let mut app = TestAppContext::single();
        let (view, visual) = app.add_window_view(Workbench::new);
        visual.simulate_resize(size(px(1_256.0), px(756.0)));
        draw(visual);
        install_completed_result(&view, visual);
        let expected_plot_data = result_plot_data(&view, visual);
        let geometry = geometry_fixture();
        let selected_role = DischargeRoleId::OutboundConductor;
        let target_role = DischargeRoleId::ReturnConductor;
        let role_focus = visual.update(|_, cx| {
            view.read(cx).hierarchy_focus[target_role.order_index()].clone()
        });
        visual.update(|_, cx| {
            view.update(cx, |workbench, cx| {
                workbench.project_geometry = Some(geometry.clone());
                workbench.selected.set(selected_role);
                workbench.route_point_draft.load_point(
                    geometry.outbound(),
                    selected_role,
                    0,
                );
                workbench.route_point_draft.coordinates_m[0] = "0.5".to_owned();
                cx.notify();
            })
        });
        draw(visual);

        visual.update(|window, cx| {
            view.update(cx, |workbench, cx| {
                workbench.activate_hierarchy_role_accessibly(
                    target_role,
                    &role_focus,
                    window,
                    cx,
                );
            })
        });
        draw(visual);

        let (selected, pending, role_focused, confirmation_focused, run_id, result_data) =
            visual.update(|window, cx| {
                let workbench = view.read(cx);
                (
                    workbench.selected.get(),
                    workbench.route_draft_navigation.pending,
                    role_focus.is_focused(window),
                    workbench.route_draft_action_focus.is_focused(window),
                    workbench.visible_run_id,
                    Arc::clone(
                        &workbench
                            .run
                            .result
                            .as_ref()
                            .expect("draft confirmation preserves completed results")
                            .plot_data,
                    ),
                )
            });
        assert_eq!(selected, selected_role);
        assert_eq!(pending, Some(RouteDraftNavigationTarget::Role(target_role)));
        assert!(!role_focused, "pending navigation does not focus the target TreeItem");
        assert!(confirmation_focused, "focus moves to the confirmation actions");
        assert_eq!(run_id, Some(7));
        assert!(Arc::ptr_eq(&expected_plot_data, &result_data));
    }

    #[gpui::test]
    fn hierarchy_pointer_enter_and_space_keep_the_existing_single_click_path() {
        let mut app = TestAppContext::single();
        let (view, visual) = app.add_window_view(Workbench::new);
        visual.simulate_resize(size(px(1_256.0), px(756.0)));
        draw(visual);
        install_completed_result(&view, visual);
        let expected_plot_data = result_plot_data(&view, visual);

        let pointer_role = DischargeRoleId::OutboundConductor;
        let pointer_bounds = visual
            .debug_bounds("hierarchy-row-outbound_conductor")
            .expect("Outbound TreeItem has painted bounds");
        visual.simulate_click(
            point(
                px(pointer_bounds.origin.x.0 + pointer_bounds.size.width.0 / 2.0),
                px(pointer_bounds.origin.y.0 + pointer_bounds.size.height.0 / 2.0),
            ),
            Modifiers::none(),
        );
        draw(visual);
        assert_eq!(
            visual.update(|_, cx| view.read(cx).selected.get()),
            pointer_role,
            "pointer click uses the existing selection handler"
        );

        for (role, key) in [
            (DischargeRoleId::ReturnConductor, "enter"),
            (DischargeRoleId::ResistiveLoad, "space"),
        ] {
            let focus = visual.update(|_, cx| {
                view.read(cx).hierarchy_focus[role.order_index()].clone()
            });
            visual.update(|window, cx| window.focus(&focus, cx));
            visual.run_until_parked();
            activate_key(visual, key);
            draw(visual);
            let (selected, run_id, result_data) = visual.update(|_, cx| {
                let workbench = view.read(cx);
                (
                    workbench.selected.get(),
                    workbench.visible_run_id,
                    Arc::clone(
                        &workbench
                            .run
                            .result
                            .as_ref()
                            .expect("keyboard activation preserves results")
                            .plot_data,
                    ),
                )
            });
            assert_eq!(selected, role, "{key} selects the focused TreeItem once");
            assert_eq!(run_id, Some(7));
            assert!(Arc::ptr_eq(&expected_plot_data, &result_data));
        }
    }
}

#[cfg(test)]
mod result_view_tests {
    use super::*;

    fn ledger_with_one_joule_residual() -> EnergyLedger {
        EnergyLedger {
            battery_chemical_decrease: Joules::new(100.0).unwrap(),
            battery_internal_heat: Joules::new(10.0).unwrap(),
            load_energy: Joules::new(80.0).unwrap(),
            wire_stored_heat: Joules::new(5.0).unwrap(),
            wire_heat_to_ambient: Joules::new(4.0).unwrap(),
        }
    }

    #[test]
    fn results_scroll_steps_are_bounded_to_the_scrollable_extent() {
        let maximum = px(300.0);

        assert!(!results_scroll_can_step(
            px(0.0),
            maximum,
            ResultsScrollDirection::Up
        ));
        assert!(results_scroll_can_step(
            px(0.0),
            maximum,
            ResultsScrollDirection::Down
        ));
        assert_eq!(
            results_scroll_offset_after_step(px(-80.0), maximum, ResultsScrollDirection::Up),
            px(0.0),
            "scroll-up clamps at the plot/header origin"
        );
        assert_eq!(
            results_scroll_offset_after_step(px(-250.0), maximum, ResultsScrollDirection::Down),
            px(-300.0),
            "scroll-down clamps at the final ledger/tolerance extent"
        );
        assert!(!results_scroll_can_step(
            px(-300.0),
            maximum,
            ResultsScrollDirection::Down
        ));
        assert_eq!(
            results_scroll_offset_after_step(px(-450.0), maximum, ResultsScrollDirection::Up),
            px(-140.0),
            "an out-of-range current offset is clamped before stepping"
        );
    }

    #[test]
    fn results_scroll_position_reports_fit_top_middle_and_bottom() {
        assert_eq!(
            results_scroll_position(px(0.0), px(0.0)),
            ResultsScrollPosition::AllVisible
        );
        assert_eq!(
            results_scroll_position(px(0.0), px(400.0)),
            ResultsScrollPosition::Top
        );
        assert_eq!(
            results_scroll_position(px(-160.0), px(400.0)),
            ResultsScrollPosition::Middle
        );
        assert_eq!(
            results_scroll_position(px(-400.0), px(400.0)),
            ResultsScrollPosition::Bottom
        );
        assert_eq!(ResultsScrollPosition::Top.label(), "top");
        assert_eq!(ResultsScrollPosition::Bottom.label(), "bottom");
        assert_eq!(
            results_scroll_position_accessible_name(ResultsScrollPosition::Middle),
            "Results scroll position: middle"
        );
        assert!(RESULTS_SCROLL_VISIBLE_HINT.chars().count() <= 50);
        assert!(RESULTS_SCROLL_VISIBLE_HINT.contains("Home: plots"));
        assert!(RESULTS_SCROLL_VISIBLE_HINT.contains("End: ledger + tolerance"));
    }

    #[test]
    fn results_home_and_end_keys_select_only_the_results_scroll_edges() {
        assert_eq!(
            results_scroll_key_action("home"),
            ResultsScrollKeyAction::ToTop
        );
        assert_eq!(
            results_scroll_key_action("end"),
            ResultsScrollKeyAction::ToBottom
        );
        assert_eq!(
            results_scroll_key_action("tab"),
            ResultsScrollKeyAction::None
        );
        assert_eq!(
            results_scroll_key_action("enter"),
            ResultsScrollKeyAction::None
        );
        for (key, expected) in [
            ("home", ResultsScrollKeyAction::ToTop),
            ("end", ResultsScrollKeyAction::ToBottom),
        ] {
            assert_eq!(
                results_scroll_key_action_for_view(key, true, true),
                expected,
                "{key} is handled while the selected Results tab has focus"
            );
            assert_eq!(
                results_scroll_key_action_for_view(key, true, false),
                ResultsScrollKeyAction::None,
                "{key} is ignored when the Results tab is not selected"
            );
            assert_eq!(
                results_scroll_key_action_for_view(key, false, false),
                ResultsScrollKeyAction::None,
                "{key} on the Viewport tab does not scroll hidden Results content"
            );
        }
    }

    #[test]
    fn results_home_and_end_offsets_reach_plot_header_and_final_tolerance_panel() {
        let maximum = px(420.0);
        assert_eq!(
            results_scroll_edge_offset(maximum, ResultsScrollEdge::Top),
            px(0.0)
        );
        assert_eq!(
            results_scroll_edge_offset(maximum, ResultsScrollEdge::Bottom),
            px(-420.0)
        );
        assert_eq!(
            results_scroll_edge_offset(px(-20.0), ResultsScrollEdge::Bottom),
            px(0.0),
            "invalid negative extents clamp to a non-scrollable top"
        );
    }

    #[test]
    fn results_keyboard_paths_reveal_tolerance_controls_before_focus_moves() {
        let tab_index = |stop| match stop {
            ResultsFocusStop::SingleStepAction => {
                simulation_action_tab_index(SimulationAction::SingleStep)
            }
            ResultsFocusStop::CancelAction => simulation_action_tab_index(SimulationAction::Cancel),
            ResultsFocusStop::AbsoluteTolerance => {
                tolerance_field_tab_index(ToleranceField::Absolute)
            }
            ResultsFocusStop::RelativeTolerance => {
                tolerance_field_tab_index(ToleranceField::Relative)
            }
            ResultsFocusStop::ApplyTolerance => ASSESS_ENERGY_TOLERANCE_TAB_INDEX,
            ResultsFocusStop::ViewportTab => view_tab_index(false),
            ResultsFocusStop::ResultsTab => view_tab_index(true),
        };
        let reverse_path = [
            ResultsFocusStop::ResultsTab,
            ResultsFocusStop::ViewportTab,
            ResultsFocusStop::ApplyTolerance,
            ResultsFocusStop::RelativeTolerance,
            ResultsFocusStop::AbsoluteTolerance,
        ];
        assert_eq!(
            reverse_path.map(tab_index),
            [31, 30, 29, 28, 27],
            "reverse Tab moves through Results, Viewport, Apply, Relative, and Absolute"
        );
        assert_eq!(
            results_focus_target_after_tab(ResultsFocusStop::ResultsTab, true, false),
            Some(ResultsFocusStop::ViewportTab)
        );
        assert_eq!(
            results_focus_reveal_edge_before_tab(true, ResultsFocusStop::ResultsTab, true, false,),
            None,
            "Results to Viewport leaves the current Results position alone"
        );
        assert_eq!(
            results_focus_target_after_tab(ResultsFocusStop::ViewportTab, true, false),
            Some(ResultsFocusStop::ApplyTolerance)
        );
        assert_eq!(
            results_focus_reveal_edge_before_tab(true, ResultsFocusStop::ViewportTab, true, false,),
            Some(ResultsScrollEdge::Bottom),
            "scroll to the bottom before focus moves to Apply"
        );
        for source in [
            ResultsFocusStop::ApplyTolerance,
            ResultsFocusStop::RelativeTolerance,
        ] {
            assert_eq!(
                results_focus_reveal_edge_before_tab(true, source, true, false),
                None,
                "subsequent reverse Tabs keep the revealed tolerance panel in place"
            );
        }

        let forward_path_with_cancel = [
            ResultsFocusStop::SingleStepAction,
            ResultsFocusStop::CancelAction,
            ResultsFocusStop::AbsoluteTolerance,
            ResultsFocusStop::RelativeTolerance,
            ResultsFocusStop::ApplyTolerance,
            ResultsFocusStop::ViewportTab,
            ResultsFocusStop::ResultsTab,
        ];
        assert_eq!(
            forward_path_with_cancel.map(tab_index),
            [25, 26, 27, 28, 29, 30, 31],
            "when Cancel is enabled, forward Tab reaches it before entering Absolute"
        );
        assert_eq!(
            results_focus_target_after_tab(ResultsFocusStop::SingleStepAction, false, true),
            Some(ResultsFocusStop::CancelAction)
        );
        assert_eq!(
            results_focus_reveal_edge_before_tab(
                true,
                ResultsFocusStop::SingleStepAction,
                false,
                true,
            ),
            None,
            "Single Step does not jump the viewport when enabled Cancel is the next focus stop"
        );
        assert_eq!(
            results_focus_target_after_tab(ResultsFocusStop::CancelAction, false, true),
            Some(ResultsFocusStop::AbsoluteTolerance)
        );
        assert_eq!(
            results_focus_reveal_edge_before_tab(true, ResultsFocusStop::CancelAction, false, true,),
            Some(ResultsScrollEdge::Bottom),
            "scroll to the bottom before forward focus enters Absolute"
        );
        for source in [
            ResultsFocusStop::AbsoluteTolerance,
            ResultsFocusStop::RelativeTolerance,
            ResultsFocusStop::ApplyTolerance,
        ] {
            assert_eq!(
                results_focus_reveal_edge_before_tab(true, source, false, true),
                None,
                "forward traversal keeps all following tolerance controls at the revealed position"
            );
        }

        let forward_path_without_cancel = [
            ResultsFocusStop::SingleStepAction,
            ResultsFocusStop::AbsoluteTolerance,
            ResultsFocusStop::RelativeTolerance,
            ResultsFocusStop::ApplyTolerance,
            ResultsFocusStop::ViewportTab,
            ResultsFocusStop::ResultsTab,
        ];
        assert_eq!(
            forward_path_without_cancel.map(tab_index),
            [25, 27, 28, 29, 30, 31],
            "disabled Cancel is omitted from sequential focus"
        );
        assert_eq!(
            results_focus_target_after_tab(ResultsFocusStop::SingleStepAction, false, false),
            Some(ResultsFocusStop::AbsoluteTolerance)
        );
        assert_eq!(
            results_focus_reveal_edge_before_tab(
                true,
                ResultsFocusStop::SingleStepAction,
                false,
                false,
            ),
            Some(ResultsScrollEdge::Bottom),
            "completed-run Single Step scrolls before focus enters Absolute when Cancel is omitted"
        );
        assert_eq!(
            results_focus_reveal_edge_before_tab(false, ResultsFocusStop::ViewportTab, true, false,),
            None,
            "the explicit Results reveal is inactive when Results is not selected"
        );
        assert_eq!(
            results_scroll_edge_offset(px(420.0), ResultsScrollEdge::Bottom),
            px(-420.0),
            "the explicit reveal changes only the Results scroll offset"
        );
    }

    #[test]
    fn focusing_any_tolerance_control_reveals_results_even_when_predecessors_are_skipped() {
        for target in [
            ResultsFocusStop::AbsoluteTolerance,
            ResultsFocusStop::RelativeTolerance,
            ResultsFocusStop::ApplyTolerance,
        ] {
            assert_eq!(
                results_focus_reveal_edge_on_focus(true, target),
                Some(ResultsScrollEdge::Bottom),
                "focusing {target:?} while Results is selected reveals the full tolerance panel"
            );
            assert_eq!(
                results_focus_reveal_edge_on_focus(false, target),
                None,
                "focusing {target:?} while Results is hidden does not scroll hidden content"
            );
        }
        assert_eq!(
            results_focus_reveal_edge_on_focus(true, ResultsFocusStop::ViewportTab),
            None,
            "non-tolerance focus targets do not move the Results scroll handle"
        );
    }

    #[test]
    fn plot_mapping_uses_full_time_and_value_ranges() {
        let range = PlotRange {
            min_time_s: 0.0,
            max_time_s: 10.0,
            min_value: 2.0,
            max_value: 6.0,
        };

        assert_eq!(range.map(0.0, 2.0, 200.0, 100.0), Some((0.0, 100.0)));
        assert_eq!(range.map(10.0, 6.0, 200.0, 100.0), Some((200.0, 0.0)));
        assert_eq!(range.map(5.0, 4.0, 200.0, 100.0), Some((100.0, 50.0)));
    }

    #[test]
    fn plot_ranges_pad_constant_series_and_include_report_time_bounds() {
        let reports = vec![StepReport {
            time: Seconds::new(1.0).unwrap(),
            elapsed: Seconds::new(1.0).unwrap(),
            state_of_charge: 1.0,
            battery_open_circuit_voltage: electrocad_units::Volts::new(48.0).unwrap(),
            battery_terminal_voltage: electrocad_units::Volts::new(47.0).unwrap(),
            current: electrocad_units::Amps::new(1.0).unwrap(),
            load_voltage: electrocad_units::Volts::new(24.0).unwrap(),
            load_power: electrocad_units::Watts::new(24.0).unwrap(),
            conductor_average_temperatures: [
                electrocad_units::Celsius::new(25.0).unwrap(),
                electrocad_units::Celsius::new(25.0).unwrap(),
            ],
            conductor_resistances: [
                electrocad_units::Ohms::new(0.1).unwrap(),
                electrocad_units::Ohms::new(0.1).unwrap(),
            ],
            conductor_voltage_drops: [
                electrocad_units::Volts::new(0.1).unwrap(),
                electrocad_units::Volts::new(0.1).unwrap(),
            ],
            conductor_temperatures: [
                electrocad_units::Celsius::new(25.0).unwrap(),
                electrocad_units::Celsius::new(25.0).unwrap(),
            ],
            conductor_powers: [
                electrocad_units::Watts::new(1.0).unwrap(),
                electrocad_units::Watts::new(1.0).unwrap(),
            ],
            energy: EnergyLedger::default(),
            energy_accounting_scope: EnergyAccountingScope::BatteryReservoirAndConductors,
            energy_residual: Joules::ZERO,
            stop_event: None,
        }];
        let lines = vec![PlotLine {
            label: "constant".to_owned(),
            color: ACCENT,
            pattern: PlotLinePattern::Solid,
            values: vec![25.0],
        }];
        let range = PlotRange::from_reports(&reports, &lines).unwrap();

        assert_eq!(range.min_time_s, 0.5);
        assert_eq!(range.max_time_s, 1.5);
        assert!(range.min_value < 25.0);
        assert!(range.max_value > 25.0);

        let mut second_report = reports[0].clone();
        second_report.time = Seconds::new(2.0).unwrap();
        let nearly_constant_reports = vec![reports[0].clone(), second_report];
        let nearly_constant = vec![PlotLine {
            label: "nearly constant".to_owned(),
            color: ACCENT,
            pattern: PlotLinePattern::Solid,
            values: vec![25.0, 25.0 + 1.0e-12],
        }];
        let readable_range =
            PlotRange::from_reports(&nearly_constant_reports, &nearly_constant).unwrap();
        assert!(readable_range.max_value - readable_range.min_value >= 2.0);

        let temperature_lines =
            wire_temperature_plot_lines(&reports, ["Outbound".to_owned(), "Return".to_owned()]);
        assert_eq!(temperature_lines[0].values, temperature_lines[1].values);
        assert_eq!(temperature_lines[0].values, vec![25.0]);
        assert_eq!(temperature_lines[0].pattern, PlotLinePattern::Solid);
        assert_eq!(temperature_lines[1].pattern, PlotLinePattern::Dashed);
    }

    #[test]
    fn plot_axes_produce_labeled_time_and_value_ticks() {
        let time_ticks = axis_ticks(1.0, 3_600.0, 1);
        assert_eq!(time_ticks, vec![1.0, 3_600.0]);
        assert_eq!(
            time_ticks
                .iter()
                .map(|time| format_axis_tick(*time))
                .collect::<Vec<_>>(),
            vec!["1", "3600"]
        );

        let temperature_ticks = axis_ticks(20.0, 30.0, 2);
        assert_eq!(temperature_ticks, vec![20.0, 25.0, 30.0]);
        assert_eq!(
            format_axis_ticks(&temperature_ticks),
            vec!["20", "25", "30"]
        );
        assert_eq!(format_axis_tick(0.005), "5.0e-3");
        assert_eq!(format_axis_tick(-0.005), "-5.0e-3");
        assert_eq!(format_axis_tick(-12.5), "-12.5");
        assert_eq!(format_axis_tick(12_345.0), "1.2e4");
        assert_eq!(format_axis_tick(-12_345.0), "-1.2e4");
        assert_eq!(format_axis_tick(-0.0), "0");
        assert_eq!(format_axis_tick(f64::NAN), "—");
        assert_eq!(format_axis_tick(f64::INFINITY), "—");
        assert!(axis_ticks(1.0, 1.0, 2).is_empty());
    }

    #[test]
    fn colliding_axis_ticks_gain_shared_precision_without_changing_values() {
        // Distinct temperatures near 25 °C used to round to the same two-decimal
        // labels. The labels gain precision while the original f64 ticks remain
        // untouched.
        let temperatures = [25.006, 25.013, 25.020];
        let labels = format_axis_ticks(&temperatures);
        assert_eq!(labels, vec!["25.006", "25.013", "25.02"]);
        assert!(axis_tick_labels_are_unique(&labels));
        assert_eq!(temperatures, [25.006, 25.013, 25.020]);

        // Scientific notation also receives enough precision when values are
        // large but differ by a small absolute amount.
        let large_values = [10_000.0, 10_000.1, 10_000.2];
        let large_labels = format_axis_ticks(&large_values);
        assert!(axis_tick_labels_are_unique(&large_labels));
        assert_eq!(large_labels, vec!["1e4", "1.00001e4", "1.00002e4"]);

        let around_zero = [-0.0004, 0.0, 0.0004];
        let zero_labels = format_axis_ticks(&around_zero);
        assert!(axis_tick_labels_are_unique(&zero_labels));
        assert!(zero_labels.iter().all(|label| label != "-0"));
    }

    #[test]
    fn dashed_trace_segments_preserve_sample_positions_and_reset_at_gaps() {
        // An 8 px dash followed by a 5 px gap yields three visible strokes over
        // a 34 px coincident series, then restarts the pattern after a gap.
        let points = [
            Some((0.0, 0.0)),
            Some((34.0, 0.0)),
            None,
            Some((0.0, 10.0)),
            Some((25.0, 10.0)),
        ];
        let dashed = chart_line_segments(&points, PlotLinePattern::Dashed);
        assert_eq!(dashed.len(), 5);
        assert_eq!(dashed[0], ((0.0, 0.0), (8.0, 0.0)));
        assert_eq!(dashed[1], ((13.0, 0.0), (21.0, 0.0)));
        assert_eq!(dashed[2], ((26.0, 0.0), (34.0, 0.0)));
        assert_eq!(dashed[3], ((0.0, 10.0), (8.0, 10.0)));
        assert_eq!(dashed[4], ((13.0, 10.0), (21.0, 10.0)));
    }

    #[test]
    fn long_chart_envelope_is_bounded_and_retains_endpoints_and_bucket_extrema() {
        // 4,192 source samples exceed the direct-path budget. At 64 px, the
        // min/max envelope emits at most four actual samples per occupied
        // pixel column while keeping the original endpoints and spikes.
        let count = 4_192;
        let times: Vec<_> = (0..count).map(|index| index as f64).collect();
        let mut values = vec![0.0; count];
        values[1_234] = 1_000.0;
        values[1_235] = -1_000.0;
        let range = PlotRange {
            min_time_s: times[0],
            max_time_s: times[count - 1],
            min_value: -1_000.0,
            max_value: 1_000.0,
        };
        let width_px = 64.0;

        let samples = chart_sample_indices(&times, &values, range, width_px);
        let selected: Vec<_> = samples.into_iter().flatten().collect();

        assert!(selected.len() <= 4 * width_px.ceil() as usize);
        assert_eq!(selected.first(), Some(&0));
        assert_eq!(selected.last(), Some(&(count - 1)));
        assert!(
            selected.contains(&1_234),
            "positive bucket extremum was dropped"
        );
        assert!(
            selected.contains(&1_235),
            "negative bucket extremum was dropped"
        );
    }

    #[test]
    fn long_chart_envelope_keeps_gaps_between_finite_runs() {
        let count = 4_192;
        let times: Vec<_> = (0..count).map(|index| index as f64).collect();
        let mut values = vec![1.0; count];
        let gap_index = 2_000;
        values[gap_index] = f64::NAN;
        let range = PlotRange {
            min_time_s: times[0],
            max_time_s: times[count - 1],
            min_value: 1.0,
            max_value: 1.0,
        };

        // One pixel puts the finite runs on either side of the gap into the
        // same envelope bucket. The sentinel must still prevent a bridge.
        let samples = chart_sample_indices(&times, &values, range, 1.0);
        let gap_position = samples
            .iter()
            .position(Option::is_none)
            .expect("the invalid sample must split the rendered path");
        assert!(samples[..gap_position]
            .iter()
            .flatten()
            .any(|&index| index < gap_index));
        assert!(samples[gap_position + 1..]
            .iter()
            .flatten()
            .any(|&index| index > gap_index));

        let points: Vec<_> = samples
            .into_iter()
            .map(|sample| sample.map(|index| (times[index] as f32, values[index] as f32)))
            .collect();
        for ((start_x, _), (end_x, _)) in chart_line_segments(&points, PlotLinePattern::Solid) {
            assert!(
                !(start_x < gap_index as f32 && end_x > gap_index as f32),
                "a rendered segment bridged the invalid sample"
            );
        }
    }

    #[test]
    fn blank_or_invalid_tolerances_never_report_a_pass() {
        let ledger = ledger_with_one_joule_residual();
        assert_eq!(
            assess_energy_tolerance(ledger, "", ""),
            ToleranceDisplay::NoLimit
        );
        assert!(matches!(
            assess_energy_tolerance(ledger, "0.5", ""),
            ToleranceDisplay::Invalid(_)
        ));
        assert!(matches!(
            assess_energy_tolerance(ledger, "-1", "0.1"),
            ToleranceDisplay::Invalid(_)
        ));
        assert!(matches!(
            assess_energy_tolerance(ledger, "NaN", "0.1"),
            ToleranceDisplay::Invalid(_)
        ));
    }

    #[test]
    fn tolerance_assessment_displays_real_residual_scale_and_bound() {
        let ledger = ledger_with_one_joule_residual();
        let ToleranceDisplay::Assessed(assessment) =
            assess_energy_tolerance(ledger, "0.5", "0.003")
        else {
            panic!("valid tolerance should return an assessment");
        };
        assert_eq!(assessment.residual.get(), 1.0);
        assert_eq!(assessment.scale.get(), 199.0);
        assert_eq!(assessment.allowed_residual.get(), 1.097);
        assert!(assessment.within_tolerance);

        let ToleranceDisplay::Assessed(exceeded) = assess_energy_tolerance(ledger, "0.5", "0.002")
        else {
            panic!("valid tolerance should return an assessment");
        };
        assert_eq!(exceeded.allowed_residual.get(), 0.898);
        assert!(!exceeded.within_tolerance);
    }
}

#[cfg(test)]
mod simulation_control_tests {
    use super::*;
    use electrocad_units::{Celsius, Volts};
    use std::{future::Future, task::Waker};

    fn session(target_time_s: f64) -> RunSession {
        let model = demonstration_model().unwrap();
        RunSession {
            state: model.initial_state(),
            model,
            reports: Vec::new(),
            target_time_s,
        }
    }

    #[test]
    fn absolute_target_requires_finite_time_later_than_current_time() {
        assert_eq!(parse_absolute_target("3600", 0.0), Ok(3600.0));
        assert_eq!(parse_absolute_target(" 2.5e1 ", 20.0), Ok(25.0));
        assert!(parse_absolute_target("NaN", 0.0).is_err());
        assert!(parse_absolute_target("inf", 0.0).is_err());
        assert!(parse_absolute_target("not a time", 0.0).is_err());
        assert!(parse_absolute_target("20", 20.0).is_err());
        assert!(parse_absolute_target("19", 20.0).is_err());
    }

    fn worker(
        session: RunSession,
        signal: &Arc<AtomicU8>,
        max_steps: Option<usize>,
    ) -> WorkerCompletion {
        gpui::block_on(run_session_worker(
            session,
            signal.clone(),
            max_steps,
            || std::future::ready(()),
        ))
    }

    fn new_signal() -> Arc<AtomicU8> {
        Arc::new(AtomicU8::new(WorkerCommand::Continue as u8))
    }

    fn solver_error_completion(signal: &Arc<AtomicU8>) -> WorkerCompletion {
        let stepped = worker(session(10.0), signal, Some(1));
        WorkerCompletion {
            session: stepped.session,
            finish: WorkerFinish::SolverError("solver did not converge".to_owned()),
        }
    }

    fn first_step_solver_error_completion() -> WorkerCompletion {
        WorkerCompletion {
            session: session(10.0),
            finish: WorkerFinish::SolverError("solver did not converge".to_owned()),
        }
    }

    fn load_edit_state_with_results() -> (
        Option<SimulationModel>,
        DeliveredRun,
        bool,
        String,
        String,
        bool,
        Option<u64>,
    ) {
        let run = solver_error_completion(&new_signal()).deliver(WorkerCommand::Continue);
        (
            Some(demonstration_model().unwrap()),
            run,
            true,
            "0.01".to_owned(),
            "0.001".to_owned(),
            true,
            Some(4),
        )
    }

    fn battery_edit_state_with_results() -> (
        Option<SimulationModel>,
        DeliveredRun,
        bool,
        String,
        String,
        bool,
        Option<u64>,
    ) {
        load_edit_state_with_results()
    }

    fn wire_edit_state_with_results() -> (
        Option<SimulationModel>,
        DeliveredRun,
        bool,
        String,
        String,
        bool,
        Option<u64>,
    ) {
        load_edit_state_with_results()
    }

    #[test]
    fn wire_drafts_are_initialized_and_isolated_per_conductor() {
        let mut config = demonstration_model().unwrap().config().clone();
        config.conductors[1] = electrocad_simulation::WireConfig::from_awg(
            Material::Aluminum,
            14,
            Meters::new(3.0).unwrap(),
        );
        config.initial_wire_temperatures =
            [Celsius::new(40.0).unwrap(), Celsius::new(30.0).unwrap()];
        let model = SimulationModel::new(config).unwrap();
        let mut drafts = [
            WireDraft::from_config(
                model.config().conductors[0],
                model.config().initial_wire_temperatures[0],
            ),
            WireDraft::from_config(
                model.config().conductors[1],
                model.config().initial_wire_temperatures[1],
            ),
        ];

        assert_eq!(drafts[0].awg_input, "12");
        assert_eq!(drafts[0].length_input, "2");
        assert_eq!(drafts[1].awg_input, "14");
        assert_eq!(drafts[1].length_input, "3");
        assert_eq!(drafts[0].initial_temperature_input, "40");
        assert_eq!(drafts[1].initial_temperature_input, "30");
        drafts[0].awg_input = "10".to_owned();
        drafts[1].length_input = "4.5".to_owned();
        drafts[0].initial_temperature_input = "50".to_owned();
        let shared_ambient_draft = model.config().ambient_temperature.get().to_string();
        assert_eq!(drafts[0].length_input, "2");
        assert_eq!(drafts[1].awg_input, "14");
        assert_eq!(drafts[0].initial_temperature_input, "50");
        assert_eq!(drafts[1].initial_temperature_input, "30");
        assert_eq!(shared_ambient_draft, "25");
    }

    #[test]
    fn unchanged_wire_edits_preserve_results_tolerance_and_run_identity() {
        for wire_index in 0..2 {
            for (edit, draft) in [
                (WireEdit::Material(Material::Copper), ""),
                (WireEdit::Awg, "12"),
                (WireEdit::Length, "2.0"),
                (WireEdit::InitialTemperature, "25.0"),
                (WireEdit::AmbientTemperature, "25.0"),
                (WireEdit::Convection, "10.0"),
            ] {
                let (
                    mut model,
                    mut run,
                    mut show_results,
                    mut absolute,
                    mut relative,
                    mut applied,
                    mut id,
                ) = wire_edit_state_with_results();
                let original = model.as_ref().unwrap().config().clone();
                let original_status = run.status.clone();
                let original_reports = run.result.as_ref().unwrap().reports.clone();
                let original_session = run.session.as_ref().map(|session| {
                    (
                        session.state.time(),
                        session.target_time_s,
                        session.reports.len(),
                    )
                });

                let outcome = apply_wire_edit_to_model(
                    &mut model,
                    &mut run,
                    &mut show_results,
                    &mut absolute,
                    &mut relative,
                    &mut applied,
                    &mut id,
                    wire_index,
                    edit,
                    draft,
                    false,
                )
                .unwrap();

                assert_eq!(outcome, ModelEditOutcome::Unchanged);
                assert_eq!(model.as_ref().unwrap().config(), &original);
                assert_eq!(run.status, original_status);
                assert_eq!(run.result.as_ref().unwrap().reports, original_reports);
                assert_eq!(
                    run.session.as_ref().map(|session| {
                        (
                            session.state.time(),
                            session.target_time_s,
                            session.reports.len(),
                        )
                    }),
                    original_session
                );
                assert!(show_results);
                assert_eq!(absolute, "0.01");
                assert_eq!(relative, "0.001");
                assert!(applied);
                assert_eq!(id, Some(4));
            }
        }
    }

    #[test]
    fn changed_wire_edits_update_only_the_selected_conductor_and_restart_at_zero() {
        let edits = [
            (WireEdit::Material(Material::Aluminum), ""),
            (WireEdit::Awg, "10"),
            (WireEdit::Length, "3.5"),
            (WireEdit::InitialTemperature, "50"),
        ];
        for wire_index in 0..2 {
            for (edit, draft) in edits {
                let (
                    mut model,
                    mut run,
                    mut show_results,
                    mut absolute,
                    mut relative,
                    mut applied,
                    mut id,
                ) = wire_edit_state_with_results();
                let original = model.as_ref().unwrap().config().clone();
                let outcome = apply_wire_edit_to_model(
                    &mut model,
                    &mut run,
                    &mut show_results,
                    &mut absolute,
                    &mut relative,
                    &mut applied,
                    &mut id,
                    wire_index,
                    edit,
                    draft,
                    false,
                )
                .unwrap();
                assert_eq!(outcome, ModelEditOutcome::Changed);

                let updated_model = model.unwrap();
                let changed_wire = updated_model.config().conductors[wire_index];
                match edit {
                    WireEdit::Material(material) => assert_eq!(changed_wire.material, material),
                    WireEdit::Awg => assert_eq!(changed_wire.awg, 10),
                    WireEdit::Length => assert_eq!(changed_wire.length, Meters::new(3.5).unwrap()),
                    WireEdit::InitialTemperature => assert_eq!(
                        updated_model.config().initial_wire_temperatures[wire_index],
                        Celsius::new(50.0).unwrap()
                    ),
                    WireEdit::AmbientTemperature | WireEdit::Convection => unreachable!(),
                }
                if edit == WireEdit::InitialTemperature {
                    assert_eq!(
                        updated_model.initial_state().wire_temperatures()[wire_index],
                        Celsius::new(50.0).unwrap()
                    );
                }
                assert_eq!(
                    updated_model.config().conductors[1 - wire_index],
                    original.conductors[1 - wire_index]
                );
                assert!(run.session.is_none());
                assert!(run.result.is_none());
                assert!(!show_results);
                assert!(absolute.is_empty());
                assert!(relative.is_empty());
                assert!(!applied);
                assert_eq!(id, None);
                assert_eq!(updated_model.initial_state().time(), Seconds::ZERO);
            }
        }
    }

    #[test]
    fn invalid_wire_edits_preserve_results_and_candidate_material_failure_is_atomic() {
        for wire_index in 0..2 {
            for (edit, drafts) in [
                (WireEdit::Awg, vec!["", "bad", "-1", "1.5", "41", "255"]),
                (WireEdit::Length, vec!["", "bad", "NaN", "inf", "0", "-1"]),
                (
                    WireEdit::InitialTemperature,
                    vec!["", "bad", "NaN", "inf", "-1", "201"],
                ),
                (
                    WireEdit::AmbientTemperature,
                    vec!["", "bad", "NaN", "inf", "-1", "201"],
                ),
                (WireEdit::Convection, vec!["", "bad", "NaN", "inf", "-1"]),
            ] {
                for draft in drafts {
                    let (
                        mut model,
                        mut run,
                        mut show_results,
                        mut absolute,
                        mut relative,
                        mut applied,
                        mut id,
                    ) = wire_edit_state_with_results();
                    let original = model.as_ref().unwrap().config().clone();
                    assert!(apply_wire_edit_to_model(
                        &mut model,
                        &mut run,
                        &mut show_results,
                        &mut absolute,
                        &mut relative,
                        &mut applied,
                        &mut id,
                        wire_index,
                        edit,
                        draft,
                        false,
                    )
                    .is_err());
                    assert_eq!(model.as_ref().unwrap().config(), &original);
                    assert!(run.result.is_some());
                    assert!(show_results);
                    assert_eq!(absolute, "0.01");
                    assert_eq!(relative, "0.001");
                    assert!(applied);
                    assert_eq!(id, Some(4));
                }
            }
        }

        let mut config = demonstration_model().unwrap().config().clone();
        config.ambient_temperature = Celsius::new(15.0).unwrap();
        config.initial_wire_temperatures = [Celsius::new(15.0).unwrap(); 2];
        let cold_model = SimulationModel::new(config).unwrap();
        let run = solver_error_completion(&new_signal()).deliver(WorkerCommand::Continue);
        let (mut model, mut run, mut show_results, mut absolute, mut relative, mut applied, mut id) = (
            Some(cold_model),
            run,
            true,
            "0.01".to_owned(),
            "0.001".to_owned(),
            true,
            Some(4),
        );
        let original = model.as_ref().unwrap().config().clone();
        assert!(apply_wire_edit_to_model(
            &mut model,
            &mut run,
            &mut show_results,
            &mut absolute,
            &mut relative,
            &mut applied,
            &mut id,
            0,
            WireEdit::Material(Material::Aluminum),
            "",
            false,
        )
        .is_err());
        assert_eq!(model.as_ref().unwrap().config(), &original);
        assert!(run.result.is_some());
        assert!(show_results);
        assert_eq!(id, Some(4));
    }

    #[test]
    fn shared_ambient_updates_both_conductors_and_validates_every_profile() {
        let mut config = demonstration_model().unwrap().config().clone();
        config.conductors[1] = electrocad_simulation::WireConfig::from_awg(
            Material::Aluminum,
            14,
            Meters::new(3.0).unwrap(),
        );
        let (mut model, mut run, mut show_results, mut absolute, mut relative, mut applied, mut id) =
            wire_edit_state_with_results();
        *model.as_mut().unwrap() = SimulationModel::new(config).unwrap();
        let original_initial = model.as_ref().unwrap().config().initial_wire_temperatures;

        assert_eq!(
            apply_wire_edit_to_model(
                &mut model,
                &mut run,
                &mut show_results,
                &mut absolute,
                &mut relative,
                &mut applied,
                &mut id,
                0,
                WireEdit::AmbientTemperature,
                "30",
                false,
            )
            .unwrap(),
            ModelEditOutcome::Changed
        );
        let updated = model.as_ref().unwrap().config();
        assert_eq!(updated.ambient_temperature, Celsius::new(30.0).unwrap());
        assert_eq!(updated.initial_wire_temperatures, original_initial);
        assert_eq!(updated.conductors[0].material, Material::Copper);
        assert_eq!(updated.conductors[1].material, Material::Aluminum);
        assert!(run.result.is_none());
        assert!(!show_results);
        assert!(absolute.is_empty());
        assert!(relative.is_empty());
        assert!(!applied);
        assert_eq!(id, None);
        assert_eq!(model.unwrap().initial_state().time(), Seconds::ZERO);

        let mut config = demonstration_model().unwrap().config().clone();
        config.conductors[1] = electrocad_simulation::WireConfig::from_awg(
            Material::Aluminum,
            14,
            Meters::new(3.0).unwrap(),
        );
        let mut model = Some(SimulationModel::new(config).unwrap());
        let mut run = solver_error_completion(&new_signal()).deliver(WorkerCommand::Continue);
        let original = model.as_ref().unwrap().config().clone();
        let (mut show_results, mut absolute, mut relative, mut applied, mut id) =
            (true, "0.01".to_owned(), "0.001".to_owned(), true, Some(4));
        let error = apply_wire_edit_to_model(
            &mut model,
            &mut run,
            &mut show_results,
            &mut absolute,
            &mut relative,
            &mut applied,
            &mut id,
            1,
            WireEdit::AmbientTemperature,
            "19",
            false,
        )
        .unwrap_err();
        assert!(error.contains("Shared ambient temperature configuration is invalid"));
        assert_eq!(model.as_ref().unwrap().config(), &original);
        assert!(run.result.is_some());
        assert!(show_results);
        assert_eq!(absolute, "0.01");
        assert_eq!(relative, "0.001");
        assert!(applied);
        assert_eq!(id, Some(4));
    }

    #[test]
    fn shared_convection_edits_apply_from_either_wire_and_change_cooling() {
        for wire_index in 0..2 {
            let (
                mut model,
                mut run,
                mut show_results,
                mut absolute,
                mut relative,
                mut applied,
                mut id,
            ) = wire_edit_state_with_results();
            let original = model.as_ref().unwrap().config().clone();
            assert_eq!(
                apply_wire_edit_to_model(
                    &mut model,
                    &mut run,
                    &mut show_results,
                    &mut absolute,
                    &mut relative,
                    &mut applied,
                    &mut id,
                    wire_index,
                    WireEdit::Convection,
                    "0",
                    false,
                )
                .unwrap(),
                ModelEditOutcome::Changed
            );
            let updated_model = model.unwrap();
            assert_eq!(
                updated_model.config().convection_coefficient,
                WattsPerSquareMeterKelvin::new(0.0).unwrap()
            );
            assert_eq!(updated_model.config().conductors, original.conductors);
            assert_eq!(
                updated_model.config().initial_wire_temperatures,
                original.initial_wire_temperatures
            );
            assert_eq!(
                updated_model.config().ambient_temperature,
                original.ambient_temperature
            );
            assert!(run.session.is_none());
            assert!(run.result.is_none());
            assert!(!show_results);
            assert!(absolute.is_empty());
            assert!(relative.is_empty());
            assert!(!applied);
            assert_eq!(id, None);
            assert_eq!(updated_model.initial_state().time(), Seconds::ZERO);
        }

        // Qualitative coupling reference: with a fixed ambient and an initially
        // ambient-temperature wire, the lumped balance is
        // C_th * dT/dt = P_joule - h*A*(T - T_ambient). For equal nonnegative
        // Joule input, h=0 cannot remove heat while h=10 can, so the expected
        // result is an ordering (adiabatic temperature > cooled temperature),
        // not a particular numeric delta. This checks that the edited model
        // changes thermal evolution; quantitative thermal accuracy is covered
        // by the simulation crate's analytic reference tests.
        let base_model = demonstration_model().unwrap();
        let mut no_convection_config = base_model.config().clone();
        no_convection_config.convection_coefficient = WattsPerSquareMeterKelvin::new(0.0).unwrap();
        let no_convection_model = SimulationModel::new(no_convection_config).unwrap();
        let dt = Seconds::new(300.0).unwrap();
        let mut base_state = base_model.initial_state();
        let mut no_convection_state = no_convection_model.initial_state();
        step(&base_model, &mut base_state, dt).unwrap();
        step(&no_convection_model, &mut no_convection_state, dt).unwrap();
        for index in 0..2 {
            assert!(
                no_convection_state.wire_temperatures()[index]
                    > base_state.wire_temperatures()[index],
                "adiabatic lumped wire should be warmer at index {index}"
            );
        }
    }

    #[test]
    fn invalid_shared_convection_preserves_results_and_rejects_derived_overflow() {
        for (wire_index, draft) in [(0, ""), (1, "bad"), (0, "NaN"), (1, "inf"), (0, "-1")] {
            let (
                mut model,
                mut run,
                mut show_results,
                mut absolute,
                mut relative,
                mut applied,
                mut id,
            ) = wire_edit_state_with_results();
            let original = model.as_ref().unwrap().config().clone();
            assert!(apply_wire_edit_to_model(
                &mut model,
                &mut run,
                &mut show_results,
                &mut absolute,
                &mut relative,
                &mut applied,
                &mut id,
                wire_index,
                WireEdit::Convection,
                draft,
                false,
            )
            .is_err());
            assert_eq!(model.as_ref().unwrap().config(), &original);
            assert!(run.result.is_some());
            assert!(show_results);
            assert_eq!(absolute, "0.01");
            assert_eq!(relative, "0.001");
            assert!(applied);
            assert_eq!(id, Some(4));
        }

        let mut config = demonstration_model().unwrap().config().clone();
        config.conductors = config.conductors.map(|mut wire| {
            wire.length = Meters::new(1_000.0).unwrap();
            wire
        });
        let long_wire_model = SimulationModel::new(config).unwrap();
        let (mut model, mut run, mut show_results, mut absolute, mut relative, mut applied, mut id) =
            wire_edit_state_with_results();
        *model.as_mut().unwrap() = long_wire_model;
        let original = model.as_ref().unwrap().config().clone();
        let error = apply_wire_edit_to_model(
            &mut model,
            &mut run,
            &mut show_results,
            &mut absolute,
            &mut relative,
            &mut applied,
            &mut id,
            1,
            WireEdit::Convection,
            "1.7976931348623157e308",
            false,
        )
        .unwrap_err();
        assert!(error.contains("Shared convection coefficient configuration is invalid"));
        assert_eq!(model.as_ref().unwrap().config(), &original);
        assert!(run.result.is_some());
        assert!(show_results);
        assert_eq!(absolute, "0.01");
        assert_eq!(relative, "0.001");
        assert!(applied);
        assert_eq!(id, Some(4));
    }

    #[test]
    fn initial_temperature_edits_respect_selected_material_ranges() {
        let mut config = demonstration_model().unwrap().config().clone();
        config.conductors[1] = electrocad_simulation::WireConfig::from_awg(
            Material::Aluminum,
            14,
            Meters::new(3.0).unwrap(),
        );
        let mut model = Some(SimulationModel::new(config).unwrap());
        let mut run = DeliveredRun::default();
        let mut show_results = false;
        let mut absolute = String::new();
        let mut relative = String::new();
        let mut applied = false;
        let mut id = None;

        for (wire_index, value) in [(0, "50"), (1, "30")] {
            assert_eq!(
                apply_wire_edit_to_model(
                    &mut model,
                    &mut run,
                    &mut show_results,
                    &mut absolute,
                    &mut relative,
                    &mut applied,
                    &mut id,
                    wire_index,
                    WireEdit::InitialTemperature,
                    value,
                    false,
                )
                .unwrap(),
                ModelEditOutcome::Changed
            );
            assert_eq!(
                model.as_ref().unwrap().config().initial_wire_temperatures[wire_index],
                Celsius::new(value.parse().unwrap()).unwrap()
            );
        }
        assert_eq!(
            model.as_ref().unwrap().config().initial_wire_temperatures[0],
            Celsius::new(50.0).unwrap()
        );
        assert_eq!(
            model.as_ref().unwrap().config().initial_wire_temperatures[1],
            Celsius::new(30.0).unwrap()
        );

        let mut config = demonstration_model().unwrap().config().clone();
        config.conductors[1] = electrocad_simulation::WireConfig::from_awg(
            Material::Aluminum,
            14,
            Meters::new(3.0).unwrap(),
        );
        let mut model = Some(SimulationModel::new(config).unwrap());
        let original = model.as_ref().unwrap().config().clone();
        let error = apply_wire_edit_to_model(
            &mut model,
            &mut run,
            &mut show_results,
            &mut absolute,
            &mut relative,
            &mut applied,
            &mut id,
            1,
            WireEdit::InitialTemperature,
            "101",
            false,
        )
        .unwrap_err();
        assert!(error.contains("Return wire initial temperature configuration is invalid"));
        assert_eq!(model.as_ref().unwrap().config(), &original);
    }

    #[test]
    fn active_wire_edit_and_invalid_entity_index_are_rejected_without_mutation() {
        for (edit, draft) in [
            (WireEdit::Material(Material::Aluminum), ""),
            (WireEdit::Awg, "10"),
            (WireEdit::Length, "3"),
            (WireEdit::InitialTemperature, "50"),
            (WireEdit::AmbientTemperature, "30"),
            (WireEdit::Convection, "0"),
        ] {
            let (
                mut model,
                mut run,
                mut show_results,
                mut absolute,
                mut relative,
                mut applied,
                mut id,
            ) = wire_edit_state_with_results();
            let original = model.as_ref().unwrap().config().clone();
            assert!(apply_wire_edit_to_model(
                &mut model,
                &mut run,
                &mut show_results,
                &mut absolute,
                &mut relative,
                &mut applied,
                &mut id,
                0,
                edit,
                draft,
                true,
            )
            .is_err());
            assert_eq!(model.as_ref().unwrap().config(), &original);
            assert!(run.result.is_some());
            assert!(show_results);
            assert_eq!(id, Some(4));
        }

        let (mut model, mut run, mut show_results, mut absolute, mut relative, mut applied, mut id) =
            wire_edit_state_with_results();
        let original = model.as_ref().unwrap().config().clone();
        assert!(apply_wire_edit_to_model(
            &mut model,
            &mut run,
            &mut show_results,
            &mut absolute,
            &mut relative,
            &mut applied,
            &mut id,
            2,
            WireEdit::Length,
            "3",
            false,
        )
        .is_err());
        assert_eq!(model.as_ref().unwrap().config(), &original);
        assert!(run.result.is_some());
        assert_eq!(id, Some(4));
    }

    #[test]
    fn awg_boundaries_zero_and_forty_are_supported() {
        for awg in ["0", "40"] {
            let (
                mut model,
                mut run,
                mut show_results,
                mut absolute,
                mut relative,
                mut applied,
                mut id,
            ) = wire_edit_state_with_results();
            assert_eq!(
                apply_wire_edit_to_model(
                    &mut model,
                    &mut run,
                    &mut show_results,
                    &mut absolute,
                    &mut relative,
                    &mut applied,
                    &mut id,
                    0,
                    WireEdit::Awg,
                    awg,
                    false,
                )
                .unwrap(),
                ModelEditOutcome::Changed
            );
            assert_eq!(
                model.unwrap().config().conductors[0].awg,
                awg.parse::<u8>().unwrap()
            );
        }
    }

    #[test]
    fn unchanged_battery_edits_preserve_session_results_and_tolerance() {
        for (parameter, draft) in [
            (BatteryParameter::Capacity, "20.0"),
            (BatteryParameter::InternalResistance, "0.080"),
            (BatteryParameter::NominalVoltage, "48.0"),
            (BatteryParameter::CutoffVoltage, "40.0"),
        ] {
            let (
                mut model,
                mut run,
                mut show_results,
                mut absolute,
                mut relative,
                mut applied,
                mut id,
            ) = battery_edit_state_with_results();
            let original_config = model.as_ref().unwrap().config().clone();
            let original_status = run.status.clone();
            let original_header = run.result.as_ref().unwrap().header();
            let original_reports = run.result.as_ref().unwrap().reports.clone();
            let original_session_reports = run.session.as_ref().unwrap().reports.clone();
            let original_diagnostic = run.solver_diagnostic.clone();

            let outcome = apply_battery_parameter_edit(
                &mut model,
                &mut run,
                &mut show_results,
                &mut absolute,
                &mut relative,
                &mut applied,
                &mut id,
                parameter,
                draft,
                false,
            )
            .unwrap();

            assert_eq!(outcome, ModelEditOutcome::Unchanged);
            assert_eq!(model.as_ref().unwrap().config(), &original_config);
            assert_eq!(run.status, original_status);
            assert_eq!(run.result.as_ref().unwrap().header(), original_header);
            assert_eq!(run.result.as_ref().unwrap().reports, original_reports);
            assert_eq!(
                run.session.as_ref().unwrap().reports,
                original_session_reports
            );
            assert_eq!(run.solver_diagnostic, original_diagnostic);
            assert!(show_results);
            assert_eq!(absolute, "0.01");
            assert_eq!(relative, "0.001");
            assert!(applied);
            assert_eq!(id, Some(4));
        }
    }

    #[test]
    fn invalid_battery_drafts_preserve_model_history_and_energy_assessment_inputs() {
        for parameter in [
            BatteryParameter::Capacity,
            BatteryParameter::InternalResistance,
            BatteryParameter::NominalVoltage,
            BatteryParameter::CutoffVoltage,
        ] {
            let drafts: &[&str] = if parameter == BatteryParameter::CutoffVoltage {
                &["", "bad", "NaN", "inf", "-1"]
            } else {
                &["", "bad", "NaN", "inf", "0", "-1"]
            };
            for draft in drafts {
                let (
                    mut model,
                    mut run,
                    mut show_results,
                    mut absolute,
                    mut relative,
                    mut applied,
                    mut id,
                ) = battery_edit_state_with_results();
                let original_config = model.as_ref().unwrap().config().clone();
                let original_status = run.status.clone();
                let original_header = run.result.as_ref().unwrap().header();
                let original_reports = run.result.as_ref().unwrap().reports.clone();
                let original_session_reports = run.session.as_ref().unwrap().reports.clone();
                let original_diagnostic = run.solver_diagnostic.clone();

                assert!(
                    apply_battery_parameter_edit(
                        &mut model,
                        &mut run,
                        &mut show_results,
                        &mut absolute,
                        &mut relative,
                        &mut applied,
                        &mut id,
                        parameter,
                        draft,
                        false,
                    )
                    .is_err(),
                    "parameter={parameter:?}, draft={draft:?}"
                );

                assert_eq!(
                    model.as_ref().unwrap().config(),
                    &original_config,
                    "parameter={parameter:?}, draft={draft:?}"
                );
                assert_eq!(run.status, original_status);
                assert_eq!(run.result.as_ref().unwrap().header(), original_header);
                assert_eq!(run.result.as_ref().unwrap().reports, original_reports);
                assert_eq!(
                    run.session.as_ref().unwrap().reports,
                    original_session_reports
                );
                assert_eq!(run.solver_diagnostic, original_diagnostic);
                assert!(show_results);
                assert_eq!(absolute, "0.01");
                assert_eq!(relative, "0.001");
                assert!(applied);
                assert_eq!(id, Some(4));
            }
        }
    }

    #[test]
    fn changed_battery_edits_replace_model_and_restart_next_run_at_zero() {
        for (
            parameter,
            draft,
            expected_capacity_ah,
            expected_resistance_ohm,
            expected_nominal_voltage,
            expected_cutoff_voltage,
        ) in [
            (BatteryParameter::Capacity, "40", 40.0, 0.08, 48.0, 40.0),
            (
                BatteryParameter::InternalResistance,
                "0.16",
                20.0,
                0.16,
                48.0,
                40.0,
            ),
            (
                BatteryParameter::NominalVoltage,
                "52",
                20.0,
                0.08,
                52.0,
                40.0,
            ),
            (
                BatteryParameter::CutoffVoltage,
                "42",
                20.0,
                0.08,
                48.0,
                42.0,
            ),
        ] {
            let (
                mut model,
                mut run,
                mut show_results,
                mut absolute,
                mut relative,
                mut applied,
                mut id,
            ) = battery_edit_state_with_results();

            let outcome = apply_battery_parameter_edit(
                &mut model,
                &mut run,
                &mut show_results,
                &mut absolute,
                &mut relative,
                &mut applied,
                &mut id,
                parameter,
                draft,
                false,
            )
            .unwrap();

            assert_eq!(outcome, ModelEditOutcome::Changed);
            let updated_model = model.unwrap();
            assert_eq!(
                updated_model.config().battery.capacity,
                AmpHours::new(expected_capacity_ah).unwrap()
            );
            assert_eq!(
                updated_model.config().battery.internal_resistance,
                Ohms::new(expected_resistance_ohm).unwrap()
            );
            assert_eq!(
                updated_model.config().battery.nominal_voltage,
                Volts::new(expected_nominal_voltage).unwrap()
            );
            assert_eq!(
                updated_model.config().battery.cutoff_voltage,
                Volts::new(expected_cutoff_voltage).unwrap()
            );
            assert!(run.session.is_none());
            assert!(run.result.is_none());
            assert!(run.solver_diagnostic.is_none());
            assert_eq!(
                run.status,
                format!("{} updated · next run starts at t = 0 s", parameter.label())
            );
            assert!(!show_results);
            assert!(absolute.is_empty());
            assert!(relative.is_empty());
            assert!(!applied);
            assert_eq!(id, None);

            let next_session = RunSession {
                state: updated_model.initial_state(),
                model: updated_model,
                reports: Vec::new(),
                target_time_s: 1.0,
            };
            assert_eq!(next_session.state.time(), Seconds::ZERO);
            let next = worker(next_session, &new_signal(), None).deliver(WorkerCommand::Continue);
            let next_result = next.result.unwrap();
            assert_eq!(next_result.reports[0].time, Seconds::new(1.0).unwrap());
        }
    }

    #[test]
    fn battery_edits_reject_active_workers_and_invalid_candidate_models() {
        for parameter in [
            BatteryParameter::Capacity,
            BatteryParameter::InternalResistance,
            BatteryParameter::NominalVoltage,
            BatteryParameter::CutoffVoltage,
        ] {
            let (
                mut model,
                mut run,
                mut show_results,
                mut absolute,
                mut relative,
                mut applied,
                mut id,
            ) = battery_edit_state_with_results();
            let original_config = model.as_ref().unwrap().config().clone();
            assert!(apply_battery_parameter_edit(
                &mut model,
                &mut run,
                &mut show_results,
                &mut absolute,
                &mut relative,
                &mut applied,
                &mut id,
                parameter,
                match parameter {
                    BatteryParameter::Capacity => "40",
                    BatteryParameter::InternalResistance => "0.16",
                    BatteryParameter::NominalVoltage => "52",
                    BatteryParameter::CutoffVoltage => "42",
                },
                true,
            )
            .is_err());
            assert_eq!(model.as_ref().unwrap().config(), &original_config);
            assert!(run.result.is_some());
            assert!(run.session.is_some());
            assert!(show_results);
            assert_eq!(absolute, "0.01");
            assert_eq!(relative, "0.001");
            assert!(applied);
            assert_eq!(id, Some(4));
        }

        let (mut model, mut run, mut show_results, mut absolute, mut relative, mut applied, mut id) =
            battery_edit_state_with_results();
        let original_config = model.as_ref().unwrap().config().clone();
        assert!(apply_battery_parameter_edit(
            &mut model,
            &mut run,
            &mut show_results,
            &mut absolute,
            &mut relative,
            &mut applied,
            &mut id,
            BatteryParameter::Capacity,
            "1e308",
            false,
        )
        .is_err());
        assert_eq!(model.as_ref().unwrap().config(), &original_config);
        assert!(run.result.is_some());
        assert!(run.session.is_some());
        assert!(show_results);
        assert_eq!(absolute, "0.01");
        assert_eq!(relative, "0.001");
        assert!(applied);
        assert_eq!(id, Some(4));

        for (parameter, draft) in [
            (BatteryParameter::NominalVoltage, "39"),
            (BatteryParameter::CutoffVoltage, "48"),
        ] {
            let (
                mut model,
                mut run,
                mut show_results,
                mut absolute,
                mut relative,
                mut applied,
                mut id,
            ) = battery_edit_state_with_results();
            let original_config = model.as_ref().unwrap().config().clone();
            assert!(apply_battery_parameter_edit(
                &mut model,
                &mut run,
                &mut show_results,
                &mut absolute,
                &mut relative,
                &mut applied,
                &mut id,
                parameter,
                draft,
                false,
            )
            .is_err());
            assert_eq!(model.as_ref().unwrap().config(), &original_config);
            assert!(run.result.is_some());
            assert!(show_results);
            assert_eq!(absolute, "0.01");
            assert_eq!(relative, "0.001");
            assert!(applied);
            assert_eq!(id, Some(4));
        }
    }

    #[test]
    fn applied_voltage_cutoff_changes_the_model_terminal_event() {
        let (mut model, mut run, mut show_results, mut absolute, mut relative, mut applied, mut id) =
            battery_edit_state_with_results();
        assert_eq!(
            apply_battery_parameter_edit(
                &mut model,
                &mut run,
                &mut show_results,
                &mut absolute,
                &mut relative,
                &mut applied,
                &mut id,
                BatteryParameter::CutoffVoltage,
                "47.9",
                false,
            )
            .unwrap(),
            ModelEditOutcome::Changed
        );

        let updated_model = model.unwrap();
        let mut state = updated_model.initial_state();
        let report = step(&updated_model, &mut state, Seconds::new(1.0).unwrap()).unwrap();
        assert!(matches!(
            state.stop_event(),
            Some(StopEvent::VoltageCutoff { .. })
        ));
        assert!(matches!(
            report.stop_event,
            Some(StopEvent::VoltageCutoff { .. })
        ));
        assert_eq!(state.time(), Seconds::ZERO);
    }

    #[test]
    fn unchanged_load_edit_preserves_session_results_and_tolerance() {
        let (mut model, mut run, mut show_results, mut absolute, mut relative, mut applied, mut id) =
            load_edit_state_with_results();
        let original_config = model.as_ref().unwrap().config().clone();
        let original_status = run.status.clone();
        let original_header = run.result.as_ref().unwrap().header();
        let original_reports = run.result.as_ref().unwrap().reports.clone();
        let original_session_reports = run.session.as_ref().unwrap().reports.clone();
        let original_diagnostic = run.solver_diagnostic.clone();

        let outcome = apply_load_resistance_edit(
            &mut model,
            &mut run,
            &mut show_results,
            &mut absolute,
            &mut relative,
            &mut applied,
            &mut id,
            "24.0",
            false,
        )
        .unwrap();

        assert_eq!(outcome, ModelEditOutcome::Unchanged);
        assert_eq!(model.as_ref().unwrap().config(), &original_config);
        assert_eq!(run.status, original_status);
        assert_eq!(run.result.as_ref().unwrap().header(), original_header);
        assert_eq!(run.result.as_ref().unwrap().reports, original_reports);
        assert_eq!(
            run.session.as_ref().unwrap().reports,
            original_session_reports
        );
        assert_eq!(run.solver_diagnostic, original_diagnostic);
        assert!(show_results);
        assert_eq!(absolute, "0.01");
        assert_eq!(relative, "0.001");
        assert!(applied);
        assert_eq!(id, Some(4));
    }

    #[test]
    fn changed_load_edit_replaces_design_and_invalidates_old_run_state() {
        let (mut model, mut run, mut show_results, mut absolute, mut relative, mut applied, mut id) =
            load_edit_state_with_results();
        let original_current = run.result.as_ref().unwrap().current_a;

        let outcome = apply_load_resistance_edit(
            &mut model,
            &mut run,
            &mut show_results,
            &mut absolute,
            &mut relative,
            &mut applied,
            &mut id,
            "12",
            false,
        )
        .unwrap();

        assert_eq!(outcome, ModelEditOutcome::Changed);
        let updated_model = model.unwrap();
        assert_eq!(
            updated_model.config().load_resistance,
            Ohms::new(12.0).unwrap()
        );
        assert!(run.session.is_none());
        assert!(run.result.is_none());
        assert!(run.solver_diagnostic.is_none());
        assert_eq!(run.status, "Load updated · next run starts at t = 0 s");
        assert!(!show_results);
        assert!(absolute.is_empty());
        assert!(relative.is_empty());
        assert!(!applied);
        assert_eq!(id, None);

        let next_session = RunSession {
            state: updated_model.initial_state(),
            model: updated_model,
            reports: Vec::new(),
            target_time_s: 1.0,
        };
        assert_eq!(next_session.state.time(), Seconds::ZERO);
        let next = worker(next_session, &new_signal(), None).deliver(WorkerCommand::Continue);
        let next_result = next.result.unwrap();
        assert_ne!(next_result.current_a, original_current);
        assert_eq!(next_result.reports[0].time, Seconds::new(1.0).unwrap());
    }

    #[test]
    fn invalid_load_drafts_preserve_model_history_and_energy_assessment_inputs() {
        for draft in ["", "bad", "NaN", "inf", "0", "-1"] {
            let (
                mut model,
                mut run,
                mut show_results,
                mut absolute,
                mut relative,
                mut applied,
                mut id,
            ) = load_edit_state_with_results();
            let original_config = model.as_ref().unwrap().config().clone();
            let original_status = run.status.clone();
            let original_header = run.result.as_ref().unwrap().header();
            let original_reports = run.result.as_ref().unwrap().reports.clone();
            let original_session_reports = run.session.as_ref().unwrap().reports.clone();
            let original_diagnostic = run.solver_diagnostic.clone();

            assert!(apply_load_resistance_edit(
                &mut model,
                &mut run,
                &mut show_results,
                &mut absolute,
                &mut relative,
                &mut applied,
                &mut id,
                draft,
                false,
            )
            .is_err());

            assert_eq!(
                model.as_ref().unwrap().config(),
                &original_config,
                "draft={draft:?}"
            );
            assert_eq!(run.status, original_status, "draft={draft:?}");
            assert_eq!(run.result.as_ref().unwrap().header(), original_header);
            assert_eq!(run.result.as_ref().unwrap().reports, original_reports);
            assert_eq!(
                run.session.as_ref().unwrap().reports,
                original_session_reports
            );
            assert_eq!(run.solver_diagnostic, original_diagnostic);
            assert!(show_results);
            assert_eq!(absolute, "0.01");
            assert_eq!(relative, "0.001");
            assert!(applied);
            assert_eq!(id, Some(4));
        }
    }

    #[test]
    fn candidate_validation_failure_and_active_worker_preserve_state() {
        let (mut model, mut run, mut show_results, mut absolute, mut relative, mut applied, mut id) =
            load_edit_state_with_results();
        let original_config = model.as_ref().unwrap().config().clone();
        let original_status = run.status.clone();
        assert!(apply_load_resistance_edit(
            &mut model,
            &mut run,
            &mut show_results,
            &mut absolute,
            &mut relative,
            &mut applied,
            &mut id,
            "12",
            true,
        )
        .is_err());
        assert_eq!(model.as_ref().unwrap().config(), &original_config);
        assert_eq!(run.status, original_status);
        assert!(run.result.is_some());
        assert_eq!(run.session.as_ref().unwrap().reports.len(), 1);
        assert_eq!(
            run.solver_diagnostic.as_deref(),
            Some("solver did not converge")
        );
        assert!(show_results);
        assert_eq!(absolute, "0.01");
        assert_eq!(relative, "0.001");
        assert!(applied);
        assert_eq!(id, Some(4));

        let mut extreme_config = demonstration_model().unwrap().config().clone();
        extreme_config.battery.internal_resistance = Ohms::new(8.0e307).unwrap();
        extreme_config.load_resistance = Ohms::new(8.0e307).unwrap();
        let extreme_model = SimulationModel::new(extreme_config).unwrap();
        let extreme_session = RunSession {
            state: extreme_model.initial_state(),
            model: extreme_model.clone(),
            reports: Vec::new(),
            target_time_s: 10.0,
        };
        let before_session_config = extreme_session.model.config().clone();
        let mut extreme_run = DeliveredRun::new_session(extreme_session.clone());
        extreme_run.status = "Paused · retained history".to_owned();
        extreme_run.solver_diagnostic = Some("older diagnostic".to_owned());
        let mut extreme_model_slot = Some(extreme_model);
        let mut extreme_visible_id = Some(9);
        let mut extreme_show_results = true;
        let mut extreme_absolute = "1".to_owned();
        let mut extreme_relative = "0.1".to_owned();
        let mut extreme_applied = true;

        let error = apply_load_resistance_edit(
            &mut extreme_model_slot,
            &mut extreme_run,
            &mut extreme_show_results,
            &mut extreme_absolute,
            &mut extreme_relative,
            &mut extreme_applied,
            &mut extreme_visible_id,
            "1e308",
            false,
        )
        .expect_err("overflowing loop resistance should reject the candidate model");

        assert!(error.contains("configuration is invalid"));
        assert_eq!(
            extreme_model_slot.as_ref().unwrap().config(),
            &before_session_config
        );
        assert_eq!(
            extreme_run.session.as_ref().unwrap().model.config(),
            &before_session_config
        );
        assert_eq!(extreme_run.status, "Paused · retained history");
        assert_eq!(
            extreme_run.solver_diagnostic.as_deref(),
            Some("older diagnostic")
        );
        assert!(extreme_show_results);
        assert_eq!(extreme_absolute, "1");
        assert_eq!(extreme_relative, "0.1");
        assert!(extreme_applied);
        assert_eq!(extreme_visible_id, Some(9));
        assert!(extreme_run.session.as_ref().unwrap().reports.is_empty());
    }

    #[test]
    fn single_step_completes_independently_of_its_absolute_target() {
        // With no cutoff, two fixed 1 s steps land exactly at t=2 s.
        // The integral seconds are exactly representable and need no tolerance.
        let signal = new_signal();
        let reached = worker(session(1.0), &signal, None);
        assert_eq!(reached.finish, WorkerFinish::ReachedTarget);
        let delivered = reached.deliver(WorkerCommand::Continue);
        assert_eq!(
            delivered.result.unwrap().header(),
            "Last sample · 1.000 s · 1 report · Snapshot captured after target completion · scroll for ledger/tolerance"
        );

        let mut retained = delivered.session.unwrap();
        retained.target_time_s = retained.state.time().get() + 1.0;
        let stepped = worker(retained, &signal, Some(1));
        assert_eq!(stepped.finish, WorkerFinish::SingleStep);
        assert_eq!(stepped.session.state.time().get(), 2.0);
        for (command, finish) in [
            (WorkerCommand::Pause, WorkerFinish::Paused),
            (WorkerCommand::Cancel, WorkerFinish::Canceled),
        ] {
            assert_eq!(
                session_finish_if_ready(&stepped.session, command, Some(1), 1),
                Some(finish)
            );
        }
        let delivered = stepped.deliver(WorkerCommand::Continue);
        assert_eq!(delivered.status, "Single step complete · t = 2.000 s");
        let snapshot = delivered.result.unwrap();
        assert_eq!(snapshot.reports.len(), 2);
        assert_eq!(snapshot.reports[1].elapsed.get(), 1.0);
        assert_eq!(
            snapshot.header(),
            "Last sample · 2.000 s · 2 reports · Snapshot captured after a single step · scroll for ledger/tolerance"
        );
    }

    #[test]
    fn paused_snapshot_survives_target_edit_and_pending_continuation() {
        let signal = new_signal();
        let stepped = worker(session(10.0), &signal, Some(1));
        WorkerCommand::Pause.request(&signal);
        let paused = worker(stepped.session, &signal, None).deliver(WorkerCommand::Pause);
        let snapshot = paused.result.unwrap();
        let header = "Last sample · 1.000 s · 1 report · Snapshot captured after a pause · scroll for ledger/tolerance";
        assert_eq!(snapshot.header(), header);

        let mut target_input = "10".to_owned();
        assert!(update_numeric_input(
            &mut target_input,
            &gpui::Keystroke::parse("0").unwrap()
        ));
        assert_eq!(snapshot.header(), header);

        let mut session = paused.session.unwrap();
        session.target_time_s =
            parse_absolute_target(&target_input, session.state.time().get()).unwrap();
        let mut resumed = std::pin::pin!(run_session_worker(
            session,
            new_signal(),
            None,
            std::future::pending::<()>,
        ));
        let mut context = std::task::Context::from_waker(Waker::noop());
        assert!(resumed.as_mut().poll(&mut context).is_pending());
        assert_eq!(snapshot.header(), header);
    }

    #[test]
    fn accessibility_numeric_drafts_preserve_blank_and_reject_invalid_set_values() {
        assert_eq!(accessible_numeric_value(""), None);
        assert_eq!(accessible_numeric_value("3600"), Some(3600.0));
        assert_eq!(accessible_numeric_value("not a number"), None);
        assert_eq!(accessible_numeric_value("NaN"), None);

        assert_eq!(accessible_nonnegative_numeric_draft(0.0), Some("0".into()));
        assert_eq!(
            accessible_nonnegative_numeric_draft(1.25),
            Some("1.25".into())
        );
        assert_eq!(accessible_nonnegative_numeric_draft(-0.1), None);
        assert_eq!(accessible_nonnegative_numeric_draft(f64::NAN), None);
        assert_eq!(accessible_nonnegative_numeric_draft(f64::INFINITY), None);
    }

    #[test]
    fn solver_error_snapshot_keeps_the_last_valid_report_and_diagnostic() {
        let completion = solver_error_completion(&new_signal());
        let reports = completion.session.reports.clone();
        let delivered = completion.deliver(WorkerCommand::Continue);
        assert_eq!(
            delivered.status,
            "Simulation error · solver did not converge"
        );
        let snapshot = delivered.result.unwrap();
        assert_eq!(snapshot.reports, reports);
        assert_eq!(
            snapshot.header(),
            "Last sample · 1.000 s · 1 report · Snapshot captured after a solver error · solver did not converge · scroll for ledger/tolerance"
        );
    }

    fn edit_target_after_cancel(delivery: &mut DeliveredRun) {
        assert!(delivery.session.is_none());
        assert_eq!(
            delivery.status,
            "Canceled at t = 1.000 s · session discarded · simulation error: solver did not converge"
        );
        let mut target = "10".to_owned();
        delivery.status = apply_target_time_keystroke(
            &mut target,
            &gpui::Keystroke::parse("0").unwrap(),
            delivery.session.as_ref(),
        )
        .unwrap();
        assert_eq!(target, "100");
        assert_eq!(delivery.status, "Target edited · choose Run Until");
    }

    #[test]
    fn cancel_at_solver_error_delivery_keeps_the_diagnostic_after_target_edit() {
        let signal = new_signal();
        let completion = solver_error_completion(&signal);
        let reports = completion.session.reports.clone();
        WorkerCommand::Cancel.request(&signal);
        let mut delivered = completion.deliver(WorkerCommand::pending(&signal));
        edit_target_after_cancel(&mut delivered);

        let snapshot = delivered.result.unwrap();
        assert_eq!(snapshot.reports, reports);
        assert_eq!(
            snapshot.header(),
            "Last sample · 1.000 s · 1 report · Snapshot captured after cancellation · solver did not converge · scroll for ledger/tolerance"
        );
    }

    #[test]
    fn cancel_after_solver_error_delivery_keeps_the_snapshot_after_target_edit() {
        let completion = solver_error_completion(&new_signal());
        let reports = completion.session.reports.clone();
        let delivered = completion.deliver(WorkerCommand::Continue);
        let header = delivered.result.as_ref().unwrap().header();
        let mut canceled = delivered;
        canceled.cancel_retained();
        edit_target_after_cancel(&mut canceled);

        let snapshot = canceled.result.unwrap();
        assert_eq!(snapshot.reports, reports);
        assert_eq!(snapshot.header(), header);
        assert!(header.contains("solver did not converge"));
    }

    #[test]
    fn first_step_solver_error_without_reports_survives_direct_cancel_and_target_edit() {
        let completion = first_step_solver_error_completion();
        assert!(completion.session.reports.is_empty());
        let mut delivered = completion.deliver(WorkerCommand::Continue);

        // There is no last-good sample from which to build a ResultSnapshot;
        // the diagnostic must therefore live independently on DeliveredRun.
        assert!(delivered.result.is_none());
        assert!(delivered.session.as_ref().unwrap().reports.is_empty());
        assert_eq!(
            delivered.solver_diagnostic.as_deref(),
            Some("solver did not converge")
        );

        delivered.cancel_retained();
        assert_eq!(
            delivered.status,
            "Canceled at t = 0.000 s · session discarded · simulation error: solver did not converge"
        );
        assert_eq!(
            delivered.solver_diagnostic.as_deref(),
            Some("solver did not converge")
        );

        let mut target = "10".to_owned();
        delivered.status = apply_target_time_keystroke(
            &mut target,
            &gpui::Keystroke::parse("0").unwrap(),
            delivered.session.as_ref(),
        )
        .unwrap();
        assert_eq!(target, "100");
        assert_eq!(delivered.status, "Target edited · choose Run Until");
        assert_eq!(
            delivered.solver_diagnostic.as_deref(),
            Some("solver did not converge")
        );
    }

    #[test]
    fn first_step_solver_error_is_retained_when_cancel_wins_at_delivery() {
        let signal = new_signal();
        let completion = first_step_solver_error_completion();
        WorkerCommand::Cancel.request(&signal);
        let mut delivered = completion.deliver(WorkerCommand::pending(&signal));

        assert!(delivered.session.is_none());
        assert!(delivered.result.is_none());
        assert_eq!(
            delivered.status,
            "Canceled at t = 0.000 s · session discarded · simulation error: solver did not converge"
        );
        assert_eq!(
            delivered.solver_diagnostic.as_deref(),
            Some("solver did not converge")
        );

        let mut target = "10".to_owned();
        delivered.status = apply_target_time_keystroke(
            &mut target,
            &gpui::Keystroke::parse("0").unwrap(),
            delivered.session.as_ref(),
        )
        .unwrap();
        assert_eq!(target, "100");
        assert_eq!(delivered.status, "Target edited · choose Run Until");
        assert_eq!(
            delivered.solver_diagnostic.as_deref(),
            Some("solver did not converge")
        );
    }

    #[test]
    fn applied_tolerance_follows_the_displayed_ledger_after_stepping() {
        // Regression fixture: the demo's fixed 1 s reports straddle the chosen
        // 2.5e-14 J absolute bound between t=2 and t=3, with zero relative allowance.
        // Compare decisions for the engine's actual ledger without rounding or extra slack.
        let signal = new_signal();
        let reached = worker(session(2.0), &signal, None).deliver(WorkerCommand::Continue);
        let check = |snapshot: &ResultSnapshot, expected: bool| {
            let ToleranceDisplay::Assessed(assessment) =
                display_for_snapshot(Some(snapshot), true, "2.5e-14", "0")
            else {
                panic!("applied inputs must yield an assessment");
            };
            assert_eq!(assessment.residual.get(), snapshot.residual_j);
            assert_eq!(assessment.within_tolerance, expected);
        };
        let first = reached.result.unwrap();
        assert_eq!((first.time_s, first.reports.len()), (2.0, 2));
        check(&first, true);
        let mut session = reached.session.unwrap();
        session.target_time_s = 3.0;
        let stepped = worker(session, &signal, Some(1)).deliver(WorkerCommand::Continue);
        let next = stepped.result.unwrap();
        assert_eq!((next.time_s, next.reports.len()), (3.0, 3));
        check(&next, false);
        assert_eq!(
            display_for_snapshot(Some(&next), false, "2.5e-14", "0"),
            ToleranceDisplay::NoLimit
        );
    }

    #[test]
    fn queued_target_and_pause_completions_honor_cancel_at_delivery() {
        for finish in [
            WorkerFinish::ReachedTarget,
            WorkerFinish::Paused,
            WorkerFinish::SingleStep,
        ] {
            let signal = new_signal();
            let mut retained = worker(session(1.0), &signal, None).session;
            if finish != WorkerFinish::ReachedTarget {
                retained.target_time_s = 10.0;
            }
            if finish == WorkerFinish::Paused {
                WorkerCommand::Pause.request(&signal);
            }
            let queued = worker(retained, &signal, Some(1));
            assert_eq!(queued.finish, finish);
            let count = queued.session.reports.len();
            let last_time = queued.session.reports.last().unwrap().time;
            WorkerCommand::Cancel.request(&signal);
            WorkerCommand::Pause.request(&signal);
            assert_eq!(WorkerCommand::pending(&signal), WorkerCommand::Cancel);
            let delivered = queued.deliver(WorkerCommand::pending(&signal));
            assert!(delivered.session.is_none());
            assert!(delivered.status.contains("Canceled"));
            let snapshot = delivered.result.unwrap();
            assert!(snapshot.canceled);
            assert!(snapshot
                .header()
                .contains("Snapshot captured after cancellation"));
            assert_eq!(snapshot.reports.len(), count);
            assert_eq!(snapshot.reports.last().unwrap().time, last_time);
        }
    }

    #[test]
    fn pause_then_resume_uses_the_same_physical_state_and_history() {
        let signal = new_signal();
        let stepped = worker(session(3.0), &signal, Some(1));
        assert_eq!(stepped.finish, WorkerFinish::SingleStep);
        let first_current = stepped.session.reports[0].current;
        WorkerCommand::Pause.request(&signal);
        let queued = worker(stepped.session, &signal, None);
        assert_eq!(queued.finish, WorkerFinish::Paused);
        let paused = queued
            .deliver(WorkerCommand::pending(&signal))
            .session
            .unwrap();
        assert_eq!(paused.state.time().get(), 1.0);
        let resumed = worker(paused, &new_signal(), None);
        assert_eq!(resumed.finish, WorkerFinish::ReachedTarget);
        assert_eq!(resumed.session.reports.len(), 3);
        assert_eq!(resumed.session.reports[0].current, first_current);
        assert_eq!(resumed.session.state.time().get(), 3.0);
    }

    #[test]
    fn active_cancel_cannot_be_overwritten_by_pause() {
        let signal = new_signal();
        let stepped = worker(session(10.0), &signal, Some(1));
        WorkerCommand::Cancel.request(&signal);
        WorkerCommand::Pause.request(&signal);
        let queued = worker(stepped.session, &signal, None);
        assert_eq!(queued.finish, WorkerFinish::Canceled);
        let delivery = queued.deliver(WorkerCommand::pending(&signal));
        assert!(delivery.session.is_none());
        assert_eq!(delivery.result.unwrap().reports.len(), 1);
    }

    #[test]
    fn late_cancel_preserves_the_engine_cutoff_event_and_report() {
        // This cutoff exceeds loaded terminal voltage at t=0, so the engine
        // returns exactly one terminal report at t=0 without advancing time.
        let mut config = demonstration_model().unwrap().config().clone();
        config.battery.cutoff_voltage = Volts::new(47.9).unwrap();
        let model = SimulationModel::new(config).unwrap();
        let session = RunSession {
            state: model.initial_state(),
            model,
            reports: Vec::new(),
            target_time_s: 10.0,
        };
        let signal = new_signal();
        let queued = worker(session, &signal, Some(1));
        assert_eq!(queued.finish, WorkerFinish::Cutoff);
        let event = *queued.session.state.stop_event().unwrap();
        let stopped = queued.deliver(WorkerCommand::Continue);
        assert_eq!(
            stopped.result.unwrap().header(),
            format!("Last sample · 0.000 s · 1 report · Snapshot captured after a battery cutoff · {event} · scroll for ledger/tolerance")
        );
        let queued = worker(stopped.session.unwrap(), &signal, Some(1));
        WorkerCommand::Cancel.request(&signal);
        let delivery = queued.deliver(WorkerCommand::pending(&signal));
        assert!(delivery.session.is_none());
        assert!(delivery.status.contains(&event.to_string()));
        let snapshot = delivery.result.unwrap();
        assert_eq!(
            snapshot.header(),
            format!("Last sample · 0.000 s · 1 report · Snapshot captured after cancellation · {event} · scroll for ledger/tolerance")
        );
        assert_eq!(snapshot.stop, Some(event));
        assert_eq!(snapshot.time_s, 0.0);
        assert_eq!(snapshot.reports.len(), 1);
        assert_eq!(snapshot.reports[0].stop_event, Some(event));
    }
}
