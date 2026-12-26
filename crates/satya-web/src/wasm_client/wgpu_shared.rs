//! Browser WebGPU (`wgpu`) Canvas, Depth, Resize & Pipeline Helpers (`wgpu_shared`).
//!
//! Pure math, `OrbitOrthoCamera`, and WGSL shader sources live in `satya_3d_assets::math`.

pub use satya_3d_assets::math::*;

#[cfg(target_arch = "wasm32")]
use satya_3d_assets::glb_model::{GlbTextureAtlas, GlbVertex};
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::JsCast;

/// Initialized WebGPU `(canvas, surface, device, queue, surface_config)` tuple for a DOM `<canvas>`.
#[cfg(target_arch = "wasm32")]
pub type WgpuCanvasContext = (
    web_sys::HtmlCanvasElement,
    wgpu::Surface<'static>,
    wgpu::Device,
    wgpu::Queue,
    wgpu::SurfaceConfiguration,
);

/// Initializes a browser WebGPU surface, adapter, device, queue, and surface configuration for `#canvas_id`.
#[cfg(target_arch = "wasm32")]
pub async fn init_wgpu_canvas_context(canvas_id: &str) -> Result<WgpuCanvasContext, String> {
    let Some(el) = crate::wasm_client::dom::get_element(canvas_id) else {
        return Err(format!("Canvas #{canvas_id} not found"));
    };
    let canvas: web_sys::HtmlCanvasElement = el
        .dyn_into::<web_sys::HtmlCanvasElement>()
        .map_err(|_| format!("Element #{canvas_id} is not an HtmlCanvasElement"))?;

    let width = canvas.client_width().max(320) as u32;
    let height = canvas.client_height().max(260) as u32;
    canvas.set_width(width);
    canvas.set_height(height);

    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends: wgpu::Backends::BROWSER_WEBGPU,
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    });
    let surface = instance
        .create_surface(wgpu::SurfaceTarget::Canvas(canvas.clone()))
        .map_err(|e| format!("WebGPU surface error: {e}"))?;
    let mut adapter = instance
        .request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: Some(&surface),
            force_fallback_adapter: false,
            ..Default::default()
        })
        .await;
    if adapter.is_err() {
        adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::LowPower,
                compatible_surface: Some(&surface),
                force_fallback_adapter: true,
                ..Default::default()
            })
            .await;
    }
    let adapter = adapter.map_err(|e| format!("WebGPU unavailable (showing SVG fallback): {e}"))?;
    let adapter_limits = adapter.limits();
    let limit_tiers = [
        wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter_limits),
        wgpu::Limits::downlevel_webgl2_defaults(),
        wgpu::Limits::default(),
    ];
    let mut device_pair = None;
    let mut last_err = String::new();
    for limits in limit_tiers {
        match adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some(canvas_id),
                required_features: wgpu::Features::empty(),
                required_limits: limits,
                memory_hints: wgpu::MemoryHints::Performance,
                ..Default::default()
            })
            .await
        {
            Ok(pair) => {
                device_pair = Some(pair);
                break;
            }
            Err(e) => {
                last_err = format!("WebGPU device error: {e}");
            }
        }
    }
    let (device, queue) = device_pair.ok_or(last_err)?;
    let log_prefix = canvas_id.to_string();
    device.on_uncaptured_error(std::sync::Arc::new(move |err| {
        web_sys::console::error_1(&format!("[satya-wgpu:{log_prefix}] {err}").into());
    }));

    let caps = surface.get_capabilities(&adapter);
    let format = caps
        .formats
        .iter()
        .copied()
        .find(|f| !f.has_srgb_suffix())
        .or_else(|| caps.formats.first().copied())
        .ok_or_else(|| "No supported WebGPU surface format".to_string())?;
    let alpha_mode = if caps
        .alpha_modes
        .contains(&wgpu::CompositeAlphaMode::PreMultiplied)
    {
        wgpu::CompositeAlphaMode::PreMultiplied
    } else {
        caps.alpha_modes
            .first()
            .copied()
            .unwrap_or(wgpu::CompositeAlphaMode::Auto)
    };
    let surface_config = wgpu::SurfaceConfiguration {
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        format,
        width,
        height,
        present_mode: wgpu::PresentMode::Fifo,
        alpha_mode,
        view_formats: vec![],
        desired_maximum_frame_latency: 2,
        color_space: wgpu::SurfaceColorSpace::Srgb,
    };
    surface.configure(&device, &surface_config);
    Ok((canvas, surface, device, queue, surface_config))
}

