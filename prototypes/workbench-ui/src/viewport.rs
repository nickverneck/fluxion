//! Depth-tested, same-device wgpu rendering for the workbench viewport.
//!
//! V1 draws a fixed illustrative scene whose coordinates are schematic. V2
//! draws saved route centerlines and nominal AWG-sized bare-metal envelopes;
//! V3 adds only explicitly authored, screen-sized terminal location symbols.
//! Each project-space layer uses one shared f64-derived, unitless display
//! transform. None represents insulation, component poses/bodies, terminal
//! contact, or field results. The centerline remains the measurement/picking
//! guide; unrepresentable envelopes are omitted instead of exaggerated.

use std::{cell::RefCell, rc::Rc, sync::Arc};

#[cfg(debug_assertions)]
use std::time::{Duration, Instant};

use anyhow::{Context as _, Result};
use bytemuck::{Pod, Zeroable};
use electrocad_geometry::{Point3, Polyline3};
use electrocad_project::{ComponentTerminalId, ProjectGeometry, TerminalLocation};
use electrocad_units::Meters;
use glam::{Mat4, Quat, Vec3, Vec4};
use gpui::{Corners, GpuCanvasContext};
use gpui_interop::{attach, WgpuSurface};
use gpui_wgpu::{ImportedTextureExt as _, WgpuRenderer};

use crate::length_display::format_metric_reference_length;
use crate::{DischargeRoleId, ACCENT};

const COLOR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const ROUTE_VERTEX_CAPACITY: usize = 16_384;
const ROUTE_ENVELOPE_VERTEX_CAPACITY: usize = 65_536;
const ROUTE_ENVELOPE_MAX_SEGMENTS: usize = 1_024;
const ROUTE_ENVELOPE_RADIAL_SIDES: usize = 8;
const SELECTED_MARKER_VERTEX_COUNT: usize = 16;
const TERMINAL_LOCATION_MARKER_VERTEX_COUNT: usize = 16;
const MAGNETIC_PROBE_MARKER_VERTEX_COUNT: usize = 16;
const MAGNETIC_PROBE_ARROW_VERTEX_COUNT: usize = 6;
const MAGNETIC_PROBE_GLYPH_VERTEX_COUNT: usize =
    MAGNETIC_PROBE_MARKER_VERTEX_COUNT + MAGNETIC_PROBE_ARROW_VERTEX_COUNT;
const VERTEX_CAPACITY: usize = ROUTE_VERTEX_CAPACITY
    + SELECTED_MARKER_VERTEX_COUNT
    + MAGNETIC_PROBE_GLYPH_VERTEX_COUNT
    + 4 * TERMINAL_LOCATION_MARKER_VERTEX_COUNT;
const ROUTE_PICK_TOLERANCE_PX: f32 = 8.0;
const TERMINAL_LOCATION_PICK_TOLERANCE_PX: f32 = 8.0;
const CAMERA_FOV_RADIANS: f32 = 45_f32.to_radians();
const CAMERA_MIN_ZOOM: f32 = 0.25;
const CAMERA_MAX_ZOOM: f32 = 3.0;
const CAMERA_NEAR_PLANE: f32 = 0.05;
const CAMERA_MIN_NEAR_PLANE: f32 = 1.0e-6;
const CAMERA_FAR_PLANE: f32 = 100.0;
const DEGENERATE_ANCHOR_FIT_RADIUS_DISPLAY_UNITS: f32 = 1.0;
// Opt-in timing samples observe existing draws only; these are not
// compositor presentation intervals or GPU execution timings.
#[cfg(debug_assertions)]
const FRAME_DIAGNOSTICS_ENV: &str = "ELECTROCAD_FRAME_DIAGNOSTICS";
#[cfg(all(debug_assertions, feature = "frame-pacing-profiler"))]
const FRAME_PACING_DIAGNOSTICS_ENV: &str = "ELECTROCAD_FRAME_PACING_DIAGNOSTICS";
#[cfg(debug_assertions)]
const FRAME_DIAGNOSTICS_BATCH_SIZE: usize = 60;
// Marker dimensions are specified in window-logical pixels and converted to
// backing pixels at draw time. The shader applies these offsets after world
// projection, keeping the selected point readable at every camera depth.
const SELECTED_MARKER_RADIUS_LOGICAL_PX: f32 = 6.0;
const TERMINAL_LOCATION_MARKER_RADIUS_LOGICAL_PX: f32 = 7.0;
/// Maximum outer extent when four coincident terminal symbols are expanded in
/// draw order: `1.35 × (7 px + 3 × 2.5 px)`.
pub(crate) const TERMINAL_LOCATION_MARKER_MAX_OUTER_EXTENT_LOGICAL_PX: f32 =
    (TERMINAL_LOCATION_MARKER_RADIUS_LOGICAL_PX + 3.0 * 2.5) * 1.35;
const MAGNETIC_PROBE_MARKER_RADIUS_LOGICAL_PX: f32 = 7.0;
/// Fixed view aid in normalized route-display units. It does not encode |B|.
const MAGNETIC_PROBE_ARROW_LENGTH_DISPLAY_UNITS: f32 = 0.20;
const MAGNETIC_PROBE_ARROW_HEAD_LENGTH_FRACTION: f32 = 0.22;
const MAGNETIC_PROBE_ARROW_HEAD_HALF_WIDTH_FRACTION: f32 = 0.12;
const MAGNETIC_PROBE_ARROW_COLOR: u32 = 0x8de1ff;
const MAGNETIC_PROBE_MARKER_COLOR: u32 = 0xf3c969;
const METRIC_SCALE_TARGET_LOGICAL_PX: f64 = 120.0;
const METRIC_SCALE_MIN_LOGICAL_PX: f64 = 64.0;
const METRIC_SCALE_MAX_LOGICAL_PX: f64 = 160.0;
const SCENE_TARGET: Vec3 = Vec3::new(-0.2, 0.82, 0.0);
// Encloses the battery, both conductor routes, the load, terminals, and axis cue.
// The grid is a view aid and is deliberately excluded from fit-to-scene bounds.
const SCENE_BOUND_MIN: Vec3 = Vec3::new(-2.72, 0.02, -1.46);
const SCENE_BOUND_MAX: Vec3 = Vec3::new(2.30, 1.64, 1.46);

const SHADER: &str = r#"
struct Camera {
    view_projection: mat4x4<f32>,
    viewport_px: vec4<f32>,
};
@group(0) @binding(0) var<uniform> camera: Camera;

struct Out {
    @builtin(position) position: vec4<f32>,
    @location(0) color: vec4<f32>,
};

@vertex fn vs(
    @location(0) position: vec3<f32>,
    @location(1) color: vec4<f32>,
    @location(2) pixel_offset: vec2<f32>,
) -> Out {
    var out: Out;
    var clip = camera.view_projection * vec4<f32>(position, 1.0);
    // `pixel_offset` is in physical backing pixels. Convert it to NDC while
    // retaining the center's clip-space depth and perspective w for depth
    // testing against the saved route geometry.
    clip.x += pixel_offset.x * (2.0 / camera.viewport_px.x) * clip.w;
    clip.y -= pixel_offset.y * (2.0 / camera.viewport_px.y) * clip.w;
    out.position = clip;
    out.color = color;
    return out;
}

@fragment fn fs(input: Out) -> @location(0) vec4<f32> {
    return input.color;
}
"#;

/// View-only camera state. It is deliberately not stored in the simulation model.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CameraState {
    yaw: f32,
    pitch: f32,
    distance: f32,
    target: Vec3,
    fit_target: Vec3,
    /// Radius used by the current framing. Local inspection changes this value.
    fit_radius: f32,
    /// Whole-project radius retained so Fit scene exits a local inspection.
    scene_fit_radius: f32,
}

/// A view-only magnetic-probe glyph in the normalized routed display frame.
/// `direction` is the normalized sampled XYZ field vector, including its sign.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct MagneticProbeGlyph {
    pub(crate) point: Vec3,
    pub(crate) direction: Vec3,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RouteEnvelopeStatus {
    Ready,
    WireDiameterUnavailable,
    SceneTooComplex,
    UnrepresentableGeometry,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MagneticProbeGlyphError {
    InvalidGeometry,
    InvalidProbe,
    InvalidField,
    ZeroField,
    OutsideFraming,
}

/// A view-only metric ruler measured on the camera target plane.
///
/// Perspective projection makes the apparent size of an object depend on depth;
/// this value therefore describes the center target plane, not a depth-invariant
/// measurement of every route segment.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct MetricReferenceScale {
    pub(crate) width_logical_px: f32,
    pub(crate) length_meters: f64,
    pub(crate) label: String,
}

impl Default for CameraState {
    fn default() -> Self {
        Self {
            yaw: 0.72,
            pitch: 0.50,
            distance: 1.0,
            target: SCENE_TARGET,
            fit_target: SCENE_TARGET,
            fit_radius: (SCENE_BOUND_MAX - SCENE_BOUND_MIN).length() * 0.5,
            scene_fit_radius: (SCENE_BOUND_MAX - SCENE_BOUND_MIN).length() * 0.5,
        }
    }
}

/// One of the six canonical camera-side views shown by the view gizmo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AxisSide {
    PositiveX,
    NegativeX,
    PositiveY,
    NegativeY,
    PositiveZ,
    NegativeZ,
}

/// Screen-space cue for a projected axis aligned with the camera direction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AxisDepthCue {
    TowardCamera,
    AwayFromCamera,
}

/// Projected positive axis and an optional cue when its stem collapses in view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct AxisIndicator {
    pub side: AxisSide,
    pub x: f32,
    pub y: f32,
    pub depth_cue: Option<AxisDepthCue>,
}

impl AxisSide {
    pub const ALL: [Self; 6] = [
        Self::PositiveX,
        Self::NegativeX,
        Self::PositiveY,
        Self::NegativeY,
        Self::PositiveZ,
        Self::NegativeZ,
    ];

    pub const fn axis_color(self) -> u32 {
        match self {
            Self::PositiveX | Self::NegativeX => 0xf06d73,
            Self::PositiveY | Self::NegativeY => 0x76d7a5,
            Self::PositiveZ | Self::NegativeZ => 0x67b9f2,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::PositiveX => "+X",
            Self::NegativeX => "−X",
            Self::PositiveY => "+Y",
            Self::NegativeY => "−Y",
            Self::PositiveZ => "+Z",
            Self::NegativeZ => "−Z",
        }
    }

    pub const fn accessible_name(self) -> &'static str {
        match self {
            Self::PositiveX => "View from positive X side",
            Self::NegativeX => "View from negative X side",
            Self::PositiveY => "View from positive Y side",
            Self::NegativeY => "View from negative Y side",
            Self::PositiveZ => "View from positive Z side",
            Self::NegativeZ => "View from negative Z side",
        }
    }

    /// Fixed grid location for the signed view-snap control, independent of camera pose.
    pub const fn control_grid(self) -> (usize, usize) {
        match self {
            Self::PositiveX => (0, 0),
            Self::NegativeX => (1, 0),
            Self::PositiveY => (0, 1),
            Self::NegativeY => (1, 1),
            Self::PositiveZ => (0, 2),
            Self::NegativeZ => (1, 2),
        }
    }

    fn vector(self) -> Vec3 {
        match self {
            Self::PositiveX => Vec3::X,
            Self::NegativeX => Vec3::NEG_X,
            Self::PositiveY => Vec3::Y,
            Self::NegativeY => Vec3::NEG_Y,
            Self::PositiveZ => Vec3::Z,
            Self::NegativeZ => Vec3::NEG_Z,
        }
    }
}

const VIEW_INDICATOR_RADIUS_PX: f32 = 18.0;
const AXIS_ALIGNMENT_THRESHOLD_PX: f32 = 0.5;
pub(crate) const VIEW_GIZMO_WIDTH_PX: f32 = 150.0;
pub(crate) const VIEW_GIZMO_HEIGHT_PX: f32 = 196.0;
pub(crate) const VIEW_GIZMO_MARGIN_PX: f32 = 12.0;
pub(crate) const VIEW_CONTROLS_TOGGLE_WIDTH_PX: f32 = 112.0;
pub(crate) const VIEW_CONTROLS_TOGGLE_HEIGHT_PX: f32 = 30.0;
pub(crate) const VIEW_GIZMO_TRIAD_CENTER_PX: (f32, f32) = (40.0, 50.0);
pub(crate) const VIEW_GIZMO_ORIGIN_DIAMETER_PX: f32 = 8.0;
pub(crate) const VIEW_GIZMO_DEPTH_CUE_DIAMETER_PX: f32 = 18.0;
pub(crate) const VIEW_GIZMO_CAMERA_HEADING_ORIGIN_PX: (f32, f32) = (8.0, 19.0);
pub(crate) const VIEW_GIZMO_CAMERA_HEADING_WIDTH_PX: f32 = 88.0;
pub(crate) const VIEW_GIZMO_SNAP_HEADING_ORIGIN_PX: (f32, f32) = (8.0, 77.0);
pub(crate) const VIEW_GIZMO_LEGEND_ORIGIN_PX: (f32, f32) = (100.0, 27.0);
pub(crate) const VIEW_GIZMO_LEGEND_ROW_PITCH_PX: f32 = 14.0;
pub(crate) const VIEW_SNAP_CONTROL_ORIGIN_PX: (f32, f32) = (12.0, 98.0);
pub(crate) const VIEW_SNAP_CONTROL_SIZE_PX: (f32, f32) = (56.0, 24.0);
pub(crate) const VIEW_SNAP_CONTROL_PITCH_PX: (f32, f32) = (70.0, 28.0);

impl CameraState {
    pub fn orbit(&mut self, delta_x: f32, delta_y: f32) {
        self.yaw -= delta_x * 0.008;
        self.pitch = (self.pitch + delta_y * 0.008)
            .clamp(-std::f32::consts::FRAC_PI_2, std::f32::consts::FRAC_PI_2);
    }

    pub fn pan(&mut self, delta_x: f32, delta_y: f32) {
        let (_, right, up) = self.basis();
        // Preserve the original whole-scene pan rate while scaling the pan
        // distance with the active local framing radius during inspection.
        let local_frame_ratio = self.fit_radius / self.scene_fit_radius;
        let scale = self.distance * 0.014 * local_frame_ratio;
        self.target += right * (-delta_x * scale) + up * (delta_y * scale);
    }

    pub fn zoom(&mut self, wheel_delta: f32) {
        self.distance =
            (self.distance * (-wheel_delta * 0.12).exp()).clamp(CAMERA_MIN_ZOOM, CAMERA_MAX_ZOOM);
    }

    /// Frames the active scene bounds while preserving the current orbit.
    pub fn fit_scene(&mut self) {
        self.target = self.fit_target;
        self.fit_radius = self.scene_fit_radius;
        self.distance = 1.0;
    }

    /// Refreshes whole-project fit bounds after an authored terminal anchor
    /// changes. When the current view was fitted, keep it fitted while
    /// preserving the orbit; local camera inspection otherwise stays put and
    /// the new bounds take effect on the next Fit action.
    pub(crate) fn update_project_fit_bounds(
        &mut self,
        geometry: Option<&ProjectGeometry>,
        terminal_locations: &[TerminalLocation],
    ) -> Result<()> {
        let was_fitted = self.target == self.fit_target
            && self.fit_radius == self.scene_fit_radius
            && self.distance == 1.0;
        let updated = Self::for_project_layout(geometry, terminal_locations)?;
        self.fit_target = updated.fit_target;
        self.scene_fit_radius = updated.scene_fit_radius;
        if was_fitted {
            self.fit_scene();
        }
        Ok(())
    }

    fn for_project_bounds(bounds: DisplayBounds) -> Self {
        let radius = bounds.radius();
        // A lone/coincident authored anchor has no physical extent. This
        // representable radius belongs to camera framing only; it is not
        // inserted into scene bounds or marker geometry.
        let fit_radius = if radius > 0.0 {
            radius
        } else {
            DEGENERATE_ANCHOR_FIT_RADIUS_DISPLAY_UNITS
        };
        Self {
            target: Vec3::ZERO,
            fit_target: Vec3::ZERO,
            fit_radius,
            scene_fit_radius: fit_radius,
            ..Self::default()
        }
    }

    #[cfg(test)]
    pub fn for_project_geometry(geometry: &ProjectGeometry) -> Result<Self> {
        Self::for_project_layout(Some(geometry), &[])
    }

    /// Fits saved project routes and explicit terminal anchors using one shared
    /// f64-derived project-space display frame. Empty geometry-free projects
    /// retain the illustrative scene's default camera.
    pub(crate) fn for_project_layout(
        geometry: Option<&ProjectGeometry>,
        terminal_locations: &[TerminalLocation],
    ) -> Result<Self> {
        let Some(scene) = project_display_geometry(geometry, terminal_locations)? else {
            return Ok(Self::default());
        };
        Ok(Self::for_project_bounds(scene.bounds))
    }

    /// Returns a metric scale bar for the perspective camera's target plane.
    /// Dimensions are GPUI logical pixels, so display scale is intentionally
    /// absent: GPUI scales the entire overlay to backing pixels itself.
    #[cfg(test)]
    pub(crate) fn metric_reference_scale(
        self,
        geometry: &ProjectGeometry,
        bounds: CanvasBounds,
    ) -> Option<MetricReferenceScale> {
        self.metric_reference_scale_for_layout(Some(geometry), &[], bounds)
    }

    pub(crate) fn metric_reference_scale_for_layout(
        self,
        geometry: Option<&ProjectGeometry>,
        terminal_locations: &[TerminalLocation],
        bounds: CanvasBounds,
    ) -> Option<MetricReferenceScale> {
        // Anchor-only coordinates are inspected in the SI properties. A ruler
        // could suggest a physical layer that the project has not authored.
        let geometry = geometry?;
        let width_logical_px = bounds.width;
        let height_logical_px = bounds.height;
        if !width_logical_px.is_finite()
            || !height_logical_px.is_finite()
            || width_logical_px <= 0.0
            || height_logical_px <= 0.0
        {
            return None;
        }

        let display = project_display_geometry(Some(geometry), terminal_locations).ok()??;
        if display.degenerate_anchor_only {
            return None;
        }
        let aspect = width_logical_px / height_logical_px;
        let fitted_distance =
            f64::from(self.distance) * f64::from(Self::fit_distance(self.fit_radius, aspect));
        let meters_per_display_unit = display.meters_per_display_unit;
        let vertical_fov_tangent = f64::from((CAMERA_FOV_RADIANS * 0.5).tan());
        if !fitted_distance.is_finite()
            || fitted_distance <= 0.0
            || !meters_per_display_unit.is_finite()
            || meters_per_display_unit <= 0.0
            || !vertical_fov_tangent.is_finite()
            || vertical_fov_tangent <= 0.0
        {
            return None;
        }

        // At the target plane, perspective maps one display unit to
        // h / (2 tan(fov_y/2) distance) logical pixels. The shared route
        // normalization maps one display unit to the maximum source-axis span
        // in meters. Canvas width bounds the overlay; height controls vertical-
        // FOV projection and aspect affects the conservative fit.
        let logical_pixels_per_meter = f64::from(height_logical_px)
            / (2.0 * vertical_fov_tangent * fitted_distance * meters_per_display_unit);
        let target_meters = METRIC_SCALE_TARGET_LOGICAL_PX / logical_pixels_per_meter;
        let scale_length_meters = nice_scale_length(target_meters, logical_pixels_per_meter)?;
        let bar_width = scale_length_meters * logical_pixels_per_meter;
        let width = bar_width as f32;
        if !width.is_finite() || width <= 0.0 || width > width_logical_px {
            return None;
        }

        let label = format_metric_reference_length(scale_length_meters)?;
        Some(MetricReferenceScale {
            width_logical_px: width,
            length_meters: scale_length_meters,
            label,
        })
    }

    /// Centers the view on a saved route vertex without changing camera
    /// orientation, zoom, fit bounds, or project geometry.
    #[cfg(test)]
    pub fn focus_route_point(
        &mut self,
        geometry: &ProjectGeometry,
        role: DischargeRoleId,
        point_index: usize,
    ) -> Result<bool> {
        self.focus_route_point_in_layout(geometry, &[], role, point_index)
    }

    pub(crate) fn focus_route_point_in_layout(
        &mut self,
        geometry: &ProjectGeometry,
        terminal_locations: &[TerminalLocation],
        role: DischargeRoleId,
        point_index: usize,
    ) -> Result<bool> {
        let display = project_display_geometry(Some(geometry), terminal_locations)?
            .context("project layout has no display geometry")?;
        let Some(route) = display.route(role) else {
            return Ok(false);
        };
        let Some(point) = route.points.get(point_index).copied() else {
            return Ok(false);
        };
        self.target = point;
        Ok(true)
    }

    /// Centers a saved route vertex and frames its adjacent saved segment(s).
    /// Camera orientation is preserved. The whole-project fit target/radius and
    /// all project geometry remain unchanged, so `fit_scene` restores the full
    /// route after inspection.
    #[cfg(test)]
    pub fn inspect_route_point(
        &mut self,
        geometry: &ProjectGeometry,
        role: DischargeRoleId,
        point_index: usize,
    ) -> Result<bool> {
        self.inspect_route_point_in_layout(geometry, &[], role, point_index)
    }

    pub(crate) fn inspect_route_point_in_layout(
        &mut self,
        geometry: &ProjectGeometry,
        terminal_locations: &[TerminalLocation],
        role: DischargeRoleId,
        point_index: usize,
    ) -> Result<bool> {
        let display = project_display_geometry(Some(geometry), terminal_locations)?
            .context("project layout has no display geometry")?;
        let Some(route) = display.route(role) else {
            return Ok(false);
        };
        let Some(point) = route.points.get(point_index).copied() else {
            return Ok(false);
        };

        let radius = point_index
            .checked_sub(1)
            .and_then(|previous_index| route.points.get(previous_index))
            .map(|neighbor| stable_distance(point, *neighbor))
            .into_iter()
            .chain(
                route
                    .points
                    .get(point_index + 1)
                    .map(|neighbor| stable_distance(point, *neighbor)),
            )
            .fold(0.0_f32, f32::max);
        if !radius.is_finite() || radius <= 0.0 {
            return Ok(false);
        }
        if !Self::local_camera_offset_is_resolvable(point, radius) {
            anyhow::bail!(
                "local camera offset is below f32 position precision at the selected route point"
            );
        }
        let nearest_near_plane = CAMERA_MIN_ZOOM * Self::fit_distance(radius, 2.0) * 0.25;
        if !nearest_near_plane.is_finite() || nearest_near_plane < CAMERA_MIN_NEAR_PLANE {
            anyhow::bail!(
                "adjacent saved segments are too short for the viewport camera's supported local scale"
            );
        }

        self.target = point;
        self.fit_radius = radius;
        self.distance = 1.0;
        Ok(true)
    }

    /// Snaps the camera to a deterministic view from one signed axis side.
    /// Distance and target are preserved, so this changes orientation only.
    pub fn snap_to_axis(&mut self, side: AxisSide) {
        let forward = -side.vector();
        self.pitch = (-forward.y).asin();
        self.yaw = forward.x.atan2(-forward.z);
    }

    /// Projects the positive X/Y/Z directions into a small view-only triad.
    /// Snap targets use a separate fixed grid, so camera-axis collisions cannot move controls.
    pub(crate) fn orientation_indicators(self) -> [AxisIndicator; 3] {
        let (forward, right, up) = self.basis();
        [
            AxisSide::PositiveX,
            AxisSide::PositiveY,
            AxisSide::PositiveZ,
        ]
        .map(|side| {
            let axis = side.vector();
            let [x, y] = [
                axis.dot(right) * VIEW_INDICATOR_RADIUS_PX,
                -axis.dot(up) * VIEW_INDICATOR_RADIUS_PX,
            ];
            let depth_cue = (x.hypot(y) <= AXIS_ALIGNMENT_THRESHOLD_PX).then(|| {
                if axis.dot(forward) < 0.0 {
                    AxisDepthCue::TowardCamera
                } else {
                    AxisDepthCue::AwayFromCamera
                }
            });
            AxisIndicator {
                side,
                x,
                y,
                depth_cue,
            }
        })
    }

    #[cfg(test)]
    pub fn orientation_markers(self) -> [(AxisSide, f32, f32); 3] {
        self.orientation_indicators()
            .map(|indicator| (indicator.side, indicator.x, indicator.y))
    }

    fn forward(self) -> Vec3 {
        let (sin_pitch, cos_pitch) = self.pitch.sin_cos();
        let cos_pitch = if self.pitch.abs() >= std::f32::consts::FRAC_PI_2 {
            0.0
        } else {
            cos_pitch
        };
        Vec3::new(
            cos_pitch * self.yaw.sin(),
            -sin_pitch,
            -cos_pitch * self.yaw.cos(),
        )
        .normalize()
    }

    /// Camera basis derived continuously from yaw and pitch, including at both poles.
    /// Keeping right tied to yaw avoids a world-up fallback discontinuity at vertical views.
    fn basis(self) -> (Vec3, Vec3, Vec3) {
        let forward = self.forward();
        let right = Vec3::new(self.yaw.cos(), 0.0, self.yaw.sin()).normalize();
        let up = right.cross(forward).normalize();
        (forward, right, up)
    }

    fn view_projection(self, aspect: f32) -> Mat4 {
        let fitted_distance = self.distance * Self::fit_distance(self.fit_radius, aspect);
        let (forward, _, up) = self.basis();
        let eye = self.target - forward * fitted_distance;
        let view = Mat4::look_at_rh(eye, self.target, up);
        // Keep a close local-inspection target in front of the near plane. The
        // ordinary full-scene view retains the 0.05-unit near plane; only a
        // deliberately close local frame reduces it, keeping target depth at
        // least four near-plane distances from the camera.
        let near_plane = (fitted_distance * 0.25).clamp(CAMERA_MIN_NEAR_PLANE, CAMERA_NEAR_PLANE);
        let projection = Mat4::perspective_rh(
            CAMERA_FOV_RADIANS,
            aspect.max(0.05),
            near_plane,
            CAMERA_FAR_PLANE,
        );
        projection * view
    }

    fn ray_for_pixel(self, x: f32, y: f32, width: f32, height: f32) -> Option<Ray> {
        if ![x, y, width, height].into_iter().all(f32::is_finite)
            || width <= 0.0
            || height <= 0.0
            || x < 0.0
            || y < 0.0
            || x >= width
            || y >= height
        {
            return None;
        }

        let ndc_x = x / width * 2.0 - 1.0;
        let ndc_y = 1.0 - y / height * 2.0;
        let inverse = self.view_projection(width / height).inverse();
        if !inverse.is_finite() {
            return None;
        }
        let near = unproject(inverse, ndc_x, ndc_y, 0.0)?;
        let far = unproject(inverse, ndc_x, ndc_y, 1.0)?;
        let direction = (far - near).normalize_or_zero();
        if direction.length_squared() < 0.5 || !direction.is_finite() {
            return None;
        }
        Some(Ray {
            origin: near,
            direction,
        })
    }

    /// Returns a conservative camera distance for the scene bounds at an aspect ratio.
    fn fit_distance(radius: f32, aspect: f32) -> f32 {
        let half_vertical_fov = CAMERA_FOV_RADIANS * 0.5;
        let half_horizontal_fov = (half_vertical_fov.tan() * aspect.max(0.05)).atan();
        let limiting_half_fov = half_vertical_fov.min(half_horizontal_fov);
        radius / limiting_half_fov.sin() * 1.12
    }

