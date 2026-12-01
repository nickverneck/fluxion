//! Depth-tested, same-device wgpu rendering for the illustrative 3D layout preview.
//!
//! Scene coordinates are schematic only. They are not tied to physical geometry,
//! dimensions, or field results from the simulation engine.

use std::{cell::RefCell, rc::Rc, sync::Arc};

use anyhow::{Context as _, Result};
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3, Vec4};
use gpui::{Corners, GpuCanvasContext};
use gpui_interop::{attach, WgpuSurface};
use gpui_wgpu::{ImportedTextureExt as _, WgpuRenderer};

use crate::{DischargeRoleId, ACCENT};

const COLOR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const VERTEX_CAPACITY: usize = 16_384;
const CAMERA_FOV_RADIANS: f32 = 45_f32.to_radians();
const SCENE_TARGET: Vec3 = Vec3::new(-0.2, 0.82, 0.0);
// Encloses the battery, both conductor routes, the load, terminals, and axis cue.
// The grid is a view aid and is deliberately excluded from fit-to-scene bounds.
const SCENE_BOUND_MIN: Vec3 = Vec3::new(-2.72, 0.02, -1.46);
const SCENE_BOUND_MAX: Vec3 = Vec3::new(2.30, 1.64, 1.46);

const SHADER: &str = r#"
struct Camera { view_projection: mat4x4<f32> };
@group(0) @binding(0) var<uniform> camera: Camera;

struct Out {
    @builtin(position) position: vec4<f32>,
    @location(0) color: vec4<f32>,
};

@vertex fn vs(@location(0) position: vec3<f32>, @location(1) color: vec4<f32>) -> Out {
    var out: Out;
    out.position = camera.view_projection * vec4<f32>(position, 1.0);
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
}

impl Default for CameraState {
    fn default() -> Self {
        Self {
            yaw: 0.72,
            pitch: 0.50,
            distance: 1.0,
            target: SCENE_TARGET,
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
        let scale = self.distance * 0.014;
        self.target += right * (-delta_x * scale) + up * (delta_y * scale);
    }

    pub fn zoom(&mut self, wheel_delta: f32) {
        self.distance = (self.distance * (-wheel_delta * 0.12).exp()).clamp(0.25, 3.0);
    }

    /// Frames the full illustrative scene while preserving the current orbit.
    pub fn fit_scene(&mut self) {
        self.target = SCENE_TARGET;
        self.distance = 1.0;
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
        let fitted_distance = self.distance * Self::fit_distance(aspect);
        let (forward, _, up) = self.basis();
        let eye = self.target - forward * fitted_distance;
        let view = Mat4::look_at_rh(eye, self.target, up);
        let projection = Mat4::perspective_rh(CAMERA_FOV_RADIANS, aspect.max(0.05), 0.05, 100.0);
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
    fn fit_distance(aspect: f32) -> f32 {
        let radius = (SCENE_BOUND_MAX - SCENE_BOUND_MIN).length() * 0.5;
        let half_vertical_fov = CAMERA_FOV_RADIANS * 0.5;
        let half_horizontal_fov = (half_vertical_fov.tan() * aspect.max(0.05)).atan();
        let limiting_half_fov = half_vertical_fov.min(half_horizontal_fov);
        radius / limiting_half_fov.sin() * 1.12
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
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct CameraUniform {
    view_projection: [[f32; 4]; 4],
}

pub struct Viewport {
    device: Arc<wgpu::Device>,
    queue: Arc<wgpu::Queue>,
    surface: WgpuSurface,
    _depth_texture: wgpu::Texture,
    depth_view: wgpu::TextureView,
    pipeline: wgpu::RenderPipeline,
    camera_buffer: wgpu::Buffer,
    camera_bind_group: wgpu::BindGroup,
    vertices: wgpu::Buffer,
    size: (u32, u32),
}

impl Viewport {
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
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("electrocad-3d-layout-pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Vertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x4],
                })],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::LessEqual),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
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
        });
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

        Ok(Self {
            device,
            queue,
            surface,
            _depth_texture: depth_texture,
            depth_view,
            pipeline,
            camera_buffer,
            camera_bind_group,
            vertices,
            size,
        })
    }

    pub fn draw(
        &mut self,
        gpu: &mut GpuCanvasContext,
        width: u32,
        height: u32,
        selected: DischargeRoleId,
        camera: CameraState,
    ) -> Result<()> {
        let size = (width.max(1), height.max(1));
        if size != self.size {
            self.surface.resize(&self.device, size.0, size.1)?;
            (self._depth_texture, self.depth_view) = create_depth(&self.device, size);
            self.size = size;
        }

        let aspect = size.0 as f32 / size.1 as f32;
        let uniform = CameraUniform {
            view_projection: camera.view_projection(aspect).to_cols_array_2d(),
        };
        self.queue
            .write_buffer(&self.camera_buffer, 0, bytemuck::bytes_of(&uniform));

        let scene = scene(selected);
        anyhow::ensure!(
            scene.vertices.len() <= VERTEX_CAPACITY,
            "3D preview vertex buffer is too small"
        );
        self.queue
            .write_buffer(&self.vertices, 0, bytemuck::cast_slice(&scene.vertices));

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
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.camera_bind_group, &[]);
            pass.set_vertex_buffer(0, self.vertices.slice(..));
            pass.draw(0..scene.vertices.len() as u32, 0..1);
        }
        self.queue.submit(Some(encoder.finish()));
        gpu.paint_texture(
            self.surface.view().to_imported_handle()?,
            Corners::default(),
            1.0,
            false,
        );
        Ok(())
    }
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
        pick_role_at_window_point, AxisDepthCue, AxisSide, CameraState, CanvasBounds,
        IllustrativeScene, PickableMesh, Ray,
    };
    use crate::DischargeRoleId;
    use glam::Vec3;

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