/// Creates a `Depth24Plus` attachment view sized to `width.max(1) x height.max(1)`.
#[cfg(target_arch = "wasm32")]
#[must_use]
pub fn create_depth_view(
    device: &wgpu::Device,
    width: u32,
    height: u32,
    label: &str,
) -> wgpu::TextureView {
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: width.max(1),
            height: height.max(1),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Depth24Plus,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    tex.create_view(&wgpu::TextureViewDescriptor::default())
}

/// Checks `#canvas_id`'s CSS client dimensions and reconfigures `surface` + `depth_view` if resized,
/// returning `Some((new_width, new_height))` when a resize occurred.
#[cfg(target_arch = "wasm32")]
pub fn resize_canvas_surface_if_needed(
    canvas_id: &str,
    device: &wgpu::Device,
    surface: &wgpu::Surface<'static>,
    surface_config: &mut wgpu::SurfaceConfiguration,
    depth_view: &mut wgpu::TextureView,
    depth_label: &str,
) -> Option<(u32, u32)> {
    let el = crate::wasm_client::dom::get_element(canvas_id)?;
    let canvas = el.dyn_into::<web_sys::HtmlCanvasElement>().ok()?;
    let cw = canvas.client_width().max(320) as u32;
    let ch = canvas.client_height().max(260) as u32;
    if cw != surface_config.width || ch != surface_config.height {
        canvas.set_width(cw);
        canvas.set_height(ch);
        surface_config.width = cw;
        surface_config.height = ch;
        surface.configure(device, surface_config);
        *depth_view = create_depth_view(device, cw, ch, depth_label);
        Some((cw, ch))
    } else {
        None
    }
}

/// Acquires the next `wgpu::SurfaceTexture`, reconfiguring the surface once on `Lost` or `Outdated`.
#[cfg(target_arch = "wasm32")]
pub fn acquire_surface_frame_with_retry(
    device: &wgpu::Device,
    surface: &wgpu::Surface<'static>,
    surface_config: &wgpu::SurfaceConfiguration,
) -> Option<wgpu::SurfaceTexture> {
    match surface.get_current_texture() {
        wgpu::CurrentSurfaceTexture::Success(frame)
        | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => Some(frame),
        wgpu::CurrentSurfaceTexture::Lost | wgpu::CurrentSurfaceTexture::Outdated => {
            surface.configure(device, surface_config);
            match surface.get_current_texture() {
                wgpu::CurrentSurfaceTexture::Success(frame)
                | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => Some(frame),
                _ => None,
            }
        }
        wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => None,
        wgpu::CurrentSurfaceTexture::Validation => {
            web_sys::console::error_1(&"[satya-wgpu] surface frame validation error".into());
            None
        }
    }
}

/// Returns the `[GlbVertex, GlbInstanceData]` vertex buffer layouts for [`SHARED_GLB_DIORAMA_WGSL`].
#[cfg(target_arch = "wasm32")]
#[must_use]
pub fn shared_glb_vertex_buffer_layouts() -> [wgpu::VertexBufferLayout<'static>; 2] {
    const V_ATTRS: [wgpu::VertexAttribute; 5] = [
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
            format: wgpu::VertexFormat::Float32x4,
            offset: 24,
            shader_location: 2,
        },
        wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Float32x4,
            offset: 40,
            shader_location: 3,
        },
        wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Float32x2,
            offset: 56,
            shader_location: 4,
        },
    ];
    const I_ATTRS: [wgpu::VertexAttribute; 5] = [
        wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Float32x4,
            offset: 0,
            shader_location: 5,
        },
        wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Float32x4,
            offset: 16,
            shader_location: 6,
        },
        wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Float32x4,
            offset: 32,
            shader_location: 7,
        },
        wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Float32x4,
            offset: 48,
            shader_location: 8,
        },
        wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Float32x4,
            offset: 64,
            shader_location: 9,
        },
    ];
    [
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<GlbVertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &V_ATTRS,
        },
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<GlbInstanceData>() as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &I_ATTRS,
        },
    ]
}

