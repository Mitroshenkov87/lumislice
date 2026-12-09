use crate::analysis::{FaceHighlight, HighlightMap};
use crate::scene::{ModelId, Scene, SceneModel};
use crate::theme;
use eframe::egui::{self, PaintCallbackInfo};
use eframe::egui_wgpu::{self, wgpu};
use std::num::NonZeroU64;
use std::sync::Arc;
use wgpu::util::DeviceExt as _;

#[derive(Clone, Copy, Debug)]
pub struct Orbit {
    pub yaw: f32,
    pub pitch: f32,
    pub zoom: f32,
}

impl Default for Orbit {
    fn default() -> Self {
        Self {
            yaw: -2.35,
            pitch: 0.65,
            zoom: 1.0,
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Vertex {
    position: [f32; 3],
    normal: [f32; 3],
    color: [f32; 4],
}

struct ViewportResources {
    pipeline: wgpu::RenderPipeline,
    camera_bind_group: wgpu::BindGroup,
    camera_buffer: wgpu::Buffer,
}

struct FrameGeometry {
    vertex_buffer: wgpu::Buffer,
    vertex_count: u32,
}

pub fn initialize(cc: &eframe::CreationContext<'_>) {
    let Some(render_state) = cc.wgpu_render_state.as_ref() else {
        return;
    };
    let device = &render_state.device;
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("Lumislice viewport"),
        source: wgpu::ShaderSource::Wgsl(include_str!("viewport.wgsl").into()),
    });
    let camera_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Lumislice camera layout"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::VERTEX,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: NonZeroU64::new(64),
            },
            count: None,
        }],
    });
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("Lumislice viewport layout"),
        bind_group_layouts: &[Some(&camera_layout)],
        immediate_size: 0,
    });
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("Lumislice viewport pipeline"),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_main"),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: size_of::<Vertex>() as wgpu::BufferAddress,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &wgpu::vertex_attr_array![
                    0 => Float32x3,
                    1 => Float32x3,
                    2 => Float32x4
                ],
            })],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs_main"),
            targets: &[Some(wgpu::ColorTargetState {
                format: render_state.target_format,
                blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        }),
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            cull_mode: None,
            ..Default::default()
        },
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    });
    let camera_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("Lumislice camera"),
        contents: bytemuck::cast_slice(&[0.0_f32; 16]),
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
    });
    let camera_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("Lumislice camera bind group"),
        layout: &camera_layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: camera_buffer.as_entire_binding(),
        }],
    });
    render_state
        .renderer
        .write()
        .callback_resources
        .insert(ViewportResources {
            pipeline,
            camera_bind_group,
            camera_buffer,
        });
}

pub fn show(
    ui: &mut egui::Ui,
    scene: &Scene,
    plate: [f32; 2],
    highlights: &Arc<HighlightMap>,
    orbit: &mut Orbit,
) -> Option<ModelId> {
    let available = ui.available_size().max(egui::vec2(240.0, 240.0));
    let (rect, response) = ui.allocate_exact_size(available, egui::Sense::click_and_drag());
    let drag = response.drag_motion();
    orbit.yaw += drag.x * 0.008;
    orbit.pitch = (orbit.pitch - drag.y * 0.008).clamp(0.12, 1.45);
    if response.hovered() {
        let scroll = ui.input(|input| input.smooth_scroll_delta.y);
        orbit.zoom = (orbit.zoom * (scroll * 0.001).exp()).clamp(0.35, 4.0);
    }
    let camera = Camera::new(
        plate,
        scene.models(),
        *orbit,
        rect.width() / rect.height().max(1.0),
    );
    let picked = if response.clicked() {
        response
            .interact_pointer_pos()
            .and_then(|position| pick_model(scene.models(), &camera, rect, position))
    } else {
        None
    };
    ui.painter().rect_filled(rect, 10.0, theme::VIEWPORT);
    ui.painter().add(egui_wgpu::Callback::new_paint_callback(
        rect,
        ViewportCallback {
            models: scene.models().to_vec(),
            selected: scene.selected(),
            plate,
            highlights: Arc::clone(highlights),
            orbit: *orbit,
            aspect: rect.width() / rect.height().max(1.0),
        },
    ));
    picked
}

struct ViewportCallback {
    models: Vec<SceneModel>,
    selected: Option<ModelId>,
    plate: [f32; 2],
    highlights: Arc<HighlightMap>,
    orbit: Orbit,
    aspect: f32,
}