    fn local_camera_offset_is_resolvable(target: Vec3, fit_radius: f32) -> bool {
        let minimum_view_distance = CAMERA_MIN_ZOOM * Self::fit_distance(fit_radius, 2.0);
        // Keep the minimum-zoom eye position several f32 ulps away from a
        // normalized target near the edge of the local display frame. This
        // conservative bound prevents `eye == target` after f32 rounding.
        let coordinate_scale = target.abs().max_element().max(1.0);
        let minimum_resolvable_offset = 4.0 * 3.0_f32.sqrt() * f32::EPSILON * coordinate_scale;
        minimum_view_distance.is_finite() && minimum_view_distance >= minimum_resolvable_offset
    }
}

fn unproject(inverse_view_projection: Mat4, x: f32, y: f32, depth: f32) -> Option<Vec3> {
    let point = inverse_view_projection * Vec4::new(x, y, depth, 1.0);
    if !point.is_finite() || point.w.abs() <= f32::EPSILON {
        return None;
    }
    let result = point.truncate() / point.w;
    result.is_finite().then_some(result)
}

/// Euclidean distance with scaling to avoid squaring tiny f32 coordinates into zero.
fn stable_distance(left: Vec3, right: Vec3) -> f32 {
    let delta = (left - right).abs();
    let scale = delta.max_element();
    if scale == 0.0 {
        0.0
    } else {
        scale * (delta / scale).length()
    }
}

/// Window-logical-pixel bounds of the GPU canvas. Mouse event positions and
/// these bounds use GPUI logical pixels; backing textures are scaled at draw.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CanvasBounds {
    origin_x: f32,
    origin_y: f32,
    width: f32,
    height: f32,
}

impl CanvasBounds {
    pub fn new(origin_x: f32, origin_y: f32, width: f32, height: f32) -> Self {
        Self {
            origin_x,
            origin_y,
            width,
            height,
        }
    }

    pub(crate) fn logical_size(self) -> (f32, f32) {
        (self.width, self.height)
    }

    fn local_point(self, window_x: f32, window_y: f32) -> Option<(f32, f32)> {
        let (local_x, local_y) = self.local_point_from_window(window_x, window_y)?;
        (local_x >= 0.0 && local_y >= 0.0 && local_x < self.width && local_y < self.height)
            .then_some((local_x, local_y))
    }

    /// Convert any finite window-logical point to canvas-local coordinates.
    /// Unlike [`Self::local_point`], this intentionally retains coordinates
    /// outside the canvas so an active pointer gesture can continue past its
    /// edge.
    pub fn local_point_from_window(self, window_x: f32, window_y: f32) -> Option<(f32, f32)> {
        if ![
            self.origin_x,
            self.origin_y,
            self.width,
            self.height,
            window_x,
            window_y,
        ]
        .into_iter()
        .all(f32::is_finite)
            || self.width <= 0.0
            || self.height <= 0.0
        {
            return None;
        }
        let local_x = window_x - self.origin_x;
        let local_y = window_y - self.origin_y;
        [local_x, local_y]
            .into_iter()
            .all(f32::is_finite)
            .then_some((local_x, local_y))
    }

    /// Convert an in-canvas logical point to window-logical coordinates.
    pub fn window_point_from_local(self, local_x: f32, local_y: f32) -> Option<(f32, f32)> {
        if ![
            self.origin_x,
            self.origin_y,
            self.width,
            self.height,
            local_x,
            local_y,
        ]
        .into_iter()
        .all(f32::is_finite)
            || self.width <= 0.0
            || self.height <= 0.0
            || local_x < 0.0
            || local_y < 0.0
            || local_x >= self.width
            || local_y >= self.height
        {
            return None;
        }
        Some((self.origin_x + local_x, self.origin_y + local_y))
    }
}

#[derive(Clone, Copy, Debug)]
struct Ray {
    origin: Vec3,
    direction: Vec3,
}

#[derive(Debug)]
struct PickableMesh {
    role: DischargeRoleId,
    triangles: Vec<[Vec3; 3]>,
}

/// All geometry in this structure is illustrative scene space, not SI geometry.
/// The same vertex batches feed rendering and role-tagged triangle picking.
#[derive(Debug)]
struct IllustrativeScene {
    vertices: Vec<Vertex>,
    pickable_meshes: Vec<PickableMesh>,
}

impl IllustrativeScene {
    fn pick(&self, ray: Ray) -> Option<DischargeRoleId> {
        let mut closest: Option<(f32, DischargeRoleId)> = None;
        for mesh in &self.pickable_meshes {
            for triangle in &mesh.triangles {
                let Some(distance) = ray_triangle_distance(ray, *triangle) else {
                    continue;
                };
                if closest.is_none_or(|(nearest, _)| distance < nearest) {
                    closest = Some((distance, mesh.role));
                }
            }
        }
        closest.map(|(_, role)| role)
    }
}

fn ray_triangle_distance(ray: Ray, triangle: [Vec3; 3]) -> Option<f32> {
    // Two-sided Möller–Trumbore intersection. The meshes are small and picking
    // is event-driven, so checking their rendered triangles avoids proxy drift.
    const DETERMINANT_EPSILON: f32 = 1.0e-7;
    let [a, b, c] = triangle;
    let edge_1 = b - a;
    let edge_2 = c - a;
    let p = ray.direction.cross(edge_2);
    let determinant = edge_1.dot(p);
    if determinant.abs() <= DETERMINANT_EPSILON {
        return None;
    }
    let inverse_determinant = 1.0 / determinant;
    let from_a = ray.origin - a;
    let u = from_a.dot(p) * inverse_determinant;
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let q = from_a.cross(edge_1);
    let v = ray.direction.dot(q) * inverse_determinant;
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    let distance = edge_2.dot(q) * inverse_determinant;
    (distance.is_finite() && distance >= 0.0).then_some(distance)
}

pub type SharedViewport = Rc<RefCell<Option<Viewport>>>;

pub fn shared() -> SharedViewport {
    Rc::new(RefCell::new(None))
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
struct Vertex {
    position: [f32; 3],
    color: [f32; 4],
    pixel_offset: [f32; 2],
}

pub(crate) struct PreparedRouteEnvelope {
    vertices: Vec<Vertex>,
    status: RouteEnvelopeStatus,
}

impl PreparedRouteEnvelope {
    pub(crate) fn status(&self) -> RouteEnvelopeStatus {
        self.status
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct CameraUniform {
    view_projection: [[f32; 4]; 4],
    viewport_px: [f32; 4],
}

pub struct Viewport {
    device: Arc<wgpu::Device>,
    queue: Arc<wgpu::Queue>,
    surface: WgpuSurface,
    _depth_texture: wgpu::Texture,
    depth_view: wgpu::TextureView,
    pipeline: wgpu::RenderPipeline,
    route_pipeline: wgpu::RenderPipeline,
    route_envelope_pipeline: wgpu::RenderPipeline,
    camera_buffer: wgpu::Buffer,
    camera_bind_group: wgpu::BindGroup,
    vertices: wgpu::Buffer,
    route_envelope_vertices: wgpu::Buffer,
    size: (u32, u32),
    #[cfg(debug_assertions)]
    frame_diagnostics: Option<FrameDiagnostics>,
}

#[cfg(debug_assertions)]
#[derive(Clone, Copy, Debug, Default)]
struct FrameTimingSample {
    draw_interval: Option<Duration>,
    cpu_prepare_encode: Option<Duration>,
    cpu_queue_submit: Option<Duration>,
    cpu_paint_texture: Option<Duration>,
    cpu_viewport_draw_total: Option<Duration>,
}

#[cfg(debug_assertions)]
/// Passive timing data for naturally occurring `Viewport::draw` calls.
struct FrameDiagnostics {
    samples: Vec<FrameTimingSample>,
    previous_draw_start: Option<Instant>,
    collecting: bool,
    scope: FrameDiagnosticsScope,
    defer_summary: bool,
    completed_summary: Option<String>,
    failed_draws: usize,
}

#[cfg(debug_assertions)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FrameDiagnosticsScope {
    PointerGesture,
    FixedSceneContinuousRedraw,
}

#[cfg(debug_assertions)]
impl FrameDiagnostics {
    fn from_environment() -> Option<Self> {
        let pointer_capture =
            frame_diagnostics_enabled(std::env::var(FRAME_DIAGNOSTICS_ENV).ok().as_deref());
        #[cfg(all(debug_assertions, feature = "frame-pacing-profiler"))]
        let fixed_scene_capture = frame_pacing_diagnostics_enabled(
            std::env::var(FRAME_PACING_DIAGNOSTICS_ENV).ok().as_deref(),
        );
        #[cfg(not(all(debug_assertions, feature = "frame-pacing-profiler")))]
        let fixed_scene_capture = false;

        if fixed_scene_capture {
            Some(Self::new(FrameDiagnosticsScope::FixedSceneContinuousRedraw))
        } else if pointer_capture {
            Some(Self::new(FrameDiagnosticsScope::PointerGesture))
        } else {
            None
        }
    }

    fn new(scope: FrameDiagnosticsScope) -> Self {
        let fixed_scene_capture = scope == FrameDiagnosticsScope::FixedSceneContinuousRedraw;
        Self {
            samples: Vec::with_capacity(FRAME_DIAGNOSTICS_BATCH_SIZE),
            previous_draw_start: None,
            collecting: fixed_scene_capture,
            scope,
            defer_summary: fixed_scene_capture,
            completed_summary: None,
            failed_draws: 0,
        }
    }

    fn begin_interaction(&mut self) {
        self.samples.clear();
        self.previous_draw_start = None;
        self.collecting = true;
        self.scope = FrameDiagnosticsScope::PointerGesture;
        self.defer_summary = false;
        self.completed_summary = None;
        self.failed_draws = 0;
    }

    fn end_interaction(&mut self) {
        self.samples.clear();
        self.previous_draw_start = None;
        self.collecting = false;
        self.completed_summary = None;
        self.failed_draws = 0;
    }

    fn record(&mut self, draw_started: Instant, sample: FrameTimingSample) {
        if let Some(summary) =
            self.record_sample(draw_started, sample, FRAME_DIAGNOSTICS_BATCH_SIZE)
        {
            if self.defer_summary {
                self.completed_summary = Some(summary);
            } else {
                use std::io::Write as _;
                let _ = writeln!(std::io::stderr().lock(), "{summary}");
            }
        }
    }

    fn record_failed_draw(&mut self, draw_started: Instant, mut sample: FrameTimingSample) {
        self.previous_draw_start = None;
        if !self.collecting || self.scope != FrameDiagnosticsScope::FixedSceneContinuousRedraw {
            return;
        }
        sample.draw_interval = None;
        sample.cpu_viewport_draw_total = Some(draw_started.elapsed());
        self.failed_draws = self.failed_draws.saturating_add(1);
        self.samples.push(sample);
        if self.samples.len() >= FRAME_DIAGNOSTICS_BATCH_SIZE {
            let summary =
                format_frame_diagnostics_for_scope(&self.samples, self.scope, self.failed_draws);
            self.samples.clear();
            self.previous_draw_start = None;
            self.collecting = false;
            self.completed_summary = Some(summary);
        }
    }

    #[cfg(feature = "frame-pacing-profiler")]
    fn take_summary_or_finish(&mut self) -> Option<String> {
        if let Some(summary) = self.completed_summary.take() {
            self.failed_draws = 0;
            return Some(summary);
        }
        if !self.collecting || self.samples.is_empty() {
            return None;
        }
        self.collecting = false;
        self.previous_draw_start = None;
        let summary =
            format_frame_diagnostics_for_scope(&self.samples, self.scope, self.failed_draws);
        self.samples.clear();
        self.failed_draws = 0;
        Some(summary)
    }

    fn record_sample(
        &mut self,
        draw_started: Instant,
        sample: FrameTimingSample,
        batch_size: usize,
    ) -> Option<String> {
        debug_assert!(batch_size > 0);
        if !self.collecting {
            return None;
        }

        let mut sample = sample;
        sample.draw_interval = self
            .previous_draw_start
            .map(|previous| draw_started.saturating_duration_since(previous));
        self.previous_draw_start = Some(draw_started);
        self.samples.push(sample);

        if self.samples.len() == batch_size {
            let summary =
                format_frame_diagnostics_for_scope(&self.samples, self.scope, self.failed_draws);
            self.samples.clear();
            // Writing the summary can delay the UI thread. Do not let that
            // diagnostic overhead appear in the next draw-interval sample.
            self.previous_draw_start = None;
            self.collecting = false;
            Some(summary)
        } else {
            None
        }
    }
}

#[cfg(debug_assertions)]
fn frame_diagnostics_enabled(value: Option<&str>) -> bool {
    matches!(value, Some("1" | "true"))
}

#[cfg(all(debug_assertions, feature = "frame-pacing-profiler"))]
fn frame_pacing_diagnostics_enabled(value: Option<&str>) -> bool {
    frame_diagnostics_enabled(value)
}

#[cfg(debug_assertions)]
#[derive(Clone, Copy, Debug, PartialEq)]
struct DurationSummary {
    count: usize,
    min: Duration,
    mean_seconds: f64,
    p50: Duration,
    p95: Duration,
    max: Duration,
}

#[cfg(debug_assertions)]
impl DurationSummary {
    fn from_samples(samples: impl IntoIterator<Item = Duration>) -> Option<Self> {
        let mut values: Vec<_> = samples.into_iter().collect();
        if values.is_empty() {
            return None;
        }

        values.sort_unstable();
        let total_seconds: f64 = values.iter().map(Duration::as_secs_f64).sum();
        let nearest_rank = |percentile: f64| {
            let rank = (percentile * values.len() as f64).ceil() as usize;
            values[rank.saturating_sub(1).min(values.len() - 1)]
        };

        Some(Self {
            count: values.len(),
            min: values[0],
            mean_seconds: total_seconds / values.len() as f64,
            p50: nearest_rank(0.50),
            p95: nearest_rank(0.95),
            max: values[values.len() - 1],
        })
    }
}

#[cfg(debug_assertions)]
fn summarize_metric(
    samples: &[FrameTimingSample],
    metric: impl Fn(&FrameTimingSample) -> Option<Duration>,
) -> Option<DurationSummary> {
    DurationSummary::from_samples(samples.iter().filter_map(metric))
}

#[cfg(debug_assertions)]
#[cfg(test)]
fn format_frame_diagnostics(samples: &[FrameTimingSample]) -> String {
    format_frame_diagnostics_for_scope(samples, FrameDiagnosticsScope::PointerGesture, 0)
}

#[cfg(debug_assertions)]
fn format_frame_diagnostics_for_scope(
    samples: &[FrameTimingSample],
    scope: FrameDiagnosticsScope,
    failed_draws: usize,
) -> String {
    fn format_metric(label: &str, summary: Option<DurationSummary>) -> String {
        let Some(summary) = summary else {
            return format!("{label}=n/a");
        };
        format!(
            "{label}[n={}]_ms[min/mean/p50/p95/max]={:.3}/{:.3}/{:.3}/{:.3}/{:.3}",
            summary.count,
            summary.min.as_secs_f64() * 1_000.0,
            summary.mean_seconds * 1_000.0,
            summary.p50.as_secs_f64() * 1_000.0,
            summary.p95.as_secs_f64() * 1_000.0,
            summary.max.as_secs_f64() * 1_000.0,
        )
    }

    let interval = summarize_metric(samples, |sample| sample.draw_interval);
    let prepare_encode = summarize_metric(samples, |sample| sample.cpu_prepare_encode);
    let queue_submit = summarize_metric(samples, |sample| sample.cpu_queue_submit);
    let paint_texture = summarize_metric(samples, |sample| sample.cpu_paint_texture);
    let draw_total = summarize_metric(samples, |sample| sample.cpu_viewport_draw_total);
    let scope_label = match scope {
        FrameDiagnosticsScope::PointerGesture => "active-viewport-pointer-gesture",
        FrameDiagnosticsScope::FixedSceneContinuousRedraw => "fixed-scene-continuous-redraw",
    };
    let batch_label = if samples.len() < FRAME_DIAGNOSTICS_BATCH_SIZE {
        "partial"
    } else {
        "complete"
    };
    let successful_draws = samples.len().saturating_sub(failed_draws);

    format!(
        "[frame-diagnostics] viewport_draw_calls={} viewport_draw_successes={} viewport_draw_failures={} batch={batch_label}[limit={FRAME_DIAGNOSTICS_BATCH_SIZE}] scope={scope_label}; interval=Viewport::draw-entry-not-presentation; timings=CPU-wall-time-not-GPU-duration {} {} {} {} {}",
        samples.len(),
        successful_draws,
        failed_draws,
        format_metric("draw_interval", interval),
        format_metric("cpu_prepare_encode", prepare_encode),
        format_metric("cpu_queue_submit_call", queue_submit),
        format_metric("cpu_paint_texture_call", paint_texture),
        format_metric("cpu_viewport_draw_total", draw_total),
    )
}

#[cfg(debug_assertions)]
struct DrawTimingRecorder<'a> {
    diagnostics: &'a mut FrameDiagnostics,
    sample: FrameTimingSample,
    started: Instant,
    succeeded: bool,
}

#[cfg(debug_assertions)]
impl<'a> DrawTimingRecorder<'a> {
    fn new(diagnostics: &'a mut FrameDiagnostics) -> Self {
        Self::new_at(diagnostics, Instant::now())
    }

    fn new_at(diagnostics: &'a mut FrameDiagnostics, started: Instant) -> Self {
        Self {
            diagnostics,
            sample: FrameTimingSample::default(),
            started,
            succeeded: false,
        }
    }

    fn mark_success(&mut self) {
        self.succeeded = true;
    }

    fn mark_prepare_encode(&mut self) {
        self.sample.cpu_prepare_encode = Some(self.started.elapsed());
    }

    fn start_phase(&self) -> Instant {
        Instant::now()
    }

    fn finish_queue_submit(&mut self, started: Instant) {
        self.sample.cpu_queue_submit = Some(started.elapsed());
    }

    fn finish_paint_texture(&mut self, started: Instant) {
        self.sample.cpu_paint_texture = Some(started.elapsed());
    }
}

#[cfg(debug_assertions)]
impl Drop for DrawTimingRecorder<'_> {
    fn drop(&mut self) {
        if self.succeeded {
            self.sample.cpu_viewport_draw_total = Some(self.started.elapsed());
            self.diagnostics.record(self.started, self.sample);
        } else {
            self.diagnostics
                .record_failed_draw(self.started, self.sample);
        }
    }
}

impl Viewport {
    #[cfg(debug_assertions)]
    pub fn begin_frame_diagnostics_interaction(&mut self) {
        if let Some(diagnostics) = self.frame_diagnostics.as_mut() {
            diagnostics.begin_interaction();
        }
    }

    #[cfg(debug_assertions)]
    pub fn end_frame_diagnostics_interaction(&mut self) {
        if let Some(diagnostics) = self.frame_diagnostics.as_mut() {
            diagnostics.end_interaction();
        }
    }

    #[cfg(all(debug_assertions, feature = "frame-pacing-profiler"))]
    pub fn take_frame_pacing_diagnostics(&mut self) -> Option<String> {
        self.frame_diagnostics
            .as_mut()
            .filter(|diagnostics| {
                diagnostics.scope == FrameDiagnosticsScope::FixedSceneContinuousRedraw
            })
            .and_then(FrameDiagnostics::take_summary_or_finish)
    }

    pub fn new(gpu: &mut GpuCanvasContext, width: u32, height: u32) -> Result<Self> {
        let interop = attach(gpu.try_device::<WgpuRenderer>())
            .map_err(|e| anyhow::anyhow!("GPUI wgpu device unavailable: {e:?}"))?;
        let (device, queue) = interop
            .adapter()
            .wgpu()
            .context("GPUI renderer is not wgpu")?;
        let size = (width.max(1), height.max(1));
        let surface = WgpuSurface::with_format(&device, size.0, size.1, COLOR_FORMAT)?;
        let (depth_texture, depth_view) = create_depth(&device, size);

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("electrocad-3d-layout-shader"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let camera_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("electrocad-camera-layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("electrocad-3d-layout-pipeline-layout"),
            bind_group_layouts: &[Some(&camera_layout)],
            immediate_size: 0,
        });
        let pipeline = create_pipeline(
            &device,
            &pipeline_layout,
            &shader,
            wgpu::PrimitiveTopology::TriangleList,
            "electrocad-3d-layout-pipeline",
            wgpu::CompareFunction::LessEqual,
            true,
        );
        let route_pipeline = create_pipeline(
            &device,
            &pipeline_layout,
            &shader,
            wgpu::PrimitiveTopology::LineList,
            "electrocad-route-centerline-pipeline",
            wgpu::CompareFunction::Always,
            false,
        );
        let route_envelope_pipeline = create_pipeline(
            &device,
            &pipeline_layout,
            &shader,
            wgpu::PrimitiveTopology::TriangleList,
            "electrocad-bare-conductor-envelope-pipeline",
            wgpu::CompareFunction::LessEqual,
            true,
        );
        let camera_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("electrocad-camera-uniform"),
            size: std::mem::size_of::<CameraUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let camera_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("electrocad-camera-bind-group"),
            layout: &camera_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: camera_buffer.as_entire_binding(),
            }],
        });
        let vertices = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("electrocad-3d-layout-vertices"),
            size: (VERTEX_CAPACITY * std::mem::size_of::<Vertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let route_envelope_vertices = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("electrocad-bare-conductor-envelope-vertices"),
            size: (ROUTE_ENVELOPE_VERTEX_CAPACITY * std::mem::size_of::<Vertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        #[cfg(debug_assertions)]
        let frame_diagnostics = FrameDiagnostics::from_environment();

        Ok(Self {
            device,
            queue,
            surface,
            _depth_texture: depth_texture,
            depth_view,
            pipeline,
            route_pipeline,
            route_envelope_pipeline,
            camera_buffer,
            camera_bind_group,
            vertices,
            route_envelope_vertices,
            size,
            #[cfg(debug_assertions)]
            frame_diagnostics,
        })
    }

    #[allow(clippy::too_many_arguments)] // Viewport dimensions and view-only selection are independent draw inputs.
    pub(crate) fn draw(
        &mut self,
        gpu: &mut GpuCanvasContext,
        width: u32,
        height: u32,
        selected: DischargeRoleId,
        selected_point_index: Option<usize>,
        camera: CameraState,
        geometry: Option<&ProjectGeometry>,
        terminal_locations: &[TerminalLocation],
        route_envelope: Option<&PreparedRouteEnvelope>,
        magnetic_probe: Option<MagneticProbeGlyph>,
    ) -> Result<()> {
        #[cfg(debug_assertions)]
        let mut timing = self
            .frame_diagnostics
            .as_mut()
            .filter(|diagnostics| diagnostics.collecting)
            .map(DrawTimingRecorder::new);

        let size = (width.max(1), height.max(1));
        if size != self.size {
            self.surface.resize(&self.device, size.0, size.1)?;
            (self._depth_texture, self.depth_view) = create_depth(&self.device, size);
            self.size = size;
        }

        let scale_factor = gpu.scale_factor();
        anyhow::ensure!(
            scale_factor.is_finite() && scale_factor > 0.0,
            "viewport display scale must be finite and positive (got {scale_factor})"
        );
        let aspect = size.0 as f32 / size.1 as f32;
        let uniform = CameraUniform {
            view_projection: camera.view_projection(aspect).to_cols_array_2d(),
            viewport_px: [size.0 as f32, size.1 as f32, 0.0, 0.0],
        };
        self.queue
            .write_buffer(&self.camera_buffer, 0, bytemuck::bytes_of(&uniform));

        let project_space_scene = geometry.is_some() || !terminal_locations.is_empty();
        let (mut vertices, is_project_space_scene) = if project_space_scene {
            (
                project_layout_vertices(
                    geometry,
                    terminal_locations,
                    selected,
                    selected_point_index,
                    scale_factor,
                )?,
                true,
            )
        } else {
            (scene(selected).vertices, false)
        };
        if let Some(glyph) = magnetic_probe.filter(|_| is_project_space_scene && geometry.is_some())
        {
            vertices.extend(magnetic_probe_glyph_vertices(glyph, scale_factor));
        }
        let envelope_vertices = route_envelope.map_or(&[][..], |envelope| &envelope.vertices);
        anyhow::ensure!(
            vertices.len() <= VERTEX_CAPACITY,
            "3D viewport vertex buffer capacity exceeded ({} vertices; maximum {})",
            vertices.len(),
            VERTEX_CAPACITY
        );
        self.queue
            .write_buffer(&self.vertices, 0, bytemuck::cast_slice(&vertices));
        if !envelope_vertices.is_empty() {
            self.queue.write_buffer(
                &self.route_envelope_vertices,
                0,
                bytemuck::cast_slice(envelope_vertices),
            );
        }

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("electrocad-3d-layout-frame"),
            });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("electrocad-3d-layout-pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: self.surface.view(),
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.025,
                            g: 0.039,
                            b: 0.061,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_bind_group(0, &self.camera_bind_group, &[]);
            if project_space_scene {
                if !envelope_vertices.is_empty() {
                    pass.set_pipeline(&self.route_envelope_pipeline);
                    pass.set_vertex_buffer(0, self.route_envelope_vertices.slice(..));
                    pass.draw(0..envelope_vertices.len() as u32, 0..1);
                }
                // Route lines stay visible as measurement and selection guides
                // over the true-scale metal envelope. The route scene has no
                // other opaque geometry for these lines to pass through.
                pass.set_pipeline(&self.route_pipeline);
            } else {
                pass.set_pipeline(&self.pipeline);
            }
            pass.set_vertex_buffer(0, self.vertices.slice(..));
            pass.draw(0..vertices.len() as u32, 0..1);
        }
        let command_buffer = encoder.finish();

        #[cfg(debug_assertions)]
        if let Some(timing) = timing.as_mut() {
            timing.mark_prepare_encode();
        }
        #[cfg(debug_assertions)]
        let submit_started = timing.as_ref().map(DrawTimingRecorder::start_phase);
        self.queue.submit(Some(command_buffer));
        #[cfg(debug_assertions)]
        if let (Some(timing), Some(submit_started)) = (timing.as_mut(), submit_started) {
            timing.finish_queue_submit(submit_started);
        }

        let imported_texture = self.surface.view().to_imported_handle()?;
        #[cfg(debug_assertions)]
        let paint_started = timing.as_ref().map(DrawTimingRecorder::start_phase);
        gpu.paint_texture(imported_texture, Corners::default(), 1.0, false);
        #[cfg(debug_assertions)]
        if let (Some(timing), Some(paint_started)) = (timing.as_mut(), paint_started) {
            timing.finish_paint_texture(paint_started);
        }
        #[cfg(debug_assertions)]
        if let Some(timing) = timing.as_mut() {
            timing.mark_success();
        }
        Ok(())
    }
}