/// Shared WebGPU resources and pipelines for [`SHARED_GLB_DIORAMA_WGSL`].
#[cfg(target_arch = "wasm32")]
pub struct SharedDioramaPipelines {
    pub bind_group_layout: wgpu::BindGroupLayout,
    pub uniform_buffer: wgpu::Buffer,
    pub sampler: wgpu::Sampler,
    pub default_texture: wgpu::Texture,
    pub default_bind_group: wgpu::BindGroup,
    pub render_pipeline: wgpu::RenderPipeline,
    pub outline_pipeline: wgpu::RenderPipeline,
}

/// Uploads an optional [`GlbTextureAtlas`] (or `1x1` white fallback) and returns `(texture, bind_group)`.
#[cfg(target_arch = "wasm32")]
#[must_use]
pub fn create_diorama_albedo_bind_group(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    bind_group_layout: &wgpu::BindGroupLayout,
    uniform_buffer: &wgpu::Buffer,
    sampler: &wgpu::Sampler,
    atlas: Option<&GlbTextureAtlas>,
    label: &str,
) -> (wgpu::Texture, wgpu::BindGroup) {
    const FALLBACK_WHITE: [u8; 4] = [255, 255, 255, 255];
    let (w, h, pixels): (u32, u32, &[u8]) = match atlas {
        Some(a) if a.width > 0 && a.height > 0 => (a.width, a.height, &a.rgba8),
        _ => (1, 1, &FALLBACK_WHITE),
    };
    let size = wgpu::Extent3d {
        width: w,
        height: h,
        depth_or_array_layers: 1,
    };
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        pixels,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(4 * w),
            rows_per_image: Some(h),
        },
        size,
    );
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some(label),
        layout: bind_group_layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform_buffer.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(&view),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
        ],
    });
    (texture, bind_group)
}

/// Builds [`SharedDioramaPipelines`] for [`SHARED_GLB_DIORAMA_WGSL`], including the
/// inverted-hull comic ink outline pass and `1x1` fallback albedo texture binding.
#[cfg(target_arch = "wasm32")]
#[must_use]
pub fn create_shared_diorama_pipelines(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    surface_format: wgpu::TextureFormat,
    label_prefix: &str,
) -> SharedDioramaPipelines {
    let uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label_prefix),
        size: std::mem::size_of::<DioramaUniforms>() as u64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some(label_prefix),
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
    let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some(label_prefix),
        address_mode_u: wgpu::AddressMode::ClampToEdge,
        address_mode_v: wgpu::AddressMode::ClampToEdge,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        ..Default::default()
    });
    let (default_texture, default_bind_group) = create_diorama_albedo_bind_group(
        device,
        queue,
        &bind_group_layout,
        &uniform_buffer,
        &sampler,
        None,
        label_prefix,
    );
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(label_prefix),
        source: wgpu::ShaderSource::Wgsl(SHARED_GLB_DIORAMA_WGSL.into()),
    });
    let playout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(label_prefix),
        bind_group_layouts: &[Some(&bind_group_layout)],
        immediate_size: 0,
    });
    let vbuffers = shared_glb_vertex_buffer_layouts().map(Some);
    let build_pipe = |vs_entry: &str, fs_entry: &str, cull_mode: Option<wgpu::Face>| {
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(label_prefix),
            layout: Some(&playout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some(vs_entry),
                buffers: &vbuffers,
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some(fs_entry),
                targets: &[Some(wgpu::ColorTargetState {
                    format: surface_format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth24Plus,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::LessEqual),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        })
    };
    let render_pipeline = build_pipe("vs_main", "fs_main", None);
    let outline_pipeline = build_pipe("vs_outline", "fs_outline", Some(wgpu::Face::Front));
    SharedDioramaPipelines {
        bind_group_layout,
        uniform_buffer,
        sampler,
        default_texture,
        default_bind_group,
        render_pipeline,
        outline_pipeline,
    }
}

