//! Browser WebGPU (`wgpu`) Two-Pass Translucent Dice Pipeline, WGSL Shader, Orbit/Pan/Zoom Camera
//! Matrix Builder, and DOM Slider/Canvas Event Synchronization.

#[cfg(target_arch = "wasm32")]
use crate::wasm_client::dice_3d::{
    ATLAS_HEIGHT, ATLAS_WIDTH, DieInstanceData, DieKind, DieVertex, SceneUniforms,
    build_polyhedral_mesh, compute_view_proj_matrix_with_camera, generate_dice_numeral_atlas_rgba8,
    pack_model_matrix, vec3_dot, vec3_sub,
};
use crate::wasm_client::dice_3d::{
    DICE_PAIR_PALETTE_STORAGE_KEY, DiceCameraConfig, DiceMaterialConfig, DicePairColor,
    DicePairPaletteConfig, DicePhysicsScene,
};
#[cfg(target_arch = "wasm32")]
use satya_3d_assets::math::DICE_WGSL_SHADER;
use satya_schema::WgpuDiceSpec;
use wasm_bindgen::JsCast;

// ============================================================================
// Browser WebGPU (`wgpu`) Runtime State
// ============================================================================

/// Shared WebGPU & host state controller for the 3D dice renderer.
#[derive(Default)]
pub struct DiceRendererController {
    #[cfg(target_arch = "wasm32")]
    pub pipeline: Option<webgpu_runtime::WebGpuDicePipeline>,
    #[cfg(target_arch = "wasm32")]
    pub initializing: bool,
    #[cfg(target_arch = "wasm32")]
    pub canvas_listeners_attached: bool,
    pub material: DiceMaterialConfig,
    pub pair_palette: DicePairPaletteConfig,
    pub pair_palette_loaded: bool,
    pub camera: DiceCameraConfig,
    #[cfg(target_arch = "wasm32")]
    pub active_drag: Option<(crate::wasm_client::wgpu_shared::CanvasDragMode, i32, i32)>,
    pub scene: Option<DicePhysicsScene>,
    pub anim_start_ms: f64,
    #[cfg(target_arch = "wasm32")]
    pub anim_loop_active: bool,
}

impl DiceRendererController {
    const fn has_pipeline(&self) -> bool {
        #[cfg(target_arch = "wasm32")]
        {
            self.pipeline.is_some()
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            false
        }
    }
}

thread_local! {
    static DICE_CONTROLLER: std::cell::RefCell<DiceRendererController> =
        std::cell::RefCell::new(DiceRendererController::default());
}

fn with_dice_controller<F, R>(f: F) -> R
where
    F: FnOnce(&mut DiceRendererController) -> R,
{
    DICE_CONTROLLER.with(|cell| f(&mut cell.borrow_mut()))
}

#[cfg(target_arch = "wasm32")]
mod webgpu_runtime {
    use super::*;
    pub(super) use super::{DiceRendererController, with_dice_controller};
    use crate::wasm_client::wgpu_shared::{
        CanvasDragMode, WgpuCanvasSurface, attach_canvas_orbit_listeners,
        drag_mode_from_mouse_event,
    };
    use std::collections::HashMap;
    use wasm_bindgen::JsCast;
    use wasm_bindgen::prelude::*;
    use wasm_bindgen_futures::spawn_local;

    struct GpuMeshBuffer {
        vertex_buffer: wgpu::Buffer,
        vertex_count: u32,
    }

    pub struct WebGpuDicePipeline {
        gpu: WgpuCanvasSurface,
        uniform_buffer: wgpu::Buffer,
        bind_group: wgpu::BindGroup,
        instance_buffer: wgpu::Buffer,
        back_pipeline: wgpu::RenderPipeline,
        front_pipeline: wgpu::RenderPipeline,
        meshes: HashMap<DieKind, GpuMeshBuffer>,
    }

