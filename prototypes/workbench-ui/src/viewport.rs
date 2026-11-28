//! Depth-tested, same-device wgpu rendering for the illustrative 3D layout preview.
//!
//! Scene coordinates are schematic only. They are not tied to physical geometry,
//! dimensions, or field results from the simulation engine.

use std::{cell::RefCell, rc::Rc, sync::Arc};

use anyhow::{Context as _, Result};
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};
use gpui::{Corners, GpuCanvasContext};
use gpui_interop::{attach, WgpuSurface};
use gpui_wgpu::{ImportedTextureExt as _, WgpuRenderer};

use crate::{Part, ACCENT};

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
#[derive(Clone, Copy, Debug)]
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

impl CameraState {
    pub fn orbit(&mut self, delta_x: f32, delta_y: f32) {
        self.yaw -= delta_x * 0.008;
        self.pitch = (self.pitch + delta_y * 0.008).clamp(-1.42, 1.42);
    }

    pub fn pan(&mut self, delta_x: f32, delta_y: f32) {
        let forward = self.forward();
        let right = forward.cross(Vec3::Y).normalize_or_zero();
        let up = right.cross(forward).normalize_or_zero();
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

    fn forward(self) -> Vec3 {
        Vec3::new(
            self.pitch.cos() * self.yaw.sin(),
            -self.pitch.sin(),
            -self.pitch.cos() * self.yaw.cos(),
        )
        .normalize()
    }

    fn view_projection(self, aspect: f32) -> Mat4 {
        let fitted_distance = self.distance * Self::fit_distance(aspect);
        let eye = self.target - self.forward() * fitted_distance;
        let view = Mat4::look_at_rh(eye, self.target, Vec3::Y);
        let projection = Mat4::perspective_rh(CAMERA_FOV_RADIANS, aspect.max(0.05), 0.05, 100.0);
        projection * view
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

pub type SharedViewport = Rc<RefCell<Option<Viewport>>>;

pub fn shared() -> SharedViewport {
    Rc::new(RefCell::new(None))
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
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
        selected: Part,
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

        let vertices = scene(selected);
        anyhow::ensure!(
            vertices.len() <= VERTEX_CAPACITY,
            "3D preview vertex buffer is too small"
        );
        self.queue
            .write_buffer(&self.vertices, 0, bytemuck::cast_slice(&vertices));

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
            pass.draw(0..vertices.len() as u32, 0..1);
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

fn scene(selected: Part) -> Vec<Vertex> {
    let mut vertices = Vec::with_capacity(3_000);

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

    let battery_body = if selected == Part::Battery {
        color(ACCENT)
    } else {
        color(0x495a69)
    };
    emit_box(
        &mut vertices,
        Vec3::new(-2.2, 0.43, 0.0),
        Vec3::new(0.50, 0.40, 0.48),
        battery_body,
    );
    let terminal_color = if selected == Part::Battery {
        color(ACCENT)
    } else {
        color(0xf3c969)
    };
    emit_cylinder(
        &mut vertices,
        Vec3::new(-2.2, 0.82, -0.20),
        Vec3::new(-2.2, 1.00, -0.20),
        0.09,
        terminal_color,
    );
    emit_cylinder(
        &mut vertices,
        Vec3::new(-2.2, 0.82, 0.20),
        Vec3::new(-2.2, 1.00, 0.20),
        0.09,
        terminal_color,
    );

    let outbound = if selected == Part::Outbound {
        color(ACCENT)
    } else {
        color(0x55b9ea)
    };
    emit_route(
        &mut vertices,
        &[
            Vec3::new(-2.2, 1.00, -0.20),
            Vec3::new(-2.2, 1.00, -1.40),
            Vec3::new(1.8, 1.00, -1.40),
            Vec3::new(1.8, 1.00, -0.28),
        ],
        0.052,
        outbound,
    );

    let load = if selected == Part::Load {
        color(ACCENT)
    } else {
        color(0xa895ee)
    };
    emit_cylinder(
        &mut vertices,
        Vec3::new(1.8, 1.00, -0.28),
        Vec3::new(1.8, 1.00, 0.28),
        0.14,
        load,
    );
    emit_cylinder(
        &mut vertices,
        Vec3::new(1.8, 1.00, -0.38),
        Vec3::new(1.8, 1.00, -0.28),
        0.065,
        load,
    );
    emit_cylinder(
        &mut vertices,
        Vec3::new(1.8, 1.00, 0.28),
        Vec3::new(1.8, 1.00, 0.38),
        0.065,
        load,
    );

    let return_wire = if selected == Part::Return {
        color(ACCENT)
    } else {
        color(0xf0a365)
    };
    emit_route(
        &mut vertices,
        &[
            Vec3::new(1.8, 1.00, 0.38),
            Vec3::new(1.8, 1.00, 1.40),
            Vec3::new(-2.2, 1.00, 1.40),
            Vec3::new(-2.2, 1.00, 0.20),
        ],
        0.052,
        return_wire,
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

    vertices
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
    use super::CameraState;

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
        assert!((close.pitch).abs() <= 1.42);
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