/// Bundled WebGPU surface, device, queue, configuration, and `Depth24Plus` attachment view
/// for a single DOM `<canvas>`.
#[cfg(target_arch = "wasm32")]
pub struct WgpuCanvasSurface {
    pub canvas_id: &'static str,
    pub depth_label: &'static str,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub surface: wgpu::Surface<'static>,
    pub surface_config: wgpu::SurfaceConfiguration,
    pub depth_view: wgpu::TextureView,
}

#[cfg(target_arch = "wasm32")]
impl WgpuCanvasSurface {
    pub async fn init(canvas_id: &'static str, depth_label: &'static str) -> Result<Self, String> {
        let (_canvas, surface, device, queue, surface_config) =
            init_wgpu_canvas_context(canvas_id).await?;
        let depth_view = create_depth_view(
            &device,
            surface_config.width,
            surface_config.height,
            depth_label,
        );
        Ok(Self {
            canvas_id,
            depth_label,
            device,
            queue,
            surface,
            surface_config,
            depth_view,
        })
    }

    pub fn resize_if_needed(&mut self) -> Option<(u32, u32)> {
        resize_canvas_surface_if_needed(
            self.canvas_id,
            &self.device,
            &self.surface,
            &mut self.surface_config,
            &mut self.depth_view,
            self.depth_label,
        )
    }

    pub fn acquire_frame(&self) -> Option<wgpu::SurfaceTexture> {
        acquire_surface_frame_with_retry(&self.device, &self.surface, &self.surface_config)
    }

    #[must_use]
    pub fn aspect_ratio(&self) -> f32 {
        (self.surface_config.width as f32) / (self.surface_config.height.max(1) as f32)
    }
}

/// Shared lifecycle shell (`pipeline`, `initializing`, `listeners_attached`) across browser WebGPU
/// canvas controllers ([`crate::wasm_client::dice_3d_wgpu`], [`crate::wasm_client::map_3d_wgpu`],
/// [`crate::wasm_client::model_3d_wgpu`]).
#[cfg(target_arch = "wasm32")]
pub struct WgpuControllerShell<P> {
    pub pipeline: Option<P>,
    pub initializing: bool,
    pub listeners_attached: bool,
}

#[cfg(target_arch = "wasm32")]
impl<P> Default for WgpuControllerShell<P> {
    fn default() -> Self {
        Self {
            pipeline: None,
            initializing: false,
            listeners_attached: false,
        }
    }
}

#[cfg(target_arch = "wasm32")]
impl<P> WgpuControllerShell<P> {
    /// Marks listeners attached if not already claimed; returns `true` when already attached.
    pub fn claim_listeners(&mut self) -> bool {
        if self.listeners_attached {
            true
        } else {
            self.listeners_attached = true;
            false
        }
    }

    /// Transitions into `initializing = true` when neither pipeline nor init is active.
    /// Returns `true` when initialization should start.
    pub fn begin_init(&mut self) -> bool {
        if self.pipeline.is_some() || self.initializing {
            false
        } else {
            self.initializing = true;
            true
        }
    }

    /// Clears `initializing` and stores `pipe` when initialization succeeded.
    pub fn finish_init(&mut self, pipe: Option<P>) {
        self.initializing = false;
        if let Some(p) = pipe {
            self.pipeline = Some(p);
        }
    }
}

/// Shared camera drag gesture classification across WebGPU canvases.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CanvasDragMode {
    Orbit,
    Pan,
}