impl egui_wgpu::CallbackTrait for ViewportCallback {
    fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        _screen_descriptor: &egui_wgpu::ScreenDescriptor,
        _egui_encoder: &mut wgpu::CommandEncoder,
        resources: &mut egui_wgpu::CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        let camera = Camera::new(self.plate, &self.models, self.orbit, self.aspect);
        if let Some(viewport) = resources.get::<ViewportResources>() {
            queue.write_buffer(
                &viewport.camera_buffer,
                0,
                bytemuck::cast_slice(&camera.view_projection),
            );
        }
        let vertices = build_vertices(
            self.plate,
            &self.models,
            self.selected,
            &self.highlights,
            &camera,
        );
        if !vertices.is_empty() {
            let vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Lumislice frame geometry"),
                contents: bytemuck::cast_slice(&vertices),
                usage: wgpu::BufferUsages::VERTEX,
            });
            resources.insert(FrameGeometry {
                vertex_buffer,
                vertex_count: vertices.len() as u32,
            });
        }
        Vec::new()
    }

    fn paint(
        &self,
        _info: PaintCallbackInfo,
        render_pass: &mut wgpu::RenderPass<'static>,
        resources: &egui_wgpu::CallbackResources,
    ) {
        let (Some(viewport), Some(frame)) = (
            resources.get::<ViewportResources>(),
            resources.get::<FrameGeometry>(),
        ) else {
            return;
        };
        render_pass.set_pipeline(&viewport.pipeline);
        render_pass.set_bind_group(0, &viewport.camera_bind_group, &[]);
        render_pass.set_vertex_buffer(0, frame.vertex_buffer.slice(..));
        render_pass.draw(0..frame.vertex_count, 0..1);
    }
}

#[derive(Clone, Copy)]
struct Camera {
    eye: [f32; 3],
    forward: [f32; 3],
    right: [f32; 3],
    up: [f32; 3],
    fov_y: f32,
    view_projection: [f32; 16],
}

impl Camera {
    fn new(plate: [f32; 2], models: &[SceneModel], orbit: Orbit, aspect: f32) -> Self {
        let model_height = models
            .iter()
            .map(|model| model.world_bounds().1[2])
            .fold(0.0_f32, f32::max);
        let scene_size = plate[0].max(plate[1]).max(model_height * 1.5);
        let target = [plate[0] * 0.5, plate[1] * 0.5, model_height * 0.15];
        let distance = scene_size * 1.75 / orbit.zoom;
        let eye = add(
            target,
            [
                distance * orbit.pitch.cos() * orbit.yaw.cos(),
                distance * orbit.pitch.cos() * orbit.yaw.sin(),
                distance * orbit.pitch.sin(),
            ],
        );
        let forward = normalize(sub(target, eye));
        let right = normalize(cross(forward, [0.0, 0.0, 1.0]));
        let up = cross(right, forward);
        let fov_y = 45.0_f32.to_radians();
        let view = look_at(eye, target, [0.0, 0.0, 1.0]);
        let projection = perspective(fov_y, aspect, distance * 0.001, distance * 8.0);
        Self {
            eye,
            forward,
            right,
            up,
            fov_y,
            view_projection: multiply(projection, view),
        }
    }

    fn depth(&self, point: [f32; 3]) -> f32 {
        dot(sub(point, self.eye), self.forward)
    }

    fn ray(&self, rect: egui::Rect, position: egui::Pos2, aspect: f32) -> [f32; 3] {
        let ndc_x = (position.x - rect.left()) / rect.width().max(1.0) * 2.0 - 1.0;
        let ndc_y = 1.0 - (position.y - rect.top()) / rect.height().max(1.0) * 2.0;
        let half_fov = (self.fov_y * 0.5).tan();
        normalize(add(
            self.forward,
            add(
                scale(self.right, ndc_x * half_fov * aspect),
                scale(self.up, ndc_y * half_fov),
            ),
        ))
    }
}

fn pick_model(
    models: &[SceneModel],
    camera: &Camera,
    rect: egui::Rect,
    position: egui::Pos2,
) -> Option<ModelId> {
    let aspect = rect.width() / rect.height().max(1.0);
    let direction = camera.ray(rect, position, aspect);
    models
        .iter()
        .filter_map(|model| {
            let (lo, hi) = model.world_bounds();
            ray_aabb(camera.eye, direction, lo, hi).map(|distance| (distance, model.id))
        })
        .min_by(|left, right| left.0.total_cmp(&right.0))
        .map(|(_, id)| id)
}

fn ray_aabb(origin: [f32; 3], direction: [f32; 3], lo: [f32; 3], hi: [f32; 3]) -> Option<f32> {
    let mut near = f32::NEG_INFINITY;
    let mut far = f32::INFINITY;
    for axis in 0..3 {
        if direction[axis].abs() < f32::EPSILON {
            if origin[axis] < lo[axis] || origin[axis] > hi[axis] {
                return None;
            }
            continue;
        }
        let first = (lo[axis] - origin[axis]) / direction[axis];
        let second = (hi[axis] - origin[axis]) / direction[axis];
        near = near.max(first.min(second));
        far = far.min(first.max(second));
        if near > far {
            return None;
        }
    }
    (far >= 0.0).then_some(near.max(0.0))
}

