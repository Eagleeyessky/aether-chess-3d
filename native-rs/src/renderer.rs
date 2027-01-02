use std::sync::Arc;

use bytemuck::{Pod, Zeroable};
use glam::Mat4;
use wgpu::util::DeviceExt;
use winit::window::Window;

use crate::chess_core::{Color, PieceKind};
use crate::geometry::{
    build_bird_vfx_mesh, build_chivalry_world_mesh, build_orb_vfx_mesh, build_piece_mesh,
    build_ring_vfx_mesh, build_square_vfx_mesh, build_tile_mesh, build_waterwheel_mesh,
    build_windmill_sail_mesh, InstanceRaw, MeshData, Vertex,
};
use crate::pixel_art::{
    build_hd2d_board_texture, build_hd2d_courtyard_texture, build_hd2d_sprite_atlas, RgbaImage,
};
use crate::shaders::{
    BLUR_WGSL, LIQUID_GLASS_WGSL, PBR_WGSL, SHADOW_WGSL, SKY_WGSL, SPRITE_WGSL, VFX_WGSL,
};

const MAX_INSTANCES: u32 = 1536;
const MAX_SPRITES: u32 = 512;
const MAX_GLASS_PANELS: usize = 64;

#[inline]
fn clamped_range(off: u32, cnt: u32, max_cap: u32) -> Option<std::ops::Range<u32>> {
    let start = off.min(max_cap);
    let end = off.saturating_add(cnt).min(max_cap);
    (start < end).then_some(start..end)
}

#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct CameraUniform {
    pub view_proj: [[f32; 4]; 4],
    pub inv_view_proj: [[f32; 4]; 4],
    pub light_view_proj: [[f32; 4]; 4],
    pub cam_pos: [f32; 4],
    pub sun_dir: [f32; 4],
    pub sky_top: [f32; 4],
    pub sky_mid: [f32; 4],
    pub fog_col: [f32; 4],
    pub params: [f32; 4],   // x=time, y=mode(0=3D,1=HD2D,2=Lichess), z=aspect, w=theme_id
    pub occ_mask: [u32; 4], // x=lo32 squares, y=hi32 squares (64-bit real-time board contact AO mask!)
    pub weather: [f32; 4],  // x=rain(0..1), y=snow(0..1), z=wind_strength(0.4..2.4), w=lightning_flash(0..1)
}

#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct BlurUniform {
    pub texel_size: [f32; 2],
    pub offset: f32,
    pub mode: f32, // 0.0 = blit/blur, 1.0 = Songs of Conquest HD-2D Diorama Pass
}

#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct ScreenInfoUniform {
    pub size: [f32; 2],
    pub time: f32,
    pub _pad: f32,
}

#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct GlassPanelInstance {
    pub rect: [f32; 4],  // x, y, w, h in physical pixels
    pub style: [f32; 4], // x=radius, y=tint_alpha, z=rim_boost, w=refract_strength
    pub tint: [f32; 4],  // rgb + glow
}

#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct SpriteInstance {
    pub pos_size: [f32; 4], // xyz = base center world pos, w = width
    pub params: [f32; 4],   // x = height/depth, y = mode (0=upright billboard, 1=flat ground), z = cam_yaw, w = alpha
    pub uv_rect: [f32; 4],  // u0, v0, u1, v1
}

struct GpuMesh {
    vbuf: wgpu::Buffer,
    ibuf: wgpu::Buffer,
    index_count: u32,
}

impl GpuMesh {
    fn upload(device: &wgpu::Device, data: &MeshData, label: &str) -> Self {
        let vbuf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some(label),
            contents: bytemuck::cast_slice(&data.vertices),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let ibuf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some(label),
            contents: bytemuck::cast_slice(&data.indices),
            usage: wgpu::BufferUsages::INDEX,
        });
        Self {
            vbuf,
            ibuf,
            index_count: data.indices.len() as u32,
        }
    }
}

pub struct FrameDrawLists {
    pub camera: CameraUniform,
    pub light_tiles: Vec<InstanceRaw>,
    pub dark_tiles: Vec<InstanceRaw>,
    // 12 buckets: [color * 6 + kind]
    pub pieces: [Vec<InstanceRaw>; 12],
    pub vfx_rings: Vec<InstanceRaw>,
    pub vfx_orbs: Vec<InstanceRaw>,
    pub vfx_squares: Vec<InstanceRaw>,
    pub sky_birds: Vec<InstanceRaw>,
    pub windmill_sails: Vec<InstanceRaw>,
    pub waterwheels: Vec<InstanceRaw>,
    pub hd2d_shadows: Vec<SpriteInstance>,
    pub hd2d_sprites: Vec<SpriteInstance>,
    pub glass_panels: Vec<GlassPanelInstance>,
    pub show_world: bool,
    pub show_3d_board: bool, // false in Lichess Flat 2D Vector Mode!
    pub hd2d_mode: bool,     // true in Songs of Conquest HD-2D Pixel-Art Mode!
    pub shadow_dirty: bool,
}

impl FrameDrawLists {
    pub fn new(camera: CameraUniform) -> Self {
        Self {
            camera,
            light_tiles: Vec::with_capacity(32),
            dark_tiles: Vec::with_capacity(32),
            pieces: std::array::from_fn(|_| Vec::with_capacity(8)),
            vfx_rings: Vec::with_capacity(32),
            vfx_orbs: Vec::with_capacity(64),
            vfx_squares: Vec::with_capacity(96),
            sky_birds: Vec::with_capacity(12),
            windmill_sails: Vec::with_capacity(4),
            waterwheels: Vec::with_capacity(2),
            hd2d_shadows: Vec::with_capacity(48),
            hd2d_sprites: Vec::with_capacity(128),
            glass_panels: Vec::with_capacity(20),
            show_world: true,
            show_3d_board: true,
            hd2d_mode: false,
            shadow_dirty: false,
        }
    }
}

pub struct GpuRenderer {
    pub surface: wgpu::Surface<'static>,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub config: wgpu::SurfaceConfiguration,
    pub msaa_samples: u32,
    pub graphics_quality: u8, // 0 = 120Hz Esports, 1 = Balanced, 2 = Ultra Crisp
    pub adapter_name: String,

    // Pipelines
    sky_pipeline: wgpu::RenderPipeline,
    sky_2d_pipeline: wgpu::RenderPipeline,
    shadow_pipeline: wgpu::RenderPipeline,
    pbr_pipeline: wgpu::RenderPipeline,
    sprite_ground_pipeline: wgpu::RenderPipeline,
    sprite_billboard_pipeline: wgpu::RenderPipeline,
    vfx_pipeline: wgpu::RenderPipeline,
    blur_pipeline: wgpu::RenderPipeline,
    glass_pipeline: wgpu::RenderPipeline,

    // HD-2D Nearest-Neighbor Pixel-Art Bindings & Buffers
    hd2d_courtyard_bg: wgpu::BindGroup,
    hd2d_board_bg: wgpu::BindGroup,
    hd2d_atlas_bg: wgpu::BindGroup,
    hd2d_static_ground_buf: wgpu::Buffer,
    sprite_inst_buf: wgpu::Buffer,

    // Shared Camera & Shadow Bindings
    cam_buf: wgpu::Buffer,
    cam_bg: wgpu::BindGroup,
    shadow_view: wgpu::TextureView,
    pbr_bg: wgpu::BindGroup,