/// Classifies a pointer button/modifier press into [`CanvasDragMode::Pan`] or [`CanvasDragMode::Orbit`].
#[cfg(target_arch = "wasm32")]
#[must_use]
pub fn drag_mode_from_mouse_event(ev: &web_sys::MouseEvent) -> CanvasDragMode {
    if ev.shift_key() || ev.button() == 1 || ev.button() == 2 {
        CanvasDragMode::Pan
    } else {
        CanvasDragMode::Orbit
    }
}

/// Converts a wheel event delta into a multiplicative zoom factor (`step` or `1.0 / step`).
#[cfg(target_arch = "wasm32")]
#[must_use]
pub fn wheel_zoom_factor(ev: &web_sys::WheelEvent, step: f32) -> f32 {
    let dy = ev.delta_y();
    if dy < 0.0 {
        step
    } else if dy > 0.0 {
        1.0 / step
    } else {
        1.0
    }
}

/// Attaches standard orbit/pan/wheel/contextmenu (and optional double-click reset) listeners
/// to `#canvas_id` and `window`. Returns `Some(canvas)` when attached, or `None` if missing.
#[cfg(target_arch = "wasm32")]
pub fn attach_canvas_orbit_listeners<FDown, FWheel, FMove, FUp>(
    canvas_id: &str,
    zoom_step: f32,
    mut on_down: FDown,
    on_dblclick: Option<Box<dyn FnMut()>>,
    mut on_wheel: FWheel,
    mut on_move: FMove,
    mut on_up: FUp,
) -> Option<web_sys::Element>
where
    FDown: FnMut(&web_sys::MouseEvent) + 'static,
    FWheel: FnMut(f32) + 'static,
    FMove: FnMut(&web_sys::MouseEvent) + 'static,
    FUp: FnMut(&web_sys::MouseEvent) + 'static,
{
    use wasm_bindgen::prelude::Closure;
    use web_sys::{MouseEvent, WheelEvent};

    let canvas = crate::wasm_client::dom::get_element(canvas_id)?;
    let win = crate::wasm_client::dom::window()?;

    let down_cb = Closure::<dyn FnMut(MouseEvent)>::new(move |ev: MouseEvent| {
        ev.prevent_default();
        on_down(&ev);
    });
    let _ = canvas.add_event_listener_with_callback("mousedown", down_cb.as_ref().unchecked_ref());
    down_cb.forget();

    let ctx_cb = Closure::<dyn FnMut(MouseEvent)>::new(move |ev: MouseEvent| {
        ev.prevent_default();
    });
    let _ = canvas.add_event_listener_with_callback("contextmenu", ctx_cb.as_ref().unchecked_ref());
    ctx_cb.forget();

    if let Some(mut dbl_fn) = on_dblclick {
        let dbl_cb = Closure::<dyn FnMut(MouseEvent)>::new(move |ev: MouseEvent| {
            ev.prevent_default();
            dbl_fn();
        });
        let _ =
            canvas.add_event_listener_with_callback("dblclick", dbl_cb.as_ref().unchecked_ref());
        dbl_cb.forget();
    }

    let wheel_cb = Closure::<dyn FnMut(WheelEvent)>::new(move |ev: WheelEvent| {
        ev.prevent_default();
        on_wheel(wheel_zoom_factor(&ev, zoom_step));
    });
    let _ = canvas.add_event_listener_with_callback("wheel", wheel_cb.as_ref().unchecked_ref());
    wheel_cb.forget();

    let move_cb = Closure::<dyn FnMut(MouseEvent)>::new(move |ev: MouseEvent| {
        on_move(&ev);
    });
    let _ = win.add_event_listener_with_callback("mousemove", move_cb.as_ref().unchecked_ref());
    move_cb.forget();

    let up_cb = Closure::<dyn FnMut(MouseEvent)>::new(move |ev: MouseEvent| {
        on_up(&ev);
    });
    let _ = win.add_event_listener_with_callback("mouseup", up_cb.as_ref().unchecked_ref());
    up_cb.forget();

    Some(canvas)
}