    pub fn attach_canvas_camera_listeners_if_needed() {
        let already_attached = with_dice_controller(|ctrl| {
            if ctrl.canvas_listeners_attached {
                true
            } else {
                ctrl.canvas_listeners_attached = true;
                false
            }
        });
        if already_attached {
            return;
        }
        let attached = attach_canvas_orbit_listeners(
            "wgpu-dice-canvas",
            1.10,
            move |ev| {
                let mode = drag_mode_from_mouse_event(ev);
                with_dice_controller(|ctrl| {
                    ctrl.active_drag = Some((mode, ev.client_x(), ev.client_y()));
                });
            },
            Some(Box::new(|| {
                with_dice_controller(|ctrl| {
                    ctrl.camera.reset();
                    super::sync_camera_dom_from_config(&ctrl.camera);
                    render_current_frame(ctrl);
                });
            })),
            move |factor| {
                with_dice_controller(|ctrl| {
                    ctrl.camera.zoom_by_factor(factor);
                    super::sync_camera_dom_from_config(&ctrl.camera);
                    render_current_frame(ctrl);
                });
            },
            move |ev| {
                with_dice_controller(|ctrl| {
                    let Some((mode, last_x, last_y)) = ctrl.active_drag else {
                        return;
                    };
                    let (cx, cy) = (ev.client_x(), ev.client_y());
                    let (dx, dy) = ((cx - last_x) as f32, (cy - last_y) as f32);
                    if dx.abs() < 0.5 && dy.abs() < 0.5 {
                        return;
                    }
                    ctrl.active_drag = Some((mode, cx, cy));
                    match mode {
                        CanvasDragMode::Orbit => ctrl.camera.orbit_by(-dx * 0.45, dy * 0.35),
                        CanvasDragMode::Pan => {
                            ctrl.camera.pan_by_screen_delta(-dx * 0.015, -dy * 0.015)
                        }
                    }
                    super::sync_camera_dom_from_config(&ctrl.camera);
                    render_current_frame(ctrl);
                });
            },
            move |_ev| {
                with_dice_controller(|ctrl| ctrl.active_drag = None);
            },
        )
        .is_some();
        if !attached {
            with_dice_controller(|ctrl| {
                ctrl.canvas_listeners_attached = false;
            });
        }
    }

    pub fn ensure_webgpu_initialized_and_render() {
        attach_canvas_camera_listeners_if_needed();
        let should_init = with_dice_controller(|ctrl| {
            if ctrl.pipeline.is_some() {
                render_current_frame(ctrl);
                false
            } else if ctrl.initializing {
                false
            } else {
                ctrl.initializing = true;
                true
            }
        });
        if !should_init {
            return;
        }

        spawn_local(async move {
            let init_res = init_webgpu_pipeline().await;
            with_dice_controller(|ctrl| {
                ctrl.initializing = false;
                match init_res {
                    Ok(pipe) => {
                        crate::wasm_client::dom::set_text(
                            "wgpu-status-pill",
                            "WebGPU Active · 2-Pass Translucent",
                        );
                        crate::wasm_client::dom::set_class("wgpu-status-pill", "pill pill-active");
                        ctrl.pipeline = Some(pipe);
                        if ctrl.scene.is_none() {
                            ctrl.scene = Some(DicePhysicsScene::from_spec(&WgpuDiceSpec {
                                dice_notation: "2d20".to_string(),
                                physics_seed: 42,
                                outcomes: vec![1, 20],
                                visibility: satya_schema::MessageVisibility::Public,
                            }));
                            ctrl.anim_start_ms = js_sys::Date::now();
                        }
                        super::sync_camera_dom_from_config(&ctrl.camera);
                        render_current_frame(ctrl);
                        start_animation_loop_if_needed(ctrl);
                    }
                    Err(err_msg) => {
                        crate::wasm_client::dom::set_text("wgpu-status-pill", &err_msg);
                        crate::wasm_client::dom::set_class("wgpu-status-pill", "pill pill-muted");
                    }
                }
            });
        });
    }

    fn create_dice_pass_pipeline(
        device: &wgpu::Device,
        layout: &wgpu::PipelineLayout,
        shader: &wgpu::ShaderModule,
        format: wgpu::TextureFormat,
        vertex_buffers: &[Option<wgpu::VertexBufferLayout<'_>>],
        is_front_pass: bool,
    ) -> wgpu::RenderPipeline {
        let (label, fs_entry, cull_mode, depth_write_enabled) = if is_front_pass {
            (
                "satya-dice-front-pipeline",
                "fs_front",
                Some(wgpu::Face::Back),
                true,
            )
        } else {
            (
                "satya-dice-back-pipeline",
                "fs_back",
                Some(wgpu::Face::Front),
                false,
            )
        };
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(label),
            layout: Some(layout),
            vertex: wgpu::VertexState {
                module: shader,
                entry_point: Some("vs_main"),
                buffers: vertex_buffers,
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: shader,
                entry_point: Some(fs_entry),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                cull_mode,
                front_face: wgpu::FrontFace::Ccw,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth24Plus,
                depth_write_enabled: Some(depth_write_enabled),
                depth_compare: Some(wgpu::CompareFunction::LessEqual),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        })
    }