    // Render targets (4x MSAA scene -> 1x resolved -> Kawase blur A/B -> Swapchain)
    scene_msaa_view: Option<wgpu::TextureView>,
    scene_color_view: wgpu::TextureView,
    depth_view: wgpu::TextureView,
    blur_a_view: wgpu::TextureView,
    blur_b_view: wgpu::TextureView,

    // Blur & Liquid Glass bindings
    blur_bgl: wgpu::BindGroupLayout,
    glass_bgl: wgpu::BindGroupLayout,
    linear_sampler: wgpu::Sampler,
    blur_buf_1: wgpu::Buffer,
    blur_buf_2: wgpu::Buffer,
    blit_buf: wgpu::Buffer,
    blur_bg_1: wgpu::BindGroup,
    blur_bg_2: wgpu::BindGroup,
    blit_bg: wgpu::BindGroup,
    screen_info_buf: wgpu::Buffer,
    glass_bg: wgpu::BindGroup,
    glass_2d_bg: wgpu::BindGroup,

    // Static GPU Meshes
    world_mesh: GpuMesh,
    world_inst_buf: wgpu::Buffer,
    light_tile_mesh: GpuMesh,
    dark_tile_mesh: GpuMesh,
    piece_meshes: Vec<GpuMesh>, // 12 meshes: white P,N,B,R,Q,K then black P,N,B,R,Q,K
    vfx_ring_mesh: GpuMesh,
    vfx_orb_mesh: GpuMesh,
    vfx_square_mesh: GpuMesh,
    bird_mesh: GpuMesh,
    windmill_sail_mesh: GpuMesh,
    waterwheel_mesh: GpuMesh,

    // Dynamic instance scratch buffers (zero per-frame heap allocations!)
    inst_buf: wgpu::Buffer,
    glass_inst_buf: wgpu::Buffer,
    all_inst_scratch: Vec<InstanceRaw>,
    all_sprites_scratch: Vec<SpriteInstance>,

    // egui wgpu renderer
    pub egui_renderer: egui_wgpu::Renderer,
    pub shadow_initialized: bool,
}