fn build_vertices(
    plate: [f32; 2],
    models: &[SceneModel],
    selected: Option<ModelId>,
    highlights: &HighlightMap,
    camera: &Camera,
) -> Vec<Vertex> {
    let mut vertices = Vec::new();
    push_quad(
        &mut vertices,
        [0.0, 0.0, -0.08],
        [plate[0], 0.0, -0.08],
        [plate[0], plate[1], -0.08],
        [0.0, plate[1], -0.08],
        [0.10, 0.035, 0.13, 1.0],
    );
    let divisions = 20;
    let line_width = plate[0].max(plate[1]) / 700.0;
    for index in 0..=divisions {
        let x = plate[0] * index as f32 / divisions as f32;
        let y = plate[1] * index as f32 / divisions as f32;
        let color = if index == 0 || index == divisions {
            [0.75, 0.43, 0.16, 1.0]
        } else {
            [0.30, 0.13, 0.34, 1.0]
        };
        push_quad(
            &mut vertices,
            [x - line_width, 0.0, -0.04],
            [x + line_width, 0.0, -0.04],
            [x + line_width, plate[1], -0.04],
            [x - line_width, plate[1], -0.04],
            color,
        );
        push_quad(
            &mut vertices,
            [0.0, y - line_width, -0.03],
            [plate[0], y - line_width, -0.03],
            [plate[0], y + line_width, -0.03],
            [0.0, y + line_width, -0.03],
            color,
        );
    }
    let mut triangles = Vec::new();
    for model in models {
        let base_color = if selected == Some(model.id) {
            [0.95, 0.70, 0.20, 1.0]
        } else {
            [0.61, 0.29, 0.88, 1.0]
        };
        let world_mesh = model.world_mesh();
        for (index, triangle) in world_mesh.tris.iter().enumerate() {
            let color = match highlights
                .get(&model.id)
                .and_then(|faces| faces.get(index))
                .copied()
                .unwrap_or_default()
            {
                FaceHighlight::None => base_color,
                FaceHighlight::Overhang => [1.0, 0.32, 0.08, 1.0],
                FaceHighlight::Island => [1.0, 0.08, 0.18, 1.0],
            };
            let normal = normalize(cross(
                sub(triangle[1], triangle[0]),
                sub(triangle[2], triangle[0]),
            ));
            let center = scale(add(add(triangle[0], triangle[1]), triangle[2]), 1.0 / 3.0);
            triangles.push((camera.depth(center), *triangle, normal, color));
        }
    }
    triangles.sort_by(|left, right| right.0.total_cmp(&left.0));
    for (_, triangle, normal, color) in triangles {
        for position in triangle {
            vertices.push(Vertex {
                position,
                normal,
                color,
            });
        }
    }
    vertices
}

fn push_quad(
    vertices: &mut Vec<Vertex>,
    a: [f32; 3],
    b: [f32; 3],
    c: [f32; 3],
    d: [f32; 3],
    color: [f32; 4],
) {
    for position in [a, b, c, a, c, d] {
        vertices.push(Vertex {
            position,
            normal: [0.0, 0.0, 1.0],
            color,
        });
    }
}

fn add(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn scale(value: [f32; 3], factor: f32) -> [f32; 3] {
    [value[0] * factor, value[1] * factor, value[2] * factor]
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn normalize(value: [f32; 3]) -> [f32; 3] {
    let length = dot(value, value).sqrt();
    if length > f32::EPSILON {
        scale(value, 1.0 / length)
    } else {
        [0.0, 0.0, 1.0]
    }
}

fn look_at(eye: [f32; 3], target: [f32; 3], up: [f32; 3]) -> [f32; 16] {
    let forward = normalize(sub(target, eye));
    let side = normalize(cross(forward, up));
    let up = cross(side, forward);
    [
        side[0],
        up[0],
        -forward[0],
        0.0,
        side[1],
        up[1],
        -forward[1],
        0.0,
        side[2],
        up[2],
        -forward[2],
        0.0,
        -dot(side, eye),
        -dot(up, eye),
        dot(forward, eye),
        1.0,
    ]
}

fn perspective(fov_y: f32, aspect: f32, near: f32, far: f32) -> [f32; 16] {
    let focal = 1.0 / (fov_y * 0.5).tan();
    [
        focal / aspect.max(0.01),
        0.0,
        0.0,
        0.0,
        0.0,
        focal,
        0.0,
        0.0,
        0.0,
        0.0,
        far / (near - far),
        -1.0,
        0.0,
        0.0,
        near * far / (near - far),
        0.0,
    ]
}

fn multiply(left: [f32; 16], right: [f32; 16]) -> [f32; 16] {
    let mut output = [0.0; 16];
    for column in 0..4 {
        for row in 0..4 {
            output[column * 4 + row] = (0..4)
                .map(|index| left[index * 4 + row] * right[column * 4 + index])
                .sum();
        }
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ray_aabb_returns_the_nearest_intersection_and_rejects_misses() {
        let distance = ray_aabb(
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [2.0, -1.0, -1.0],
            [4.0, 1.0, 1.0],
        );
        assert_eq!(distance, Some(2.0));
        assert_eq!(
            ray_aabb(
                [0.0, 2.0, 0.0],
                [1.0, 0.0, 0.0],
                [2.0, -1.0, -1.0],
                [4.0, 1.0, 1.0],
            ),
            None
        );
    }
}