fn create_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    topology: wgpu::PrimitiveTopology,
    label: &'static str,
    depth_compare: wgpu::CompareFunction,
    depth_write_enabled: bool,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vs"),
            compilation_options: Default::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<Vertex>() as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x4, 2 => Float32x2],
            })],
        },
        primitive: wgpu::PrimitiveState {
            topology,
            cull_mode: None,
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(depth_write_enabled),
            depth_compare: Some(depth_compare),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: Default::default(),
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some("fs"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: COLOR_FORMAT,
                blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

#[cfg(test)]
fn route_vertices(geometry: &ProjectGeometry, selected: DischargeRoleId) -> Result<Vec<Vertex>> {
    route_vertices_with_selected_point(geometry, selected, None, 1.0)
}

#[cfg(test)]
fn route_vertices_with_selected_point(
    geometry: &ProjectGeometry,
    selected: DischargeRoleId,
    selected_point_index: Option<usize>,
    scale_factor: f32,
) -> Result<Vec<Vertex>> {
    project_layout_vertices(
        Some(geometry),
        &[],
        selected,
        selected_point_index,
        scale_factor,
    )
}

fn project_layout_vertices(
    geometry: Option<&ProjectGeometry>,
    terminal_locations: &[TerminalLocation],
    selected: DischargeRoleId,
    selected_point_index: Option<usize>,
    scale_factor: f32,
) -> Result<Vec<Vertex>> {
    let Some(display) = project_display_geometry(geometry, terminal_locations)? else {
        return Ok(Vec::new());
    };
    let segment_count = display
        .outbound
        .iter()
        .chain(display.return_conductor.iter())
        .try_fold(0_usize, |count, route| {
            count.checked_add(route.points.len().saturating_sub(1))
        })
        .context("project route segment count overflowed usize")?;
    let mut vertices = Vec::with_capacity(
        segment_count
            .saturating_mul(2)
            .saturating_add(terminal_locations.len() * TERMINAL_LOCATION_MARKER_VERTEX_COUNT),
    );
    let mut routes = display
        .outbound
        .iter()
        .chain(display.return_conductor.iter())
        .collect::<Vec<_>>();
    // When routes coincide in depth, drawing the selected role last preserves
    // its highlight through the depth-tested line pass.
    routes.sort_by_key(|route| route.role == selected);
    for route in routes {
        let tint = route_color(route.role, selected);
        for segment in route.points.windows(2) {
            vertices.extend([vertex(segment[0], tint), vertex(segment[1], tint)]);
        }
    }
    for (index, location) in display.terminal_locations.iter().enumerate() {
        let coordinates = point_coordinates(location.source_point);
        let same_position_rank = display.terminal_locations[..index]
            .iter()
            .filter(|previous| point_coordinates(previous.source_point) == coordinates)
            .count();
        vertices.extend(terminal_location_marker_vertices(
            location.point,
            location.terminal_id,
            same_position_rank,
            scale_factor,
        ));
    }
    if let Some(point_index) = selected_point_index {
        if let Some(route) = display.route(selected) {
            if let Some(center) = route.points.get(point_index).copied() {
                vertices.extend(selected_vertex_marker_vertices(center, scale_factor));
            }
        }
    }
    anyhow::ensure!(
        vertices.len() <= VERTEX_CAPACITY,
        "route scene plus selected marker exceeds the {}-vertex buffer capacity",
        VERTEX_CAPACITY
    );
    Ok(vertices)
}

/// Emits a screen-sized location symbol. Every vertex keeps the authored
/// center point; only the pixel offsets change, so this adds no scene radius.
fn terminal_location_marker_vertices(
    center: Vec3,
    terminal_id: ComponentTerminalId,
    stack_index: usize,
    scale_factor: f32,
) -> [Vertex; TERMINAL_LOCATION_MARKER_VERTEX_COUNT] {
    let radius = TERMINAL_LOCATION_MARKER_RADIUS_LOGICAL_PX * scale_factor
        + stack_index as f32 * 2.5 * scale_factor;
    let diamond = |radius: f32, tint: [f32; 4]| -> [Vertex; 8] {
        let points = [[0.0, -radius], [radius, 0.0], [0.0, radius], [-radius, 0.0]];
        std::array::from_fn(|vertex_index| {
            let edge = vertex_index / 2;
            let point_index = if vertex_index % 2 == 0 {
                edge
            } else {
                (edge + 1) % points.len()
            };
            marker_vertex(center, tint, points[point_index])
        })
    };
    let tint = match terminal_id {
        ComponentTerminalId::BatteryPositive => color(0xff6878),
        ComponentTerminalId::BatteryNegative => color(0x70b7ff),
        ComponentTerminalId::LoadA => color(0x7fe0ae),
        ComponentTerminalId::LoadB => color(0xf0b96a),
    };
    let outer = diamond(radius * 1.35, color(0x0d1118));
    let inner = diamond(radius, tint);
    std::array::from_fn(|index| {
        if index < outer.len() {
            outer[index]
        } else {
            inner[index - outer.len()]
        }
    })
}

fn selected_vertex_marker_vertices(
    center: Vec3,
    scale_factor: f32,
) -> [Vertex; SELECTED_MARKER_VERTEX_COUNT] {
    let radius = SELECTED_MARKER_RADIUS_LOGICAL_PX * scale_factor;

    let diamond = |radius: f32, tint: [f32; 4]| -> [Vertex; 8] {
        let points = [[0.0, -radius], [radius, 0.0], [0.0, radius], [-radius, 0.0]];
        std::array::from_fn(|vertex_index| {
            let edge = vertex_index / 2;
            let point_index = if vertex_index % 2 == 0 {
                edge
            } else {
                (edge + 1) % points.len()
            };
            marker_vertex(center, tint, points[point_index])
        })
    };
    let outer = diamond(radius * 1.45, color(0x0d1118));
    let inner = diamond(radius, color(0xf3c969));
    std::array::from_fn::<_, SELECTED_MARKER_VERTEX_COUNT, _>(|index| {
        if index < outer.len() {
            outer[index]
        } else {
            inner[index - outer.len()]
        }
    })
}

fn validate_route_segment_capacity(segment_count: usize) -> Result<()> {
    anyhow::ensure!(
        segment_count <= ROUTE_VERTEX_CAPACITY / 2,
        "route scene exceeds the {}-vertex buffer capacity",
        ROUTE_VERTEX_CAPACITY
    );
    Ok(())
}

fn create_depth(device: &wgpu::Device, size: (u32, u32)) -> (wgpu::Texture, wgpu::TextureView) {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("electrocad-3d-depth"),
        size: wgpu::Extent3d {
            width: size.0,
            height: size.1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: DEPTH_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    (texture, view)
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct DisplayBounds {
    min: Vec3,
    max: Vec3,
}

impl DisplayBounds {
    fn radius(self) -> f32 {
        (self.max - self.min).length() * 0.5
    }
}

#[derive(Clone, Debug, PartialEq)]
struct DisplayRoute {
    role: DischargeRoleId,
    points: Vec<Vec3>,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg(test)]
struct RouteDisplayGeometry {
    outbound: DisplayRoute,
    return_conductor: DisplayRoute,
    bounds: DisplayBounds,
    source_origin_m: [f64; 3],
    /// The source SI distance represented by one unit in the shared normalized
    /// display frame. Retained separately so overlays can report metric scale.
    meters_per_display_unit: f64,
}

#[derive(Clone, Debug, PartialEq)]
struct DisplayTerminalLocation {
    terminal_id: ComponentTerminalId,
    source_point: Point3,
    point: Vec3,
}

#[derive(Clone, Debug, PartialEq)]
struct ProjectDisplayGeometry {
    outbound: Option<DisplayRoute>,
    return_conductor: Option<DisplayRoute>,
    terminal_locations: Vec<DisplayTerminalLocation>,
    bounds: DisplayBounds,
    source_origin_m: [f64; 3],
    meters_per_display_unit: f64,
    degenerate_anchor_only: bool,
}

impl ProjectDisplayGeometry {
    fn route(&self, role: DischargeRoleId) -> Option<&DisplayRoute> {
        match role {
            DischargeRoleId::OutboundConductor => self.outbound.as_ref(),
            DischargeRoleId::ReturnConductor => self.return_conductor.as_ref(),
            DischargeRoleId::Battery | DischargeRoleId::ResistiveLoad => None,
        }
    }
}

/// Converts optional project routes and explicit terminal anchors into one
/// local display frame. Source coordinates remain f64 SI and are never edited.
fn project_display_geometry(
    geometry: Option<&ProjectGeometry>,
    terminal_locations: &[TerminalLocation],
) -> Result<Option<ProjectDisplayGeometry>> {
    let routes = geometry.map(|geometry| {
        [
            (DischargeRoleId::OutboundConductor, geometry.outbound()),
            (
                DischargeRoleId::ReturnConductor,
                geometry.return_conductor(),
            ),
        ]
    });
    if let Some(routes) = routes {
        let segment_count = routes
            .iter()
            .try_fold(0_usize, |count, (_, route)| {
                count.checked_add(route.segment_count())
            })
            .context("route segment count overflowed usize")?;
        validate_route_segment_capacity(segment_count)?;
    }

    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];
    let mut has_source_point = false;
    if let Some(routes) = routes {
        for (_, route) in routes {
            for point in route.points() {
                has_source_point = true;
                let coordinates = point_coordinates(*point);
                for axis in 0..3 {
                    min[axis] = min[axis].min(coordinates[axis]);
                    max[axis] = max[axis].max(coordinates[axis]);
                }
            }
        }
    }
    for location in terminal_locations {
        let point = location.position();
        has_source_point = true;
        let coordinates = point_coordinates(point);
        for axis in 0..3 {
            min[axis] = min[axis].min(coordinates[axis]);
            max[axis] = max[axis].max(coordinates[axis]);
        }
    }
    if !has_source_point {
        return Ok(None);
    }

    let mut extent = 0.0_f64;
    for axis in 0..3 {
        let axis_extent = max[axis] - min[axis];
        anyhow::ensure!(
            axis_extent.is_finite(),
            "project bounds are not representable in f64"
        );
        extent = extent.max(axis_extent);
    }
    anyhow::ensure!(
        geometry.is_none() || extent > 0.0,
        "project routes have no displayable extent"
    );

    // A single/coincident anchor set has no geometric extent. This 1 m/unit
    // scale defines only a finite display transform; it does not add bounds.
    let degenerate_anchor_only = geometry.is_none() && extent == 0.0;
    let meters_per_display_unit = if extent > 0.0 { extent } else { 1.0 };
    // Halving before addition avoids overflow for two same-sign large values.
    let origin = std::array::from_fn::<_, 3, _>(|axis| min[axis] * 0.5 + max[axis] * 0.5);
    let normalize_point = |point: Point3, description: &dyn Fn() -> String| -> Result<Vec3> {
        let coordinates = point_coordinates(point);
        let normalized = std::array::from_fn::<_, 3, _>(|axis| {
            (coordinates[axis] - origin[axis]) / meters_per_display_unit
        });
        if !normalized.into_iter().all(f64::is_finite) {
            anyhow::bail!("{} cannot be normalized in f64", description());
        }
        let display = Vec3::new(
            normalized[0] as f32,
            normalized[1] as f32,
            normalized[2] as f32,
        );
        if !display.is_finite() {
            anyhow::bail!("{} is outside the f32 display range", description());
        }
        Ok(display)
    };
    let normalize_route = |role: DischargeRoleId, route: &Polyline3| -> Result<DisplayRoute> {
        let points = route
            .points()
            .iter()
            .enumerate()
            .map(|(point_index, point)| {
                normalize_point(*point, &|| format!("{role:?} route point {point_index}"))
            })
            .collect::<Result<Vec<_>>>()?;
        for (segment_index, pair) in points.windows(2).enumerate() {
            anyhow::ensure!(
                pair[0] != pair[1],
                "{role:?} route segment {segment_index} collapses in f32 display coordinates"
            );
        }
        Ok(DisplayRoute { role, points })
    };
    let (outbound, return_conductor) = if let Some(routes) = routes {
        (
            Some(normalize_route(routes[0].0, routes[0].1)?),
            Some(normalize_route(routes[1].0, routes[1].1)?),
        )
    } else {
        (None, None)
    };
    let terminal_locations = terminal_locations
        .iter()
        .map(|location| {
            Ok(DisplayTerminalLocation {
                terminal_id: location.terminal().terminal_id(),
                source_point: location.position(),
                point: normalize_point(location.position(), &|| {
                    format!("terminal {:?} location", location.terminal().terminal_id())
                })?,
            })
        })
        .collect::<Result<Vec<_>>>()?;

    for (index, location) in terminal_locations.iter().enumerate() {
        let source_coordinates = point_coordinates(location.source_point);
        for previous in &terminal_locations[..index] {
            if point_coordinates(previous.source_point) != source_coordinates {
                anyhow::ensure!(
                    previous.point != location.point,
                    "distinct terminal locations collapse to the same f32 display coordinate"
                );
            }
        }
        if let Some(routes) = routes {
            for (role, source_route) in routes {
                let display_route = match role {
                    DischargeRoleId::OutboundConductor => outbound.as_ref(),
                    DischargeRoleId::ReturnConductor => return_conductor.as_ref(),
                    DischargeRoleId::Battery | DischargeRoleId::ResistiveLoad => None,
                }
                .expect("the project display contains both saved routes");
                for (point_index, source_point) in source_route.points().iter().enumerate() {
                    if point_coordinates(*source_point) != source_coordinates {
                        anyhow::ensure!(
                            display_route.points[point_index] != location.point,
                            "terminal {:?} location collapses onto a distinct {role:?} route point in f32 display coordinates",
                            location.terminal_id
                        );
                    }
                }
            }
        }
    }

    let displayed_points = outbound
        .iter()
        .chain(return_conductor.iter())
        .flat_map(|route| route.points.iter().copied())
        .chain(terminal_locations.iter().map(|location| location.point))
        .collect::<Vec<_>>();
    let bounds = DisplayBounds {
        min: displayed_points
            .iter()
            .copied()
            .reduce(Vec3::min)
            .expect("project layout has at least one source point"),
        max: displayed_points
            .iter()
            .copied()
            .reduce(Vec3::max)
            .expect("project layout has at least one source point"),
    };
    Ok(Some(ProjectDisplayGeometry {
        outbound,
        return_conductor,
        terminal_locations,
        bounds,
        source_origin_m: origin,
        meters_per_display_unit,
        degenerate_anchor_only,
    }))
}

fn point_coordinates(point: Point3) -> [f64; 3] {
    [point.x().get(), point.y().get(), point.z().get()]
}

/// Compatibility helper for route-only consumers and references.
#[cfg(test)]
fn route_display_geometry(geometry: &ProjectGeometry) -> Result<RouteDisplayGeometry> {
    let display = project_display_geometry(Some(geometry), &[])?
        .context("project routes have no displayable geometry")?;
    Ok(RouteDisplayGeometry {
        outbound: display
            .outbound
            .expect("routed project has outbound geometry"),
        return_conductor: display
            .return_conductor
            .expect("routed project has return geometry"),
        bounds: display.bounds,
        source_origin_m: display.source_origin_m,
        meters_per_display_unit: display.meters_per_display_unit,
    })
}

/// Builds true-scale, eight-sided bare-metal envelopes in route order. The
/// retained centerlines remain the interaction and measurement authority. If
/// the display radius cannot survive f32 vertex placement, the route envelope
/// is omitted rather than thickened to an arbitrary pixel size.
#[cfg(test)]
pub(crate) fn prepare_route_envelope(
    geometry: &ProjectGeometry,
    diameters: Option<[Meters; 2]>,
    selected: DischargeRoleId,
) -> PreparedRouteEnvelope {
    prepare_route_envelope_with_locations(geometry, &[], diameters, selected)
}

pub(crate) fn prepare_route_envelope_with_locations(
    geometry: &ProjectGeometry,
    terminal_locations: &[TerminalLocation],
    diameters: Option<[Meters; 2]>,
    selected: DischargeRoleId,
) -> PreparedRouteEnvelope {
    let Some(diameters) = diameters else {
        return PreparedRouteEnvelope {
            vertices: Vec::new(),
            status: RouteEnvelopeStatus::WireDiameterUnavailable,
        };
    };
    let Ok(Some(display)) = project_display_geometry(Some(geometry), terminal_locations) else {
        return PreparedRouteEnvelope {
            vertices: Vec::new(),
            status: RouteEnvelopeStatus::UnrepresentableGeometry,
        };
    };
    let (Some(outbound), Some(return_conductor)) =
        (display.outbound.as_ref(), display.return_conductor.as_ref())
    else {
        return PreparedRouteEnvelope {
            vertices: Vec::new(),
            status: RouteEnvelopeStatus::UnrepresentableGeometry,
        };
    };
    let routes = [outbound, return_conductor];
    let segment_count = routes.iter().try_fold(0_usize, |count, route| {
        count.checked_add(route.points.len().saturating_sub(1))
    });
    let Some(segment_count) = segment_count else {
        return PreparedRouteEnvelope {
            vertices: Vec::new(),
            status: RouteEnvelopeStatus::SceneTooComplex,
        };
    };
    let Some(max_vertices) = segment_count
        .checked_mul(ROUTE_ENVELOPE_RADIAL_SIDES * 6)
        .and_then(|count| count.checked_add(routes.len() * ROUTE_ENVELOPE_RADIAL_SIDES * 6))
    else {
        return PreparedRouteEnvelope {
            vertices: Vec::new(),
            status: RouteEnvelopeStatus::SceneTooComplex,
        };
    };
    if segment_count > ROUTE_ENVELOPE_MAX_SEGMENTS || max_vertices > ROUTE_ENVELOPE_VERTEX_CAPACITY
    {
        return PreparedRouteEnvelope {
            vertices: Vec::new(),
            status: RouteEnvelopeStatus::SceneTooComplex,
        };
    }

    let mut vertices = Vec::with_capacity(max_vertices);
    let mut status = RouteEnvelopeStatus::Ready;
    for (route, diameter) in routes.into_iter().zip(diameters) {
        let Some(radius) = display_radius(diameter, display.meters_per_display_unit) else {
            // A bad or unrepresentable cross-section must not invalidate the
            // saved route or hide its centerline representation.
            status = RouteEnvelopeStatus::UnrepresentableGeometry;
            continue;
        };
        let tint = route_color(route.role, selected);
        if let Some(mut route_vertices) = polyline_envelope_vertices(&route.points, radius, tint) {
            if vertices.len().saturating_add(route_vertices.len()) > ROUTE_ENVELOPE_VERTEX_CAPACITY
            {
                // Preserve the centerline fallback when a mesh exceeds the
                // bounded viewport allocation.
                return PreparedRouteEnvelope {
                    vertices: Vec::new(),
                    status: RouteEnvelopeStatus::SceneTooComplex,
                };
            }
            vertices.append(&mut route_vertices);
        } else {
            status = RouteEnvelopeStatus::UnrepresentableGeometry;
        }
    }
    PreparedRouteEnvelope { vertices, status }
}

fn route_color(role: DischargeRoleId, selected: DischargeRoleId) -> [f32; 4] {
    if role == selected {
        color(ACCENT)
    } else {
        match role {
            DischargeRoleId::OutboundConductor => color(0x55b9ea),
            DischargeRoleId::ReturnConductor => color(0xf0a365),
            DischargeRoleId::Battery | DischargeRoleId::ResistiveLoad => {
                unreachable!("route conversion contains only conductor roles")
            }
        }
    }
}

fn display_radius(diameter: Meters, meters_per_display_unit: f64) -> Option<f32> {
    let diameter_m = diameter.get();
    if !diameter_m.is_finite()
        || diameter_m <= 0.0
        || !meters_per_display_unit.is_finite()
        || meters_per_display_unit <= 0.0
    {
        return None;
    }
    let radius_display_f64 = (diameter_m * 0.5) / meters_per_display_unit;
    if !radius_display_f64.is_finite() || radius_display_f64 <= 0.0 {
        return None;
    }
    let radius_display_f32 = radius_display_f64 as f32;
    (radius_display_f32.is_finite() && radius_display_f32 > 0.0).then_some(radius_display_f32)
}

fn polyline_envelope_vertices(points: &[Vec3], radius: f32, tint: [f32; 4]) -> Option<Vec<Vertex>> {
    if points.len() < 2 || !radius.is_finite() || radius <= 0.0 {
        return None;
    }
    if !points.iter().all(|point| point.is_finite()) {
        return None;
    }

    let mut tangents = Vec::with_capacity(points.len());
    for point_index in 0..points.len() {
        let tangent = if point_index == 0 {
            (points[1] - points[0]).try_normalize()?
        } else if point_index + 1 == points.len() {
            (points[point_index] - points[point_index - 1]).try_normalize()?
        } else {
            let incoming = (points[point_index] - points[point_index - 1]).try_normalize()?;
            let outgoing = (points[point_index + 1] - points[point_index]).try_normalize()?;
            // A 180-degree reversal has no unique bisector frame. Leave that
            // route as a centerline instead of creating a folded surface.
            (incoming + outgoing).try_normalize()?
        };
        tangents.push(tangent);
    }

    let mut frames = Vec::with_capacity(points.len());
    let mut previous_tangent: Option<Vec3> = None;
    let mut previous_u: Option<Vec3> = None;
    for tangent in tangents {
        let u = if let (Some(previous_tangent), Some(previous_u)) = (previous_tangent, previous_u) {
            let dot = previous_tangent.dot(tangent).clamp(-1.0, 1.0);
            if dot <= -1.0 + 16.0 * f32::EPSILON {
                return None;
            }
            let axis = previous_tangent.cross(tangent);
            let transported = if axis.length_squared() > f32::EPSILON * f32::EPSILON {
                let axis_length = axis.length();
                let angle = axis_length.atan2(dot);
                Quat::from_axis_angle(axis / axis_length, angle) * previous_u
            } else {
                previous_u
            };
            (transported - tangent * transported.dot(tangent)).try_normalize()?
        } else {
            let reference =
                if tangent.x.abs() <= tangent.y.abs() && tangent.x.abs() <= tangent.z.abs() {
                    Vec3::X
                } else if tangent.y.abs() <= tangent.z.abs() {
                    Vec3::Y
                } else {
                    Vec3::Z
                };
            tangent.cross(reference).try_normalize()?
        };
        let v = tangent.cross(u).try_normalize()?;
        frames.push((u, v));
        previous_tangent = Some(tangent);
        previous_u = Some(u);
    }

    let mut rings = Vec::with_capacity(points.len());
    for (center, (u, v)) in points.iter().copied().zip(frames) {
        let mut ring = Vec::with_capacity(ROUTE_ENVELOPE_RADIAL_SIDES);
        for side in 0..ROUTE_ENVELOPE_RADIAL_SIDES {
            let angle = std::f32::consts::TAU * side as f32 / ROUTE_ENVELOPE_RADIAL_SIDES as f32;
            let offset = (u * angle.cos() + v * angle.sin()) * radius;
            let position = center + offset;
            let represented_radius = stable_distance(center, position);
            if !position.is_finite()
                || position == center
                || !represented_radius.is_finite()
                || represented_radius <= 0.0
                || (represented_radius - radius).abs() > radius * 0.05
            {
                // Detect offsets erased or badly distorted by f32 addition at
                // this route's normalized coordinate scale.
                return None;
            }
            ring.push(position);
        }
        rings.push(ring);
    }

    let segment_count = points.len() - 1;
    let capacity = segment_count
        .checked_mul(ROUTE_ENVELOPE_RADIAL_SIDES * 6)?
        .checked_add(ROUTE_ENVELOPE_RADIAL_SIDES * 6)?;
    let mut vertices = Vec::with_capacity(capacity);
    for rings_pair in rings.windows(2) {
        let [start, end] = rings_pair else {
            unreachable!("ring windows contain two entries")
        };
        for side in 0..ROUTE_ENVELOPE_RADIAL_SIDES {
            let next = (side + 1) % ROUTE_ENVELOPE_RADIAL_SIDES;
            let a = start[side];
            let b = start[next];
            let c = end[next];
            let d = end[side];
            triangle(&mut vertices, a, b, c, tint);
            triangle(&mut vertices, a, c, d, tint);
        }
    }
    for side in 0..ROUTE_ENVELOPE_RADIAL_SIDES {
        let next = (side + 1) % ROUTE_ENVELOPE_RADIAL_SIDES;
        triangle(
            &mut vertices,
            points[0],
            rings[0][next],
            rings[0][side],
            tint,
        );
        let end = points.len() - 1;
        triangle(
            &mut vertices,
            points[end],
            rings[end][side],
            rings[end][next],
            tint,
        );
    }
    Some(vertices)
}

/// Converts a sampled SI probe and magnetic field into a view-only routed-scene
/// glyph. Both inputs stay f64 through translation and normalization; f32 is
/// used only after representability checks. The observation must lie inside the
/// routed bounds and the whole fixed-length glyph must project into the current
/// camera frustum. This function never changes camera state.
#[cfg(test)]
pub(crate) fn magnetic_probe_glyph(
    geometry: &ProjectGeometry,
    coordinates_m: [f64; 3],
    field_t: [f64; 3],
    camera: CameraState,
    canvas: CanvasBounds,
) -> Result<MagneticProbeGlyph, MagneticProbeGlyphError> {
    magnetic_probe_glyph_in_layout(geometry, &[], coordinates_m, field_t, camera, canvas)
}

pub(crate) fn magnetic_probe_glyph_in_layout(
    geometry: &ProjectGeometry,
    terminal_locations: &[TerminalLocation],
    coordinates_m: [f64; 3],
    field_t: [f64; 3],
    camera: CameraState,
    canvas: CanvasBounds,
) -> Result<MagneticProbeGlyph, MagneticProbeGlyphError> {
    let display = project_display_geometry(Some(geometry), terminal_locations)
        .map_err(|_| MagneticProbeGlyphError::InvalidGeometry)?
        .ok_or(MagneticProbeGlyphError::InvalidGeometry)?;
    if !coordinates_m.into_iter().all(f64::is_finite) {
        return Err(MagneticProbeGlyphError::InvalidProbe);
    }
    let extent = display.meters_per_display_unit;
    let normalized = std::array::from_fn::<_, 3, _>(|axis| {
        (coordinates_m[axis] - display.source_origin_m[axis]) / extent
    });
    if !normalized.into_iter().all(f64::is_finite) {
        return Err(MagneticProbeGlyphError::InvalidProbe);
    }
    if normalized
        .into_iter()
        .any(|coordinate| coordinate.abs() > f64::from(f32::MAX))
    {
        return Err(MagneticProbeGlyphError::InvalidProbe);
    }
    let point = Vec3::new(
        normalized[0] as f32,
        normalized[1] as f32,
        normalized[2] as f32,
    );
    if !point.is_finite() {
        return Err(MagneticProbeGlyphError::InvalidProbe);
    }
    if point.x < display.bounds.min.x
        || point.x > display.bounds.max.x
        || point.y < display.bounds.min.y
        || point.y > display.bounds.max.y
        || point.z < display.bounds.min.z
        || point.z > display.bounds.max.z
    {
        return Err(MagneticProbeGlyphError::OutsideFraming);
    }

    if !field_t.into_iter().all(f64::is_finite) {
        return Err(MagneticProbeGlyphError::InvalidField);
    }
    let magnitude = field_t[0].hypot(field_t[1]).hypot(field_t[2]);
    if !magnitude.is_finite() {
        return Err(MagneticProbeGlyphError::InvalidField);
    }
    if magnitude == 0.0 {
        return Err(MagneticProbeGlyphError::ZeroField);
    }
    let direction_f64 = field_t.map(|component| component / magnitude);
    if !direction_f64.into_iter().all(f64::is_finite) {
        return Err(MagneticProbeGlyphError::InvalidField);
    }
    let direction = Vec3::new(
        direction_f64[0] as f32,
        direction_f64[1] as f32,
        direction_f64[2] as f32,
    );
    if !direction.is_finite() || direction.length_squared() <= 0.0 {
        return Err(MagneticProbeGlyphError::InvalidField);
    }
    let glyph = MagneticProbeGlyph { point, direction };
    if !glyph_fits_camera(glyph, camera, canvas) {
        return Err(MagneticProbeGlyphError::OutsideFraming);
    }
    Ok(glyph)
}

fn glyph_arrow_points(glyph: MagneticProbeGlyph) -> [Vec3; MAGNETIC_PROBE_ARROW_VERTEX_COUNT] {
    let direction = glyph.direction.normalize();
    let length = MAGNETIC_PROBE_ARROW_LENGTH_DISPLAY_UNITS;
    let tip = glyph.point + direction * length;
    let reference =
        if direction.x.abs() <= direction.y.abs() && direction.x.abs() <= direction.z.abs() {
            Vec3::X
        } else if direction.y.abs() <= direction.z.abs() {
            Vec3::Y
        } else {
            Vec3::Z
        };
    let side = direction.cross(reference).normalize();
    let head_length = length * MAGNETIC_PROBE_ARROW_HEAD_LENGTH_FRACTION;
    let head_half_width = length * MAGNETIC_PROBE_ARROW_HEAD_HALF_WIDTH_FRACTION;
    let base = tip - direction * head_length;
    [
        glyph.point,
        tip,
        tip,
        base + side * head_half_width,
        tip,
        base - side * head_half_width,
    ]
}

fn glyph_fits_camera(glyph: MagneticProbeGlyph, camera: CameraState, canvas: CanvasBounds) -> bool {
    if ![canvas.width, canvas.height]
        .into_iter()
        .all(f32::is_finite)
        || canvas.width <= 0.0
        || canvas.height <= 0.0
    {
        return false;
    }
    let view_projection = camera.view_projection(canvas.width / canvas.height);
    glyph_arrow_points(glyph).into_iter().all(|point| {
        let clip = view_projection * point.extend(1.0);
        clip.is_finite()
            && clip.w > f32::EPSILON
            && clip.x >= -clip.w
            && clip.x <= clip.w
            && clip.y >= -clip.w
            && clip.y <= clip.w
            && clip.z >= 0.0
            && clip.z <= clip.w
    })
}

fn magnetic_probe_glyph_vertices(
    glyph: MagneticProbeGlyph,
    scale_factor: f32,
) -> [Vertex; MAGNETIC_PROBE_GLYPH_VERTEX_COUNT] {
    let points = glyph_arrow_points(glyph);
    let arrow = points.map(|point| vertex(point, color(MAGNETIC_PROBE_ARROW_COLOR)));
    let radius = MAGNETIC_PROBE_MARKER_RADIUS_LOGICAL_PX * scale_factor;
    let diamond =
        |radius: f32, tint: [f32; 4]| -> [Vertex; MAGNETIC_PROBE_MARKER_VERTEX_COUNT / 2] {
            let points = [[0.0, -radius], [radius, 0.0], [0.0, radius], [-radius, 0.0]];
            std::array::from_fn(|vertex_index| {
                let edge = vertex_index / 2;
                let point_index = if vertex_index % 2 == 0 {
                    edge
                } else {
                    (edge + 1) % points.len()
                };
                marker_vertex(glyph.point, tint, points[point_index])
            })
        };
    let outer = diamond(radius * 1.45, color(0x0d1118));
    let inner = diamond(radius, color(MAGNETIC_PROBE_MARKER_COLOR));
    let mut vertices = [Vertex::zeroed(); MAGNETIC_PROBE_GLYPH_VERTEX_COUNT];
    vertices[..MAGNETIC_PROBE_ARROW_VERTEX_COUNT].copy_from_slice(&arrow);
    vertices[MAGNETIC_PROBE_ARROW_VERTEX_COUNT..MAGNETIC_PROBE_ARROW_VERTEX_COUNT + outer.len()]
        .copy_from_slice(&outer);
    vertices[MAGNETIC_PROBE_ARROW_VERTEX_COUNT + outer.len()..].copy_from_slice(&inner);
    vertices
}

fn nice_scale_length(target_meters: f64, logical_pixels_per_meter: f64) -> Option<f64> {
    if !target_meters.is_finite()
        || target_meters <= 0.0
        || !logical_pixels_per_meter.is_finite()
        || logical_pixels_per_meter <= 0.0
    {
        return None;
    }

    let exponent = target_meters.log10().floor();
    if !exponent.is_finite() {
        return None;
    }

    let base_exponent = exponent.clamp(-320.0, 308.0) as i32;
    let mut candidates = Vec::new();
    for exponent in (base_exponent - 2)..=(base_exponent + 2) {
        let decade = 10_f64.powi(exponent);
        if !decade.is_finite() || decade <= 0.0 {
            continue;
        }
        for multiplier in [1.0, 2.0, 5.0] {
            let length = multiplier * decade;
            let width = length * logical_pixels_per_meter;
            if length.is_finite() && length > 0.0 && width.is_finite() && width > 0.0 {
                candidates.push((length, width));
            }
        }
    }

    candidates
        .iter()
        .filter(|(_, width)| {
            *width >= METRIC_SCALE_MIN_LOGICAL_PX && *width <= METRIC_SCALE_MAX_LOGICAL_PX
        })
        .min_by(|(_, left), (_, right)| {
            (left - METRIC_SCALE_TARGET_LOGICAL_PX)
                .abs()
                .total_cmp(&(right - METRIC_SCALE_TARGET_LOGICAL_PX).abs())
        })
        .or_else(|| {
            candidates.iter().min_by(|(_, left), (_, right)| {
                (left - METRIC_SCALE_TARGET_LOGICAL_PX)
                    .abs()
                    .total_cmp(&(right - METRIC_SCALE_TARGET_LOGICAL_PX).abs())
            })
        })
        .map(|(length, _)| *length)
}

fn scene(selected: DischargeRoleId) -> IllustrativeScene {
    let mut vertices = Vec::with_capacity(3_000);
    let mut pickable_meshes = Vec::with_capacity(4);

    let grid = color(0x243442);
    for index in -8..=8 {
        let coordinate = index as f32 * 0.5;
        emit_box(
            &mut vertices,
            Vec3::new(coordinate, 0.015, 0.0),
            Vec3::new(0.005, 0.004, 8.0),
            grid,
        );
        emit_box(
            &mut vertices,
            Vec3::new(0.0, 0.015, coordinate),
            Vec3::new(8.0, 0.004, 0.005),
            grid,
        );
    }

    // Orientation axes are view cues only; they do not define a physical scale.
    emit_box(
        &mut vertices,
        Vec3::new(0.0, 0.03, 0.0),
        Vec3::new(0.50, 0.012, 0.012),
        color(0x82494b),
    );
    emit_box(
        &mut vertices,
        Vec3::new(0.0, 0.53, 0.0),
        Vec3::new(0.012, 0.50, 0.012),
        color(0x477c66),
    );
    emit_box(
        &mut vertices,
        Vec3::new(0.0, 0.03, 0.0),
        Vec3::new(0.012, 0.012, 0.50),
        color(0x426d92),
    );

    let battery_body = if selected == DischargeRoleId::Battery {
        color(ACCENT)
    } else {
        color(0x495a69)
    };
    let terminal_color = if selected == DischargeRoleId::Battery {
        color(ACCENT)
    } else {
        color(0xf3c969)
    };
    append_pickable_mesh(
        &mut vertices,
        &mut pickable_meshes,
        DischargeRoleId::Battery,
        |vertices| {
            emit_box(
                vertices,
                Vec3::new(-2.2, 0.43, 0.0),
                Vec3::new(0.50, 0.40, 0.48),
                battery_body,
            );
            emit_cylinder(
                vertices,
                Vec3::new(-2.2, 0.82, -0.20),
                Vec3::new(-2.2, 1.00, -0.20),
                0.09,
                terminal_color,
            );
            emit_cylinder(
                vertices,
                Vec3::new(-2.2, 0.82, 0.20),
                Vec3::new(-2.2, 1.00, 0.20),
                0.09,
                terminal_color,
            );
        },
    );

    let outbound = if selected == DischargeRoleId::OutboundConductor {
        color(ACCENT)
    } else {
        color(0x55b9ea)
    };
    append_pickable_mesh(
        &mut vertices,
        &mut pickable_meshes,
        DischargeRoleId::OutboundConductor,
        |vertices| {
            emit_route(
                vertices,
                &[
                    Vec3::new(-2.2, 1.00, -0.20),
                    Vec3::new(-2.2, 1.00, -1.40),
                    Vec3::new(1.8, 1.00, -1.40),
                    Vec3::new(1.8, 1.00, -0.28),
                ],
                0.052,
                outbound,
            );
        },
    );

    let load = if selected == DischargeRoleId::ResistiveLoad {
        color(ACCENT)
    } else {
        color(0xa895ee)
    };
    append_pickable_mesh(
        &mut vertices,
        &mut pickable_meshes,
        DischargeRoleId::ResistiveLoad,
        |vertices| {
            emit_cylinder(
                vertices,
                Vec3::new(1.8, 1.00, -0.28),
                Vec3::new(1.8, 1.00, 0.28),
                0.14,
                load,
            );
            emit_cylinder(
                vertices,
                Vec3::new(1.8, 1.00, -0.38),
                Vec3::new(1.8, 1.00, -0.28),
                0.065,
                load,
            );
            emit_cylinder(
                vertices,
                Vec3::new(1.8, 1.00, 0.28),
                Vec3::new(1.8, 1.00, 0.38),
                0.065,
                load,
            );
        },
    );

    let return_wire = if selected == DischargeRoleId::ReturnConductor {
        color(ACCENT)
    } else {
        color(0xf0a365)
    };
    append_pickable_mesh(
        &mut vertices,
        &mut pickable_meshes,
        DischargeRoleId::ReturnConductor,
        |vertices| {
            emit_route(
                vertices,
                &[
                    Vec3::new(1.8, 1.00, 0.38),
                    Vec3::new(1.8, 1.00, 1.40),
                    Vec3::new(-2.2, 1.00, 1.40),
                    Vec3::new(-2.2, 1.00, 0.20),
                ],
                0.052,
                return_wire,
            );
        },
    );

    // Small terminal marks visually distinguish the two sides of the load.
    emit_box(
        &mut vertices,
        Vec3::new(1.8, 1.15, -0.32),
        Vec3::new(0.08, 0.012, 0.012),
        color(0xc5d5e5),
    );
    emit_box(
        &mut vertices,
        Vec3::new(1.8, 1.15, 0.32),
        Vec3::new(0.08, 0.012, 0.012),
        color(0xc5d5e5),
    );

    IllustrativeScene {
        vertices,
        pickable_meshes,
    }
}

/// Returns the nearest role hit by a click expressed in GPUI window-logical
/// pixels. Pick triangles are the same scene-space vertices sent to wgpu.
pub fn pick_role_at_window_point(
    camera: CameraState,
    bounds: CanvasBounds,
    window_x: f32,
    window_y: f32,
    selected: DischargeRoleId,
) -> Option<DischargeRoleId> {
    let (local_x, local_y) = bounds.local_point(window_x, window_y)?;
    let ray = camera.ray_for_pixel(local_x, local_y, bounds.width, bounds.height)?;
    scene(selected).pick(ray)
}

/// Picks only a visible outbound or return centerline from the V2 route scene.
/// The screen-space allowance accommodates a one-pixel line on high-DPI and
/// compact canvases; it does not add conductor thickness to the model.
#[cfg(test)]
pub fn pick_route_role_at_window_point(
    camera: CameraState,
    bounds: CanvasBounds,
    window_x: f32,
    window_y: f32,
    geometry: &ProjectGeometry,
    selected: DischargeRoleId,
) -> Option<DischargeRoleId> {
    pick_route_role_at_window_point_in_layout(
        camera,
        bounds,
        window_x,
        window_y,
        geometry,
        &[],
        selected,
    )
}

#[cfg(test)]
pub(crate) fn pick_route_role_at_window_point_in_layout(
    camera: CameraState,
    bounds: CanvasBounds,
    window_x: f32,
    window_y: f32,
    geometry: &ProjectGeometry,
    terminal_locations: &[TerminalLocation],
    selected: DischargeRoleId,
) -> Option<DischargeRoleId> {
    let (local_x, local_y) = bounds.local_point(window_x, window_y)?;
    let display = project_display_geometry(Some(geometry), terminal_locations).ok()??;
    let view_projection = camera.view_projection(bounds.width / bounds.height);
    pick_route_role_at_local_point(
        view_projection,
        bounds,
        (local_x, local_y),
        &display,
        selected,
    )
}

/// A pick result from the project-space viewport. Terminal IDs remain the
/// authored project IDs; a marker pick never writes a position or estimates a
/// contact size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ViewportPick {
    Role(DischargeRoleId),
    Terminal(ComponentTerminalId),
}

/// Picks a rendered terminal point symbol before the route centerlines beneath
/// it. Both hit tests use the same logical canvas coordinates as pointer input.
pub(crate) fn pick_viewport_target_at_window_point_in_layout(
    camera: CameraState,
    bounds: CanvasBounds,
    window_x: f32,
    window_y: f32,
    geometry: Option<&ProjectGeometry>,
    terminal_locations: &[TerminalLocation],
    selected: DischargeRoleId,
) -> Option<ViewportPick> {
    let (local_x, local_y) = bounds.local_point(window_x, window_y)?;
    let display = project_display_geometry(geometry, terminal_locations).ok()??;
    let view_projection = camera.view_projection(bounds.width / bounds.height);
    if let Some(terminal_id) =
        pick_terminal_location_at_local_point(view_projection, bounds, (local_x, local_y), &display)
    {
        return Some(ViewportPick::Terminal(terminal_id));
    }
    geometry.and_then(|_| {
        pick_route_role_at_local_point(
            view_projection,
            bounds,
            (local_x, local_y),
            &display,
            selected,
        )
        .map(ViewportPick::Role)
    })
}

/// Returns the rendered authored terminal marker centers in canvas-local
/// logical pixels. The Workbench uses these exact projected centers to keep
/// view-only status overlays clear of the dimensionless point symbols.
pub(crate) fn terminal_marker_centers_in_layout(
    camera: CameraState,
    bounds: CanvasBounds,
    geometry: Option<&ProjectGeometry>,
    terminal_locations: &[TerminalLocation],
    edge_margin_logical_px: f32,
) -> Vec<(ComponentTerminalId, f32, f32)> {
    if !bounds.width.is_finite()
        || !bounds.height.is_finite()
        || bounds.width <= 0.0
        || bounds.height <= 0.0
        || !edge_margin_logical_px.is_finite()
        || edge_margin_logical_px < 0.0
    {
        return Vec::new();
    }
    let edge_query_extent =
        TERMINAL_LOCATION_MARKER_MAX_OUTER_EXTENT_LOGICAL_PX + edge_margin_logical_px;
    let Ok(Some(display)) = project_display_geometry(geometry, terminal_locations) else {
        return Vec::new();
    };
    let view_projection = camera.view_projection(bounds.width / bounds.height);
    display
        .terminal_locations
        .into_iter()
        .filter_map(|location| {
            let center = project_point_to_canvas(
                view_projection,
                location.point,
                bounds.width,
                bounds.height,
            )?;
            (center.0 >= -edge_query_extent
                && center.0 < bounds.width + edge_query_extent
                && center.1 >= -edge_query_extent
                && center.1 < bounds.height + edge_query_extent)
                .then_some((location.terminal_id, center.0, center.1))
        })
        .collect()
}

fn pick_route_role_at_local_point(
    view_projection: Mat4,
    bounds: CanvasBounds,
    point: (f32, f32),
    display: &ProjectDisplayGeometry,
    selected: DischargeRoleId,
) -> Option<DischargeRoleId> {
    let mut best: Option<(bool, f32, f32, bool, DischargeRoleId)> = None;
    for route in [
        display.outbound.as_ref()?,
        display.return_conductor.as_ref()?,
    ] {
        for segment in route.points.windows(2) {
            let Some((a, b)) = project_segment_to_canvas(
                view_projection,
                segment[0],
                segment[1],
                bounds.width,
                bounds.height,
            ) else {
                continue;
            };
            let (distance, depth) = point_segment_distance_and_depth(point, a, b);
            if distance > ROUTE_PICK_TOLERANCE_PX {
                continue;
            }
            let directly_visible = distance <= 1.5;
            let candidate = (
                directly_visible,
                distance,
                depth,
                route.role == selected,
                route.role,
            );
            let replace = best.is_none_or(|current| {
                if candidate.0 != current.0 {
                    candidate.0
                } else {
                    let (candidate_primary, candidate_secondary) = if candidate.0 {
                        (candidate.2, candidate.1)
                    } else {
                        (candidate.1, candidate.2)
                    };
                    let (current_primary, current_secondary) = if current.0 {
                        (current.2, current.1)
                    } else {
                        (current.1, current.2)
                    };
                    candidate_primary < current_primary
                        || (candidate_primary == current_primary
                            && (candidate.3 && !current.3
                                || (candidate.3 == current.3
                                    && candidate_secondary < current_secondary)))
                }
            });
            if replace {
                best = Some(candidate);
            }
        }
    }
    best.map(|(_, _, _, _, role)| role)
}

fn pick_terminal_location_at_local_point(
    view_projection: Mat4,
    bounds: CanvasBounds,
    point: (f32, f32),
    display: &ProjectDisplayGeometry,
) -> Option<ComponentTerminalId> {
    let mut best: Option<(f32, usize, ComponentTerminalId)> = None;
    for (index, location) in display.terminal_locations.iter().enumerate() {
        let Some(center) =
            project_point_to_canvas(view_projection, location.point, bounds.width, bounds.height)
        else {
            continue;
        };
        let distance = (point.0 - center.0).hypot(point.1 - center.1);
        let coordinates = point_coordinates(location.source_point);
        let stack_index = display.terminal_locations[..index]
            .iter()
            .filter(|previous| point_coordinates(previous.source_point) == coordinates)
            .count();
        // The rendered diamond has a 1.35× outer outline and same-position
        // symbols expand in list order. The additional allowance is a
        // logical-pixel interaction tolerance, not a physical terminal size.
        let hit_radius = TERMINAL_LOCATION_MARKER_RADIUS_LOGICAL_PX * 1.35
            + stack_index as f32 * 2.5
            + TERMINAL_LOCATION_PICK_TOLERANCE_PX;
        if distance > hit_radius {
            continue;
        }
        let candidate = (distance, index, location.terminal_id);
        // Nearest projected center wins. Exact distance ties follow the last
        // rendered marker, matching the overlay's depth-independent pass.
        let replace = best.is_none_or(|current| {
            candidate.0 < current.0 || (candidate.0 == current.0 && candidate.1 > current.1)
        });
        if replace {
            best = Some(candidate);
        }
    }
    best.map(|(_, _, terminal_id)| terminal_id)
}

type ProjectedPoint = (f32, f32, f32);
type ProjectedSegment = (ProjectedPoint, ProjectedPoint);

/// Clips a world-space segment against the homogeneous WGPU clip volume before
/// projecting it. This keeps the visible portion pickable when one endpoint is
/// behind the eye or beyond a near/far plane.
fn project_segment_to_canvas(
    view_projection: Mat4,
    start: Vec3,
    end: Vec3,
    width: f32,
    height: f32,
) -> Option<ProjectedSegment> {
    let start_clip = view_projection * start.extend(1.0);
    let end_clip = view_projection * end.extend(1.0);
    if !start_clip.is_finite() || !end_clip.is_finite() {
        return None;
    }

    // WGPU's homogeneous clip inequalities: -w<=x<=w, -w<=y<=w, 0<=z<=w.
    let planes: [fn(Vec4) -> f32; 6] = [
        |p| p.x + p.w,
        |p| p.w - p.x,
        |p| p.y + p.w,
        |p| p.w - p.y,
        |p| p.z,
        |p| p.w - p.z,
    ];
    let mut t_enter = 0.0_f32;
    let mut t_exit = 1.0_f32;
    for plane in planes {
        let start_distance = plane(start_clip);
        let end_distance = plane(end_clip);
        if start_distance < 0.0 && end_distance < 0.0 {
            return None;
        }
        if start_distance < 0.0 || end_distance < 0.0 {
            let crossing = start_distance / (start_distance - end_distance);
            if start_distance < 0.0 {
                t_enter = t_enter.max(crossing);
            } else {
                t_exit = t_exit.min(crossing);
            }
        }
    }
    if t_enter > t_exit {
        return None;
    }

    let start = start_clip.lerp(end_clip, t_enter);
    let end = start_clip.lerp(end_clip, t_exit);
    Some((
        project_clip_to_canvas(start, width, height)?,
        project_clip_to_canvas(end, width, height)?,
    ))
}

fn project_clip_to_canvas(clip: Vec4, width: f32, height: f32) -> Option<ProjectedPoint> {
    if !clip.is_finite() || clip.w <= f32::EPSILON {
        return None;
    }
    let ndc = clip.truncate() / clip.w;
    if !ndc.is_finite() || !(0.0..=1.0).contains(&ndc.z) {
        return None;
    }
    Some((
        (ndc.x + 1.0) * 0.5 * width,
        (1.0 - ndc.y) * 0.5 * height,
        ndc.z,
    ))
}

fn project_point_to_canvas(
    view_projection: Mat4,
    point: Vec3,
    width: f32,
    height: f32,
) -> Option<ProjectedPoint> {
    let clip = view_projection * point.extend(1.0);
    project_clip_to_canvas(clip, width, height)
}

fn point_segment_distance_and_depth(
    point: (f32, f32),
    start: (f32, f32, f32),
    end: (f32, f32, f32),
) -> (f32, f32) {
    let delta_x = end.0 - start.0;
    let delta_y = end.1 - start.1;
    let length_squared = delta_x * delta_x + delta_y * delta_y;
    let fraction = if length_squared <= f32::EPSILON {
        0.0
    } else {
        (((point.0 - start.0) * delta_x + (point.1 - start.1) * delta_y) / length_squared)
            .clamp(0.0, 1.0)
    };
    let nearest_x = start.0 + delta_x * fraction;
    let nearest_y = start.1 + delta_y * fraction;
    let depth = start.2 + (end.2 - start.2) * fraction;
    ((point.0 - nearest_x).hypot(point.1 - nearest_y), depth)
}

fn append_pickable_mesh(
    scene_vertices: &mut Vec<Vertex>,
    pickable_meshes: &mut Vec<PickableMesh>,
    role: DischargeRoleId,
    emit: impl FnOnce(&mut Vec<Vertex>),
) {
    let first_vertex = scene_vertices.len();
    emit(scene_vertices);
    let emitted = &scene_vertices[first_vertex..];
    debug_assert_eq!(emitted.len() % 3, 0);
    let triangles = emitted
        .chunks_exact(3)
        .map(|vertices| {
            [
                Vec3::from_array(vertices[0].position),
                Vec3::from_array(vertices[1].position),
                Vec3::from_array(vertices[2].position),
            ]
        })
        .collect();
    pickable_meshes.push(PickableMesh { role, triangles });
}

fn emit_route(vertices: &mut Vec<Vertex>, points: &[Vec3], radius: f32, tint: [f32; 4]) {
    for segment in points.windows(2) {
        emit_cylinder(vertices, segment[0], segment[1], radius, tint);
    }
}

fn emit_cylinder(vertices: &mut Vec<Vertex>, start: Vec3, end: Vec3, radius: f32, tint: [f32; 4]) {
    const SIDES: usize = 10;
    let axis = (end - start).normalize_or_zero();
    if axis.length_squared() < 0.5 {
        return;
    }
    let reference = if axis.y.abs() < 0.9 { Vec3::Y } else { Vec3::X };
    let basis_u = axis.cross(reference).normalize();
    let basis_v = axis.cross(basis_u).normalize();

    for side in 0..SIDES {
        let angle_a = side as f32 * std::f32::consts::TAU / SIDES as f32;
        let angle_b = (side + 1) as f32 * std::f32::consts::TAU / SIDES as f32;
        let radial_a = (basis_u * angle_a.cos() + basis_v * angle_a.sin()) * radius;
        let radial_b = (basis_u * angle_b.cos() + basis_v * angle_b.sin()) * radius;
        let start_a = start + radial_a;
        let start_b = start + radial_b;
        let end_a = end + radial_a;
        let end_b = end + radial_b;
        let shade = if side % 2 == 0 { 1.0 } else { 0.82 };
        let face = shade_color(tint, shade);
        triangle(vertices, start_a, end_a, end_b, face);
        triangle(vertices, start_a, end_b, start_b, face);
        triangle(vertices, start, start_b, start_a, shade_color(tint, 0.72));
        triangle(vertices, end, end_a, end_b, shade_color(tint, 1.08));
    }
}

fn emit_box(vertices: &mut Vec<Vertex>, center: Vec3, half: Vec3, tint: [f32; 4]) {
    let points = [
        center + Vec3::new(-half.x, -half.y, -half.z),
        center + Vec3::new(half.x, -half.y, -half.z),
        center + Vec3::new(half.x, half.y, -half.z),
        center + Vec3::new(-half.x, half.y, -half.z),
        center + Vec3::new(-half.x, -half.y, half.z),
        center + Vec3::new(half.x, -half.y, half.z),
        center + Vec3::new(half.x, half.y, half.z),
        center + Vec3::new(-half.x, half.y, half.z),
    ];
    let faces = [
        ([0, 1, 2, 3], 0.68),
        ([4, 7, 6, 5], 0.86),
        ([0, 4, 5, 1], 0.76),
        ([3, 2, 6, 7], 1.0),
        ([1, 5, 6, 2], 0.92),
        ([0, 3, 7, 4], 0.82),
    ];
    for (face, shade) in faces {
        let color = shade_color(tint, shade);
        let [a, b, c, d] = face.map(|index| points[index]);
        triangle(vertices, a, b, c, color);
        triangle(vertices, a, c, d, color);
    }
}

fn triangle(vertices: &mut Vec<Vertex>, a: Vec3, b: Vec3, c: Vec3, color: [f32; 4]) {
    vertices.extend([vertex(a, color), vertex(b, color), vertex(c, color)]);
}

fn vertex(position: Vec3, color: [f32; 4]) -> Vertex {
    Vertex {
        position: position.to_array(),
        color,
        pixel_offset: [0.0; 2],
    }
}

fn marker_vertex(center: Vec3, color: [f32; 4], pixel_offset: [f32; 2]) -> Vertex {
    Vertex {
        position: center.to_array(),
        color,
        pixel_offset,
    }
}

fn color(hex: u32) -> [f32; 4] {
    [
        ((hex >> 16) & 255) as f32 / 255.0,
        ((hex >> 8) & 255) as f32 / 255.0,
        (hex & 255) as f32 / 255.0,
        1.0,
    ]
}

fn shade_color(mut color: [f32; 4], factor: f32) -> [f32; 4] {
    for channel in &mut color[..3] {
        *channel = (*channel * factor).clamp(0.0, 1.0);
    }
    color
}

#[cfg(test)]
mod tests {
    use super::{
        display_radius, glyph_arrow_points, magnetic_probe_glyph, magnetic_probe_glyph_in_layout,
        nice_scale_length, pick_role_at_window_point, pick_route_role_at_window_point,
        pick_route_role_at_window_point_in_layout, pick_viewport_target_at_window_point_in_layout,
        polyline_envelope_vertices, prepare_route_envelope, prepare_route_envelope_with_locations,
        project_display_geometry, project_layout_vertices, project_segment_to_canvas,
        route_display_geometry, route_vertices, route_vertices_with_selected_point,
        selected_vertex_marker_vertices, terminal_location_marker_vertices,
        validate_route_segment_capacity, AxisDepthCue, AxisSide, CameraState, CanvasBounds,
        IllustrativeScene, MagneticProbeGlyphError, PickableMesh, Ray, RouteEnvelopeStatus,
        ViewportPick,
    };
    use crate::length_display::format_metric_reference_length;
    use crate::{DischargeRoleId, ACCENT};
    use electrocad_geometry::{Point3, Polyline3};
    use electrocad_project::{
        ComponentTerminalId, ProjectComponentIds, ProjectGeometry, TerminalLocation, TerminalRef,
    };
    use electrocad_units::Meters;
    use glam::Vec3;
    #[cfg(debug_assertions)]
    use std::time::{Duration, Instant};

    #[cfg(all(debug_assertions, feature = "frame-pacing-profiler"))]
    use super::frame_pacing_diagnostics_enabled;
    #[cfg(debug_assertions)]
    use super::{
        format_frame_diagnostics, frame_diagnostics_enabled, summarize_metric, DrawTimingRecorder,
        DurationSummary, FrameDiagnostics, FrameDiagnosticsScope, FrameTimingSample,
        FRAME_DIAGNOSTICS_BATCH_SIZE,
    };

    #[cfg(debug_assertions)]
    #[test]
    fn frame_diagnostics_environment_gate_requires_an_explicit_true_value() {
        assert!(frame_diagnostics_enabled(Some("1")));
        assert!(frame_diagnostics_enabled(Some("true")));
        assert!(!frame_diagnostics_enabled(None));
        assert!(!frame_diagnostics_enabled(Some("")));
        assert!(!frame_diagnostics_enabled(Some("0")));
        assert!(!frame_diagnostics_enabled(Some("TRUE")));
    }

    #[cfg(all(debug_assertions, feature = "frame-pacing-profiler"))]
    #[test]
    fn frame_pacing_diagnostics_environment_gate_requires_an_explicit_true_value() {
        assert!(frame_pacing_diagnostics_enabled(Some("1")));
        assert!(frame_pacing_diagnostics_enabled(Some("true")));
        assert!(!frame_pacing_diagnostics_enabled(None));
        assert!(!frame_pacing_diagnostics_enabled(Some("0")));
        assert!(!frame_pacing_diagnostics_enabled(Some("TRUE")));
    }

    #[cfg(debug_assertions)]
    #[test]
    fn duration_summary_uses_nearest_rank_percentiles_and_reports_count() {
        let summary = DurationSummary::from_samples([
            Duration::from_millis(10),
            Duration::from_millis(20),
            Duration::from_millis(30),
            Duration::from_millis(40),
            Duration::from_millis(50),
        ])
        .unwrap();

        assert_eq!(summary.count, 5);
        assert_eq!(summary.min, Duration::from_millis(10));
        assert!((summary.mean_seconds - 0.03).abs() < f64::EPSILON);
        assert_eq!(summary.p50, Duration::from_millis(30));
        assert_eq!(summary.p95, Duration::from_millis(50));
        assert_eq!(summary.max, Duration::from_millis(50));
    }

    #[cfg(debug_assertions)]
    #[test]
    fn frame_diagnostics_summarize_available_metrics_without_claiming_presentation() {
        let samples = [
            FrameTimingSample {
                draw_interval: None,
                cpu_prepare_encode: Some(Duration::from_millis(2)),
                cpu_queue_submit: Some(Duration::from_millis(1)),
                cpu_paint_texture: Some(Duration::from_millis(1)),
                cpu_viewport_draw_total: Some(Duration::from_millis(4)),
            },
            FrameTimingSample {
                draw_interval: Some(Duration::from_millis(33)),
                cpu_prepare_encode: Some(Duration::from_millis(4)),
                cpu_queue_submit: Some(Duration::from_millis(2)),
                cpu_paint_texture: Some(Duration::from_millis(2)),
                cpu_viewport_draw_total: Some(Duration::from_millis(8)),
            },
        ];

        let intervals = summarize_metric(&samples, |sample| sample.draw_interval).unwrap();
        assert_eq!(intervals.count, 1);
        assert_eq!(intervals.mean_seconds, 0.033);

        let summary = format_frame_diagnostics(&samples);
        assert!(summary.contains("viewport_draw_calls=2"));
        assert!(summary.contains("viewport_draw_successes=2"));
        assert!(summary.contains("viewport_draw_failures=0"));
        assert!(summary.contains("draw_interval[n=1]_ms"));
        assert!(summary.contains("cpu_prepare_encode[n=2]_ms"));
        assert!(summary.contains("cpu_viewport_draw_total[n=2]_ms"));
        assert!(summary.contains("CPU-wall-time-not-GPU-duration"));
        assert!(summary.contains("scope=active-viewport-pointer-gesture"));
        assert!(summary.contains("interval=Viewport::draw-entry-not-presentation"));
        assert!(!summary.contains("FPS"));
    }

    #[cfg(debug_assertions)]
    #[test]
    fn frame_diagnostics_exclude_idle_time_before_and_between_gestures() {
        let base = Instant::now();
        let mut diagnostics = FrameDiagnostics::new(FrameDiagnosticsScope::PointerGesture);

        assert!(diagnostics
            .record_sample(
                base + Duration::from_secs(30),
                FrameTimingSample::default(),
                FRAME_DIAGNOSTICS_BATCH_SIZE,
            )
            .is_none());
        assert!(diagnostics.samples.is_empty());

        diagnostics.begin_interaction();
        let gesture_start = base + Duration::from_secs(3_600);
        for offset_ms in [0, 10] {
            diagnostics.record_sample(
                gesture_start + Duration::from_millis(offset_ms),
                FrameTimingSample::default(),
                FRAME_DIAGNOSTICS_BATCH_SIZE,
            );
        }
        assert_eq!(diagnostics.samples[0].draw_interval, None);
        assert_eq!(
            diagnostics.samples[1].draw_interval,
            Some(Duration::from_millis(10))
        );

        diagnostics.end_interaction();
        let next_gesture_start = gesture_start + Duration::from_secs(6 * 60 * 60);
        assert!(diagnostics
            .record_sample(
                next_gesture_start,
                FrameTimingSample::default(),
                FRAME_DIAGNOSTICS_BATCH_SIZE,
            )
            .is_none());
        diagnostics.begin_interaction();
        diagnostics.record_sample(
            next_gesture_start + Duration::from_secs(1),
            FrameTimingSample::default(),
            FRAME_DIAGNOSTICS_BATCH_SIZE,
        );
        diagnostics.record_sample(
            next_gesture_start + Duration::from_secs(1) + Duration::from_millis(8),
            FrameTimingSample::default(),
            FRAME_DIAGNOSTICS_BATCH_SIZE,
        );
        assert_eq!(diagnostics.samples[0].draw_interval, None);
        assert_eq!(
            diagnostics.samples[1].draw_interval,
            Some(Duration::from_millis(8))
        );
    }

    #[cfg(debug_assertions)]
    #[test]
    fn frame_diagnostics_emit_one_batch_after_sixty_draw_calls_with_fifty_nine_intervals() {
        let base = Instant::now();
        let mut diagnostics = FrameDiagnostics::new(FrameDiagnosticsScope::PointerGesture);
        diagnostics.begin_interaction();

        let mut summary = None;
        for draw_index in 0..FRAME_DIAGNOSTICS_BATCH_SIZE {
            summary = diagnostics
                .record_sample(
                    base + Duration::from_millis(draw_index as u64 * 16),
                    FrameTimingSample::default(),
                    FRAME_DIAGNOSTICS_BATCH_SIZE,
                )
                .or(summary);
        }

        let summary = summary.expect("the 60th natural draw should complete one batch");
        assert!(summary.contains("viewport_draw_calls=60"));
        assert!(summary.contains("draw_interval[n=59]_ms"));
        assert!(!diagnostics.collecting);
        assert!(diagnostics.samples.is_empty());

        for draw_index in 60..65 {
            assert!(diagnostics
                .record_sample(
                    base + Duration::from_millis(draw_index as u64 * 16),
                    FrameTimingSample::default(),
                    FRAME_DIAGNOSTICS_BATCH_SIZE,
                )
                .is_none());
        }
        assert!(diagnostics.samples.is_empty());
    }

    #[cfg(debug_assertions)]
    #[test]
    fn frame_diagnostics_discard_partial_batch_and_reset_at_gesture_end() {
        let base = Instant::now();
        let mut diagnostics = FrameDiagnostics::new(FrameDiagnosticsScope::PointerGesture);
        diagnostics.begin_interaction();
        for draw_index in 0..4 {
            diagnostics.record_sample(
                base + Duration::from_millis(draw_index * 16),
                FrameTimingSample::default(),
                FRAME_DIAGNOSTICS_BATCH_SIZE,
            );
        }
        assert_eq!(diagnostics.samples.len(), 4);
        assert!(diagnostics.previous_draw_start.is_some());

        diagnostics.end_interaction();
        assert!(diagnostics.samples.is_empty());
        assert!(diagnostics.previous_draw_start.is_none());
        assert!(!diagnostics.collecting);

        let later_gesture_start = base + Duration::from_secs(3_600);
        assert!(diagnostics
            .record_sample(
                later_gesture_start,
                FrameTimingSample::default(),
                FRAME_DIAGNOSTICS_BATCH_SIZE,
            )
            .is_none());
        diagnostics.begin_interaction();
        diagnostics.record_sample(
            later_gesture_start + Duration::from_millis(25),
            FrameTimingSample::default(),
            FRAME_DIAGNOSTICS_BATCH_SIZE,
        );
        assert_eq!(diagnostics.samples.len(), 1);
        assert_eq!(diagnostics.samples[0].draw_interval, None);
    }

    #[cfg(all(debug_assertions, feature = "frame-pacing-profiler"))]
    #[test]
    fn fixed_scene_capture_buffers_complete_summary_until_final_drain() {
        let base = Instant::now();
        let mut diagnostics =
            FrameDiagnostics::new(FrameDiagnosticsScope::FixedSceneContinuousRedraw);
        assert!(diagnostics.collecting);
        assert!(diagnostics.defer_summary);

        for draw_index in 0..FRAME_DIAGNOSTICS_BATCH_SIZE {
            diagnostics.record(
                base + Duration::from_millis(draw_index as u64 * 40),
                FrameTimingSample {
                    cpu_prepare_encode: Some(Duration::from_millis(2)),
                    cpu_queue_submit: Some(Duration::from_millis(1)),
                    cpu_paint_texture: Some(Duration::from_millis(1)),
                    cpu_viewport_draw_total: Some(Duration::from_millis(4)),
                    ..FrameTimingSample::default()
                },
            );
        }

        assert!(!diagnostics.collecting);
        assert!(diagnostics.samples.is_empty());
        assert!(diagnostics.completed_summary.is_some());
        let summary = diagnostics.take_summary_or_finish().unwrap();
        assert!(summary.contains("viewport_draw_calls=60"));
        assert!(summary.contains("viewport_draw_successes=60"));
        assert!(summary.contains("viewport_draw_failures=0"));
        assert!(summary.contains("batch=complete[limit=60]"));
        assert!(summary.contains("scope=fixed-scene-continuous-redraw"));
        assert!(summary.contains("CPU-wall-time-not-GPU-duration"));
        assert!(diagnostics.completed_summary.is_none());
    }

    #[cfg(all(debug_assertions, feature = "frame-pacing-profiler"))]
    #[test]
    fn fixed_scene_capture_flushes_partial_batch_and_counts_failed_calls() {
        let base = Instant::now();
        let mut diagnostics =
            FrameDiagnostics::new(FrameDiagnosticsScope::FixedSceneContinuousRedraw);

        let failed = DrawTimingRecorder::new_at(&mut diagnostics, base + Duration::from_millis(1));
        drop(failed);
        diagnostics.record(
            base + Duration::from_millis(40),
            FrameTimingSample {
                cpu_prepare_encode: Some(Duration::from_millis(2)),
                cpu_queue_submit: Some(Duration::from_millis(1)),
                cpu_paint_texture: Some(Duration::from_millis(1)),
                cpu_viewport_draw_total: Some(Duration::from_millis(4)),
                ..FrameTimingSample::default()
            },
        );
        diagnostics.record(
            base + Duration::from_millis(80),
            FrameTimingSample::default(),
        );

        let summary = diagnostics.take_summary_or_finish().unwrap();
        assert!(summary.contains("viewport_draw_calls=3"));
        assert!(summary.contains("viewport_draw_successes=2"));
        assert!(summary.contains("viewport_draw_failures=1"));
        assert!(summary.contains("batch=partial[limit=60]"));
        assert!(summary.contains("draw_interval[n=1]_ms"));
        assert!(!diagnostics.collecting);
        assert!(diagnostics.samples.is_empty());
    }

    #[cfg(debug_assertions)]
    #[test]
    fn draw_timing_recorder_excludes_failures_and_starts_a_new_interval_segment() {
        let base = Instant::now();
        let mut diagnostics = FrameDiagnostics::new(FrameDiagnosticsScope::PointerGesture);
        diagnostics.collecting = true;

        let mut first = DrawTimingRecorder::new_at(&mut diagnostics, base);
        first.mark_success();
        drop(first);
        assert_eq!(diagnostics.samples.len(), 1);
        assert_eq!(diagnostics.samples[0].draw_interval, None);
        assert_eq!(diagnostics.previous_draw_start, Some(base));

        drop(DrawTimingRecorder::new_at(
            &mut diagnostics,
            base + Duration::from_millis(16),
        ));
        assert_eq!(diagnostics.samples.len(), 1, "failed draws are excluded");
        assert_eq!(
            diagnostics.previous_draw_start, None,
            "a failed draw must break the interval sequence"
        );

        let next_healthy_start = base + Duration::from_millis(32);
        let mut next_healthy = DrawTimingRecorder::new_at(&mut diagnostics, next_healthy_start);
        next_healthy.mark_success();
        drop(next_healthy);
        assert_eq!(diagnostics.samples.len(), 2);
        assert_eq!(
            diagnostics.samples[1].draw_interval, None,
            "the first healthy draw after a failure starts a new segment"
        );

        let following_healthy_start = next_healthy_start + Duration::from_millis(16);
        let mut following_healthy =
            DrawTimingRecorder::new_at(&mut diagnostics, following_healthy_start);
        following_healthy.mark_success();
        drop(following_healthy);
        assert_eq!(diagnostics.samples.len(), 3);
        assert_eq!(
            diagnostics.samples[2].draw_interval,
            Some(Duration::from_millis(16))
        );
    }

    fn route(points: &[[f64; 3]]) -> Polyline3 {
        Polyline3::new(
            points
                .iter()
                .map(|point| Point3::from_meters(point[0], point[1], point[2]).unwrap())
                .collect::<Vec<_>>(),
        )
        .unwrap()
    }

    fn project_geometry(offset: f64) -> ProjectGeometry {
        ProjectGeometry::new(
            route(&[
                [offset, offset - 1.0, offset + 2.0],
                [offset + 3.0, offset - 1.0, offset + 2.0],
                [offset + 3.0, offset + 1.0, offset + 2.0],
            ]),
            route(&[
                [offset + 3.0, offset + 1.0, offset - 2.0],
                [offset, offset + 1.0, offset - 2.0],
                [offset, offset - 1.0, offset - 2.0],
            ]),
        )
    }

    fn terminal_location(
        terminal_id: ComponentTerminalId,
        coordinates: [f64; 3],
    ) -> TerminalLocation {
        let ids = ProjectComponentIds::fixed_model_defaults();
        let component_id = match terminal_id {
            ComponentTerminalId::BatteryPositive | ComponentTerminalId::BatteryNegative => {
                ids.battery().clone()
            }
            ComponentTerminalId::LoadA | ComponentTerminalId::LoadB => ids.resistive_load().clone(),
        };
        TerminalLocation::new(
            TerminalRef::new(component_id, terminal_id),
            Point3::from_meters(coordinates[0], coordinates[1], coordinates[2]).unwrap(),
        )
    }

    #[test]
    fn terminal_location_removal_refreshes_project_fit_and_empty_scene_fallback() {
        let geometry_free = None;
        let first = terminal_location(ComponentTerminalId::BatteryPositive, [-2.0, 0.0, 0.0]);
        let second = terminal_location(ComponentTerminalId::LoadA, [4.0, 0.0, 0.0]);
        let mut camera =
            CameraState::for_project_layout(geometry_free, &[first.clone(), second.clone()])
                .unwrap();
        let prior_scene_fit_radius = camera.scene_fit_radius;
        assert_ne!(camera.scene_fit_radius, 1.0);

        // Removing one anchor while another remains updates the authoritative
        // anchor-only bounds and keeps a previously fitted camera fitted.
        camera
            .update_project_fit_bounds(geometry_free, std::slice::from_ref(&second))
            .unwrap();
        let remaining_fit =
            CameraState::for_project_layout(geometry_free, std::slice::from_ref(&second)).unwrap();
        assert_eq!(camera.fit_target, remaining_fit.fit_target);
        assert_eq!(camera.target, camera.fit_target);
        assert_eq!(camera.fit_radius, camera.scene_fit_radius);
        assert_ne!(camera.scene_fit_radius, prior_scene_fit_radius);

        // The final removal restores the documented illustrative-scene camera
        // fallback in a geometry-free project.
        camera
            .update_project_fit_bounds(geometry_free, &[])
            .unwrap();
        let fallback = CameraState::default();
        assert_eq!(camera.fit_target, fallback.fit_target);
        assert_eq!(camera.scene_fit_radius, fallback.scene_fit_radius);
        assert_eq!(camera.target, fallback.target);
        assert_eq!(camera.fit_radius, fallback.fit_radius);
        assert_eq!(camera.distance, fallback.distance);
    }

    #[test]
    fn terminal_location_fit_refresh_keeps_a_local_camera_view_until_fit_is_requested() {
        let first = terminal_location(ComponentTerminalId::BatteryPositive, [-1.0, 0.0, 0.0]);
        let mut camera =
            CameraState::for_project_layout(None, std::slice::from_ref(&first)).unwrap();
        camera.orbit(23.0, -11.0);
        camera.pan(8.0, -4.0);
        camera.zoom(0.6);
        let local_view = (camera.target, camera.yaw, camera.pitch, camera.distance);
        let added = terminal_location(ComponentTerminalId::LoadA, [8.0, 3.0, 0.0]);
        let updated_locations = [first, added.clone()];
        camera
            .update_project_fit_bounds(None, &updated_locations)
            .unwrap();
        assert_eq!(
            (camera.target, camera.yaw, camera.pitch, camera.distance),
            local_view,
            "changing project bounds does not disturb an actively inspected view"
        );
        let new_fit = CameraState::for_project_layout(None, &updated_locations).unwrap();
        assert_eq!(camera.fit_target, new_fit.fit_target);
        assert_eq!(camera.scene_fit_radius, new_fit.scene_fit_radius);
        camera.fit_scene();
        assert_eq!(camera.target, camera.fit_target);
        assert_eq!(camera.fit_radius, camera.scene_fit_radius);
    }

    #[test]
    fn awg_reference_diameters_map_to_f64_meters_before_display_radius_conversion() {
        // AWG equation references already surfaced by the wire inspector:
        // AWG 0 = 8.25146 mm and AWG 40 = 79.8711 µm (nominal bare metal).
        let awg0_diameter = Meters::new(8.251_46e-3).unwrap();
        let awg40_diameter = Meters::new(79.871_1e-6).unwrap();
        let scale_m = 3.0_f64;
        let awg0_radius = display_radius(awg0_diameter, scale_m).unwrap();
        let awg40_radius = display_radius(awg40_diameter, scale_m).unwrap();

        assert!((f64::from(awg0_radius) - 8.251_46e-3 / 6.0).abs() < 1.0e-10);
        assert!((f64::from(awg40_radius) - 79.871_1e-6 / 6.0).abs() < 1.0e-10);
        let diameter_ratio = awg0_diameter.get() / awg40_diameter.get();
        let radius_ratio = f64::from(awg0_radius) / f64::from(awg40_radius);
        assert!((radius_ratio / diameter_ratio - 1.0).abs() < 1.0e-6);
    }

    #[test]
    fn rounded_polyline_envelope_has_constant_bare_radius_and_closes_each_end() {
        let points = [
            Vec3::new(-0.5, -0.25, 0.0),
            Vec3::new(0.25, -0.25, 0.0),
            Vec3::new(0.25, 0.5, 0.0),
        ];
        let radius = 0.01;
        let vertices = polyline_envelope_vertices(&points, radius, [0.2, 0.4, 0.6, 1.0])
            .expect("the saved right-angle route has a representable tube frame");

        // Two eight-sided swept segments (48 vertices each) and two polygon
        // caps (24 vertices each). Every emitted f32 position is finite.
        assert_eq!(vertices.len(), 2 * 8 * 6 + 2 * 8 * 3);
        assert!(vertices.iter().all(|vertex| {
            vertex.position.into_iter().all(f32::is_finite) && vertex.color == [0.2, 0.4, 0.6, 1.0]
        }));
        let start_cap_centers = vertices
            .iter()
            .filter(|vertex| vertex.position == points[0].to_array());
        assert_eq!(start_cap_centers.count(), 8);
        let end_cap_centers = vertices
            .iter()
            .filter(|vertex| vertex.position == points[2].to_array());
        assert_eq!(end_cap_centers.count(), 8);
        let max_y = vertices
            .iter()
            .map(|vertex| vertex.position[1])
            .fold(f32::NEG_INFINITY, f32::max);
        assert!(max_y > points[1].y + radius * 0.5);
        assert!(max_y <= points[2].y + radius + 1.0e-6);
    }

    #[test]
    fn envelope_preparation_reports_fallbacks_without_discarding_route_geometry() {
        let geometry = project_geometry(0.0);
        let valid = Meters::new(1.0e-3).unwrap();
        let valid_mesh = prepare_route_envelope(
            &geometry,
            Some([valid, valid]),
            DischargeRoleId::OutboundConductor,
        );
        assert_eq!(valid_mesh.status, RouteEnvelopeStatus::Ready);
        assert_eq!(valid_mesh.vertices.len(), 2 * (2 * 8 * 6 + 2 * 8 * 3));

        let terminal_locations = [terminal_location(
            ComponentTerminalId::BatteryPositive,
            [10.0, 0.0, 0.0],
        )];
        let anchor_frame_mesh = prepare_route_envelope_with_locations(
            &geometry,
            &terminal_locations,
            Some([valid, valid]),
            DischargeRoleId::OutboundConductor,
        );
        assert_eq!(anchor_frame_mesh.status, RouteEnvelopeStatus::Ready);
        assert_eq!(anchor_frame_mesh.vertices.len(), valid_mesh.vertices.len());
        assert!(
            anchor_frame_mesh
                .vertices
                .iter()
                .zip(&valid_mesh.vertices)
                .any(|(anchor, route_only)| anchor.position != route_only.position),
            "routes and envelopes use the same expanded transform when anchors change the frame"
        );

        let missing = prepare_route_envelope(&geometry, None, DischargeRoleId::OutboundConductor);
        assert_eq!(missing.status, RouteEnvelopeStatus::WireDiameterUnavailable);
        assert!(missing.vertices.is_empty());

        let zero_diameter = prepare_route_envelope(
            &geometry,
            Some([Meters::new(0.0).unwrap(), valid]),
            DischargeRoleId::OutboundConductor,
        );
        assert_eq!(
            zero_diameter.status,
            RouteEnvelopeStatus::UnrepresentableGeometry
        );
        assert!(!zero_diameter.vertices.is_empty());
        // The unrepresentable outbound envelope is omitted, but the valid
        // return route is still a real mesh and both saved centerlines persist.
        assert_eq!(zero_diameter.vertices.len(), 2 * 8 * 6 + 2 * 8 * 3);
    }

    #[test]
    fn envelope_omission_is_reported_for_f32_precision_cusps_and_mesh_capacity() {
        let small_radius_route = [Vec3::new(0.5, -0.5, 0.5), Vec3::new(0.5, 0.5, 0.5)];
        assert!(polyline_envelope_vertices(&small_radius_route, 1.0e-8, [1.0; 4]).is_none());
        let reversing_route = [Vec3::ZERO, Vec3::X, Vec3::ZERO];
        assert!(polyline_envelope_vertices(&reversing_route, 0.01, [1.0; 4]).is_none());

        let long_route = (0..=1_025)
            .map(|index| [f64::from(index), 0.0, 0.0])
            .collect::<Vec<_>>();
        let geometry = ProjectGeometry::new(
            route(&long_route),
            route(&[[0.0, 2.0, 0.0], [1_025.0, 2.0, 0.0]]),
        );
        let diameter = Meters::new(1.0e-3).unwrap();
        let prepared = prepare_route_envelope(
            &geometry,
            Some([diameter, diameter]),
            DischargeRoleId::OutboundConductor,
        );
        assert_eq!(prepared.status, RouteEnvelopeStatus::SceneTooComplex);
        assert!(prepared.vertices.is_empty());
        assert!(route_display_geometry(&geometry).is_ok());
    }

    fn project_point(
        camera: CameraState,
        point: Vec3,
        width: f32,
        height: f32,
    ) -> Option<(f32, f32)> {
        let clip = camera.view_projection(width / height) * point.extend(1.0);
        if !clip.is_finite() || clip.w <= 0.0 {
            return None;
        }
        let ndc = clip.truncate() / clip.w;
        if !ndc.is_finite() || !(0.0..=1.0).contains(&ndc.z) {
            return None;
        }
        Some(((ndc.x + 1.0) * 0.5 * width, (1.0 - ndc.y) * 0.5 * height))
    }

    fn probe_canvas() -> CanvasBounds {
        CanvasBounds::new(0.0, 0.0, 1_200.0, 700.0)
    }

    fn probe_glyph(
        geometry: &ProjectGeometry,
        point_m: [f64; 3],
        field_t: [f64; 3],
        camera: CameraState,
    ) -> Result<super::MagneticProbeGlyph, MagneticProbeGlyphError> {
        magnetic_probe_glyph(geometry, point_m, field_t, camera, probe_canvas())
    }

    #[test]
    fn magnetic_probe_arrow_tracks_computed_discharge_and_reverse_current() {
        use electrocad_electromagnetics::{
            sample_discharge_magnetic_field_frames, StoredRouteCurrentDirection::*,
        };
        use electrocad_units::Seconds;

        let project = electrocad_project::Project::from_json(include_str!(
            "../../../experiments/discharge.json"
        ))
        .unwrap();
        let geometry = project.geometry().unwrap();
        let model = project.model();
        let run = electrocad_simulation::run_until(
            model,
            model.initial_state(),
            Seconds::new(1.0).unwrap(),
            Seconds::new(0.5).unwrap(),
        )
        .unwrap();
        // At the midpoint of the parallel wires both fields point along
        // +Z by the right-hand rule. Allow f32 rounding in the final vertices.
        for (direction, expected) in [(AlongVertices, Vec3::Z), (AgainstVertices, -Vec3::Z)] {
            let frames = sample_discharge_magnetic_field_frames(
                &run,
                geometry.outbound(),
                direction,
                geometry.return_conductor(),
                direction,
                &[Point3::from_meters(5., 0.05, 0.).unwrap()],
            )
            .unwrap();
            assert_eq!(frames.len(), 2);
            for frame in frames {
                let b = frame.samples[0].field.unwrap();
                let glyph = probe_glyph(
                    geometry,
                    [5., 0.05, 0.],
                    [b.x.get(), b.y.get(), b.z.get()],
                    CameraState::for_project_geometry(geometry).unwrap(),
                )
                .unwrap();
                let vertices = super::magnetic_probe_glyph_vertices(glyph, 1.0);
                let arrow = (Vec3::from_array(vertices[1].position)
                    - Vec3::from_array(vertices[0].position))
                .normalize();
                assert!(arrow.abs_diff_eq(expected, 1.0e-6));
            }
        }
    }

    #[test]
    fn magnetic_probe_si_point_uses_the_same_translation_invariant_route_transform() {
        let origin_geometry = project_geometry(0.0);
        let translated_geometry = project_geometry(1.0e12);
        let camera = CameraState::for_project_geometry(&origin_geometry).unwrap();
        let origin_glyph =
            probe_glyph(&origin_geometry, [1.5, 0.0, 0.0], [0.0, 0.0, 1.0], camera).unwrap();
        let translated_glyph = probe_glyph(
            &translated_geometry,
            [1.0e12 + 1.5, 1.0e12, 1.0e12],
            [0.0, 0.0, 1.0],
            CameraState::for_project_geometry(&translated_geometry).unwrap(),
        )
        .unwrap();

        // The probe is the source-bounds center, so both transforms target
        // display origin. 1e-6 display units allows f32 conversion rounding.
        assert!(origin_glyph.point.abs_diff_eq(Vec3::ZERO, 1.0e-6));
        assert!(translated_glyph.point.abs_diff_eq(Vec3::ZERO, 1.0e-6));
        assert!(origin_glyph
            .point
            .abs_diff_eq(translated_glyph.point, 1.0e-6));
    }

    #[test]
    fn magnetic_probe_rejects_nonfinite_and_f32_unrepresentable_si_transforms() {
        let geometry = project_geometry(0.0);
        let camera = CameraState::for_project_geometry(&geometry).unwrap();
        assert_eq!(
            probe_glyph(
                &geometry,
                [f64::INFINITY, 0.0, 0.0],
                [0.0, 0.0, 1.0],
                camera
            ),
            Err(MagneticProbeGlyphError::InvalidProbe)
        );
        assert_eq!(
            probe_glyph(&geometry, [f64::MAX, 0.0, 0.0], [0.0, 0.0, 1.0], camera),
            Err(MagneticProbeGlyphError::InvalidProbe)
        );
        assert_eq!(
            probe_glyph(&geometry, [1.5, 0.0, 0.0], [f64::NAN, 0.0, 1.0], camera),
            Err(MagneticProbeGlyphError::InvalidField)
        );
        assert_eq!(
            probe_glyph(&geometry, [1.5, 0.0, 0.0], [f64::MAX; 3], camera),
            Err(MagneticProbeGlyphError::InvalidField)
        );
    }

    #[test]
    fn magnetic_probe_zero_and_cardinal_or_noncardinal_directions_are_explicit() {
        let geometry = project_geometry(0.0);
        let camera = CameraState::for_project_geometry(&geometry).unwrap();
        assert_eq!(
            probe_glyph(&geometry, [1.5, 0.0, 0.0], [0.0; 3], camera),
            Err(MagneticProbeGlyphError::ZeroField)
        );

        for side in AxisSide::ALL {
            let expected = side.vector();
            let field = expected.to_array().map(f64::from);
            let glyph = probe_glyph(&geometry, [1.5, 0.0, 0.0], field, camera).unwrap();
            assert!(glyph.direction.abs_diff_eq(expected, 1.0e-6));
            let arrow = glyph_arrow_points(glyph);
            let actual = (arrow[1] - arrow[0]).normalize();
            assert!(actual.abs_diff_eq(expected, 1.0e-6));
        }

        let diagonal = probe_glyph(&geometry, [1.5, 0.0, 0.0], [1.0, 2.0, -2.0], camera).unwrap();
        let expected = Vec3::new(1.0 / 3.0, 2.0 / 3.0, -2.0 / 3.0);
        assert!(diagonal.direction.abs_diff_eq(expected, 1.0e-6));
        assert!((diagonal.direction.length() - 1.0).abs() <= 1.0e-6);
    }

    #[test]
    fn magnetic_probe_sign_reversal_and_camera_rotation_preserve_world_xyz_arrow_direction() {
        let geometry = project_geometry(0.0);
        let expected = Vec3::new(1.0 / 3.0, 2.0 / 3.0, -2.0 / 3.0);
        let field = [1.0, 2.0, -2.0];
        let cameras = [
            CameraState::for_project_geometry(&geometry).unwrap(),
            {
                let mut camera = CameraState::for_project_geometry(&geometry).unwrap();
                camera.snap_to_axis(AxisSide::PositiveY);
                camera
            },
            {
                let mut camera = CameraState::for_project_geometry(&geometry).unwrap();
                camera.orbit(31.0, -18.0);
                camera
            },
        ];
        for camera in cameras {
            let forward = probe_glyph(&geometry, [1.5, 0.0, 0.0], field, camera).unwrap();
            let reversed = probe_glyph(
                &geometry,
                [1.5, 0.0, 0.0],
                field.map(|component| -component),
                camera,
            )
            .unwrap();
            assert!(forward.direction.abs_diff_eq(expected, 1.0e-6));
            assert!(reversed.direction.abs_diff_eq(-expected, 1.0e-6));
            let forward_tip = glyph_arrow_points(forward)[1] - forward.point;
            let reversed_tip = glyph_arrow_points(reversed)[1] - reversed.point;
            assert!(forward_tip.abs_diff_eq(-reversed_tip, 1.0e-6));
        }
    }

    #[test]
    fn magnetic_probe_outside_routed_scene_or_camera_framing_has_no_glyph() {
        let geometry = project_geometry(0.0);
        let camera = CameraState::for_project_geometry(&geometry).unwrap();
        assert_eq!(
            probe_glyph(&geometry, [1.5, 0.0, 100.0], [0.0, 0.0, 1.0], camera),
            Err(MagneticProbeGlyphError::OutsideFraming)
        );

        let mut panned_camera = camera;
        panned_camera.pan(100_000.0, 0.0);
        assert_eq!(
            probe_glyph(&geometry, [1.5, 0.0, 0.0], [0.0, 0.0, 1.0], panned_camera),
            Err(MagneticProbeGlyphError::OutsideFraming)
        );
    }

    /// CPU equivalent of the marker part of the vertex shader. Offsets are
    /// backing pixels, while test dimensions are the render target's backing
    /// dimensions. X/Y are returned even outside the viewport to exercise clip
    /// behavior; depth clipping matches wgpu's 0..w range.
    fn project_marker_vertex(
        camera: CameraState,
        vertex: super::Vertex,
        width: f32,
        height: f32,
    ) -> Option<(f32, f32, f32)> {
        let mut clip =
            camera.view_projection(width / height) * Vec3::from_array(vertex.position).extend(1.0);
        if !clip.is_finite() || clip.w <= 0.0 {
            return None;
        }
        clip.x += vertex.pixel_offset[0] * (2.0 / width) * clip.w;
        clip.y -= vertex.pixel_offset[1] * (2.0 / height) * clip.w;
        let ndc = clip.truncate() / clip.w;
        if !ndc.is_finite() || !(0.0..=1.0).contains(&ndc.z) {
            return None;
        }
        Some((
            (ndc.x + 1.0) * 0.5 * width,
            (1.0 - ndc.y) * 0.5 * height,
            ndc.z,
        ))
    }

    #[test]
    fn route_display_uses_shared_local_origin_and_is_translation_invariant() {
        let origin_geometry = project_geometry(0.0);
        let translated_geometry = project_geometry(1.0e12);
        let origin_before = origin_geometry.clone();
        let translated_before = translated_geometry.clone();
        let origin_display = route_display_geometry(&origin_geometry).unwrap();
        let translated_display = route_display_geometry(&translated_geometry).unwrap();

        assert_eq!(
            origin_display.outbound.role,
            DischargeRoleId::OutboundConductor
        );
        assert_eq!(
            origin_display.return_conductor.role,
            DischargeRoleId::ReturnConductor
        );
        for (original, translated) in origin_display
            .outbound
            .points
            .iter()
            .chain(&origin_display.return_conductor.points)
            .zip(
                translated_display
                    .outbound
                    .points
                    .iter()
                    .chain(&translated_display.return_conductor.points),
            )
        {
            assert!(original.abs_diff_eq(*translated, 1.0e-6));
        }
        assert!(origin_display
            .bounds
            .min
            .abs_diff_eq(translated_display.bounds.min, 1.0e-6));
        assert!(origin_display
            .bounds
            .max
            .abs_diff_eq(translated_display.bounds.max, 1.0e-6));
        assert_eq!(origin_geometry, origin_before);
        assert_eq!(translated_geometry, translated_before);
        let displayed_extent = origin_display.bounds.max - origin_display.bounds.min;
        assert!((displayed_extent.max_element() - 1.0).abs() < 1e-6);
    }

    #[test]
    fn routes_and_terminal_locations_share_the_f64_frame_and_fit_bounds() {
        let geometry = project_geometry(0.0);
        let locations = [terminal_location(
            ComponentTerminalId::BatteryPositive,
            [10.0, 3.0, 4.0],
        )];
        let display = project_display_geometry(Some(&geometry), &locations)
            .unwrap()
            .unwrap();

        assert_eq!(display.source_origin_m, [5.0, 1.0, 1.0]);
        assert_eq!(display.meters_per_display_unit, 10.0);
        let expected_route_point = Vec3::new(-0.5, -0.2, 0.1);
        assert!(
            display.outbound.as_ref().unwrap().points[0].abs_diff_eq(expected_route_point, 1.0e-6)
        );
        assert!(display.terminal_locations[0]
            .point
            .abs_diff_eq(Vec3::new(0.5, 0.2, 0.3), 1.0e-6));
        assert!(display.bounds.max.x >= 0.5);
        assert_eq!(
            display.bounds,
            display
                .outbound
                .as_ref()
                .unwrap()
                .points
                .iter()
                .chain(&display.return_conductor.as_ref().unwrap().points)
                .chain(
                    display
                        .terminal_locations
                        .iter()
                        .map(|location| &location.point)
                )
                .copied()
                .fold(
                    super::DisplayBounds {
                        min: Vec3::splat(f32::INFINITY),
                        max: Vec3::splat(f32::NEG_INFINITY),
                    },
                    |mut bounds, point| {
                        bounds.min = bounds.min.min(point);
                        bounds.max = bounds.max.max(point);
                        bounds
                    }
                )
        );
        let camera = CameraState::for_project_layout(Some(&geometry), &locations).unwrap();
        assert_eq!(camera.fit_radius, display.bounds.radius());
    }

    #[test]
    fn translated_routes_and_locations_preserve_relative_display_geometry() {
        let base_geometry = project_geometry(0.0);
        let translated_geometry = project_geometry(1.0e12);
        let base_locations = [terminal_location(
            ComponentTerminalId::LoadA,
            [8.0, 0.5, 3.0],
        )];
        let translated_locations = [terminal_location(
            ComponentTerminalId::LoadA,
            [1.0e12 + 8.0, 1.0e12 + 0.5, 1.0e12 + 3.0],
        )];
        let base = project_display_geometry(Some(&base_geometry), &base_locations)
            .unwrap()
            .unwrap();
        let translated =
            project_display_geometry(Some(&translated_geometry), &translated_locations)
                .unwrap()
                .unwrap();

        for (base, translated) in base
            .outbound
            .as_ref()
            .unwrap()
            .points
            .iter()
            .chain(&base.return_conductor.as_ref().unwrap().points)
            .chain(
                base.terminal_locations
                    .iter()
                    .map(|location| &location.point),
            )
            .zip(
                translated
                    .outbound
                    .as_ref()
                    .unwrap()
                    .points
                    .iter()
                    .chain(&translated.return_conductor.as_ref().unwrap().points)
                    .chain(
                        translated
                            .terminal_locations
                            .iter()
                            .map(|location| &location.point),
                    ),
            )
        {
            assert!(base.abs_diff_eq(*translated, 1.0e-5));
        }
    }

    #[test]
    fn coincident_anchor_only_fit_uses_camera_radius_without_scene_extent() {
        let location = terminal_location(ComponentTerminalId::BatteryNegative, [-1.0e12, 2.0, 3.0]);
        let display = project_display_geometry(None, std::slice::from_ref(&location))
            .unwrap()
            .unwrap();
        assert!(display.degenerate_anchor_only);
        assert_eq!(display.meters_per_display_unit, 1.0);
        assert_eq!(display.source_origin_m, [-1.0e12, 2.0, 3.0]);
        assert_eq!(display.terminal_locations[0].point, Vec3::ZERO);
        assert_eq!(display.bounds.min, Vec3::ZERO);
        assert_eq!(display.bounds.max, Vec3::ZERO);

        let camera =
            CameraState::for_project_layout(None, std::slice::from_ref(&location)).unwrap();
        assert_eq!(camera.target, Vec3::ZERO);
        assert_eq!(camera.fit_target, Vec3::ZERO);
        assert_eq!(camera.fit_radius, 1.0);
        assert_eq!(camera.scene_fit_radius, 1.0);
        assert!(CameraState::fit_distance(camera.fit_radius, 1.5).is_finite());
        assert!(CameraState::fit_distance(camera.fit_radius, 1.5) > 0.0);
        assert!(camera.view_projection(1.5).is_finite());
        assert!(camera
            .metric_reference_scale_for_layout(
                None,
                std::slice::from_ref(&location),
                probe_canvas()
            )
            .is_none());
    }

    #[test]
    fn distinct_terminal_points_that_collapse_after_shared_f32_conversion_error() {
        let locations = [
            terminal_location(ComponentTerminalId::BatteryPositive, [0.0, 0.0, 0.0]),
            terminal_location(ComponentTerminalId::BatteryNegative, [1.0, 0.0, 0.0]),
            terminal_location(ComponentTerminalId::LoadA, [1.0e40, 0.0, 0.0]),
        ];
        let error = project_display_geometry(None, &locations)
            .unwrap_err()
            .to_string();
        assert!(error.contains("distinct terminal locations collapse"));

        let geometry_error = project_display_geometry(
            Some(&project_geometry(0.0)),
            &[terminal_location(
                ComponentTerminalId::LoadB,
                [1.0e40, 0.0, 0.0],
            )],
        )
        .unwrap_err()
        .to_string();
        assert!(geometry_error.contains("collapses in f32 display coordinates"));
    }

    #[test]
    fn no_anchor_geometry_free_layout_keeps_the_existing_illustrative_camera() {
        assert_eq!(
            CameraState::for_project_layout(None, &[]).unwrap(),
            CameraState::default()
        );
        assert!(project_display_geometry(None, &[]).unwrap().is_none());
    }

    #[test]
    fn coincident_location_markers_keep_the_authored_point_and_separate_by_pixels() {
        let locations = [
            terminal_location(ComponentTerminalId::BatteryPositive, [4.0, 5.0, 6.0]),
            terminal_location(ComponentTerminalId::BatteryNegative, [4.0, 5.0, 6.0]),
            terminal_location(ComponentTerminalId::LoadA, [4.0, 5.0, 6.0]),
            terminal_location(ComponentTerminalId::LoadB, [4.0, 5.0, 6.0]),
        ];
        let display = project_display_geometry(None, &locations).unwrap().unwrap();
        let vertices =
            project_layout_vertices(None, &locations, DischargeRoleId::Battery, None, 1.0).unwrap();
        assert_eq!(
            vertices.len(),
            4 * super::TERMINAL_LOCATION_MARKER_VERTEX_COUNT
        );
        assert_eq!(display.bounds.min, Vec3::ZERO);
        assert_eq!(display.bounds.max, Vec3::ZERO);
        assert!(vertices
            .iter()
            .all(|vertex| Vec3::from_array(vertex.position) == Vec3::ZERO));
        let rings = vertices
            .chunks_exact(super::TERMINAL_LOCATION_MARKER_VERTEX_COUNT)
            .collect::<Vec<_>>();
        for pair in rings.windows(2) {
            assert_ne!(
                pair[0]
                    .iter()
                    .map(|vertex| vertex.pixel_offset)
                    .collect::<Vec<_>>(),
                pair[1]
                    .iter()
                    .map(|vertex| vertex.pixel_offset)
                    .collect::<Vec<_>>(),
                "same-position symbols use concentric screen-space outlines without moving their centers"
            );
        }
        assert_eq!(
            terminal_location_marker_vertices(Vec3::ZERO, ComponentTerminalId::LoadA, 0, 1.0).len(),
            super::TERMINAL_LOCATION_MARKER_VERTEX_COUNT
        );
    }

    #[test]
    fn terminal_location_marker_size_is_screen_space_across_depth_zoom_and_hidpi() {
        let geometry = project_geometry(0.0);
        let location = terminal_location(ComponentTerminalId::LoadA, [1.0, 0.0, 0.0]);
        let display = project_display_geometry(Some(&geometry), std::slice::from_ref(&location))
            .unwrap()
            .unwrap();
        let center = display.terminal_locations[0].point;
        let mut camera =
            CameraState::for_project_layout(Some(&geometry), std::slice::from_ref(&location))
                .unwrap();
        let marker_1x =
            terminal_location_marker_vertices(center, ComponentTerminalId::LoadA, 0, 1.0);
        let measure_logical_diameter =
            |camera: CameraState,
             marker: &[super::Vertex; super::TERMINAL_LOCATION_MARKER_VERTEX_COUNT],
             scale: f32| {
                let width = 640.0 * scale;
                let height = 480.0 * scale;
                let top = project_marker_vertex(camera, marker[0], width, height).unwrap();
                let bottom = project_marker_vertex(camera, marker[4], width, height).unwrap();
                (top.1 - bottom.1).abs() / scale
            };
        let baseline = measure_logical_diameter(camera, &marker_1x, 1.0);
        let marker_2x =
            terminal_location_marker_vertices(center, ComponentTerminalId::LoadA, 0, 2.0);
        assert!((measure_logical_diameter(camera, &marker_2x, 2.0) - baseline).abs() < 0.01);
        camera.zoom(2.0);
        assert!((measure_logical_diameter(camera, &marker_1x, 1.0) - baseline).abs() < 0.01);
        camera.pan(0.0, 0.0);
        camera.orbit(22.0, -12.0);
        assert!((measure_logical_diameter(camera, &marker_1x, 1.0) - baseline).abs() < 0.01);

        assert!(marker_1x
            .iter()
            .all(|vertex| Vec3::from_array(vertex.position) == center));
    }

    #[test]
    fn magnetic_probe_uses_the_routes_and_anchor_shared_frame() {
        let geometry = project_geometry(0.0);
        let locations = [terminal_location(
            ComponentTerminalId::LoadB,
            [10.0, 0.0, 0.0],
        )];
        let camera = CameraState::for_project_layout(Some(&geometry), &locations).unwrap();
        let glyph = magnetic_probe_glyph_in_layout(
            &geometry,
            &locations,
            [1.5, 0.0, 0.0],
            [0.0, 0.0, 1.0],
            camera,
            probe_canvas(),
        )
        .unwrap();
        let display = project_display_geometry(Some(&geometry), &locations)
            .unwrap()
            .unwrap();
        let expected = Vec3::new(
            ((1.5 - display.source_origin_m[0]) / display.meters_per_display_unit) as f32,
            ((0.0 - display.source_origin_m[1]) / display.meters_per_display_unit) as f32,
            ((0.0 - display.source_origin_m[2]) / display.meters_per_display_unit) as f32,
        );
        assert!(glyph.point.abs_diff_eq(expected, 1.0e-6));
    }

    #[test]
    fn metric_scale_matches_target_plane_projection_and_si_route_extent() {
        let geometry = project_geometry(0.0);
        let display = route_display_geometry(&geometry).unwrap();
        assert_eq!(display.meters_per_display_unit, 4.0);

        let camera = CameraState::for_project_geometry(&geometry).unwrap();
        let (width, height) = (640.0, 480.0);
        let scale = camera
            .metric_reference_scale(&geometry, CanvasBounds::new(0.0, 0.0, width, height))
            .expect("a finite project viewport has a metric scale");
        assert!((64.0..=160.0).contains(&scale.width_logical_px));
        assert!(scale.length_meters.is_finite() && scale.length_meters > 0.0);
        assert_eq!(
            scale.label,
            format_metric_reference_length(scale.length_meters).unwrap()
        );

        // The bar lies in the plane through the camera target and is oriented
        // along camera-right. Project its ends through the render matrix and
        // compare the actual logical-pixel distance with the scale calculation.
        let display_length = (scale.length_meters / display.meters_per_display_unit) as f32;
        let right = camera.basis().1;
        let start = camera.target - right * (display_length * 0.5);
        let end = camera.target + right * (display_length * 0.5);
        let start_px = project_point(camera, start, width, height).unwrap().0;
        let end_px = project_point(camera, end, width, height).unwrap().0;
        let projected_width = (end_px - start_px).abs();
        assert!(
            (projected_width - scale.width_logical_px).abs() < 0.02,
            "projected {projected_width} logical px, scale bar is {} px",
            scale.width_logical_px
        );
    }

    #[test]
    fn metric_scale_responds_to_zoom_and_canvas_aspect_without_hidpi_scaling() {
        let geometry = project_geometry(0.0);
        let camera = CameraState::for_project_geometry(&geometry).unwrap();
        // The same logical canvas at 1x and 2x backing resolution has the same
        // metric ruler: GPUI scales the overlay as a whole.
        let logical_bounds_at_1x = CanvasBounds::new(0.0, 0.0, 800.0 / 1.0, 600.0 / 1.0);
        let logical_bounds_at_2x = CanvasBounds::new(0.0, 0.0, 1600.0 / 2.0, 1200.0 / 2.0);
        let wide = camera
            .metric_reference_scale(&geometry, logical_bounds_at_1x)
            .unwrap();
        let same_logical_bounds_at_hidpi = camera
            .metric_reference_scale(&geometry, logical_bounds_at_2x)
            .unwrap();
        assert_eq!(wide, same_logical_bounds_at_hidpi);

        let narrow = camera
            .metric_reference_scale(&geometry, CanvasBounds::new(0.0, 0.0, 260.0, 600.0))
            .unwrap();
        assert!(
            narrow.length_meters > wide.length_meters,
            "the narrow view's horizontal fit should show a larger metric span: {narrow:?} vs {wide:?}"
        );

        let mut zoomed_in = camera;
        zoomed_in.zoom(5.0);
        let close_scale = zoomed_in
            .metric_reference_scale(&geometry, CanvasBounds::new(0.0, 0.0, 800.0, 600.0))
            .unwrap();
        assert!(close_scale.length_meters < wide.length_meters);

        let mut zoomed_out = camera;
        zoomed_out.zoom(-5.0);
        let far_scale = zoomed_out
            .metric_reference_scale(&geometry, CanvasBounds::new(0.0, 0.0, 800.0, 600.0))
            .unwrap();
        assert!(far_scale.length_meters > wide.length_meters);
    }

    #[test]
    fn metric_scale_uses_readable_si_labels() {
        assert_eq!(format_metric_reference_length(1.0).as_deref(), Some("1 m"));
        assert_eq!(format_metric_reference_length(0.0).as_deref(), Some("0 m"));
        assert_eq!(
            format_metric_reference_length(0.2).as_deref(),
            Some("20 cm")
        );
        assert_eq!(
            format_metric_reference_length(0.005).as_deref(),
            Some("5 mm")
        );
        assert_eq!(
            format_metric_reference_length(1.2e-6).as_deref(),
            Some("1.2 µm")
        );
        assert_eq!(
            format_metric_reference_length(1.0e-7).as_deref(),
            Some("100 nm")
        );
        assert!(nice_scale_length(0.005, 24_000.0).is_some());
        assert!(nice_scale_length(0.0, 100.0).is_none());
        assert!(nice_scale_length(1.0, f64::INFINITY).is_none());
    }

    #[test]
    fn route_display_reports_unrepresentable_bounds_and_f32_collapsed_segments() {
        let unrepresentable = ProjectGeometry::new(
            route(&[[-1.0e308, 0.0, 0.0], [-9.0e307, 0.0, 0.0]]),
            route(&[[9.0e307, 0.0, 0.0], [1.0e308, 0.0, 0.0]]),
        );
        assert!(route_display_geometry(&unrepresentable)
            .unwrap_err()
            .to_string()
            .contains("not representable in f64"));

        let collapsed = ProjectGeometry::new(
            route(&[[0.0, 0.0, 0.0], [1.0e-50, 0.0, 0.0]]),
            route(&[[0.5e50, 1.0, 0.0], [1.0e50, 1.0, 0.0]]),
        );
        let error = route_display_geometry(&collapsed).unwrap_err().to_string();
        assert!(error.contains("OutboundConductor route segment 0 collapses"));
    }

    #[test]
    fn route_vertex_capacity_is_checked_at_the_boundary() {
        assert!(validate_route_segment_capacity(super::ROUTE_VERTEX_CAPACITY / 2).is_ok());
        let error = validate_route_segment_capacity(super::ROUTE_VERTEX_CAPACITY / 2 + 1)
            .unwrap_err()
            .to_string();
        assert!(error.contains("route scene exceeds the 16384-vertex buffer capacity"));
    }

    #[test]
    fn route_camera_fits_all_shared_display_bounds() {
        let geometry = project_geometry(1.0e12);
        let display = route_display_geometry(&geometry).unwrap();
        let mut camera = CameraState::for_project_geometry(&geometry).unwrap();
        camera.pan(100.0, -80.0);
        camera.zoom(2.0);
        camera.fit_scene();

        assert_eq!(camera.target, Vec3::ZERO);
        assert_eq!(camera.target, camera.fit_target);
        assert_eq!(camera.distance, 1.0);
        let (width, height) = (640.0, 480.0);
        for point in display
            .outbound
            .points
            .iter()
            .chain(&display.return_conductor.points)
        {
            let (x, y) = project_point(camera, *point, width, height)
                .expect("every route bound point should remain inside camera clipping planes");
            assert!((0.0..=width).contains(&x), "x={x}");
            assert!((0.0..=height).contains(&y), "y={y}");
        }
    }

    #[test]
    fn local_route_inspection_frames_saved_neighbors_and_fit_restores_whole_scene() {
        let geometry = project_geometry(1.0e12);
        let original_geometry = geometry.clone();
        let display = route_display_geometry(&geometry).unwrap();
        let cases = [
            (DischargeRoleId::OutboundConductor, &display.outbound),
            (DischargeRoleId::ReturnConductor, &display.return_conductor),
        ];
        let viewports = [(1000.0_f32, 700.0_f32), (1256.0, 756.0)];

        for (role, route) in cases {
            for point_index in 0..route.points.len() {
                let point = route.points[point_index];
                let mut neighbors = Vec::new();
                if let Some(previous_index) = point_index.checked_sub(1) {
                    neighbors.push(route.points[previous_index]);
                }
                if let Some(next) = route.points.get(point_index + 1) {
                    neighbors.push(*next);
                }
                assert!(!neighbors.is_empty());
                let expected_local_radius = neighbors
                    .iter()
                    .map(|neighbor| point.distance(*neighbor))
                    .fold(0.0_f32, f32::max);

                for starting_zoom in [0.25_f32, 3.0] {
                    let mut camera = CameraState::for_project_geometry(&geometry).unwrap();
                    camera.orbit(13.0, -9.0);
                    camera.distance = starting_zoom;
                    let (yaw, pitch, fit_target, scene_fit_radius) = (
                        camera.yaw,
                        camera.pitch,
                        camera.fit_target,
                        camera.scene_fit_radius,
                    );

                    assert!(camera
                        .inspect_route_point(&geometry, role, point_index)
                        .unwrap());
                    assert_eq!(camera.target, point, "{role:?} P{}", point_index + 1);
                    assert_eq!(camera.yaw, yaw);
                    assert_eq!(camera.pitch, pitch);
                    assert_eq!(camera.distance, 1.0);
                    assert_eq!(camera.fit_radius, expected_local_radius);
                    assert_eq!(camera.fit_target, fit_target);
                    assert_eq!(camera.scene_fit_radius, scene_fit_radius);

                    for (width, height) in viewports {
                        for neighbor in &neighbors {
                            let (x, y) = project_point(camera, *neighbor, width, height)
                                .expect("adjacent saved point remains in near/far depth");
                            assert!(
                                x >= width * 0.02 && x <= width * 0.98,
                                "{role:?} P{} neighbor x={x} at {width}x{height}",
                                point_index + 1
                            );
                            assert!(
                                y >= height * 0.02 && y <= height * 0.98,
                                "{role:?} P{} neighbor y={y} at {width}x{height}",
                                point_index + 1
                            );
                        }
                    }

                    assert_eq!(geometry, original_geometry);
                    camera.fit_scene();
                    assert_eq!(camera.target, fit_target);
                    assert_eq!(camera.fit_radius, scene_fit_radius);
                    assert_eq!(camera.distance, 1.0);
                    assert_eq!(camera.yaw, yaw);
                    assert_eq!(camera.pitch, pitch);
                    for (width, height) in viewports {
                        for route_point in display
                            .outbound
                            .points
                            .iter()
                            .chain(&display.return_conductor.points)
                        {
                            let (x, y) = project_point(camera, *route_point, width, height)
                                .expect("Fit scene restores route points inside clip depth");
                            assert!((0.0..=width).contains(&x));
                            assert!((0.0..=height).contains(&y));
                        }
                    }
                }
            }
        }

        // Both routed roles pass through the same exact saved-coordinate
        // crossing, but have different adjacent segment lengths. The selected
        // role must determine which neighbors define the local camera radius.
        let crossing_geometry = ProjectGeometry::new(
            route(&[[-1.0, 0.0, 0.0], [0.0, 0.0, 0.0], [0.0, 1.0, 0.0]]),
            route(&[[-10.0, 0.0, 0.0], [0.0, 0.0, 0.0], [0.0, 2.0, 0.0]]),
        );
        let original_crossing_geometry = crossing_geometry.clone();
        let crossing_display = route_display_geometry(&crossing_geometry).unwrap();
        let outbound_crossing = crossing_display.outbound.points[1];
        let return_crossing = crossing_display.return_conductor.points[1];
        assert_eq!(
            crossing_display.bounds.max.x - crossing_display.bounds.min.x,
            1.0
        );
        assert_eq!(outbound_crossing, return_crossing);

        let outbound_radius =
            super::stable_distance(outbound_crossing, crossing_display.outbound.points[0]).max(
                super::stable_distance(outbound_crossing, crossing_display.outbound.points[2]),
            );
        let return_radius =
            super::stable_distance(return_crossing, crossing_display.return_conductor.points[0])
                .max(super::stable_distance(
                    return_crossing,
                    crossing_display.return_conductor.points[2],
                ));
        assert!((outbound_radius - 0.1).abs() < 1.0e-6);
        assert!((return_radius - 1.0).abs() < 1.0e-6);

        for (role, target, expected_radius) in [
            (
                DischargeRoleId::OutboundConductor,
                outbound_crossing,
                outbound_radius,
            ),
            (
                DischargeRoleId::ReturnConductor,
                return_crossing,
                return_radius,
            ),
        ] {
            let mut camera = CameraState::for_project_geometry(&crossing_geometry).unwrap();
            assert!(camera
                .inspect_route_point(&crossing_geometry, role, 1)
                .unwrap());
            assert_eq!(camera.target, target);
            assert_eq!(camera.fit_radius, expected_radius);
        }
        assert_eq!(crossing_geometry, original_crossing_geometry);
    }

    #[test]
    fn camera_pan_distance_scales_with_active_local_frame() {
        let geometry = project_geometry(0.0);
        let mut full_frame = CameraState::for_project_geometry(&geometry).unwrap();
        let original_target = full_frame.target;
        let mut local_frame = full_frame;
        local_frame.fit_radius *= 0.2;

        full_frame.pan(1.0, -0.5);
        local_frame.pan(1.0, -0.5);
        let full_delta = full_frame.target - original_target;
        let local_delta = local_frame.target - original_target;
        assert!((local_delta.length() - full_delta.length() * 0.2).abs() < 1.0e-6);
    }

    #[test]
    fn local_route_inspection_rejects_non_route_roles_and_bad_indices_unchanged() {
        let geometry = project_geometry(0.0);
        for (role, point_index) in [
            (DischargeRoleId::Battery, 0),
            (DischargeRoleId::ResistiveLoad, 0),
            (DischargeRoleId::OutboundConductor, usize::MAX),
            (DischargeRoleId::ReturnConductor, usize::MAX),
        ] {
            let mut camera = CameraState::for_project_geometry(&geometry).unwrap();
            let before = camera;
            assert!(!camera
                .inspect_route_point(&geometry, role, point_index)
                .unwrap());
            assert_eq!(camera, before);
        }
    }

    #[test]
    fn local_route_inspection_reports_segments_below_near_plane_resolution() {
        let geometry = ProjectGeometry::new(
            route(&[[0.0, 0.0, 0.0], [4.0e-6, 0.0, 0.0], [1.0, 0.0, 0.0]]),
            route(&[[0.0, 1.0, 0.0], [1.0, 1.0, 0.0]]),
        );
        let mut camera = CameraState::for_project_geometry(&geometry).unwrap();
        let before = camera;
        let error = camera
            .inspect_route_point(&geometry, DischargeRoleId::OutboundConductor, 0)
            .unwrap_err()
            .to_string();
        assert!(error.contains("too short for the viewport camera"));
        assert_eq!(camera, before);
    }

    #[test]
    fn local_route_camera_rejects_offsets_lost_to_f32_ulp_at_nonzero_targets() {
        let geometry = ProjectGeometry::new(
            route(&[[0.0, 0.25, 0.0], [1.0e-30, 0.25, 0.0]]),
            route(&[[-0.5, -0.5, -0.5], [0.5, 0.5, 0.5]]),
        );
        let original_geometry = geometry.clone();
        let display = route_display_geometry(&geometry).unwrap();
        let selected = display.outbound.points[0];
        let adjacent = display.outbound.points[1];

        // The global extent is exactly 1 m, so the saved point normalizes to
        // (0, 0.25, 0) and the 1e-30 m segment remains distinct in f32 because
        // it lies on the zero-valued X axis. A scale-safe norm is needed here:
        // squaring this delta in ordinary f32 arithmetic would underflow to 0.
        assert_eq!(display.bounds.max.x - display.bounds.min.x, 1.0);
        assert_eq!(selected, Vec3::new(0.0, 0.25, 0.0));
        assert_ne!(selected, adjacent);
        assert_eq!(super::stable_distance(selected, adjacent), 1.0e-30);

        let mut camera = CameraState::for_project_geometry(&geometry).unwrap();
        let before = camera;
        let error = camera
            .inspect_route_point(&geometry, DischargeRoleId::OutboundConductor, 0)
            .unwrap_err()
            .to_string();
        assert!(error.contains("f32 position precision"));
        assert_eq!(
            camera, before,
            "rejected local framing must not mutate the camera"
        );
        assert_eq!(
            geometry, original_geometry,
            "inspection must not mutate design geometry"
        );
    }

    #[test]
    fn selected_marker_is_centered_on_normalized_saved_vertex_and_keeps_geometry_immutable() {
        let geometry = project_geometry(1.0e12);
        let original_geometry = geometry.clone();
        let display = route_display_geometry(&geometry).unwrap();
        let point_index = 1;
        let expected_center = display.outbound.points[point_index];
        let base = route_vertices(&geometry, DischargeRoleId::OutboundConductor).unwrap();
        let rendered = route_vertices_with_selected_point(
            &geometry,
            DischargeRoleId::OutboundConductor,
            Some(point_index),
            1.0,
        )
        .unwrap();
        let marker = &rendered[base.len()..];

        assert_eq!(marker.len(), super::SELECTED_MARKER_VERTEX_COUNT);
        let center = marker
            .iter()
            .map(|vertex| Vec3::from_array(vertex.position))
            .sum::<Vec3>()
            / marker.len() as f32;
        assert!(center.abs_diff_eq(expected_center, 1.0e-6));
        assert_eq!(marker[8].color, super::color(0xf3c969));
        assert_eq!(geometry, original_geometry);
    }

    #[test]
    fn selected_marker_keeps_logical_size_across_camera_depth_viewport_and_scale() {
        let logical_viewports = [(1000_u32, 700_u32), (1256, 756), (700, 1000), (800, 800)];
        let scales = [1.0_f32, 2.0];
        let zooms = [0.25_f32, 0.5, 1.0, 3.0];
        let depths = [0.06_f32, 0.2, 1.0, 20.0, 99.0];

        for (logical_width, logical_height) in logical_viewports {
            for scale in scales {
                let backing_width = logical_width as f32 * scale;
                let backing_height = logical_height as f32 * scale;
                for zoom in zooms {
                    let camera = CameraState {
                        target: Vec3::ZERO,
                        fit_target: Vec3::ZERO,
                        fit_radius: 1.0,
                        distance: zoom,
                        ..CameraState::default()
                    };
                    let (forward, _, _) = camera.basis();
                    let fitted_distance = camera.distance
                        * CameraState::fit_distance(
                            camera.fit_radius,
                            backing_width / backing_height,
                        );
                    let eye = camera.target - forward * fitted_distance;

                    for depth in depths {
                        let center = eye + forward * depth;
                        let marker = selected_vertex_marker_vertices(center, scale);
                        let top =
                            project_marker_vertex(camera, marker[8], backing_width, backing_height)
                                .unwrap_or_else(|| {
                                    panic!(
                                        "center depth {depth} should remain inside near/far planes"
                                    )
                                });
                        let bottom = project_marker_vertex(
                            camera,
                            marker[12],
                            backing_width,
                            backing_height,
                        )
                        .unwrap();
                        let outer_top =
                            project_marker_vertex(camera, marker[0], backing_width, backing_height)
                                .unwrap();
                        let outer_bottom =
                            project_marker_vertex(camera, marker[4], backing_width, backing_height)
                                .unwrap();
                        let inner_height_logical = (top.1 - bottom.1).abs() / scale;
                        let outer_height_logical = (outer_top.1 - outer_bottom.1).abs() / scale;

                        assert!(
                            (inner_height_logical - 12.0).abs() < 0.01,
                            "inner marker={inner_height_logical} logical px, viewport={logical_width}x{logical_height}, scale={scale}, zoom={zoom}, depth={depth}"
                        );
                        assert!(
                            (outer_height_logical - 17.4).abs() < 0.02,
                            "outlined marker={outer_height_logical} logical px, viewport={logical_width}x{logical_height}, scale={scale}, zoom={zoom}, depth={depth}"
                        );
                        assert!(
                            marker
                                .iter()
                                .all(|vertex| vertex.position == center.to_array()),
                            "screen-size offsets must not perturb saved/world positions"
                        );
                        let center_depth = top.2;
                        assert!(
                            marker.iter().all(|vertex| {
                                project_marker_vertex(
                                    camera,
                                    *vertex,
                                    backing_width,
                                    backing_height,
                                )
                                .is_some_and(|projected| projected.2 == center_depth)
                            }),
                            "marker offsets must retain the center depth for route occlusion"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn selected_marker_at_viewport_edge_is_clipped_without_changing_center_depth() {
        let camera = CameraState {
            target: Vec3::ZERO,
            fit_target: Vec3::ZERO,
            fit_radius: 1.0,
            ..CameraState::default()
        };
        let (forward, right, _) = camera.basis();
        let backing_size = (2000.0, 1400.0);
        let aspect = backing_size.0 / backing_size.1;
        let depth = 2.0;
        let eye = camera.target - forward * CameraState::fit_distance(camera.fit_radius, aspect);
        let center = eye
            + forward * depth
            + right * (depth * (super::CAMERA_FOV_RADIANS * 0.5).tan() * aspect);
        let center_pixel = project_point(camera, center, backing_size.0, backing_size.1).unwrap();
        assert!((center_pixel.0 - backing_size.0).abs() < 0.01);

        let marker = selected_vertex_marker_vertices(center, 2.0);
        let left =
            project_marker_vertex(camera, marker[13], backing_size.0, backing_size.1).unwrap();
        let right =
            project_marker_vertex(camera, marker[9], backing_size.0, backing_size.1).unwrap();
        assert!((left.0 - (backing_size.0 - 12.0)).abs() < 0.01);
        assert!((right.0 - (backing_size.0 + 12.0)).abs() < 0.01);
        assert!(left.0 < backing_size.0 && right.0 > backing_size.0);
        assert_eq!(left.2, right.2, "screen offsets do not bias depth at edges");
    }

    #[test]
    fn selected_marker_obeys_near_and_far_clip_planes() {
        let camera = CameraState {
            target: Vec3::ZERO,
            fit_target: Vec3::ZERO,
            fit_radius: 1.0,
            ..CameraState::default()
        };
        let (forward, _, _) = camera.basis();
        let aspect = 1000.0 / 700.0;
        let eye = camera.target - forward * CameraState::fit_distance(camera.fit_radius, aspect);

        for (depth, expected_visible) in [
            (0.049_f32, false),
            (0.051, true),
            (99.0, true),
            (100.1, false),
        ] {
            let center = eye + forward * depth;
            let marker = selected_vertex_marker_vertices(center, 1.0);
            let visible: Vec<_> = marker
                .iter()
                .map(|vertex| project_marker_vertex(camera, *vertex, 1000.0, 700.0).is_some())
                .collect();
            assert!(
                visible
                    .iter()
                    .all(|is_visible| *is_visible == expected_visible),
                "all marker lines share the center depth; depth={depth}, visibility={visible:?}"
            );
        }
    }

    #[test]
    fn selected_marker_is_screen_sized_and_focus_moves_only_camera_target() {
        let geometry = project_geometry(0.0);
        let original_geometry = geometry.clone();
        let display = route_display_geometry(&geometry).unwrap();
        let point_index = 2;
        let center = display.outbound.points[point_index];
        let mut camera = CameraState::for_project_geometry(&geometry).unwrap();
        camera.orbit(24.0, -18.0);
        camera.pan(30.0, -12.0);
        camera.zoom(0.3);
        let (yaw, pitch, distance, fit_target, fit_radius, scene_fit_radius) = (
            camera.yaw,
            camera.pitch,
            camera.distance,
            camera.fit_target,
            camera.fit_radius,
            camera.scene_fit_radius,
        );
        let marker = selected_vertex_marker_vertices(center, 1.0);
        let top_pixel = project_marker_vertex(camera, marker[8], 640.0, 480.0).unwrap();
        let bottom_pixel = project_marker_vertex(camera, marker[12], 640.0, 480.0).unwrap();
        let marker_height_px = (top_pixel.1 - bottom_pixel.1).abs();

        assert!((marker_height_px - 12.0).abs() < 0.25, "{marker_height_px}");
        assert!(camera
            .focus_route_point(&geometry, DischargeRoleId::OutboundConductor, point_index)
            .unwrap());
        assert_eq!(camera.target, center);
        assert_eq!(camera.yaw, yaw);
        assert_eq!(camera.pitch, pitch);
        assert_eq!(camera.distance, distance);
        assert_eq!(camera.fit_target, fit_target);
        assert_eq!(camera.fit_radius, fit_radius);
        assert_eq!(camera.scene_fit_radius, scene_fit_radius);
        assert_eq!(geometry, original_geometry);
    }

    #[test]
    fn selected_marker_and_focus_ignore_wrong_roles_and_invalid_indices() {
        let geometry = project_geometry(0.0);
        let base = route_vertices(&geometry, DischargeRoleId::Battery).unwrap();
        for (role, point_index) in [
            (DischargeRoleId::Battery, 0),
            (DischargeRoleId::ResistiveLoad, 0),
            (DischargeRoleId::OutboundConductor, usize::MAX),
            (DischargeRoleId::ReturnConductor, usize::MAX),
        ] {
            let rendered =
                route_vertices_with_selected_point(&geometry, role, Some(point_index), 1.0)
                    .unwrap();
            assert_eq!(rendered.len(), base.len());
            let mut unchanged = CameraState::for_project_geometry(&geometry).unwrap();
            let before = unchanged;
            assert!(!unchanged
                .focus_route_point(&geometry, role, point_index)
                .unwrap());
            assert_eq!(unchanged, before);
        }
    }

    #[test]
    fn route_picking_maps_only_rendered_conductor_centerlines_to_roles() {
        let geometry = project_geometry(25.0);
        let display = route_display_geometry(&geometry).unwrap();
        let rendered_vertices = route_vertices(&geometry, DischargeRoleId::Battery).unwrap();
        let expected_segment_count =
            display.outbound.points.len() - 1 + display.return_conductor.points.len() - 1;
        assert_eq!(rendered_vertices.len(), expected_segment_count * 2);
        for (rendered, expected) in rendered_vertices.iter().zip(
            display
                .outbound
                .points
                .windows(2)
                .chain(display.return_conductor.points.windows(2))
                .flat_map(|segment| segment.iter()),
        ) {
            assert_eq!(Vec3::from_array(rendered.position), *expected);
        }
        let camera = CameraState::for_project_geometry(&geometry).unwrap();
        let bounds = CanvasBounds::new(53.0, 29.0, 640.0, 480.0);

        for (route, expected_role) in [
            (&display.outbound, DischargeRoleId::OutboundConductor),
            (&display.return_conductor, DischargeRoleId::ReturnConductor),
        ] {
            let midpoint = route.points[0].lerp(route.points[1], 0.5);
            let (x, y) = project_point(camera, midpoint, bounds.width, bounds.height).unwrap();
            assert_eq!(
                pick_route_role_at_window_point(
                    camera,
                    bounds,
                    bounds.origin_x + x,
                    bounds.origin_y + y,
                    &geometry,
                    DischargeRoleId::Battery,
                ),
                Some(expected_role)
            );
        }

        let outbound_midpoint = display.outbound.points[0].lerp(display.outbound.points[1], 0.5);
        let (x, y) = project_point(camera, outbound_midpoint, bounds.width, bounds.height).unwrap();
        assert_eq!(
            pick_route_role_at_window_point(
                camera,
                bounds,
                bounds.origin_x + x + 5.0,
                bounds.origin_y + y,
                &geometry,
                DischargeRoleId::Battery,
            ),
            Some(DischargeRoleId::OutboundConductor),
            "route picking should tolerate compact-canvas line width"
        );
        assert_eq!(
            pick_route_role_at_window_point(
                camera,
                bounds,
                bounds.origin_x + x + 24.0,
                bounds.origin_y + y + 24.0,
                &geometry,
                DischargeRoleId::Battery,
            ),
            None,
            "battery/load roles have no rendered poses in V2 route mode"
        );
    }

    #[test]
    fn route_picking_uses_the_shared_frame_when_anchors_expand_the_bounds() {
        let geometry = project_geometry(0.0);
        let locations = [terminal_location(
            ComponentTerminalId::BatteryPositive,
            [10.0, 0.0, 0.0],
        )];
        let camera = CameraState::for_project_layout(Some(&geometry), &locations).unwrap();
        let bounds = CanvasBounds::new(20.0, 10.0, 640.0, 480.0);
        let display = project_display_geometry(Some(&geometry), &locations)
            .unwrap()
            .unwrap();
        let route = display.outbound.as_ref().unwrap();
        let view_projection = camera.view_projection(bounds.width / bounds.height);
        let (start, end) = project_segment_to_canvas(
            view_projection,
            route.points[0],
            route.points[1],
            bounds.width,
            bounds.height,
        )
        .expect("fitted route segment should remain visible");
        let target = (
            bounds.origin_x + (start.0 + end.0) * 0.5,
            bounds.origin_y + (start.1 + end.1) * 0.5,
        );

        assert_eq!(
            pick_route_role_at_window_point_in_layout(
                camera,
                bounds,
                target.0,
                target.1,
                &geometry,
                &locations,
                DischargeRoleId::Battery,
            ),
            Some(DischargeRoleId::OutboundConductor)
        );
    }

    #[test]
    fn viewport_marker_picker_selects_each_authored_terminal_id() {
        let geometry = project_geometry(0.0);
        let bounds = CanvasBounds::new(31.0, 17.0, 640.0, 480.0);
        for (terminal_id, position) in [
            (ComponentTerminalId::BatteryPositive, [1.0, 0.25, 0.0]),
            (ComponentTerminalId::BatteryNegative, [1.5, 0.25, 0.0]),
            (ComponentTerminalId::LoadA, [2.0, 0.25, 0.0]),
            (ComponentTerminalId::LoadB, [2.5, 0.25, 0.0]),
        ] {
            let location = terminal_location(terminal_id, position);
            let locations = [location.clone()];
            let camera = CameraState::for_project_layout(Some(&geometry), &locations).unwrap();
            let display = project_display_geometry(Some(&geometry), &locations)
                .unwrap()
                .unwrap();
            let center = display.terminal_locations[0].point;
            let (x, y) = project_point(camera, center, bounds.width, bounds.height).unwrap();

            assert_eq!(
                pick_viewport_target_at_window_point_in_layout(
                    camera,
                    bounds,
                    bounds.origin_x + x,
                    bounds.origin_y + y,
                    Some(&geometry),
                    &locations,
                    DischargeRoleId::OutboundConductor,
                ),
                Some(ViewportPick::Terminal(terminal_id)),
                "the exact authored ID {terminal_id:?} is returned"
            );
            assert_eq!(locations[0], location, "picking does not edit the SI point");
        }
    }

    #[test]
    fn viewport_marker_picker_misses_blank_canvas_and_prefers_nearest_marker() {
        let bounds = CanvasBounds::new(24.0, 13.0, 640.0, 480.0);
        let coincident_frame_locations = [terminal_location(
            ComponentTerminalId::BatteryPositive,
            [0.0, 0.0, 0.0],
        )];
        let camera = CameraState::for_project_layout(None, &coincident_frame_locations).unwrap();
        let (center_x, center_y) =
            project_point(camera, Vec3::ZERO, bounds.width, bounds.height).unwrap();
        assert_eq!(
            pick_viewport_target_at_window_point_in_layout(
                camera,
                bounds,
                bounds.origin_x + center_x,
                bounds.origin_y + center_y,
                None,
                &coincident_frame_locations,
                DischargeRoleId::Battery,
            ),
            Some(ViewportPick::Terminal(ComponentTerminalId::BatteryPositive))
        );
        assert_eq!(
            pick_viewport_target_at_window_point_in_layout(
                camera,
                bounds,
                bounds.origin_x + 2.0,
                bounds.origin_y + 2.0,
                None,
                &coincident_frame_locations,
                DischargeRoleId::Battery,
            ),
            None,
            "a blank miss does not choose an arbitrary component"
        );

        let geometry = project_geometry(0.0);
        let locations = [
            terminal_location(ComponentTerminalId::BatteryPositive, [1.0, 0.0, 0.0]),
            terminal_location(ComponentTerminalId::LoadB, [1.05, 0.0, 0.0]),
        ];
        let camera = CameraState::for_project_layout(Some(&geometry), &locations).unwrap();
        let display = project_display_geometry(Some(&geometry), &locations)
            .unwrap()
            .unwrap();
        let first = project_point(
            camera,
            display.terminal_locations[0].point,
            bounds.width,
            bounds.height,
        )
        .unwrap();
        let second = project_point(
            camera,
            display.terminal_locations[1].point,
            bounds.width,
            bounds.height,
        )
        .unwrap();
        assert_eq!(
            pick_viewport_target_at_window_point_in_layout(
                camera,
                bounds,
                bounds.origin_x + first.0,
                bounds.origin_y + first.1,
                Some(&geometry),
                &locations,
                DischargeRoleId::Battery,
            ),
            Some(ViewportPick::Terminal(ComponentTerminalId::BatteryPositive)),
            "the closer projected marker wins inside overlapping hit tolerances"
        );
        assert_eq!(
            pick_viewport_target_at_window_point_in_layout(
                camera,
                bounds,
                bounds.origin_x + second.0,
                bounds.origin_y + second.1,
                Some(&geometry),
                &locations,
                DischargeRoleId::Battery,
            ),
            Some(ViewportPick::Terminal(ComponentTerminalId::LoadB))
        );
    }

    #[test]
    fn viewport_marker_picker_precedes_route_hit_and_breaks_coincident_ties_by_draw_order() {
        let geometry = project_geometry(0.0);
        let outbound_midpoint = Point3::from_meters(1.5, -1.0, 2.0).unwrap();
        let marker = TerminalLocation::new(
            TerminalRef::new(
                ProjectComponentIds::fixed_model_defaults()
                    .battery()
                    .clone(),
                ComponentTerminalId::BatteryNegative,
            ),
            outbound_midpoint,
        );
        let locations = [marker];
        let camera = CameraState::for_project_layout(Some(&geometry), &locations).unwrap();
        let bounds = CanvasBounds::new(50.0, 20.0, 640.0, 480.0);
        let display = project_display_geometry(Some(&geometry), &locations)
            .unwrap()
            .unwrap();
        let (x, y) = project_point(
            camera,
            display.terminal_locations[0].point,
            bounds.width,
            bounds.height,
        )
        .unwrap();
        assert_eq!(
            pick_route_role_at_window_point_in_layout(
                camera,
                bounds,
                bounds.origin_x + x,
                bounds.origin_y + y,
                &geometry,
                &locations,
                DischargeRoleId::Battery,
            ),
            Some(DischargeRoleId::OutboundConductor),
            "the existing route-only picker keeps its centerline result"
        );
        assert_eq!(
            pick_viewport_target_at_window_point_in_layout(
                camera,
                bounds,
                bounds.origin_x + x,
                bounds.origin_y + y,
                Some(&geometry),
                &locations,
                DischargeRoleId::Battery,
            ),
            Some(ViewportPick::Terminal(ComponentTerminalId::BatteryNegative)),
            "the later-rendered marker is directly pickable over a route"
        );

        let coincident = [
            terminal_location(ComponentTerminalId::BatteryPositive, [0.0, 0.0, 0.0]),
            terminal_location(ComponentTerminalId::BatteryNegative, [0.0, 0.0, 0.0]),
            terminal_location(ComponentTerminalId::LoadA, [0.0, 0.0, 0.0]),
            terminal_location(ComponentTerminalId::LoadB, [0.0, 0.0, 0.0]),
        ];
        let camera = CameraState::for_project_layout(None, &coincident).unwrap();
        let (x, y) = project_point(camera, Vec3::ZERO, bounds.width, bounds.height).unwrap();
        assert_eq!(
            pick_viewport_target_at_window_point_in_layout(
                camera,
                bounds,
                bounds.origin_x + x,
                bounds.origin_y + y,
                None,
                &coincident,
                DischargeRoleId::Battery,
            ),
            Some(ViewportPick::Terminal(ComponentTerminalId::LoadB)),
            "exactly coincident ties select the last rendered symbol deterministically"
        );
    }

    #[test]
    fn viewport_marker_pick_tolerance_is_logical_pixel_invariant_across_views() {
        let position = [0.25, -0.125, 0.375];
        let locations = [terminal_location(ComponentTerminalId::LoadA, position)];
        let original = locations.clone();
        for (width, height) in [(1_000.0, 700.0), (1_256.0, 756.0)] {
            for (yaw, pitch, zoom) in [(0.0, 0.0, 1.0), (31.0, -17.0, 0.45), (-52.0, 23.0, 2.6)] {
                let mut camera = CameraState::for_project_layout(None, &locations).unwrap();
                camera.orbit(yaw, pitch);
                camera.zoom(zoom);
                camera.pan(19.0, -11.0);
                let bounds = CanvasBounds::new(33.0, 21.0, width, height);
                let display = project_display_geometry(None, &locations).unwrap().unwrap();
                let center =
                    project_point(camera, display.terminal_locations[0].point, width, height)
                        .unwrap();
                assert_eq!(
                    pick_viewport_target_at_window_point_in_layout(
                        camera,
                        bounds,
                        bounds.origin_x + center.0 + 16.0,
                        bounds.origin_y + center.1,
                        None,
                        &locations,
                        DischargeRoleId::Battery,
                    ),
                    Some(ViewportPick::Terminal(ComponentTerminalId::LoadA)),
                    "a 16 logical-pixel offset stays within the drawn marker plus interaction allowance at {width}×{height}"
                );
                assert_eq!(
                    locations, original,
                    "the pick leaves exact f64 SI input unchanged"
                );
            }
        }
    }

    #[test]
    fn overlapping_routes_render_and_pick_the_selected_role() {
        let coincident_route = route(&[[-1.0, 0.0, 0.0], [1.0, 0.0, 0.0]]);
        let geometry = ProjectGeometry::new(coincident_route.clone(), coincident_route);
        let camera = CameraState::for_project_geometry(&geometry).unwrap();
        let bounds = CanvasBounds::new(0.0, 0.0, 640.0, 480.0);
        let (x, y) = project_point(camera, Vec3::ZERO, bounds.width, bounds.height).unwrap();

        for (selected, expected) in [
            (
                DischargeRoleId::OutboundConductor,
                DischargeRoleId::OutboundConductor,
            ),
            (
                DischargeRoleId::ReturnConductor,
                DischargeRoleId::ReturnConductor,
            ),
        ] {
            let vertices = route_vertices(&geometry, selected).unwrap();
            assert_eq!(vertices.last().unwrap().color, super::color(ACCENT));
            assert_eq!(
                pick_route_role_at_window_point(camera, bounds, x, y, &geometry, selected,),
                Some(expected)
            );
        }
    }

    #[test]
    fn route_picking_clips_segments_crossing_the_near_plane() {
        let default_camera = CameraState::default();
        let axis = default_camera.forward();
        let points = [
            [-f64::from(axis.x), -f64::from(axis.y), -f64::from(axis.z)],
            [f64::from(axis.x), f64::from(axis.y), f64::from(axis.z)],
        ];
        let coincident_route = route(&points);
        let geometry = ProjectGeometry::new(coincident_route.clone(), coincident_route);
        let mut camera = CameraState::for_project_geometry(&geometry).unwrap();
        camera.zoom(20.0);
        let aspect = 640.0 / 480.0;
        let view_projection = camera.view_projection(aspect);
        let (forward, _, _) = camera.basis();
        let eye = camera.target
            - forward * camera.distance * CameraState::fit_distance(camera.fit_radius, aspect);
        let start = eye - forward * 0.1;
        let end = eye + forward * 2.0;
        let clipped = project_segment_to_canvas(view_projection, start, end, 640.0, 480.0)
            .expect("the segment's in-frustum portion should remain projectable");
        assert!(clipped.0 .2 >= 0.0 && clipped.0 .2 <= 1.0);
        assert!(clipped.1 .2 >= 0.0 && clipped.1 .2 <= 1.0);

        let bounds = CanvasBounds::new(0.0, 0.0, 640.0, 480.0);
        assert_eq!(
            pick_route_role_at_window_point(
                camera,
                bounds,
                320.0,
                240.0,
                &geometry,
                DischargeRoleId::ReturnConductor,
            ),
            Some(DischargeRoleId::ReturnConductor),
            "the visible route portion must remain pickable after near-plane clipping"
        );
    }

    fn assert_role_at_projected_point(
        camera: CameraState,
        role: DischargeRoleId,
        scene_point: Vec3,
        size: (f32, f32),
    ) {
        let bounds = CanvasBounds::new(91.0, 37.0, size.0, size.1);
        let (local_x, local_y) = project_point(camera, scene_point, size.0, size.1)
            .expect("sample point should project inside camera depth range");
        assert_eq!(
            pick_role_at_window_point(
                camera,
                bounds,
                bounds.origin_x + local_x,
                bounds.origin_y + local_y,
                DischargeRoleId::Battery,
            ),
            Some(role),
            "role {role:?} at {scene_point:?}"
        );
    }

    #[test]
    fn picking_hits_all_role_meshes_across_canvas_sizes_and_views() {
        let roles_and_samples = [
            (DischargeRoleId::Battery, Vec3::new(-2.2, 0.43, 0.0)),
            (
                DischargeRoleId::OutboundConductor,
                Vec3::new(-0.2, 1.0, -1.4),
            ),
            (DischargeRoleId::ReturnConductor, Vec3::new(-0.2, 1.0, 1.4)),
            (DischargeRoleId::ResistiveLoad, Vec3::new(1.8, 1.0, 0.0)),
        ];
        let default_camera = CameraState::default();
        // The second size matches the 600×381 logical GPU canvas in the native
        // 1000×700 compact workbench; the first keeps the larger prototype view covered.
        for size in [(1000.0, 700.0), (600.0, 381.0)] {
            for (role, point) in roles_and_samples {
                assert_role_at_projected_point(default_camera, role, point, size);
            }
        }

        let mut positive_x_camera = CameraState::default();
        positive_x_camera.snap_to_axis(AxisSide::PositiveX);
        assert_role_at_projected_point(
            positive_x_camera,
            DischargeRoleId::Battery,
            Vec3::new(-2.2, 0.43, 0.0),
            (1000.0, 700.0),
        );
        assert_role_at_projected_point(
            positive_x_camera,
            DischargeRoleId::ResistiveLoad,
            Vec3::new(1.8, 1.0, 0.0),
            (1000.0, 700.0),
        );

        let mut oblique_camera = CameraState::default();
        oblique_camera.orbit(83.0, -51.0);
        assert_role_at_projected_point(
            oblique_camera,
            DischargeRoleId::OutboundConductor,
            Vec3::new(-0.2, 1.0, -1.4),
            (1000.0, 700.0),
        );
    }

    #[test]
    fn picking_maps_window_logical_bounds_and_rejects_misses() {
        let camera = CameraState::default();
        let scene_point = Vec3::new(-2.2, 0.43, 0.0);
        // GPUI event coordinates and canvas bounds are logical pixels. This
        // uses a 2x physical backing size with the same aspect ratio.
        let bounds = CanvasBounds::new(91.0, 37.0, 500.0, 350.0);
        let (local_x, local_y) =
            project_point(camera, scene_point, bounds.width, bounds.height).unwrap();
        assert_eq!(
            pick_role_at_window_point(
                camera,
                bounds,
                bounds.origin_x + local_x,
                bounds.origin_y + local_y,
                DischargeRoleId::Battery,
            ),
            Some(DischargeRoleId::Battery)
        );
        assert_eq!(
            pick_role_at_window_point(
                camera,
                bounds,
                bounds.origin_x - 0.01,
                bounds.origin_y + local_y,
                DischargeRoleId::Battery,
            ),
            None
        );
        assert_eq!(
            pick_role_at_window_point(
                camera,
                bounds,
                bounds.origin_x + bounds.width,
                bounds.origin_y + local_y,
                DischargeRoleId::Battery,
            ),
            None
        );
        assert_eq!(
            pick_role_at_window_point(
                camera,
                CanvasBounds::default(),
                bounds.origin_x,
                bounds.origin_y,
                DischargeRoleId::Battery,
            ),
            None
        );
    }

    #[test]
    fn picking_chooses_nearest_role_and_ignores_unowned_decoration() {
        let triangle_at = |z| {
            [
                Vec3::new(-1.0, -1.0, z),
                Vec3::new(1.0, -1.0, z),
                Vec3::new(0.0, 1.0, z),
            ]
        };
        let ray = Ray {
            origin: Vec3::ZERO,
            direction: Vec3::Z,
        };
        let scene = IllustrativeScene {
            vertices: Vec::new(),
            pickable_meshes: vec![
                PickableMesh {
                    role: DischargeRoleId::Battery,
                    triangles: vec![triangle_at(3.0)],
                },
                PickableMesh {
                    role: DischargeRoleId::ResistiveLoad,
                    triangles: vec![triangle_at(1.0)],
                },
            ],
        };
        assert_eq!(scene.pick(ray), Some(DischargeRoleId::ResistiveLoad));

        // A visible decoration with no role ownership must never be selectable.
        let decoration = IllustrativeScene {
            vertices: triangle_at(1.0)
                .map(|position| super::vertex(position, [1.0; 4]))
                .to_vec(),
            pickable_meshes: Vec::new(),
        };
        assert_eq!(decoration.pick(ray), None);
    }

    #[test]
    fn rendered_scene_has_one_pick_mesh_per_stable_role() {
        let scene = super::scene(DischargeRoleId::Battery);
        let roles: Vec<_> = scene.pickable_meshes.iter().map(|mesh| mesh.role).collect();
        assert_eq!(roles.len(), DischargeRoleId::ALL.len());
        for expected in DischargeRoleId::ALL {
            assert_eq!(roles.iter().filter(|role| **role == expected).count(), 1);
        }
        let role_vertex_count: usize = scene
            .pickable_meshes
            .iter()
            .map(|mesh| mesh.triangles.len() * 3)
            .sum();
        assert!(scene.vertices.len() > role_vertex_count);
    }

    #[test]
    fn camera_controls_keep_orbit_and_zoom_in_valid_ranges() {
        let mut camera = CameraState::default();
        camera.orbit(400.0, 900.0);
        camera.zoom(100.0);
        let close = camera;
        camera.zoom(-100.0);
        let far = camera;

        assert!(close.distance >= 0.25);
        assert!(far.distance <= 3.0);
        assert!(close.pitch.abs() <= std::f32::consts::FRAC_PI_2);
    }

    #[test]
    fn reset_and_fit_keep_scene_bounds_inside_tall_and_landscape_views() {
        let mut camera = CameraState::default();
        for aspect in [0.35, 0.75, 1.0, 1.6] {
            assert_scene_fits(camera, aspect);
        }

        camera.orbit(140.0, -80.0);
        camera.zoom(3.0);
        camera.target += super::Vec3::new(2.0, 0.0, 0.0);
        camera.fit_scene();
        for aspect in [0.35, 1.6] {
            assert_scene_fits(camera, aspect);
        }
    }

    #[test]
    fn gizmo_projection_follows_orbit_but_not_camera_scale_or_translation() {
        let camera = CameraState::default();
        let default_markers = camera.orientation_markers();

        let mut orbited = camera;
        orbited.orbit(125.0, -73.0);
        assert_ne!(default_markers, orbited.orientation_markers());

        let mut moved_and_zoomed = orbited;
        moved_and_zoomed.zoom(4.0);
        moved_and_zoomed.target += super::Vec3::new(25.0, -4.0, 9.0);
        assert_eq!(
            orbited.orientation_markers(),
            moved_and_zoomed.orientation_markers()
        );
    }

    #[test]
    fn canonical_axis_snaps_face_the_selected_side_and_preserve_camera_fit() {
        for side in AxisSide::ALL {
            let mut camera = CameraState::default();
            camera.zoom(1.2);
            camera.target += super::Vec3::new(1.0, -2.0, 3.0);
            let previous_distance = camera.distance;
            let previous_target = camera.target;

            camera.snap_to_axis(side);

            assert!(camera.forward().dot(-side.vector()) > 0.99999, "{side:?}");
            assert_eq!(camera.distance, previous_distance);
            assert_eq!(camera.target, previous_target);
            assert!(camera
                .view_projection(1.0)
                .to_cols_array()
                .into_iter()
                .all(f32::is_finite));
        }
    }

    #[test]
    fn canonical_axis_indicators_show_depth_cues_and_leave_the_origin_ring_visible() {
        let canonical_views = [
            (
                AxisSide::PositiveX,
                AxisSide::PositiveX,
                AxisDepthCue::TowardCamera,
            ),
            (
                AxisSide::NegativeX,
                AxisSide::PositiveX,
                AxisDepthCue::AwayFromCamera,
            ),
            (
                AxisSide::PositiveY,
                AxisSide::PositiveY,
                AxisDepthCue::TowardCamera,
            ),
            (
                AxisSide::NegativeY,
                AxisSide::PositiveY,
                AxisDepthCue::AwayFromCamera,
            ),
            (
                AxisSide::PositiveZ,
                AxisSide::PositiveZ,
                AxisDepthCue::TowardCamera,
            ),
            (
                AxisSide::NegativeZ,
                AxisSide::PositiveZ,
                AxisDepthCue::AwayFromCamera,
            ),
        ];

        assert!(
            origin_ring_is_visible_over_depth_cue(
                super::VIEW_GIZMO_DEPTH_CUE_DIAMETER_PX,
                super::VIEW_GIZMO_ORIGIN_DIAMETER_PX,
            ),
            "the origin ring should remain visible over the larger depth marker"
        );

        for (view_side, aligned_axis, expected_cue) in canonical_views {
            let mut camera = CameraState::default();
            camera.snap_to_axis(view_side);
            let indicators = camera.orientation_indicators();
            let aligned: Vec<_> = indicators
                .iter()
                .filter(|indicator| indicator.depth_cue.is_some())
                .collect();

            assert_eq!(aligned.len(), 1, "unexpected aligned axes in {view_side:?}");
            let indicator = aligned[0];
            assert_eq!(indicator.side, aligned_axis, "{view_side:?}");
            assert_eq!(indicator.depth_cue, Some(expected_cue), "{view_side:?}");
            assert!(indicator.x.hypot(indicator.y) <= super::AXIS_ALIGNMENT_THRESHOLD_PX);
            assert!(indicators
                .iter()
                .filter(|other| other.side != aligned_axis)
                .all(|other| {
                    other.depth_cue.is_none()
                        && other.x.hypot(other.y) > super::AXIS_ALIGNMENT_THRESHOLD_PX
                }));
        }
    }

    fn origin_ring_is_visible_over_depth_cue(
        depth_cue_diameter: f32,
        origin_diameter: f32,
    ) -> bool {
        origin_diameter > 0.0 && depth_cue_diameter > origin_diameter
    }

    #[test]
    fn fixed_snap_targets_are_unique_and_independent_of_camera_pose() {
        let mut coordinates = Vec::new();
        for side in AxisSide::ALL {
            let (column, row) = side.control_grid();
            assert!(column < 2 && row < 3, "out of grid: {side:?}");
            coordinates.push((column, row));
        }

        coordinates.sort_unstable();
        coordinates.dedup();
        assert_eq!(coordinates.len(), AxisSide::ALL.len());
        assert_eq!(AxisSide::PositiveX.control_grid(), (0, 0));
        assert_eq!(AxisSide::NegativeX.control_grid(), (1, 0));
        assert_eq!(AxisSide::PositiveY.control_grid(), (0, 1));
        assert_eq!(AxisSide::NegativeY.control_grid(), (1, 1));
        assert_eq!(AxisSide::PositiveZ.control_grid(), (0, 2));
        assert_eq!(AxisSide::NegativeZ.control_grid(), (1, 2));

        let (panel_width, panel_height) = (super::VIEW_GIZMO_WIDTH_PX, super::VIEW_GIZMO_HEIGHT_PX);
        let (origin_x, origin_y) = super::VIEW_SNAP_CONTROL_ORIGIN_PX;
        let (button_width, button_height) = super::VIEW_SNAP_CONTROL_SIZE_PX;
        let (pitch_x, pitch_y) = super::VIEW_SNAP_CONTROL_PITCH_PX;
        assert!(pitch_x >= button_width && pitch_y >= button_height);
        assert!(
            button_height >= 24.0,
            "snap hit targets must be at least 24 px high"
        );
        let max_right = origin_x + pitch_x + button_width;
        let max_bottom = origin_y + 2.0 * pitch_y + button_height;
        assert!(max_right <= panel_width, "buttons exceed panel width");
        assert!(max_bottom <= panel_height, "buttons exceed panel height");

        let (triad_x, triad_y) = super::VIEW_GIZMO_TRIAD_CENTER_PX;
        let triad_radius = super::VIEW_INDICATOR_RADIUS_PX;
        assert!(
            super::VIEW_GIZMO_CAMERA_HEADING_ORIGIN_PX.0
                + super::VIEW_GIZMO_CAMERA_HEADING_WIDTH_PX
                <= super::VIEW_GIZMO_LEGEND_ORIGIN_PX.0,
            "camera-axis heading must not collide with the axis legend"
        );
        assert!(triad_x - triad_radius >= 0.0 && triad_x + triad_radius <= panel_width);
        assert!(
            triad_y - triad_radius >= 0.0
                && triad_y + triad_radius < super::VIEW_GIZMO_SNAP_HEADING_ORIGIN_PX.1
        );

        // The app's minimum window is 1000×700; a corner anchored panel of this
        // fixed size remains inside that envelope with its documented margin.
        let (window_width, window_height) = (1000.0, 700.0);
        assert!(panel_width + 2.0 * super::VIEW_GIZMO_MARGIN_PX <= window_width);
        assert!(panel_height + 2.0 * super::VIEW_GIZMO_MARGIN_PX <= window_height);
    }

    #[test]
    fn collapsed_view_controls_keep_a_small_discoverable_footprint() {
        let collapsed_width = super::VIEW_CONTROLS_TOGGLE_WIDTH_PX;
        let collapsed_height = super::VIEW_CONTROLS_TOGGLE_HEIGHT_PX;
        let expanded_area = super::VIEW_GIZMO_WIDTH_PX * super::VIEW_GIZMO_HEIGHT_PX;
        let collapsed_area = collapsed_width * collapsed_height;

        assert!(collapsed_width < super::VIEW_GIZMO_WIDTH_PX);
        assert!(collapsed_height < super::VIEW_GIZMO_HEIGHT_PX);
        assert!(collapsed_area * 8.0 < expanded_area);

        // The client minimum is 1000×700. Check the corner control itself and
        // the expanded snap panel remain inside both reviewed client sizes.
        for (window_width, window_height) in [(1000.0, 700.0), (1256.0, 756.0)] {
            for (panel_width, panel_height) in [
                (collapsed_width, collapsed_height),
                (super::VIEW_GIZMO_WIDTH_PX, super::VIEW_GIZMO_HEIGHT_PX),
            ] {
                assert!(
                    panel_width + 2.0 * super::VIEW_GIZMO_MARGIN_PX <= window_width,
                    "view control width exceeds {window_width} px client"
                );
                assert!(
                    panel_height + 2.0 * super::VIEW_GIZMO_MARGIN_PX <= window_height,
                    "view control height exceeds {window_height} px client"
                );
            }
        }
    }

    #[test]
    fn triad_stem_endpoints_and_arrowheads_remain_inside_widget_at_canonical_and_oblique_views() {
        let (panel_width, panel_height) = (super::VIEW_GIZMO_WIDTH_PX, super::VIEW_GIZMO_HEIGHT_PX);
        let (center_x, center_y) = super::VIEW_GIZMO_TRIAD_CENTER_PX;
        let radius = super::VIEW_INDICATOR_RADIUS_PX;
        let arrow_extent = 7.0;

        let mut cameras: Vec<CameraState> = AxisSide::ALL
            .into_iter()
            .map(|side| {
                let mut camera = CameraState::default();
                camera.snap_to_axis(side);
                camera
            })
            .collect();
        let mut oblique = CameraState::default();
        oblique.orbit(37.0, -19.0);
        cameras.push(oblique);

        for camera in cameras {
            for (_, x, y) in camera.orientation_markers() {
                assert!(x.is_finite() && y.is_finite());
                assert!(x.abs() <= radius + 1.0e-5);
                assert!(y.abs() <= radius + 1.0e-5);
                assert!(center_x + x - arrow_extent >= 0.0);
                assert!(center_x + x + arrow_extent <= panel_width);
                assert!(center_y + y - arrow_extent >= 0.0);
                assert!(center_y + y + arrow_extent < super::VIEW_GIZMO_SNAP_HEADING_ORIGIN_PX.1);
                assert!(center_y + y + arrow_extent <= panel_height);
            }
        }
    }

    #[test]
    fn projected_triad_rotates_continuously_during_small_orbits_at_all_six_snaps() {
        let drags = [(-0.5, 0.0), (0.5, 0.0), (0.0, -0.5), (0.0, 0.5)];
        for side in AxisSide::ALL {
            for (delta_x, delta_y) in drags {
                let mut camera = CameraState::default();
                camera.snap_to_axis(side);
                let mut previous_markers = camera.orientation_markers();

                for step in 0..160 {
                    camera.orbit(delta_x, delta_y);
                    let markers = camera.orientation_markers();
                    assert_eq!(
                        markers.map(|marker| marker.0),
                        [
                            AxisSide::PositiveX,
                            AxisSide::PositiveY,
                            AxisSide::PositiveZ,
                        ]
                    );
                    for (old, new) in previous_markers.iter().zip(&markers) {
                        assert!(new.1.is_finite() && new.2.is_finite());
                        let motion = (new.1 - old.1).hypot(new.2 - old.2);
                        assert!(
                            motion <= 0.2,
                            "triad marker jumped for {side:?} drag ({delta_x}, {delta_y}) step {step}: {old:?} -> {new:?} ({motion}px)"
                        );
                    }
                    previous_markers = markers;
                    assert_view_is_finite(camera, side);
                }
            }
        }
    }

    #[test]
    fn vertical_snaps_keep_basis_and_gizmo_continuous_during_orbit_and_pan() {
        for (side, vertical_drag) in [(AxisSide::PositiveY, -1.0), (AxisSide::NegativeY, 1.0)] {
            let mut camera = CameraState::default();
            camera.snap_to_axis(side);
            let pole_pitch = camera.pitch;
            let pole_basis = camera.basis();
            let pole_markers = camera.orientation_markers();

            camera.orbit(2.0, 0.0);
            assert_eq!(
                camera.pitch, pole_pitch,
                "horizontal drag moved {side:?} off pole"
            );
            assert_basis_near(pole_basis, camera.basis(), 0.99, side);
            assert_triad_finite_and_close(&pole_markers, &camera.orientation_markers(), 2.0, side);
            assert_view_is_finite(camera, side);

            let before_vertical_drag = camera;
            let before_vertical_basis = camera.basis();
            let before_vertical_markers = camera.orientation_markers();
            camera.orbit(0.0, vertical_drag);
            assert!(
                (camera.pitch - (before_vertical_drag.pitch + vertical_drag * 0.008)).abs() < 1e-6,
                "vertical drag was clamped away from the pole for {side:?}"
            );
            assert_basis_near(before_vertical_basis, camera.basis(), 0.99, side);
            assert_triad_finite_and_close(
                &before_vertical_markers,
                &camera.orientation_markers(),
                2.0,
                side,
            );
            assert_view_is_finite(camera, side);

            let before_pan = camera.target;
            camera.pan(1.0, -1.0);
            assert!(camera.target.is_finite());
            assert_ne!(camera.target, before_pan);
            assert_view_is_finite(camera, side);
        }
    }

    #[test]
    fn triad_projection_is_finite_and_tracks_axes_over_a_deterministic_view_grid() {
        for yaw_step in 0..16 {
            for pitch in [
                -std::f32::consts::FRAC_PI_2,
                -1.1,
                -0.5,
                0.0,
                0.5,
                1.1,
                std::f32::consts::FRAC_PI_2,
            ] {
                let camera = CameraState {
                    yaw: yaw_step as f32 * std::f32::consts::TAU / 16.0,
                    pitch,
                    ..CameraState::default()
                };
                let markers = camera.orientation_markers();
                for (marker, expected_axis) in
                    markers
                        .iter()
                        .zip([super::Vec3::X, super::Vec3::Y, super::Vec3::Z])
                {
                    let (_, right, up) = camera.basis();
                    assert!(
                        (marker.1 - expected_axis.dot(right) * super::VIEW_INDICATOR_RADIUS_PX)
                            .abs()
                            < 1e-5
                    );
                    assert!(
                        (marker.2 + expected_axis.dot(up) * super::VIEW_INDICATOR_RADIUS_PX).abs()
                            < 1e-5
                    );
                    assert!(marker.1.is_finite() && marker.2.is_finite());
                }
            }
        }
    }

    fn assert_basis_near(
        before: (super::Vec3, super::Vec3, super::Vec3),
        after: (super::Vec3, super::Vec3, super::Vec3),
        minimum_dot: f32,
        side: AxisSide,
    ) {
        for (before_vector, after_vector) in [
            (before.0, after.0),
            (before.1, after.1),
            (before.2, after.2),
        ] {
            assert!(
                before_vector.dot(after_vector) > minimum_dot,
                "camera basis jumped for {side:?}: {before_vector:?} -> {after_vector:?}"
            );
        }
    }

    fn assert_triad_finite_and_close(
        before: &[(AxisSide, f32, f32); 3],
        after: &[(AxisSide, f32, f32); 3],
        maximum_motion: f32,
        side: AxisSide,
    ) {
        for (old, new) in before.iter().zip(after) {
            assert_eq!(old.0, new.0);
            assert!(
                new.1.is_finite() && new.2.is_finite(),
                "non-finite marker at {side:?}"
            );
            assert!(
                (new.1 - old.1).hypot(new.2 - old.2) <= maximum_motion,
                "marker jumped for {side:?}: {old:?} -> {new:?}"
            );
        }
    }

    fn assert_view_is_finite(camera: CameraState, side: AxisSide) {
        assert!(
            camera
                .view_projection(1.0)
                .to_cols_array()
                .into_iter()
                .all(f32::is_finite),
            "non-finite view matrix after camera interaction at {side:?}"
        );
    }

    fn assert_scene_fits(camera: CameraState, aspect: f32) {
        use super::{SCENE_BOUND_MAX, SCENE_BOUND_MIN};

        let view_projection = camera.view_projection(aspect);
        for x in [SCENE_BOUND_MIN.x, SCENE_BOUND_MAX.x] {
            for y in [SCENE_BOUND_MIN.y, SCENE_BOUND_MAX.y] {
                for z in [SCENE_BOUND_MIN.z, SCENE_BOUND_MAX.z] {
                    let projected = view_projection.project_point3(super::Vec3::new(x, y, z));
                    assert!(
                        projected.x.abs() < 0.9,
                        "x={}; aspect={aspect}",
                        projected.x
                    );
                    assert!(
                        projected.y.abs() < 0.9,
                        "y={}; aspect={aspect}",
                        projected.y
                    );
                }
            }
        }
    }
}