impl GpuRenderer {
    pub fn new(window: Arc<Window>) -> Self {
        let size = window.inner_size();
        let width = size.width.max(1);
        let height = size.height.max(1);

        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::all(),
            ..Default::default()
        });

        let surface = instance
            .create_surface(window)
            .expect("Failed to create native GPU surface");

        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: Some(&surface),
            force_fallback_adapter: false,
        }))
        .expect("Failed to find Vulkan/DX12 GPU adapter");

        let adapter_name = adapter.get_info().name;
        log::info!("Chivalry Chess Native GPU: {} ({:?})", adapter_name, adapter.get_info().backend);

        let (device, queue) = pollster::block_on(adapter.request_device(
            &wgpu::DeviceDescriptor {
                label: Some("chivalry_device"),
                required_features: wgpu::Features::empty(),
                required_limits: wgpu::Limits::downlevel_webgl2_defaults()
                    .using_resolution(adapter.limits()),
                memory_hints: wgpu::MemoryHints::Performance,
            },
            None,
        ))
        .expect("Failed to create GPU device");

        let caps = surface.get_capabilities(&adapter);
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|f| f.is_srgb())
            .unwrap_or(caps.formats[0]);

        // Strictly VSync-locked Fifo caps presentation at display refresh (120Hz on Y700, 60/120/144Hz on PC) — no 200 FPS battery burn!
        let present_mode = wgpu::PresentMode::Fifo;

        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width,
            height,
            present_mode,
            alpha_mode: caps.alpha_modes[0],
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };
        surface.configure(&device, &config);

        // Desktop PC: 4x Hardware MSAA for razor-sharp 4K edges.
        // Android Mobile (e.g. Adreno 650 1600x2560 120Hz): 1x MSAA + 0.78x scene target unlocks 90-120 FPS 3D while UI/2D stays 100% native!
        let fmt_feats = adapter.get_texture_format_features(format);
        let msaa_samples = if cfg!(target_os = "android") {
            1
        } else if fmt_feats.flags.contains(wgpu::TextureFormatFeatureFlags::MULTISAMPLE_X4) {
            4
        } else {
            1
        };

        // Shared Camera Uniform Buffer
        let cam_init = CameraUniform {
            view_proj: Mat4::IDENTITY.to_cols_array_2d(),
            inv_view_proj: Mat4::IDENTITY.to_cols_array_2d(),
            light_view_proj: Mat4::IDENTITY.to_cols_array_2d(),
            cam_pos: [0.0, 10.0, 14.0, 1.0],
            sun_dir: [0.45, 0.78, 0.42, 0.0],
            sky_top: [0.12, 0.24, 0.45, 1.0],
            sky_mid: [0.58, 0.66, 0.78, 1.0],
            fog_col: [0.34, 0.45, 0.62, 0.0082],
            params: [0.0, 0.0, 1.6, 0.0],
            occ_mask: [0, 0, 0, 0],
            weather: [0.0, 0.0, 1.0, 0.0],
        };
        let cam_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("cam_uniform"),
            contents: bytemuck::bytes_of(&cam_init),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

        let cam_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("cam_bgl"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let cam_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("cam_bg"),
            layout: &cam_bgl,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: cam_buf.as_entire_binding(),
            }],
        });

        // Directional Shadow Map: 2048x2048 on Desktop PC, ultra-fast 1024x1024 on Android mobile Vulkan!
        let shadow_dim: u32 = if cfg!(target_os = "android") { 1024 } else { 2048 };
        let shadow_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("shadow_map"),
            size: wgpu::Extent3d {
                width: shadow_dim,
                height: shadow_dim,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Depth32Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let shadow_view = shadow_tex.create_view(&wgpu::TextureViewDescriptor::default());
        let shadow_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("shadow_sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            compare: Some(wgpu::CompareFunction::LessEqual),
            ..Default::default()
        });

        let pbr_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("pbr_bgl"),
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
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
                    count: None,
                },
            ],
        });
        let pbr_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("pbr_bg"),
            layout: &pbr_bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: cam_buf.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&shadow_view) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&shadow_sampler) },
            ],
        });

        let linear_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("linear_sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });

        let blur_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("blur_bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });

        let glass_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("glass_bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });

        // Vertex & Instance buffer layouts (includes 8-Bone GPU Skeletal Rig @location(9) & @location(10)!)
        let v_layout = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Vertex>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &[
                wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x3, offset: 0, shader_location: 0 },
                wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x3, offset: 12, shader_location: 1 },
                wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x2, offset: 24, shader_location: 2 },
                wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x4, offset: 32, shader_location: 3 },
                wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x4, offset: 48, shader_location: 9 },
            ],
        };
        let i_layout = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<InstanceRaw>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &[
                wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x4, offset: 0, shader_location: 4 },
                wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x4, offset: 16, shader_location: 5 },
                wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x4, offset: 32, shader_location: 6 },
                wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x4, offset: 48, shader_location: 7 },
                wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x4, offset: 64, shader_location: 8 },
                wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x4, offset: 80, shader_location: 10 },
            ],
        };
        let glass_layout = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<GlassPanelInstance>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &[
                wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x4, offset: 0, shader_location: 0 },
                wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x4, offset: 16, shader_location: 1 },
                wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x4, offset: 32, shader_location: 2 },
            ],
        };
        let sprite_layout = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<SpriteInstance>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &[
                wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x4, offset: 0, shader_location: 0 },
                wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x4, offset: 16, shader_location: 1 },
                wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x4, offset: 32, shader_location: 2 },
            ],
        };

        let nearest_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("nearest_sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });
        let sprite_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("sprite_bgl"),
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
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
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
        let sprite_mod = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("sprite_wgsl"),
            source: wgpu::ShaderSource::Wgsl(SPRITE_WGSL.into()),
        });
        let sprite_pipe_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("sprite_pl"),
            bind_group_layouts: &[&sprite_bgl],
            push_constant_ranges: &[],
        });
        let sprite_ground_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("sprite_ground_pipe"),
            layout: Some(&sprite_pipe_layout),
            vertex: wgpu::VertexState {
                module: &sprite_mod,
                entry_point: "vs_main",
                buffers: &[sprite_layout.clone()],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &sprite_mod,
                entry_point: "fs_main",
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: false,
                depth_compare: wgpu::CompareFunction::LessEqual,
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState {
                count: msaa_samples,
                mask: !0,
                alpha_to_coverage_enabled: false,
            },
            multiview: None,
            cache: None,
        });
        let sprite_billboard_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("sprite_billboard_pipe"),
            layout: Some(&sprite_pipe_layout),
            vertex: wgpu::VertexState {
                module: &sprite_mod,
                entry_point: "vs_main",
                buffers: &[sprite_layout],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &sprite_mod,
                entry_point: "fs_main",
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: true,
                depth_compare: wgpu::CompareFunction::LessEqual,
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState {
                count: msaa_samples,
                mask: !0,
                alpha_to_coverage_enabled: false,
            },
            multiview: None,
            cache: None,
        });

        let upload_rgba = |img: &RgbaImage, label: &str| -> wgpu::BindGroup {
            let tex = device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d { width: img.width, height: img.height, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8UnormSrgb,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            queue.write_texture(
                wgpu::ImageCopyTexture {
                    texture: &tex,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &img.data,
                wgpu::ImageDataLayout {
                    offset: 0,
                    bytes_per_row: Some(img.width * 4),
                    rows_per_image: Some(img.height),
                },
                wgpu::Extent3d { width: img.width, height: img.height, depth_or_array_layers: 1 },
            );
            let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(label),
                layout: &sprite_bgl,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: cam_buf.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&view) },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&nearest_sampler) },
                ],
            })
        };
        let hd2d_courtyard_bg = upload_rgba(&build_hd2d_courtyard_texture(), "hd2d_courtyard");
        let hd2d_board_bg = upload_rgba(&build_hd2d_board_texture(), "hd2d_board");
        let hd2d_atlas_bg = upload_rgba(&build_hd2d_sprite_atlas(), "hd2d_atlas");
        let hd2d_static_ground_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("hd2d_static_ground"),
            contents: bytemuck::cast_slice(&[
                // 0: 26x26 Songs of Conquest Courtyard Clearing
                SpriteInstance {
                    pos_size: [0.0, -0.025, 0.0, 26.0],
                    params: [26.0, 1.0, 0.0, 1.0],
                    uv_rect: [0.0, 0.0, 1.0, 1.0],
                },
                // 1: 10x10 Hand-Crafted 640x640 Stone Flagstone Chessboard (exact 1.0 unit per square!)
                SpriteInstance {
                    pos_size: [0.0, 0.004, 0.0, 10.0],
                    params: [10.0, 1.0, 0.0, 1.0],
                    uv_rect: [0.0, 0.0, 1.0, 1.0],
                },
            ]),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let sprite_inst_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("hd2d_sprites"),
            size: (std::mem::size_of::<SpriteInstance>() * MAX_SPRITES as usize) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        // Compile all 6 WGSL Shaders & Pipelines
        let sky_mod = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("sky_wgsl"),
            source: wgpu::ShaderSource::Wgsl(SKY_WGSL.into()),
        });
        let sky_pipe_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("sky_pl"),
            bind_group_layouts: &[&cam_bgl],
            push_constant_ranges: &[],
        });
        let sky_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("sky_pipe"),
            layout: Some(&sky_pipe_layout),
            vertex: wgpu::VertexState {
                module: &sky_mod,
                entry_point: "vs_main",
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &sky_mod,
                entry_point: "fs_main",
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: false,
                depth_compare: wgpu::CompareFunction::LessEqual,
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState {
                count: msaa_samples,
                mask: !0,
                alpha_to_coverage_enabled: false,
            },
            multiview: None,
            cache: None,
        });
        // Direct-to-swapchain 1x sky pipeline (no MSAA, no depth) for Flat Lichess 2D Mode!
        let sky_2d_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("sky_2d_pipe"),
            layout: Some(&sky_pipe_layout),
            vertex: wgpu::VertexState {
                module: &sky_mod,
                entry_point: "vs_main",
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &sky_mod,
                entry_point: "fs_main",
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        let sh_mod = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("shadow_wgsl"),
            source: wgpu::ShaderSource::Wgsl(SHADOW_WGSL.into()),
        });
        let shadow_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("shadow_pipe"),
            layout: Some(&device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: None,
                bind_group_layouts: &[&cam_bgl],
                push_constant_ranges: &[],
            })),
            vertex: wgpu::VertexState {
                module: &sh_mod,
                entry_point: "vs_main",
                buffers: &[v_layout.clone(), i_layout.clone()],
                compilation_options: Default::default(),
            },
            fragment: None,
            primitive: wgpu::PrimitiveState {
                cull_mode: Some(wgpu::Face::Front),
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: true,
                depth_compare: wgpu::CompareFunction::LessEqual,
                stencil: Default::default(),
                bias: wgpu::DepthBiasState {
                    constant: 2,
                    slope_scale: 2.0,
                    clamp: 0.0,
                },
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        let pbr_mod = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("pbr_wgsl"),
            source: wgpu::ShaderSource::Wgsl(PBR_WGSL.into()),
        });
        let pbr_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("pbr_pipe"),
            layout: Some(&device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: None,
                bind_group_layouts: &[&pbr_bgl],
                push_constant_ranges: &[],
            })),
            vertex: wgpu::VertexState {
                module: &pbr_mod,
                entry_point: "vs_main",
                buffers: &[v_layout.clone(), i_layout.clone()],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &pbr_mod,
                entry_point: "fs_main",
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: Some(wgpu::Face::Back),
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: true,
                depth_compare: wgpu::CompareFunction::Less,
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState {
                count: msaa_samples,
                mask: !0,
                alpha_to_coverage_enabled: false,
            },
            multiview: None,
            cache: None,
        });

        let vfx_mod = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("vfx_wgsl"),
            source: wgpu::ShaderSource::Wgsl(VFX_WGSL.into()),
        });
        let vfx_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("vfx_pipe"),
            layout: Some(&device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: None,
                bind_group_layouts: &[&cam_bgl],
                push_constant_ranges: &[],
            })),
            vertex: wgpu::VertexState {
                module: &vfx_mod,
                entry_point: "vs_main",
                buffers: &[v_layout, i_layout],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &vfx_mod,
                entry_point: "fs_main",
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState {
                        color: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::SrcAlpha,
                            dst_factor: wgpu::BlendFactor::One,
                            operation: wgpu::BlendOperation::Add,
                        },
                        alpha: wgpu::BlendComponent::OVER,
                    }),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: false,
                depth_compare: wgpu::CompareFunction::LessEqual,
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState {
                count: msaa_samples,
                mask: !0,
                alpha_to_coverage_enabled: false,
            },
            multiview: None,
            cache: None,
        });

        let blur_mod = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("blur_wgsl"),
            source: wgpu::ShaderSource::Wgsl(BLUR_WGSL.into()),
        });
        let blur_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("blur_pipe"),
            layout: Some(&device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: None,
                bind_group_layouts: &[&blur_bgl],
                push_constant_ranges: &[],
            })),
            vertex: wgpu::VertexState {
                module: &blur_mod,
                entry_point: "vs_main",
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &blur_mod,
                entry_point: "fs_main",
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        let glass_mod = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("glass_wgsl"),
            source: wgpu::ShaderSource::Wgsl(LIQUID_GLASS_WGSL.into()),
        });
        let glass_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("glass_pipe"),
            layout: Some(&device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: None,
                bind_group_layouts: &[&glass_bgl],
                push_constant_ranges: &[],
            })),
            vertex: wgpu::VertexState {
                module: &glass_mod,
                entry_point: "vs_main",
                buffers: &[glass_layout],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &glass_mod,
                entry_point: "fs_main",
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        // Uniform buffers for blur & liquid glass
        let blur_buf_1 = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("blur_1"),
            contents: bytemuck::bytes_of(&BlurUniform {
                texel_size: [1.0 / width as f32, 1.0 / height as f32],
                offset: 1.8,
                mode: 0.0,
            }),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let blur_buf_2 = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("blur_2"),
            contents: bytemuck::bytes_of(&BlurUniform {
                texel_size: [2.0 / width as f32, 2.0 / height as f32],
                offset: 3.1,
                mode: 0.0,
            }),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let blit_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("blit_0"),
            contents: bytemuck::bytes_of(&BlurUniform {
                texel_size: [1.0 / width as f32, 1.0 / height as f32],
                offset: 0.0,
                mode: 0.0,
            }),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let screen_info_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("screen_info"),
            contents: bytemuck::bytes_of(&ScreenInfoUniform {
                size: [width as f32, height as f32],
                time: 0.0,
                _pad: 0.0,
            }),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

        // 1x1 neutral dark backdrop for Flat Lichess 2D HUD capsules (bypasses all Kawase blur passes!)
        let glass_2d_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("glass_2d_backdrop"),
            size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        queue.write_texture(
            wgpu::ImageCopyTexture {
                texture: &glass_2d_tex,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &[14u8, 18, 28, 255],
            wgpu::ImageDataLayout {
                offset: 0,
                bytes_per_row: Some(4),
                rows_per_image: Some(1),
            },
            wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
        );
        let glass_2d_view = glass_2d_tex.create_view(&wgpu::TextureViewDescriptor::default());
        let glass_2d_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("glass_2d_bg"),
            layout: &glass_bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&glass_2d_view) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&linear_sampler) },
                wgpu::BindGroupEntry { binding: 2, resource: screen_info_buf.as_entire_binding() },
            ],
        });

        let graphics_quality: u8 = 1; // Synchronized immediately with saved user setting after init
        let (scene_msaa_view, scene_color_view, depth_view, blur_a_view, blur_b_view, blur_bg_1, blur_bg_2, blit_bg, glass_bg) =
            Self::create_size_dependent(
                &device,
                format,
                width,
                height,
                msaa_samples,
                graphics_quality,
                &blur_bgl,
                &glass_bgl,
                &linear_sampler,
                &blur_buf_1,
                &blur_buf_2,
                &blit_buf,
                &screen_info_buf,
            );

        // Build & upload all procedural 3D meshes ONCE at startup (<25ms!)
        let world_mesh = GpuMesh::upload(&device, &build_chivalry_world_mesh(), "world");
        let world_inst_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("world_inst"),
            contents: bytemuck::bytes_of(&InstanceRaw::from_mat4(Mat4::IDENTITY, [1.0, 1.0, 1.0, 0.0])),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let light_tile_mesh = GpuMesh::upload(&device, &build_tile_mesh(true), "tile_l");
        let dark_tile_mesh = GpuMesh::upload(&device, &build_tile_mesh(false), "tile_d");

        let mut piece_meshes = Vec::with_capacity(12);
        for color in [Color::White, Color::Black] {
            for kind in [
                PieceKind::Pawn,
                PieceKind::Knight,
                PieceKind::Bishop,
                PieceKind::Rook,
                PieceKind::Queen,
                PieceKind::King,
            ] {
                piece_meshes.push(GpuMesh::upload(&device, &build_piece_mesh(kind, color), "piece"));
            }
        }
        let vfx_ring_mesh = GpuMesh::upload(&device, &build_ring_vfx_mesh(0.32, 0.48), "vfx_ring");
        let vfx_orb_mesh = GpuMesh::upload(&device, &build_orb_vfx_mesh(), "vfx_orb");
        let vfx_square_mesh = GpuMesh::upload(&device, &build_square_vfx_mesh(), "vfx_sq");
        let bird_mesh = GpuMesh::upload(&device, &build_bird_vfx_mesh(), "sky_birds");
        let windmill_sail_mesh = GpuMesh::upload(&device, &build_windmill_sail_mesh(), "windmill_sails");
        let waterwheel_mesh = GpuMesh::upload(&device, &build_waterwheel_mesh(), "waterwheel");

        // Pre-allocated dynamic instance buffers (zero reallocations per frame — sized for full weather precipitation + sparks!)
        let inst_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dynamic_instances"),
            size: (std::mem::size_of::<InstanceRaw>() * MAX_INSTANCES as usize) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let glass_inst_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("glass_instances"),
            size: (std::mem::size_of::<GlassPanelInstance>() * MAX_GLASS_PANELS) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let egui_renderer = egui_wgpu::Renderer::new(&device, format, None, 1, false);

        Self {
            surface,
            device,
            queue,
            config,
            msaa_samples,
            graphics_quality,
            adapter_name,
            sky_pipeline,
            sky_2d_pipeline,
            shadow_pipeline,
            pbr_pipeline,
            sprite_ground_pipeline,
            sprite_billboard_pipeline,
            vfx_pipeline,
            blur_pipeline,
            glass_pipeline,
            hd2d_courtyard_bg,
            hd2d_board_bg,
            hd2d_atlas_bg,
            hd2d_static_ground_buf,
            sprite_inst_buf,
            cam_buf,
            cam_bg,
            shadow_view,
            pbr_bg,
            scene_msaa_view,
            scene_color_view,
            depth_view,
            blur_a_view,
            blur_b_view,
            blur_bgl,
            glass_bgl,
            linear_sampler,
            blur_buf_1,
            blur_buf_2,
            blit_buf,
            blur_bg_1,
            blur_bg_2,
            blit_bg,
            screen_info_buf,
            glass_bg,
            glass_2d_bg,
            world_mesh,
            world_inst_buf,
            light_tile_mesh,
            dark_tile_mesh,
            piece_meshes,
            vfx_ring_mesh,
            vfx_orb_mesh,
            vfx_square_mesh,
            bird_mesh,
            windmill_sail_mesh,
            waterwheel_mesh,
            inst_buf,
            glass_inst_buf,
            all_inst_scratch: Vec::with_capacity(768),
            all_sprites_scratch: Vec::with_capacity(256),
            egui_renderer,
            shadow_initialized: false,
        }
    }

    #[allow(clippy::too_many_arguments, clippy::type_complexity)]
    fn create_size_dependent(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        width: u32,
        height: u32,
        msaa_samples: u32,
        graphics_quality: u8,
        blur_bgl: &wgpu::BindGroupLayout,
        glass_bgl: &wgpu::BindGroupLayout,
        linear_sampler: &wgpu::Sampler,
        blur_buf_1: &wgpu::Buffer,
        blur_buf_2: &wgpu::Buffer,
        blit_buf: &wgpu::Buffer,
        screen_info_buf: &wgpu::Buffer,
    ) -> (
        Option<wgpu::TextureView>,
        wgpu::TextureView,
        wgpu::TextureView,
        wgpu::TextureView,
        wgpu::TextureView,
        wgpu::BindGroup,
        wgpu::BindGroup,
        wgpu::BindGroup,
        wgpu::BindGroup,
    ) {
        // Dynamic user-selectable resolution scaling (0=120Hz Esports, 1=Balanced, 2=Ultra Crisp Native!)
        let (sw, sh) = Self::scene_dims(width, height, graphics_quality);

        let scene_msaa_view = if msaa_samples > 1 {
            let t = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("scene_msaa"),
                size: wgpu::Extent3d { width: sw, height: sh, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: msaa_samples,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            });
            Some(t.create_view(&wgpu::TextureViewDescriptor::default()))
        } else {
            None
        };

        let scene_color_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("scene_color"),
            size: wgpu::Extent3d { width: sw, height: sh, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let scene_color_view = scene_color_tex.create_view(&wgpu::TextureViewDescriptor::default());

        let depth_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("scene_depth"),
            size: wgpu::Extent3d { width: sw, height: sh, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: msaa_samples,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Depth32Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let depth_view = depth_tex.create_view(&wgpu::TextureViewDescriptor::default());

        // Low-res frosted glass blur targets: 1/6 res single-pass on Android (saves a full Vulkan pass!), 1/4 res 2-pass on Desktop PC!
        let blur_div = if cfg!(target_os = "android") { 6 } else { 4 };
        let bw = (width / blur_div).max(1);
        let bh = (height / blur_div).max(1);
        let mk_blur = |lbl| {
            let t = device.create_texture(&wgpu::TextureDescriptor {
                label: Some(lbl),
                size: wgpu::Extent3d { width: bw, height: bh, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });
            t.create_view(&wgpu::TextureViewDescriptor::default())
        };
        let blur_a_view = mk_blur("blur_a");
        let blur_b_view = mk_blur("blur_b");

        let blur_bg_1 = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("blur_bg_1"),
            layout: blur_bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&scene_color_view) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(linear_sampler) },
                wgpu::BindGroupEntry { binding: 2, resource: blur_buf_1.as_entire_binding() },
            ],
        });
        let blur_bg_2 = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("blur_bg_2"),
            layout: blur_bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&blur_a_view) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(linear_sampler) },
                wgpu::BindGroupEntry { binding: 2, resource: blur_buf_2.as_entire_binding() },
            ],
        });
        let blit_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("blit_bg"),
            layout: blur_bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&scene_color_view) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(linear_sampler) },
                wgpu::BindGroupEntry { binding: 2, resource: blit_buf.as_entire_binding() },
            ],
        });
        let glass_blur_view = if cfg!(target_os = "android") {
            &blur_a_view
        } else {
            &blur_b_view
        };
        let glass_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("glass_bg"),
            layout: glass_bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(glass_blur_view) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(linear_sampler) },
                wgpu::BindGroupEntry { binding: 2, resource: screen_info_buf.as_entire_binding() },
            ],
        });

        (scene_msaa_view, scene_color_view, depth_view, blur_a_view, blur_b_view, blur_bg_1, blur_bg_2, blit_bg, glass_bg)
    }

    fn scene_dims(width: u32, height: u32, graphics_quality: u8) -> (u32, u32) {
        let scale = if cfg!(target_os = "android") {
            if width.max(height) > 1100 {
                match graphics_quality {
                    0 => 0.64, // 120Hz Esports: locked 115-120 FPS on Y700 Adreno 650!
                    1 => 0.74, // Balanced: crisp ~1184x1894 + Fast FXAA @ 95-115+ FPS!
                    _ => 0.92, // Ultra Crisp: ~1472x2355 + Fast FXAA @ 65-85 FPS!
                }
            } else {
                1.00
            }
        } else {
            match graphics_quality {
                0 => 0.85, // 120Hz Esports on integrated GPUs
                _ => 1.00, // Balanced & Ultra Crisp: Full Native + 4x MSAA
            }
        };
        if scale >= 0.999 {
            (width.max(1), height.max(1))
        } else {
            (((width as f32 * scale) as u32).max(1), ((height as f32 * scale) as u32).max(1))
        }
    }

    pub fn active_scene_dims(&self) -> (u32, u32) {
        Self::scene_dims(self.config.width, self.config.height, self.graphics_quality)
    }

    pub fn set_graphics_quality(&mut self, quality: u8) {
        let q = quality.min(2);
        if self.graphics_quality == q {
            return;
        }
        self.graphics_quality = q;
        let width = self.config.width;
        let height = self.config.height;
        if width == 0 || height == 0 {
            return;
        }
        let (msaa, sc, dep, ba, bb, bg1, bg2, bl, gl) = Self::create_size_dependent(
            &self.device,
            self.config.format,
            width,
            height,
            self.msaa_samples,
            self.graphics_quality,
            &self.blur_bgl,
            &self.glass_bgl,
            &self.linear_sampler,
            &self.blur_buf_1,
            &self.blur_buf_2,
            &self.blit_buf,
            &self.screen_info_buf,
        );
        self.scene_msaa_view = msaa;
        self.scene_color_view = sc;
        self.depth_view = dep;
        self.blur_a_view = ba;
        self.blur_b_view = bb;
        self.blur_bg_1 = bg1;
        self.blur_bg_2 = bg2;
        self.blit_bg = bl;
        self.glass_bg = gl;
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        self.config.width = width;
        self.config.height = height;
        self.surface.configure(&self.device, &self.config);

        self.queue.write_buffer(
            &self.blur_buf_1,
            0,
            bytemuck::bytes_of(&BlurUniform {
                texel_size: [1.0 / width as f32, 1.0 / height as f32],
                offset: if cfg!(target_os = "android") { 2.65 } else { 1.85 },
                mode: 0.0,
            }),
        );
        self.queue.write_buffer(
            &self.blur_buf_2,
            0,
            bytemuck::bytes_of(&BlurUniform {
                texel_size: [2.0 / width as f32, 2.0 / height as f32],
                offset: 3.25,
                mode: 0.0,
            }),
        );

        let (msaa, sc, dep, ba, bb, bg1, bg2, bl, gl) = Self::create_size_dependent(
            &self.device,
            self.config.format,
            width,
            height,
            self.msaa_samples,
            self.graphics_quality,
            &self.blur_bgl,
            &self.glass_bgl,
            &self.linear_sampler,
            &self.blur_buf_1,
            &self.blur_buf_2,
            &self.blit_buf,
            &self.screen_info_buf,
        );
        self.scene_msaa_view = msaa;
        self.scene_color_view = sc;
        self.depth_view = dep;
        self.blur_a_view = ba;
        self.blur_b_view = bb;
        self.blur_bg_1 = bg1;
        self.blur_bg_2 = bg2;
        self.blit_bg = bl;
        self.glass_bg = gl;
    }

    pub fn render(
        &mut self,
        lists: &FrameDrawLists,
        egui_tris: &[egui::ClippedPrimitive],
        egui_textures_delta: &egui::TexturesDelta,
        screen_desc: &egui_wgpu::ScreenDescriptor,
    ) -> Result<(), wgpu::SurfaceError> {
        let glass_cnt = lists.glass_panels.len().min(MAX_GLASS_PANELS);
        if glass_cnt > 0 {
            self.queue.write_buffer(
                &self.glass_inst_buf,
                0,
                bytemuck::cast_slice(&lists.glass_panels[..glass_cnt]),
            );
        }

        self.queue.write_buffer(&self.cam_buf, 0, bytemuck::bytes_of(&lists.camera));
        self.queue.write_buffer(
            &self.screen_info_buf,
            0,
            bytemuck::bytes_of(&ScreenInfoUniform {
                size: [self.config.width as f32, self.config.height as f32],
                time: lists.camera.params[0],
                _pad: 0.0,
            }),
        );

        let frame = self.surface.get_current_texture()?;
        let surface_view = frame.texture.create_view(&wgpu::TextureViewDescriptor::default());

        let mut encoder = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("chivalry_encoder"),
        });

        // FAST PATH: Flat Lichess 2D Mode — bypasses Shadow Map, offscreen MSAA, Depth32Float, Kawase Blur & Blit!
        // Renders SKY_WGSL + HUD capsules + egui 2D board in a single direct swapchain pass!
        if !lists.show_3d_board {
            for (id, delta) in &egui_textures_delta.set {
                self.egui_renderer.update_texture(&self.device, &self.queue, *id, delta);
            }
            self.egui_renderer.update_buffers(&self.device, &self.queue, &mut encoder, egui_tris, screen_desc);

            {
                let mut fp = encoder
                    .begin_render_pass(&wgpu::RenderPassDescriptor {
                        label: Some("flat_2d_direct_pass"),
                        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                            view: &surface_view,
                            resolve_target: None,
                            ops: wgpu::Operations {
                                load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                                store: wgpu::StoreOp::Store,
                            },
                        })],
                        depth_stencil_attachment: None,
                        ..Default::default()
                    })
                    .forget_lifetime();

                // 1. Render Royal Grandmaster Study backdrop (SKY_WGSL) directly onto swapchain!
                fp.set_pipeline(&self.sky_2d_pipeline);
                fp.set_bind_group(0, &self.cam_bg, &[]);
                fp.draw(0..3, 0..1);

                // 2. Render HUD capsules directly onto swapchain (zero Kawase blur passes!)
                if glass_cnt > 0 {
                    fp.set_pipeline(&self.glass_pipeline);
                    fp.set_bind_group(0, &self.glass_2d_bg, &[]);
                    fp.set_vertex_buffer(0, self.glass_inst_buf.slice(..));
                    fp.draw(0..6, 0..glass_cnt as u32);
                }

                // 3. Render crisp egui 2D board, pieces, typography, buttons, clocks & modals!
                self.egui_renderer.render(&mut fp, egui_tris, screen_desc);
            }

            self.queue.submit(std::iter::once(encoder.finish()));
            frame.present();

            for id in &egui_textures_delta.free {
                self.egui_renderer.free_texture(id);
            }
            return Ok(());
        }

        // Pack all dynamic instances into pre-allocated scratch slice (ZERO per-frame heap allocations!)
        self.all_inst_scratch.clear();
        let off_lt = self.all_inst_scratch.len() as u32;
        self.all_inst_scratch.extend_from_slice(&lists.light_tiles);
        let cnt_lt = lists.light_tiles.len() as u32;

        let off_dt = self.all_inst_scratch.len() as u32;
        self.all_inst_scratch.extend_from_slice(&lists.dark_tiles);
        let cnt_dt = lists.dark_tiles.len() as u32;

        let mut piece_ranges = [(0u32, 0u32); 12];
        for (i, bucket) in lists.pieces.iter().enumerate() {
            let off = self.all_inst_scratch.len() as u32;
            self.all_inst_scratch.extend_from_slice(bucket);
            piece_ranges[i] = (off, bucket.len() as u32);
        }

        let off_rings = self.all_inst_scratch.len() as u32;
        self.all_inst_scratch.extend_from_slice(&lists.vfx_rings);
        let cnt_rings = lists.vfx_rings.len() as u32;

        let off_orbs = self.all_inst_scratch.len() as u32;
        self.all_inst_scratch.extend_from_slice(&lists.vfx_orbs);
        let cnt_orbs = lists.vfx_orbs.len() as u32;

        let off_sqs = self.all_inst_scratch.len() as u32;
        self.all_inst_scratch.extend_from_slice(&lists.vfx_squares);
        let cnt_sqs = lists.vfx_squares.len() as u32;

        let off_birds = self.all_inst_scratch.len() as u32;
        self.all_inst_scratch.extend_from_slice(&lists.sky_birds);
        let cnt_birds = lists.sky_birds.len() as u32;

        let off_sails = self.all_inst_scratch.len() as u32;
        self.all_inst_scratch.extend_from_slice(&lists.windmill_sails);
        let cnt_sails = lists.windmill_sails.len() as u32;

        let off_wheels = self.all_inst_scratch.len() as u32;
        self.all_inst_scratch.extend_from_slice(&lists.waterwheels);
        let cnt_wheels = lists.waterwheels.len() as u32;

        if !self.all_inst_scratch.is_empty() {
            let cap_count = self.all_inst_scratch.len().min(MAX_INSTANCES as usize);
            self.queue.write_buffer(&self.inst_buf, 0, bytemuck::cast_slice(&self.all_inst_scratch[..cap_count]));
        }

        // Pack HD-2D ground shadows + upright pixel-art sprites into pre-allocated scratch buffer!
        let (off_sh, cnt_sh, off_sp, cnt_sp) = if lists.hd2d_mode {
            self.all_sprites_scratch.clear();
            let o_sh = 0u32;
            self.all_sprites_scratch.extend_from_slice(&lists.hd2d_shadows);
            let c_sh = lists.hd2d_shadows.len() as u32;
            let o_sp = self.all_sprites_scratch.len() as u32;
            self.all_sprites_scratch.extend_from_slice(&lists.hd2d_sprites);
            let c_sp = lists.hd2d_sprites.len() as u32;
            if !self.all_sprites_scratch.is_empty() {
                let cap = self.all_sprites_scratch.len().min(MAX_SPRITES as usize);
                self.queue.write_buffer(&self.sprite_inst_buf, 0, bytemuck::cast_slice(&self.all_sprites_scratch[..cap]));
            }
            (o_sh, c_sh, o_sp, c_sp)
        } else {
            (0, 0, 0, 0)
        };

        // PASS 1: On-Demand Directional Shadow Depth Map (3D mode only!)
        if !lists.hd2d_mode && (!self.shadow_initialized || lists.shadow_dirty) {
            self.shadow_initialized = true;
            let mut sp = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("shadow_pass"),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.shadow_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            sp.set_pipeline(&self.shadow_pipeline);
            sp.set_bind_group(0, &self.cam_bg, &[]);
            sp.set_vertex_buffer(1, self.inst_buf.slice(..));
            for (i, (off, cnt)) in piece_ranges.iter().enumerate() {
                if let Some(range) = clamped_range(*off, *cnt, MAX_INSTANCES) {
                    let mesh = &self.piece_meshes[i];
                    sp.set_vertex_buffer(0, mesh.vbuf.slice(..));
                    sp.set_index_buffer(mesh.ibuf.slice(..), wgpu::IndexFormat::Uint32);
                    sp.draw_indexed(0..mesh.index_count, 0, range);
                }
            }
        }

        // PASS 2: Main 4x MSAA Sunlit 3D World + Board + Pieces + Additive VFX!
        {
            let color_att = if let Some(ref msaa) = self.scene_msaa_view {
                wgpu::RenderPassColorAttachment {
                    view: msaa,
                    resolve_target: Some(&self.scene_color_view),
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color { r: 0.12, g: 0.22, b: 0.38, a: 1.0 }),
                        store: wgpu::StoreOp::Discard,
                    },
                }
            } else {
                wgpu::RenderPassColorAttachment {
                    view: &self.scene_color_view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color { r: 0.12, g: 0.22, b: 0.38, a: 1.0 }),
                        store: wgpu::StoreOp::Store,
                    },
                }
            };

            let mut rp = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("scene_pass"),
                color_attachments: &[Some(color_att)],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });

            // 2a. Sky Dome first ONLY for HD-2D (In 3D mode we draw Front-to-Back and Sky LAST for huge Early-Z speedup!)
            if lists.hd2d_mode {
                rp.set_pipeline(&self.sky_pipeline);
                rp.set_bind_group(0, &self.cam_bg, &[]);
                rp.draw(0..3, 0..1);
            }

            // 2b. Either True Songs-of-Conquest HD-2D Pixel-Art Diorama OR Full 4K 3D Sunlit Siege Valley!
            if lists.hd2d_mode {
                // Draw 1024x1024 Pixel Courtyard + 640x640 Chiseled Pixel Stone Chessboard
                rp.set_pipeline(&self.sprite_ground_pipeline);
                rp.set_vertex_buffer(0, self.hd2d_static_ground_buf.slice(..));
                rp.set_bind_group(0, &self.hd2d_courtyard_bg, &[]);
                rp.draw(0..6, 0..1);
                rp.set_bind_group(0, &self.hd2d_board_bg, &[]);
                rp.draw(0..6, 1..2);

                // Draw Crisp Pixel-Dithered Ground Shadows & Pixel Tactical Overlays underneath all warriors
                if let Some(range) = clamped_range(off_sh, cnt_sh, MAX_SPRITES) {
                    rp.set_bind_group(0, &self.hd2d_atlas_bg, &[]);
                    rp.set_vertex_buffer(0, self.sprite_inst_buf.slice(..));
                    rp.draw(0..6, range);
                }

                // Draw ALL 32 Animated 64x88 Pixel-Art Warriors + Surrounding Castle Keeps, Pines, Oaks, Runestones, Trebuchets, Tents & Flames!
                if let Some(range) = clamped_range(off_sp, cnt_sp, MAX_SPRITES) {
                    rp.set_pipeline(&self.sprite_billboard_pipeline);
                    rp.set_bind_group(0, &self.hd2d_atlas_bg, &[]);
                    rp.set_vertex_buffer(0, self.sprite_inst_buf.slice(..));
                    rp.draw(0..6, range);
                }

                // Draw Additive Weather & Combat VFX AFTER sprite billboards so foreground rain, snow, fireflies & sparks render IN FRONT of warriors, castles & trees!
                rp.set_pipeline(&self.vfx_pipeline);
                rp.set_bind_group(0, &self.cam_bg, &[]);
                rp.set_vertex_buffer(1, self.inst_buf.slice(..));
                if let Some(range) = clamped_range(off_sqs, cnt_sqs, MAX_INSTANCES) {
                    rp.set_vertex_buffer(0, self.vfx_square_mesh.vbuf.slice(..));
                    rp.set_index_buffer(self.vfx_square_mesh.ibuf.slice(..), wgpu::IndexFormat::Uint32);
                    rp.draw_indexed(0..self.vfx_square_mesh.index_count, 0, range);
                }
                if let Some(range) = clamped_range(off_rings, cnt_rings, MAX_INSTANCES) {
                    rp.set_vertex_buffer(0, self.vfx_ring_mesh.vbuf.slice(..));
                    rp.set_index_buffer(self.vfx_ring_mesh.ibuf.slice(..), wgpu::IndexFormat::Uint32);
                    rp.draw_indexed(0..self.vfx_ring_mesh.index_count, 0, range);
                }
                if let Some(range) = clamped_range(off_orbs, cnt_orbs, MAX_INSTANCES) {
                    rp.set_vertex_buffer(0, self.vfx_orb_mesh.vbuf.slice(..));
                    rp.set_index_buffer(self.vfx_orb_mesh.ibuf.slice(..), wgpu::IndexFormat::Uint32);
                    rp.draw_indexed(0..self.vfx_orb_mesh.index_count, 0, range);
                }
            } else {
                // FRONT-TO-BACK EARLY-Z DRAW ORDER (Pieces -> 64 Tiles -> World -> Sky LAST!)
                // Hardware Early-Z rejects 100% of occluded world & sky pixels behind the board & warriors!
                rp.set_pipeline(&self.pbr_pipeline);
                rp.set_bind_group(0, &self.pbr_bg, &[]);
                rp.set_vertex_buffer(1, self.inst_buf.slice(..));

                for (i, (off, cnt)) in piece_ranges.iter().enumerate() {
                    if let Some(range) = clamped_range(*off, *cnt, MAX_INSTANCES) {
                        let mesh = &self.piece_meshes[i];
                        rp.set_vertex_buffer(0, mesh.vbuf.slice(..));
                        rp.set_index_buffer(mesh.ibuf.slice(..), wgpu::IndexFormat::Uint32);
                        rp.draw_indexed(0..mesh.index_count, 0, range);
                    }
                }
                if let Some(range) = clamped_range(off_lt, cnt_lt, MAX_INSTANCES) {
                    rp.set_vertex_buffer(0, self.light_tile_mesh.vbuf.slice(..));
                    rp.set_index_buffer(self.light_tile_mesh.ibuf.slice(..), wgpu::IndexFormat::Uint32);
                    rp.draw_indexed(0..self.light_tile_mesh.index_count, 0, range);
                }
                if let Some(range) = clamped_range(off_dt, cnt_dt, MAX_INSTANCES) {
                    rp.set_vertex_buffer(0, self.dark_tile_mesh.vbuf.slice(..));
                    rp.set_index_buffer(self.dark_tile_mesh.ibuf.slice(..), wgpu::IndexFormat::Uint32);
                    rp.draw_indexed(0..self.dark_tile_mesh.index_count, 0, range);
                }
                if lists.show_world {
                    rp.set_vertex_buffer(0, self.world_mesh.vbuf.slice(..));
                    rp.set_vertex_buffer(1, self.world_inst_buf.slice(..));
                    rp.set_index_buffer(self.world_mesh.ibuf.slice(..), wgpu::IndexFormat::Uint32);
                    rp.draw_indexed(0..self.world_mesh.index_count, 0, 0..1);
                }
                if let Some(range) = clamped_range(off_birds, cnt_birds, MAX_INSTANCES) {
                    rp.set_vertex_buffer(0, self.bird_mesh.vbuf.slice(..));
                    rp.set_vertex_buffer(1, self.inst_buf.slice(..));
                    rp.set_index_buffer(self.bird_mesh.ibuf.slice(..), wgpu::IndexFormat::Uint32);
                    rp.draw_indexed(0..self.bird_mesh.index_count, 0, range);
                }
                if let Some(range) = clamped_range(off_sails, cnt_sails, MAX_INSTANCES) {
                    rp.set_vertex_buffer(0, self.windmill_sail_mesh.vbuf.slice(..));
                    rp.set_vertex_buffer(1, self.inst_buf.slice(..));
                    rp.set_index_buffer(self.windmill_sail_mesh.ibuf.slice(..), wgpu::IndexFormat::Uint32);
                    rp.draw_indexed(0..self.windmill_sail_mesh.index_count, 0, range);
                }
                if let Some(range) = clamped_range(off_wheels, cnt_wheels, MAX_INSTANCES) {
                    rp.set_vertex_buffer(0, self.waterwheel_mesh.vbuf.slice(..));
                    rp.set_vertex_buffer(1, self.inst_buf.slice(..));
                    rp.set_index_buffer(self.waterwheel_mesh.ibuf.slice(..), wgpu::IndexFormat::Uint32);
                    rp.draw_indexed(0..self.waterwheel_mesh.index_count, 0, range);
                }

                // Sky Dome drawn AFTER opaque 3D geometry (z = 0.9999) — skips 80-90% of cloud/sun pixels via Early-Z!
                rp.set_pipeline(&self.sky_pipeline);
                rp.set_bind_group(0, &self.cam_bg, &[]);
                rp.draw(0..3, 0..1);

                // 2c. Additive Tactical Overlays & Combat VFX
                rp.set_pipeline(&self.vfx_pipeline);
                rp.set_bind_group(0, &self.cam_bg, &[]);
                rp.set_vertex_buffer(1, self.inst_buf.slice(..));
                if let Some(range) = clamped_range(off_sqs, cnt_sqs, MAX_INSTANCES) {
                    rp.set_vertex_buffer(0, self.vfx_square_mesh.vbuf.slice(..));
                    rp.set_index_buffer(self.vfx_square_mesh.ibuf.slice(..), wgpu::IndexFormat::Uint32);
                    rp.draw_indexed(0..self.vfx_square_mesh.index_count, 0, range);
                }
                if let Some(range) = clamped_range(off_rings, cnt_rings, MAX_INSTANCES) {
                    rp.set_vertex_buffer(0, self.vfx_ring_mesh.vbuf.slice(..));
                    rp.set_index_buffer(self.vfx_ring_mesh.ibuf.slice(..), wgpu::IndexFormat::Uint32);
                    rp.draw_indexed(0..self.vfx_ring_mesh.index_count, 0, range);
                }
                if let Some(range) = clamped_range(off_orbs, cnt_orbs, MAX_INSTANCES) {
                    rp.set_vertex_buffer(0, self.vfx_orb_mesh.vbuf.slice(..));
                    rp.set_index_buffer(self.vfx_orb_mesh.ibuf.slice(..), wgpu::IndexFormat::Uint32);
                    rp.draw_indexed(0..self.vfx_orb_mesh.index_count, 0, range);
                }
            }
        }

        // PASS 3: GPU Kawase Frosted Glass Blur (Single-pass 1/6 res on Android TBDR, Dual-pass 1/4 res on PC; Clear avoids GMEM unresolve!)
        if glass_cnt > 0 {
            {
                let mut bp = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("blur_pass_1"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &self.blur_a_view,
                        resolve_target: None,
                        ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                    })],
                    depth_stencil_attachment: None,
                    ..Default::default()
                });
                bp.set_pipeline(&self.blur_pipeline);
                bp.set_bind_group(0, &self.blur_bg_1, &[]);
                bp.draw(0..3, 0..1);
            }
            if !cfg!(target_os = "android") {
                let mut bp = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("blur_pass_2"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &self.blur_b_view,
                        resolve_target: None,
                        ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                    })],
                    depth_stencil_attachment: None,
                    ..Default::default()
                });
                bp.set_pipeline(&self.blur_pipeline);
                bp.set_bind_group(0, &self.blur_bg_2, &[]);
                bp.draw(0..3, 0..1);
            }
        }

        // Upload egui texture & vertex buffers before final swapchain composite pass
        for (id, delta) in &egui_textures_delta.set {
            self.egui_renderer.update_texture(&self.device, &self.queue, *id, delta);
        }
        self.egui_renderer.update_buffers(&self.device, &self.queue, &mut encoder, egui_tris, screen_desc);

        // Configure Pass 4a Blit (single upload per frame!): Fast Console FXAA ON in Balanced/Ultra 3D mode (crisp 1-tap blit in HD-2D & Esports 0!)
        let (sw, sh) = Self::scene_dims(self.config.width, self.config.height, self.graphics_quality);
        let fxaa_on = !lists.hd2d_mode
            && ((cfg!(target_os = "android") && self.graphics_quality >= 1) || self.graphics_quality >= 2);
        self.queue.write_buffer(
            &self.blit_buf,
            0,
            bytemuck::bytes_of(&BlurUniform {
                texel_size: [1.0 / sw as f32, 1.0 / sh as f32],
                offset: 0.0,
                mode: if fxaa_on { 1.0 } else { 0.0 },
            }),
        );

        // PASS 4: Final Swapchain Pass (LoadOp::Clear avoids 16MB GMEM tile unresolve on Adreno 650!)
        {
            let mut fp = encoder
                .begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("final_composite"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &surface_view,
                        resolve_target: None,
                        ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                    })],
                    depth_stencil_attachment: None,
                    ..Default::default()
                })
                .forget_lifetime();

            // 4a. Blit crisp 4x MSAA resolved 3D scene onto swapchain
            fp.set_pipeline(&self.blur_pipeline);
            fp.set_bind_group(0, &self.blit_bg, &[]);
            fp.draw(0..3, 0..1);

            // 4b. Render True Optical Apple Liquid Glass Capsules directly over live 3D framebuffer!
            if glass_cnt > 0 {
                fp.set_pipeline(&self.glass_pipeline);
                fp.set_bind_group(0, &self.glass_bg, &[]);
                fp.set_vertex_buffer(0, self.glass_inst_buf.slice(..));
                fp.draw(0..6, 0..glass_cnt as u32);
            }

            // 4c. Render crisp egui typography, buttons, clocks & modals atop the refracting glass lenses!
            self.egui_renderer.render(&mut fp, egui_tris, screen_desc);
        }

        self.queue.submit(std::iter::once(encoder.finish()));
        frame.present();

        for id in &egui_textures_delta.free {
            self.egui_renderer.free_texture(id);
        }
        Ok(())
    }
}