    async fn init_webgpu_pipeline() -> Result<WebGpuDicePipeline, String> {
        let gpu = WgpuCanvasSurface::init("wgpu-dice-canvas", "satya-dice-depth").await?;

        // Upload procedural 5x4 numeral texture atlas (faces 1..=20)
        let atlas_rgba = generate_dice_numeral_atlas_rgba8();
        let atlas_size = wgpu::Extent3d {
            width: ATLAS_WIDTH,
            height: ATLAS_HEIGHT,
            depth_or_array_layers: 1,
        };
        let atlas_tex = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("satya-dice-numeral-atlas"),
            size: atlas_size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        gpu.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &atlas_tex,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &atlas_rgba,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4 * ATLAS_WIDTH),
                rows_per_image: Some(ATLAS_HEIGHT),
            },
            atlas_size,
        );
        let atlas_view = atlas_tex.create_view(&wgpu::TextureViewDescriptor::default());
        let atlas_sampler = gpu.device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("satya-dice-sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });

        let uniform_buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("satya-dice-scene-uniforms"),
            size: std::mem::size_of::<SceneUniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let instance_buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("satya-dice-instances"),
            size: (std::mem::size_of::<DieInstanceData>() * 24) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let bind_group_layout =
            gpu.device
                .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some("satya-dice-bgl"),
                    entries: &[
                        wgpu::BindGroupLayoutEntry {
                            binding: 0,
                            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                            ty: wgpu::BindingType::Buffer {
                                ty: wgpu::BufferBindingType::Uniform,
                                has_dynamic_offset: false,
                                min_binding_size: None,
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 1,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Texture {
                                multisampled: false,
                                view_dimension: wgpu::TextureViewDimension::D2,
                                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 2,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                            count: None,
                        },
                    ],
                });

        let bind_group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("satya-dice-bg"),
            layout: &bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&atlas_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&atlas_sampler),
                },
            ],
        });

        let shader = gpu
            .device
            .create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("satya-dice-wgsl"),
                source: wgpu::ShaderSource::Wgsl(DICE_WGSL_SHADER.into()),
            });
        let pipeline_layout = gpu
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("satya-dice-pipeline-layout"),
                bind_group_layouts: &[Some(&bind_group_layout)],
                immediate_size: 0,
            });

        let vertex_buffers = [
            Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<DieVertex>() as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &[
                    wgpu::VertexAttribute {
                        format: wgpu::VertexFormat::Float32x3,
                        offset: 0,
                        shader_location: 0,
                    },
                    wgpu::VertexAttribute {
                        format: wgpu::VertexFormat::Float32x3,
                        offset: 12,
                        shader_location: 1,
                    },
                    wgpu::VertexAttribute {
                        format: wgpu::VertexFormat::Float32x2,
                        offset: 24,
                        shader_location: 2,
                    },
                    wgpu::VertexAttribute {
                        format: wgpu::VertexFormat::Float32x3,
                        offset: 32,
                        shader_location: 3,
                    },
                ],
            }),
            Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<DieInstanceData>() as u64,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &[
                    wgpu::VertexAttribute {
                        format: wgpu::VertexFormat::Float32x4,
                        offset: 0,
                        shader_location: 4,
                    },
                    wgpu::VertexAttribute {
                        format: wgpu::VertexFormat::Float32x4,
                        offset: 16,
                        shader_location: 5,
                    },
                    wgpu::VertexAttribute {
                        format: wgpu::VertexFormat::Float32x4,
                        offset: 32,
                        shader_location: 6,
                    },
                    wgpu::VertexAttribute {
                        format: wgpu::VertexFormat::Float32x4,
                        offset: 48,
                        shader_location: 7,
                    },
                    wgpu::VertexAttribute {
                        format: wgpu::VertexFormat::Float32x4,
                        offset: 64,
                        shader_location: 8,
                    },
                    wgpu::VertexAttribute {
                        format: wgpu::VertexFormat::Float32x4,
                        offset: 80,
                        shader_location: 9,
                    },
                ],
            }),
        ];

        let format = gpu.surface_config.format;
        let back_pipeline = create_dice_pass_pipeline(
            &gpu.device,
            &pipeline_layout,
            &shader,
            format,
            &vertex_buffers,
            false,
        );
        let front_pipeline = create_dice_pass_pipeline(
            &gpu.device,
            &pipeline_layout,
            &shader,
            format,
            &vertex_buffers,
            true,
        );

        let mut meshes = HashMap::new();
        for kind in [
            DieKind::D4,
            DieKind::D6,
            DieKind::D8,
            DieKind::D10,
            DieKind::D12,
            DieKind::D20,
        ] {
            let cpu_mesh = build_polyhedral_mesh(kind);
            let bytes = bytemuck::cast_slice(&cpu_mesh.vertices);
            let vb = gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(kind.label()),
                size: bytes.len() as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            gpu.queue.write_buffer(&vb, 0, bytes);
            meshes.insert(
                kind,
                GpuMeshBuffer {
                    vertex_buffer: vb,
                    vertex_count: cpu_mesh.vertices.len() as u32,
                },
            );
        }

        Ok(WebGpuDicePipeline {
            gpu,
            uniform_buffer,
            bind_group,
            instance_buffer,
            back_pipeline,
            front_pipeline,
            meshes,
        })
    }

    pub fn render_current_frame(ctrl: &mut DiceRendererController) {
        let Some(pipe) = ctrl.pipeline.as_mut() else {
            return;
        };
        let Some(scene) = ctrl.scene.as_ref() else {
            return;
        };

        pipe.gpu.resize_if_needed();

        let aspect = pipe.gpu.aspect_ratio();
        let die_count = scene.dice.len().max(1);
        let (view_proj, eye) =
            compute_view_proj_matrix_with_camera(aspect, die_count, &ctrl.camera);

        let uniforms = SceneUniforms {
            view_proj,
            camera_pos: [eye[0], eye[1], eye[2], scene.progress],
        };
        pipe.gpu
            .queue
            .write_buffer(&pipe.uniform_buffer, 0, bytemuck::bytes_of(&uniforms));

        let active_kind = scene.dice.first().map(|d| d.kind).unwrap_or(DieKind::D20);
        let Some(gpu_mesh) = pipe.meshes.get(&active_kind) else {
            return;
        };

        // Sort dice back-to-front relative to camera eye for accurate translucent compositing
        let total_dice = scene.dice.len();
        let mut instances_with_dist: Vec<(f32, DieInstanceData)> = Vec::with_capacity(total_dice);
        for i in 0..total_dice {
            let (pos, rot) = scene.sample_die_transform(i, scene.progress);
            let diff = vec3_sub(pos, eye);
            let dist_sq = vec3_dot(diff, diff);
            let die_kind = scene.dice[i].kind;
            let (base_color, ink_color) =
                ctrl.pair_palette
                    .resolve_die_colors(i, die_kind, total_dice, &ctrl.material);
            instances_with_dist.push((
                dist_sq,
                DieInstanceData {
                    model: pack_model_matrix(pos, rot),
                    base_color,
                    ink_color,
                },
            ));
        }
        instances_with_dist
            .sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
        let instances: Vec<DieInstanceData> =
            instances_with_dist.into_iter().map(|(_, d)| d).collect();
        pipe.gpu
            .queue
            .write_buffer(&pipe.instance_buffer, 0, bytemuck::cast_slice(&instances));

        let Some(frame) = pipe.gpu.acquire_frame() else {
            return;
        };
        let color_view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        let mut encoder = pipe
            .gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("satya-dice-encoder"),
            });

        {
            let mut rpass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("satya-dice-pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &color_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.035,
                            g: 0.051,
                            b: 0.086,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &pipe.gpu.depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });

            rpass.set_bind_group(0, &pipe.bind_group, &[]);
            rpass.set_vertex_buffer(0, gpu_mesh.vertex_buffer.slice(..));
            rpass.set_vertex_buffer(1, pipe.instance_buffer.slice(..));

            let inst_count = instances.len() as u32;
            if ctrl.material.opacity < 0.99 {
                rpass.set_pipeline(&pipe.back_pipeline);
                rpass.draw(0..gpu_mesh.vertex_count, 0..inst_count);
            }
            rpass.set_pipeline(&pipe.front_pipeline);
            rpass.draw(0..gpu_mesh.vertex_count, 0..inst_count);
        }

        pipe.gpu.queue.submit(std::iter::once(encoder.finish()));
        pipe.gpu.queue.present(frame);
    }

    pub fn start_animation_loop_if_needed(ctrl: &mut DiceRendererController) {
        if ctrl.anim_loop_active {
            return;
        }
        ctrl.anim_loop_active = true;
        schedule_next_animation_frame();
    }

    fn schedule_next_animation_frame() {
        let Some(win) = crate::wasm_client::dom::window() else {
            return;
        };
        let cb = Closure::once_into_js(move || {
            let keep_going = with_dice_controller(|ctrl| {
                let now = js_sys::Date::now();
                let elapsed_ms = (now - ctrl.anim_start_ms).max(0.0);
                let t = (elapsed_ms / 1250.0).clamp(0.0, 1.0) as f32;
                if let Some(sc) = ctrl.scene.as_mut() {
                    sc.progress = t;
                }
                render_current_frame(ctrl);
                if t < 1.0 {
                    true
                } else {
                    ctrl.anim_loop_active = false;
                    false
                }
            });
            if keep_going {
                schedule_next_animation_frame();
            }
        });
        let _ = win.request_animation_frame(cb.unchecked_ref());
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod webgpu_runtime {
    pub(super) use super::{DiceRendererController, with_dice_controller};

    pub fn render_current_frame(_ctrl: &mut DiceRendererController) {}
    pub fn start_animation_loop_if_needed(_ctrl: &mut DiceRendererController) {}
    pub fn ensure_webgpu_initialized_and_render() {}
}

fn sync_range_slider_css_vars(
    id: &str,
    min_str: &str,
    max_str: &str,
    val_str: &str,
    aria_text: &str,
) {
    if let Some(slider_el) = crate::wasm_client::dom::get_element(id)
        && let Ok(html_el) = slider_el.clone().dyn_into::<web_sys::HtmlElement>()
    {
        let _ = html_el.style().set_property("--attr-min", min_str);
        let _ = html_el.style().set_property("--attr-max", max_str);
        let _ = html_el.style().set_property("--control-value", val_str);
        let _ = slider_el.set_attribute("aria-valuetext", aria_text);
    }
}

/// Synchronizes the DOM camera sliders and readouts (`#dice-camera-yaw`, `#dice-camera-pitch`,
/// `#dice-camera-zoom`, `#dice-camera-pan-readout`) with `cam`.
pub fn sync_camera_dom_from_config(cam: &DiceCameraConfig) {
    let yaw_i = cam.yaw_deg.round() as i32;
    let pitch_i = cam.pitch_deg.round() as i32;
    let zoom_pct = (cam.zoom * 100.0).round() as i32;

    crate::wasm_client::dom::set_input_value("dice-camera-yaw", &yaw_i.to_string());
    crate::wasm_client::dom::set_input_value("dice-camera-pitch", &pitch_i.to_string());
    crate::wasm_client::dom::set_input_value("dice-camera-zoom", &zoom_pct.to_string());

    sync_range_slider_css_vars(
        "dice-camera-yaw",
        "-180",
        "180",
        &yaw_i.to_string(),
        &format!("{yaw_i} degrees yaw"),
    );
    sync_range_slider_css_vars(
        "dice-camera-pitch",
        "12",
        "88",
        &pitch_i.to_string(),
        &format!("{pitch_i} degrees pitch"),
    );
    sync_range_slider_css_vars(
        "dice-camera-zoom",
        "40",
        "250",
        &zoom_pct.to_string(),
        &format!("{zoom_pct}% zoom"),
    );

    crate::wasm_client::dom::set_text("dice-camera-yaw-readout", &format!("{yaw_i}°"));
    crate::wasm_client::dom::set_text("dice-camera-pitch-readout", &format!("{pitch_i}°"));
    crate::wasm_client::dom::set_text("dice-camera-zoom-readout", &format!("{zoom_pct}%"));
    crate::wasm_client::dom::set_text(
        "dice-camera-pan-readout",
        &format!("({:+.1}, {:+.1})", cam.pan[0], cam.pan[1]),
    );
}

fn ensure_pair_palette_loaded(ctrl: &mut webgpu_runtime::DiceRendererController) {
    if !ctrl.pair_palette_loaded {
        ctrl.pair_palette_loaded = true;
        if let Some(raw) = crate::wasm_client::dom::local_storage_get(DICE_PAIR_PALETTE_STORAGE_KEY)
            && let Some(parsed) = DicePairPaletteConfig::from_storage_json(&raw)
        {
            ctrl.pair_palette = parsed;
        }
    }
}

/// Synchronizes the DOM 2d20 pair color controls (`#dice-pair-colors-enabled`,
/// `#dice-pair-randomize-roll`, and `#dice-pair-base-{1..=8}` / `#dice-pair-ink-{1..=8}`) from `cfg`.
pub fn sync_pair_palette_dom_from_config(cfg: &DicePairPaletteConfig) {
    crate::wasm_client::dom::set_input_checked("dice-pair-colors-enabled", cfg.pair_colors_enabled);
    crate::wasm_client::dom::set_input_checked("dice-pair-randomize-roll", cfg.randomize_per_roll);
    for (idx, pair) in cfg.pairs.iter().enumerate() {
        let slot = idx + 1;
        crate::wasm_client::dom::set_input_value(
            &format!("dice-pair-base-{slot}"),
            &pair.base_color_hex,
        );
        crate::wasm_client::dom::set_input_value(
            &format!("dice-pair-ink-{slot}"),
            &pair.ink_color_hex,
        );
    }
}

/// Loads the persisted 2d20 pair palette from `localStorage` (if present) and syncs the DOM controls.
pub fn ensure_pair_palette_loaded_and_synced_dom() {
    if crate::wasm_client::dom::window().is_none() {
        return;
    }
    let cfg = webgpu_runtime::with_dice_controller(|ctrl| {
        ensure_pair_palette_loaded(ctrl);
        ctrl.pair_palette.clone()
    });
    sync_pair_palette_dom_from_config(&cfg);
}

/// Returns the active [`DicePairPaletteConfig`] (loading from `localStorage` if not yet initialized).
pub fn current_dice_pair_palette() -> DicePairPaletteConfig {
    webgpu_runtime::with_dice_controller(|ctrl| {
        ensure_pair_palette_loaded(ctrl);
        ctrl.pair_palette.clone()
    })
}

/// Spawns a new 3D physics roll in the WebGPU dice canvas and starts the throw animation.
pub fn spawn_wgpu_dice_scene(spec: &WgpuDiceSpec) {
    if crate::wasm_client::dom::window().is_none() {
        return;
    }
    let randomized_cfg = webgpu_runtime::with_dice_controller(|ctrl| {
        ensure_pair_palette_loaded(ctrl);
        let scene = DicePhysicsScene::from_spec(spec);
        let first_kind = scene
            .dice
            .first()
            .map(|d| d.kind)
            .unwrap_or(crate::wasm_client::dice_3d::DieKind::D20);
        let die_count = scene.dice.len();
        let mut updated_palette = None;
        if ctrl.pair_palette.pair_colors_enabled
            && ctrl.pair_palette.randomize_per_roll
            && DicePairPaletteConfig::is_multi_2d20_roll(first_kind, die_count)
        {
            ctrl.pair_palette
                .randomize_from_seed(spec.physics_seed as u64);
            crate::wasm_client::dom::local_storage_set(
                DICE_PAIR_PALETTE_STORAGE_KEY,
                &ctrl.pair_palette.to_storage_json(),
            );
            updated_palette = Some(ctrl.pair_palette.clone());
        }
        ctrl.scene = Some(scene);
        ctrl.anim_start_ms = js_sys::Date::now();
        if ctrl.has_pipeline() {
            webgpu_runtime::render_current_frame(ctrl);
            webgpu_runtime::start_animation_loop_if_needed(ctrl);
        }
        updated_palette
    });
    if let Some(cfg) = randomized_cfg {
        sync_pair_palette_dom_from_config(&cfg);
    }
    webgpu_runtime::ensure_webgpu_initialized_and_render();
}

/// Reads the 2d20 pair color controls and up to 8 `(body, ink)` color pickers from the DOM,
/// persists them to `localStorage`, and re-renders the 3D WebGPU dice canvas.
pub fn sync_dice_pair_palette_from_dom_and_render() {
    if crate::wasm_client::dom::window().is_none() {
        return;
    }
    let pair_colors_enabled = crate::wasm_client::dom::input_checked("dice-pair-colors-enabled");
    let randomize_per_roll = crate::wasm_client::dom::input_checked("dice-pair-randomize-roll");
    let current = current_dice_pair_palette();
    let pairs = std::array::from_fn(|idx| {
        let slot = idx + 1;
        let base_raw = crate::wasm_client::dom::input_value(&format!("dice-pair-base-{slot}"));
        let ink_raw = crate::wasm_client::dom::input_value(&format!("dice-pair-ink-{slot}"));
        DicePairColor::from_hex(
            if base_raw.is_empty() {
                &current.pairs[idx].base_color_hex
            } else {
                &base_raw
            },
            if ink_raw.is_empty() {
                &current.pairs[idx].ink_color_hex
            } else {
                &ink_raw
            },
        )
    });
    let next_cfg = DicePairPaletteConfig {
        pair_colors_enabled,
        randomize_per_roll,
        pairs,
    };
    crate::wasm_client::dom::local_storage_set(
        DICE_PAIR_PALETTE_STORAGE_KEY,
        &next_cfg.to_storage_json(),
    );
    webgpu_runtime::with_dice_controller(|ctrl| {
        ctrl.pair_palette_loaded = true;
        ctrl.pair_palette = next_cfg;
        webgpu_runtime::render_current_frame(ctrl);
    });
    webgpu_runtime::ensure_webgpu_initialized_and_render();
}

/// Randomizes all 8 `2d20` color pairs, persists to `localStorage`, updates the DOM pickers, and re-renders.
pub fn randomize_dice_pair_palette_and_render() {
    if crate::wasm_client::dom::window().is_none() {
        return;
    }
    #[cfg(target_arch = "wasm32")]
    let seed =
        ((js_sys::Math::random() * 9_000_000_000_000.0) as u64) ^ (js_sys::Date::now() as u64);
    #[cfg(not(target_arch = "wasm32"))]
    let seed = 0x5a7a_d1ce_u64;

    let updated = webgpu_runtime::with_dice_controller(|ctrl| {
        ensure_pair_palette_loaded(ctrl);
        ctrl.pair_palette.randomize_from_seed(seed);
        crate::wasm_client::dom::local_storage_set(
            DICE_PAIR_PALETTE_STORAGE_KEY,
            &ctrl.pair_palette.to_storage_json(),
        );
        webgpu_runtime::render_current_frame(ctrl);
        ctrl.pair_palette.clone()
    });
    sync_pair_palette_dom_from_config(&updated);
    webgpu_runtime::ensure_webgpu_initialized_and_render();
}

/// Resets all 8 `2d20` color pairs to their default high-contrast palette, persists, and re-renders.
pub fn reset_dice_pair_palette_and_render() {
    if crate::wasm_client::dom::window().is_none() {
        return;
    }
    let updated = webgpu_runtime::with_dice_controller(|ctrl| {
        ctrl.pair_palette_loaded = true;
        ctrl.pair_palette = DicePairPaletteConfig::default();
        crate::wasm_client::dom::local_storage_set(
            DICE_PAIR_PALETTE_STORAGE_KEY,
            &ctrl.pair_palette.to_storage_json(),
        );
        webgpu_runtime::render_current_frame(ctrl);
        ctrl.pair_palette.clone()
    });
    sync_pair_palette_dom_from_config(&updated);
    webgpu_runtime::ensure_webgpu_initialized_and_render();
}

/// Updates the active [`DiceMaterialConfig`] (base color, ink color, and opacity/translucency)
/// from the DOM controls and immediately re-renders the 3D WebGPU dice canvas.
pub fn sync_dice_material_from_dom_and_render() {
    if crate::wasm_client::dom::window().is_none() {
        return;
    }
    let base_hex = crate::wasm_client::dom::input_value("dice-base-color");
    let ink_hex = crate::wasm_client::dom::input_value("dice-ink-color");
    let opacity_raw = crate::wasm_client::dom::input_value("dice-opacity-slider");
    let opacity_pct = opacity_raw.parse::<f32>().unwrap_or(38.0).clamp(8.0, 100.0);
    let opacity = opacity_pct / 100.0;

    sync_range_slider_css_vars(
        "dice-opacity-slider",
        "8",
        "100",
        &format!("{opacity_pct:.0}"),
        &format!("{opacity_pct:.0}% opacity"),
    );
    crate::wasm_client::dom::set_text("dice-opacity-readout", &format!("{opacity_pct:.0}%"));

    let mat = DiceMaterialConfig::from_hex_and_opacity(
        if base_hex.is_empty() {
            "#0ea5e9"
        } else {
            &base_hex
        },
        if ink_hex.is_empty() {
            "#f8fafc"
        } else {
            &ink_hex
        },
        opacity,
    );

    webgpu_runtime::with_dice_controller(|ctrl| {
        ctrl.material = mat;
        webgpu_runtime::render_current_frame(ctrl);
    });
    webgpu_runtime::ensure_webgpu_initialized_and_render();
}

/// Applies a material preset selected in `#dice-material-preset` to the color inputs and opacity slider,
/// then re-renders the WebGPU dice canvas.
pub fn apply_dice_material_preset_from_dom() {
    if crate::wasm_client::dom::window().is_none() {
        return;
    }
    let preset = crate::wasm_client::dom::select_value("dice-material-preset");
    let mat = DiceMaterialConfig::from_preset(&preset);
    let pct = (mat.opacity * 100.0).round() as i32;
    crate::wasm_client::dom::set_input_value("dice-base-color", &mat.colors.base_color_hex);
    crate::wasm_client::dom::set_input_value("dice-ink-color", &mat.colors.ink_color_hex);
    crate::wasm_client::dom::set_input_value("dice-opacity-slider", &pct.to_string());
    sync_dice_material_from_dom_and_render();
}

/// Reads camera orbit angle (`#dice-camera-yaw`, `#dice-camera-pitch`) and zoom (`#dice-camera-zoom`)
/// sliders from the DOM and immediately re-renders the 3D WebGPU dice canvas.
pub fn sync_dice_camera_from_dom_and_render() {
    if crate::wasm_client::dom::window().is_none() {
        return;
    }
    let yaw = crate::wasm_client::dom::input_value("dice-camera-yaw")
        .parse::<f32>()
        .unwrap_or(0.0)
        .clamp(-180.0, 180.0);
    let pitch = crate::wasm_client::dom::input_value("dice-camera-pitch")
        .parse::<f32>()
        .unwrap_or(55.0)
        .clamp(12.0, 88.0);
    let zoom_pct = crate::wasm_client::dom::input_value("dice-camera-zoom")
        .parse::<f32>()
        .unwrap_or(100.0)
        .clamp(40.0, 250.0);

    webgpu_runtime::with_dice_controller(|ctrl| {
        ctrl.camera.yaw_deg = yaw;
        ctrl.camera.pitch_deg = pitch;
        ctrl.camera.zoom = zoom_pct / 100.0;
        sync_camera_dom_from_config(&ctrl.camera);
        webgpu_runtime::render_current_frame(ctrl);
    });
    webgpu_runtime::ensure_webgpu_initialized_and_render();
}

/// Pans the 3D WebGPU dice camera across the tray floor by `(dx, dz)` and re-renders.
pub fn pan_dice_camera_and_render(dx: f32, dz: f32) {
    if crate::wasm_client::dom::window().is_none() {
        return;
    }
    webgpu_runtime::with_dice_controller(|ctrl| {
        ctrl.camera.pan_by_screen_delta(dx, -dz);
        sync_camera_dom_from_config(&ctrl.camera);
        webgpu_runtime::render_current_frame(ctrl);
    });
    webgpu_runtime::ensure_webgpu_initialized_and_render();
}

/// Resets the 3D WebGPU dice camera orbit angle, pan offset, and zoom factor to defaults and re-renders.
pub fn reset_dice_camera_and_render() {
    if crate::wasm_client::dom::window().is_none() {
        return;
    }
    webgpu_runtime::with_dice_controller(|ctrl| {
        ctrl.camera.reset();
        sync_camera_dom_from_config(&ctrl.camera);
        webgpu_runtime::render_current_frame(ctrl);
    });
    webgpu_runtime::ensure_webgpu_initialized_and_render();
}
