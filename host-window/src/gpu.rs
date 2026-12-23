//! The path from a finished frame to the screen, on the graphics adapter through `wgpu` (section 4.4).
//!
//! The 8-bit frame goes up as one texture of its size (640 by 480 unless resized) of one byte a pixel and the palette as a table of 256 entries. The
//! conversion step draws the three bytes of each pixel's entry, with alpha 255, into the *frame texture* (the same size, four
//! 8-bit unsigned normalised components). The scaling step draws the frame texture, nearest-neighbour, into a target at the
//! factor and offset of section 4.4. Neither step changes a byte: the targets are formats with no conversion. A frame shown at
//! a scale that is not whole (a match size other than 640 by 480, or a 640 by 480 frame filled to the window, `keys::set_fill`)
//! is not covered by section 4.4: it is drawn sharp-bilinear, whole blocks with their edges blended, so that its pixels are even.
//!
//! A picture under the frame (`Under`) is converted to a texture of its own. The frame's index texture then has a second byte a
//! pixel, not 0 where the picture shows; the frame texture has alpha 0 there, and the scaling step draws the picture at its own
//! scale behind it.

use std::collections::HashMap;
use std::sync::Arc;

use crate::display::Under;
use crate::keys::Fit;

pub const W: u32 = 640;
pub const H: u32 = 480;

const SHADER: &str = r#"
struct Params {
    offset: vec2<i32>,
    shown: vec2<i32>,
    border: vec4<f32>,
    cursor: i32,
    filtered: i32,
    under: i32,
    rect: vec4<i32>,
}

@group(0) @binding(0) var index_tex: texture_2d<u32>;
@group(0) @binding(1) var palette_tex: texture_2d<u32>;

@group(1) @binding(0) var frame_tex: texture_2d<f32>;
@group(1) @binding(1) var cursor_tex: texture_2d<f32>;
@group(1) @binding(2) var<uniform> params: Params;
@group(1) @binding(3) var under_tex: texture_2d<f32>;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4<f32>(p * 2.0 - 1.0, 0.0, 1.0);
}

@fragment
fn convert(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let i = textureLoad(index_tex, vec2<i32>(pos.xy), 0);
    if (i.g != 0u) {
        return vec4<f32>(0.0);
    }
    let c = textureLoad(palette_tex, vec2<i32>(i32(i.r), 0), 0);
    return vec4<f32>(f32(c.r), f32(c.g), f32(c.b), 255.0) / 255.0;
}

// A pixel of the picture shown: the frame's, or the cursor's where the cursor has one. The cursor is laid over the frame here,
// before the scaling, so that it is made larger as the frame is (filtered too, at a scale that is not whole).
fn shown_texel(i: vec2<i32>) -> vec4<f32> {
    var c = textureLoad(frame_tex, i, 0);
    if (params.cursor != 0) {
        let k = textureLoad(cursor_tex, i, 0);
        if (k.a > 0.5) {
            c = vec4<f32>(k.rgb, 1.0);
        }
    }
    return c;
}

// A scale that is not whole: each frame pixel is a block of k by k (k the whole part of the scale, at least 1), and only the
// edges between blocks are blended, linearly, so the picture is as sharp as a whole scale allows and its pixels come out even.
fn sharp_bilinear(p: vec2<i32>, dims: vec2<i32>) -> vec4<f32> {
    let s = vec2<f32>(params.shown) / vec2<f32>(dims);
    let texel = (vec2<f32>(p) + 0.5) / s;
    let k = max(floor(s), vec2<f32>(1.0));
    let base = floor(texel);
    let d = texel - base - 0.5;
    let r = 0.5 - 0.5 / k;
    let at = base + (d - clamp(d, -r, r)) * k;
    let i0 = vec2<i32>(floor(at));
    let t = at - floor(at);
    let top = dims - 1;
    let a = shown_texel(clamp(i0, vec2<i32>(0), top));
    let b = shown_texel(clamp(i0 + vec2<i32>(1, 0), vec2<i32>(0), top));
    let e = shown_texel(clamp(i0 + vec2<i32>(0, 1), vec2<i32>(0), top));
    let g = shown_texel(clamp(i0 + vec2<i32>(1, 1), vec2<i32>(0), top));
    return mix(mix(a, b, t.x), mix(e, g, t.x), t.y);
}

// The picture under the frame at a window pixel: sharp-bilinear when it is made larger, the mean of its pixels when smaller.
fn under_at(p: vec2<i32>, dims: vec2<i32>) -> vec3<f32> {
    let size = vec2<i32>(textureDimensions(under_tex));
    let top = size - 1;
    let to = vec2<f32>(size) / vec2<f32>(params.rect.zw);
    let pace = vec2<f32>(dims) / vec2<f32>(params.shown) * to;
    let corner = (vec2<f32>(p) * vec2<f32>(dims) / vec2<f32>(params.shown) - vec2<f32>(params.rect.xy)) * to;
    if (max(pace.x, pace.y) > 1.001) {
        let n = vec2<i32>(clamp(ceil(pace), vec2<f32>(1.0), vec2<f32>(8.0)));
        var sum = vec3<f32>(0.0);
        for (var y = 0; y < n.y; y++) {
            for (var x = 0; x < n.x; x++) {
                let q = corner + (vec2<f32>(f32(x), f32(y)) + 0.5) / vec2<f32>(n) * pace;
                sum += textureLoad(under_tex, clamp(vec2<i32>(floor(q)), vec2<i32>(0), top), 0).rgb;
            }
        }
        return sum / f32(n.x * n.y);
    }
    let k = max(floor(1.0 / pace + 0.001), vec2<f32>(1.0));
    let texel = corner + 0.5 * pace;
    let base = floor(texel);
    let d = texel - base - 0.5;
    let r = 0.5 - 0.5 / k;
    let at = base + (d - clamp(d, -r, r)) * k;
    let i0 = vec2<i32>(floor(at));
    let t = at - floor(at);
    let a = textureLoad(under_tex, clamp(i0, vec2<i32>(0), top), 0).rgb;
    let b = textureLoad(under_tex, clamp(i0 + vec2<i32>(1, 0), vec2<i32>(0), top), 0).rgb;
    let e = textureLoad(under_tex, clamp(i0 + vec2<i32>(0, 1), vec2<i32>(0), top), 0).rgb;
    let g = textureLoad(under_tex, clamp(i0 + vec2<i32>(1, 1), vec2<i32>(0), top), 0).rgb;
    return mix(mix(a, b, t.x), mix(e, g, t.x), t.y);
}

@fragment
fn scale(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let p = vec2<i32>(pos.xy) - params.offset;
    if (p.x < 0 || p.y < 0 || p.x >= params.shown.x || p.y >= params.shown.y) {
        return params.border;
    }
    let dims = vec2<i32>(textureDimensions(frame_tex));
    var c: vec4<f32>;
    if (params.filtered != 0) {
        c = sharp_bilinear(p, dims);
    } else {
        c = shown_texel(p * dims / params.shown);
    }
    if (params.under != 0 && c.a < 1.0) {
        return vec4<f32>(c.rgb + under_at(p, dims) * (1.0 - c.a), 1.0);
    }
    return vec4<f32>(c.rgb, 1.0);
}
"#;

/// The bytes of the shader's `Params`.
const PARAMS_SIZE: u64 = 64;

/// The colour of the border and the letterbox (free).
const BORDER: [f32; 4] = [0.05, 0.05, 0.08, 1.0];

#[derive(Debug)]
pub struct GpuError(pub String);

impl std::fmt::Display for GpuError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

static FAILURE: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

/// Record the first failure of the device.
pub fn fail(why: String) {
    let mut f = FAILURE.lock().unwrap_or_else(|e| e.into_inner());
    if f.is_none() {
        *f = Some(why);
    }
}

/// The failure of the device that was recorded, if any (it is taken).
pub fn take_failure() -> Option<String> {
    FAILURE.lock().unwrap_or_else(|e| e.into_inner()).take()
}

/// Run `f` and return what it did to the failure slot apart from what was recorded before: the earlier failure stays recorded.
pub fn scoped_failure<T>(f: impl FnOnce() -> T) -> (T, Option<String>) {
    let earlier = take_failure();
    let out = f();
    let mine = take_failure();
    if let Some(e) = earlier {
        fail(e);
    }
    (out, mine)
}

/// The fixture of part G of the smoke check (section 7.1), built only with the cargo feature `fixtures`: the outcome that the
/// next attempt at the surface's texture *made by a present* is made to have. A redraw that no present asked for (the
/// housekeeper's, a resize's) leaves it alone. The default build has none of it.
#[cfg(feature = "fixtures")]
mod fixture {
    use std::sync::atomic::{AtomicU8, Ordering};
    static ARMED: AtomicU8 = AtomicU8::new(0);

    /// What an armed attempt gives instead of the window system's answer.
    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    pub enum Outcome {
        Lost = 1,
        Outdated = 2,
        TimedOut = 3,
        AdapterLost = 4,
    }

    pub fn arm(o: Outcome) {
        ARMED.store(o as u8, Ordering::SeqCst);
    }

    /// The armed outcome, used up, when the attempt is a present's.
    pub fn take(from_present: bool) -> Option<Outcome> {
        if !from_present {
            return None;
        }
        match ARMED.swap(0, Ordering::SeqCst) {
            1 => Some(Outcome::Lost),
            2 => Some(Outcome::Outdated),
            3 => Some(Outcome::TimedOut),
            4 => Some(Outcome::AdapterLost),
            _ => None,
        }
    }
}

#[cfg(feature = "fixtures")]
pub use fixture::{arm, Outcome};

/// What is made anew when the frame takes another size.
struct Sized {
    index_tex: wgpu::Texture,
    frame_tex: wgpu::Texture,
    cursor_tex: wgpu::Texture,
    src_group: wgpu::BindGroup,
    shade_group: wgpu::BindGroup,
    under: Option<UnderTex>,
}

/// The textures of a picture under the frame.
struct UnderTex {
    size: (u32, u32),
    index_tex: wgpu::Texture,
    colour_tex: wgpu::Texture,
    src_group: wgpu::BindGroup,
}

pub struct Gpu {
    pub instance: wgpu::Instance,
    pub adapter: wgpu::Adapter,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    size: (u32, u32),
    sized: Sized,
    /// Where the picture under the frame lies.
    rect: (u32, u32, u32, u32),
    palette_tex: wgpu::Texture,
    params_buf: wgpu::Buffer,
    src_layout: wgpu::BindGroupLayout,
    shade_layout: wgpu::BindGroupLayout,
    shader: wgpu::ShaderModule,
    pipe_layout_scale: wgpu::PipelineLayout,
    convert: wgpu::RenderPipeline,
    scale: HashMap<wgpu::TextureFormat, wgpu::RenderPipeline>,
    /// Whether the cursor layer holds anything.
    cursor_on: bool,
    cursor_layer: Vec<u8>,
    /// The rows `[from, to)` of the layer that hold the cursor last put.
    cursor_rows: (u32, u32),
}

fn tex(
    device: &wgpu::Device,
    label: &str,
    w: u32,
    h: u32,
    format: wgpu::TextureFormat,
    usage: wgpu::TextureUsages,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

impl Sized {
    fn new(
        device: &wgpu::Device,
        (w, h): (u32, u32),
        src_layout: &wgpu::BindGroupLayout,
        shade_layout: &wgpu::BindGroupLayout,
        palette_tex: &wgpu::Texture,
        params_buf: &wgpu::Buffer,
        under: Option<(u32, u32)>,
    ) -> Sized {
        use wgpu::{TextureFormat as F, TextureUsages as U};
        let view = |t: &wgpu::Texture| t.create_view(&wgpu::TextureViewDescriptor::default());
        let group = |index: &wgpu::Texture| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("convert"),
                layout: src_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&view(index)),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(&view(palette_tex)),
                    },
                ],
            })
        };
        let under = under.map(|(w, h)| {
            let index_tex = tex(
                device,
                "under index",
                w,
                h,
                F::R8Uint,
                U::TEXTURE_BINDING | U::COPY_DST,
            );
            let colour_tex = tex(
                device,
                "under",
                w,
                h,
                F::Rgba8Unorm,
                U::RENDER_ATTACHMENT | U::TEXTURE_BINDING,
            );
            UnderTex {
                size: (w, h),
                src_group: group(&index_tex),
                index_tex,
                colour_tex,
            }
        });
        let index_tex = tex(
            device,
            "index",
            w,
            h,
            if under.is_some() {
                F::Rg8Uint
            } else {
                F::R8Uint
            },
            U::TEXTURE_BINDING | U::COPY_DST,
        );
        let frame_tex = tex(
            device,
            "frame",
            w,
            h,
            F::Rgba8Unorm,
            U::RENDER_ATTACHMENT | U::TEXTURE_BINDING | U::COPY_SRC | U::COPY_DST,
        );
        let cursor_tex = tex(
            device,
            "cursor",
            w,
            h,
            F::Rgba8Unorm,
            U::TEXTURE_BINDING | U::COPY_DST,
        );
        let src_group = group(&index_tex);
        let shade_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("scale"),
            layout: shade_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view(&frame_tex)),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&view(&cursor_tex)),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: params_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(&view(
                        under.as_ref().map_or(&frame_tex, |u| &u.colour_tex),
                    )),
                },
            ],
        });
        Sized {
            index_tex,
            frame_tex,
            cursor_tex,
            src_group,
            shade_group,
            under,
        }
    }
}

impl Gpu {
    /// Find an adapter (that can show `surface` when one is given) and make the device and the fixed resources.
    pub fn new(
        instance: wgpu::Instance,
        surface: Option<&wgpu::Surface<'_>>,
    ) -> Result<Gpu, GpuError> {
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::default(),
            force_fallback_adapter: false,
            compatible_surface: surface,
            apply_limit_buckets: false,
        }))
        .map_err(|e| GpuError(format!("no graphics adapter can show the window: {e}")))?;
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("host-window"),
            ..Default::default()
        }))
        .map_err(|e| GpuError(format!("the graphics adapter gave no device: {e}")))?;
        Ok(Gpu::with_device(instance, adapter, device, queue))
    }

    fn with_device(
        instance: wgpu::Instance,
        adapter: wgpu::Adapter,
        device: wgpu::Device,
        queue: wgpu::Queue,
    ) -> Gpu {
        use wgpu::TextureFormat as F;
        // An error that no scope takes and a lost device are kept for the window code to end the program (section 4.9): the
        // default handler would panic, and the callbacks may run on any thread.
        device.on_uncaptured_error(Arc::new(|e: wgpu::Error| {
            fail(format!("the graphics adapter reported an error: {e}"))
        }));
        device.set_device_lost_callback(|reason, why| {
            if reason != wgpu::DeviceLostReason::Destroyed {
                fail(format!("the graphics device is lost: {why}"));
            }
        });
        use wgpu::TextureUsages as U;
        let palette_tex = tex(
            &device,
            "palette",
            256,
            1,
            F::Rgba8Uint,
            U::TEXTURE_BINDING | U::COPY_DST,
        );
        let params_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("params"),
            size: PARAMS_SIZE,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("host-window"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let tex_entry =
            |binding: u32, sample: wgpu::TextureSampleType| wgpu::BindGroupLayoutEntry {
                binding,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: sample,
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            };
        let src_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("convert"),
            entries: &[
                tex_entry(0, wgpu::TextureSampleType::Uint),
                tex_entry(1, wgpu::TextureSampleType::Uint),
            ],
        });
        let shade_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("scale"),
            entries: &[
                tex_entry(0, wgpu::TextureSampleType::Float { filterable: false }),
                tex_entry(1, wgpu::TextureSampleType::Float { filterable: false }),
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
                tex_entry(3, wgpu::TextureSampleType::Float { filterable: false }),
            ],
        });
        let pipe_layout_convert = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("convert"),
            bind_group_layouts: &[Some(&src_layout)],
            immediate_size: 0,
        });
        let pipe_layout_scale = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("scale"),
            bind_group_layouts: &[None, Some(&shade_layout)],
            immediate_size: 0,
        });
        let convert = Self::pipeline(
            &device,
            &shader,
            &pipe_layout_convert,
            "convert",
            F::Rgba8Unorm,
        );
        let size = (W, H);
        let sized = Sized::new(
            &device,
            size,
            &src_layout,
            &shade_layout,
            &palette_tex,
            &params_buf,
            None,
        );
        let g = Gpu {
            instance,
            adapter,
            device,
            queue,
            size,
            sized,
            rect: (0, 0, 0, 0),
            palette_tex,
            params_buf,
            src_layout,
            shade_layout,
            shader,
            pipe_layout_scale,
            convert,
            scale: HashMap::new(),
            cursor_on: false,
            cursor_layer: Vec::new(),
            cursor_rows: (0, 0),
        };
        g.upload_palette(&[0u8; 1024]);
        g.upload_indices(&vec![0u8; (W * H) as usize]);
        g.convert_frame();
        g
    }

    fn pipeline(
        device: &wgpu::Device,
        shader: &wgpu::ShaderModule,
        layout: &wgpu::PipelineLayout,
        entry: &str,
        format: wgpu::TextureFormat,
    ) -> wgpu::RenderPipeline {
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(entry),
            layout: Some(layout),
            vertex: wgpu::VertexState {
                module: shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: shader,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        })
    }

    /// The frame's size in pixels.
    pub fn size(&self) -> (u32, u32) {
        self.size
    }

    /// The frame takes another size; its contents are to be sent again.
    pub fn resize(&mut self, size: (u32, u32)) {
        if size == self.size {
            return;
        }
        self.size = size;
        self.make_sized(None);
    }

    fn make_sized(&mut self, under: Option<(u32, u32)>) {
        self.sized = Sized::new(
            &self.device,
            self.size,
            &self.src_layout,
            &self.shade_layout,
            &self.palette_tex,
            &self.params_buf,
            under,
        );
        self.cursor_on = false;
        self.cursor_layer = Vec::new();
    }

    /// Send the frame up with the picture under it, if any. A change of that picture's size takes the cursor away.
    pub fn upload_frame(&mut self, pixels: &[u8], under: Option<&Under>) {
        let under = under.filter(|u| u.fits(self.size));
        let size = under.map(|u| u.size);
        if self.sized.under.as_ref().map(|u| u.size) != size {
            self.make_sized(size);
        }
        let (Some(u), Some(t)) = (under, &self.sized.under) else {
            return self.upload_indices(pixels);
        };
        self.rect = u.rect;
        self.upload_bytes(&t.index_tex, u.size, 1, &u.pixels);
        let mut both: Vec<u8> = pixels.iter().flat_map(|&i| [i, 0]).collect();
        let (x, y, w, _) = u.rect;
        for (row, clear) in u.clear.chunks_exact(w as usize).enumerate() {
            let at = (y as usize + row) * self.size.0 as usize + x as usize;
            for (i, &c) in clear.iter().enumerate() {
                both[(at + i) * 2 + 1] = c;
            }
        }
        self.upload_bytes(&self.sized.index_tex, self.size, 2, &both);
    }

    fn upload_bytes(&self, to: &wgpu::Texture, (w, h): (u32, u32), each: u32, bytes: &[u8]) {
        self.queue.write_texture(
            to.as_image_copy(),
            bytes,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(w * each),
                rows_per_image: Some(h),
            },
            wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
        );
    }

    /// Send the frame's indices up as one byte a pixel.
    fn upload_indices(&self, pixels: &[u8]) {
        self.upload_bytes(&self.sized.index_tex, self.size, 1, pixels);
    }

    /// Send the palette up: 256 entries of four bytes.
    pub fn upload_palette(&self, entries: &[u8]) {
        self.queue.write_texture(
            self.palette_tex.as_image_copy(),
            entries,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(1024),
                rows_per_image: Some(1),
            },
            wgpu::Extent3d {
                width: 256,
                height: 1,
                depth_or_array_layers: 1,
            },
        );
    }

    /// The conversion step: the indices and the palette into the frame texture, and into that of the picture under it.
    pub fn convert_frame(&self) {
        self.convert_into(&self.sized.frame_tex, &self.sized.src_group);
        if let Some(u) = &self.sized.under {
            self.convert_into(&u.colour_tex, &u.src_group);
        }
    }

    fn convert_into(&self, target: &wgpu::Texture, from: &wgpu::BindGroup) {
        let view = target.create_view(&wgpu::TextureViewDescriptor::default());
        let mut enc = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("convert"),
            });
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("convert"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.convert);
            pass.set_bind_group(0, from, &[]);
            pass.draw(0..3, 0..1);
        }
        self.queue.submit([enc.finish()]);
    }

    /// Put the cursor's pixels (`(x, y, red, green, blue)` for each one) over the picture shown; none removes it.
    pub fn set_cursor(&mut self, pixels: &[(i32, i32, [u8; 3])]) {
        if pixels.is_empty() {
            self.cursor_on = false;
            return;
        }
        let (w, h) = self.size;
        // The layer is kept between calls; only the rows that held the last cursor or hold this one are written and uploaded.
        if self.cursor_layer.len() != (w * h * 4) as usize {
            self.cursor_layer = vec![0u8; (w * h * 4) as usize];
            self.cursor_rows = (0, h);
        }
        let (mut y0, mut y1) = if self.cursor_on {
            self.cursor_rows
        } else {
            (h, 0)
        };
        let (old0, old1) = (y0, y1);
        for row in old0..old1 {
            let i = (row * w * 4) as usize;
            self.cursor_layer[i..i + (w * 4) as usize].fill(0);
        }
        let (mut n0, mut n1) = (h, 0);
        for &(x, y, c) in pixels {
            if x >= 0 && y >= 0 && (x as u32) < w && (y as u32) < h {
                let i = ((y as u32 * w + x as u32) * 4) as usize;
                self.cursor_layer[i..i + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
                n0 = n0.min(y as u32);
                n1 = n1.max(y as u32 + 1);
            }
        }
        y0 = y0.min(n0);
        y1 = y1.max(n1);
        if y0 < y1 {
            self.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    origin: wgpu::Origin3d { x: 0, y: y0, z: 0 },
                    ..self.sized.cursor_tex.as_image_copy()
                },
                &self.cursor_layer[(y0 * w * 4) as usize..(y1 * w * 4) as usize],
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(w * 4),
                    rows_per_image: Some(y1 - y0),
                },
                wgpu::Extent3d {
                    width: w,
                    height: y1 - y0,
                    depth_or_array_layers: 1,
                },
            );
        }
        self.cursor_rows = (n0.min(n1), n1);
        self.cursor_on = true;
    }

    fn scale_pipeline(&mut self, format: wgpu::TextureFormat) -> &wgpu::RenderPipeline {
        let (device, shader, layout) = (&self.device, &self.shader, &self.pipe_layout_scale);
        self.scale
            .entry(format)
            .or_insert_with(|| Self::pipeline(device, shader, layout, "scale", format))
    }

    /// The scaling step: the frame texture (and the cursor) into `target`, at the size and offset of `fit`.
    pub fn scale_into(
        &mut self,
        target: &wgpu::TextureView,
        format: wgpu::TextureFormat,
        fit: Fit,
        cursor: bool,
    ) {
        let mut p = Vec::with_capacity(PARAMS_SIZE as usize);
        for v in [fit.offset.0, fit.offset.1, fit.shown.0, fit.shown.1] {
            p.extend_from_slice(&(v as i32).to_le_bytes());
        }
        for c in BORDER {
            p.extend_from_slice(&c.to_le_bytes());
        }
        p.extend_from_slice(&((cursor && self.cursor_on) as i32).to_le_bytes());
        p.extend_from_slice(&(!fit.is_whole() as i32).to_le_bytes());
        p.extend_from_slice(&(self.sized.under.is_some() as i32).to_le_bytes());
        // the uniform's rect is aligned to 16 bytes
        p.resize(48, 0);
        for v in [self.rect.0, self.rect.1, self.rect.2, self.rect.3] {
            p.extend_from_slice(&(v as i32).to_le_bytes());
        }
        self.queue.write_buffer(&self.params_buf, 0, &p);
        self.scale_pipeline(format);
        let pipe = &self.scale[&format];
        let mut enc = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("scale"),
            });
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("scale"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(pipe);
            pass.set_bind_group(1, &self.sized.shade_group, &[]);
            pass.draw(0..3, 0..1);
        }
        self.queue.submit([enc.finish()]);
    }

    /// The hook of the check: the frame texture as 4 bytes a pixel, before the cursor and before scaling.
    pub fn read_frame_texture(&self) -> Vec<u8> {
        self.read_texture(&self.sized.frame_tex, self.size.0, self.size.1)
    }

    /// The hook of the check: the frame texture drawn through the scaling pass into an off-screen target `f` times its
    /// size at offset 0, read back as 4 bytes a pixel.
    pub fn scaled_frame(&mut self, f: u32) -> Vec<u8> {
        self.scaled_to((self.size.0 * f, self.size.1 * f), false)
    }

    /// The frame texture drawn through the scaling pass into an off-screen target of `window` pixels, placed by
    /// `Fit::with(.., fill)`, read back as 4 bytes a pixel.
    pub fn scaled_to(&mut self, (w, h): (u32, u32), fill: bool) -> Vec<u8> {
        let target = tex(
            &self.device,
            "offscreen",
            w,
            h,
            wgpu::TextureFormat::Rgba8Unorm,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        );
        let view = target.create_view(&wgpu::TextureViewDescriptor::default());
        let fit = Fit::with(self.size, (w, h), fill);
        self.scale_into(&view, wgpu::TextureFormat::Rgba8Unorm, fit, false);
        self.read_texture(&target, w, h)
    }

    fn read_texture(&self, t: &wgpu::Texture, w: u32, h: u32) -> Vec<u8> {
        let row = w * 4;
        let padded = row.div_ceil(256) * 256;
        let buf = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("readback"),
            size: (padded * h) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut enc = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("readback"),
            });
        enc.copy_texture_to_buffer(
            t.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buf,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded),
                    rows_per_image: Some(h),
                },
            },
            wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
        );
        self.queue.submit([enc.finish()]);
        let slice = buf.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |r| {
            let _ = tx.send(r);
        });
        let _ = self.device.poll(wgpu::PollType::wait_indefinitely());
        rx.recv().expect("readback").expect("map");
        let data = slice.get_mapped_range().expect("mapped range");
        let mut out = Vec::with_capacity((row * h) as usize);
        for y in 0..h {
            let s = (y * padded) as usize;
            out.extend_from_slice(&data[s..s + row as usize]);
        }
        drop(data);
        buf.unmap();
        out
    }
}

/// A surface the frame is shown on, with its configuration.
pub struct Screen {
    window: Arc<winit::window::Window>,
    pub surface: wgpu::Surface<'static>,
    pub format: wgpu::TextureFormat,
    pub config: wgpu::SurfaceConfiguration,
}

impl Screen {
    /// Make the surface for `window` and the GPU that can show it.
    pub fn new(
        window: Arc<winit::window::Window>,
        size: (u32, u32),
    ) -> Result<(Gpu, Screen), GpuError> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let surface = instance
            .create_surface(window.clone())
            .map_err(|e| GpuError(format!("no surface for the window: {e}")))?;
        let gpu = Gpu::new(instance, Some(&surface))?;
        let caps = surface.get_capabilities(&gpu.adapter);
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|f| {
                matches!(
                    f,
                    wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Rgba8Unorm
                )
            })
            .ok_or_else(|| {
                GpuError("the surface has no format that writes bytes as they are".into())
            })?;
        let present_mode = if caps.present_modes.contains(&wgpu::PresentMode::Fifo) {
            wgpu::PresentMode::Fifo
        } else {
            caps.present_modes[0]
        };
        let alpha_mode = caps.alpha_modes[0];
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            color_space: Default::default(),
            width: size
                .0
                .clamp(1, gpu.device.limits().max_texture_dimension_2d),
            height: size
                .1
                .clamp(1, gpu.device.limits().max_texture_dimension_2d),
            present_mode,
            // Each frame queued ahead of the screen is a refresh the cursor trails the pointer by.
            desired_maximum_frame_latency: 1,
            alpha_mode,
            view_formats: vec![],
        };
        surface.configure(&gpu.device, &config);
        Ok((
            gpu,
            Screen {
                window,
                surface,
                format,
                config,
            },
        ))
    }

    pub fn resize(&mut self, gpu: &Gpu, w: u32, h: u32) {
        let limit = gpu.device.limits().max_texture_dimension_2d;
        self.config.width = w.clamp(1, limit);
        self.config.height = h.clamp(1, limit);
        self.surface.configure(&gpu.device, &self.config);
    }
}

/// How a try at the surface's next texture went.
pub enum Shown {
    Done,
    /// The surface was outdated, lost or timed out: it was made again, and the frame is to be drawn once more.
    Again,
    /// The surface cannot be shown for now (occluded): nothing to do until it can.
    Skipped,
    /// The device or the surface is lost for good.
    Dead(String),
}

impl Screen {
    /// Draw the frame texture on the surface and present it.
    pub fn show(&mut self, gpu: &mut Gpu, cursor: bool, from_present: bool) -> Shown {
        use wgpu::CurrentSurfaceTexture as C;
        #[cfg(feature = "fixtures")]
        let armed = fixture::take(from_present);
        #[cfg(not(feature = "fixtures"))]
        let _ = from_present;
        let (got, made) = match () {
            #[cfg(feature = "fixtures")]
            () if armed == Some(Outcome::Lost) => (C::Lost, None),
            #[cfg(feature = "fixtures")]
            () if armed == Some(Outcome::Outdated) => (C::Outdated, None),
            #[cfg(feature = "fixtures")]
            () if armed == Some(Outcome::TimedOut) => (C::Timeout, None),
            #[cfg(feature = "fixtures")]
            () if armed == Some(Outcome::AdapterLost) => {
                return Shown::Dead(
                    "the adapter reports that it is lost (armed by the check)".into(),
                )
            }
            () => scoped_failure(|| self.surface.get_current_texture()),
        };
        let st = match got {
            C::Success(t) | C::Suboptimal(t) => {
                made.into_iter().for_each(fail);
                t
            }
            C::Outdated | C::Timeout | C::Validation => {
                // A validation error of the acquire was reported to the handler too: it is not a loss of the adapter, and a
                // loss recorded before it stays recorded.
                self.surface.configure(&gpu.device, &self.config);
                return Shown::Again;
            }
            C::Occluded => {
                made.into_iter().for_each(fail);
                return Shown::Skipped;
            }
            C::Lost => {
                made.into_iter().for_each(fail);
                // Only the surface is lost: make it again from the window, let the old one go (a driver may give one swapchain
                // to a window), and then configure the new one.
                return match gpu.instance.create_surface(self.window.clone()) {
                    Ok(s) => {
                        drop(std::mem::replace(&mut self.surface, s));
                        self.surface.configure(&gpu.device, &self.config);
                        Shown::Again
                    }
                    Err(e) => Shown::Dead(format!("the surface cannot be made again: {e}")),
                };
            }
        };
        let fit = Fit::new(gpu.size(), (self.config.width, self.config.height));
        let view = st
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        gpu.scale_into(&view, self.format, fit, cursor);
        gpu.queue.present(st);
        Shown::Done
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_earlier_failure_survives_a_scope_and_the_scopes_own_is_returned() {
        let _ = take_failure();
        fail("device lost".into());
        let (v, mine) = scoped_failure(|| {
            fail("acquire".into());
            7
        });
        assert_eq!((v, mine.as_deref()), (7, Some("acquire")));
        assert_eq!(take_failure().as_deref(), Some("device lost"));
        let (_, mine) = scoped_failure(|| ());
        assert!(mine.is_none() && take_failure().is_none());
    }

    #[test]
    fn a_picture_under_the_frame_keeps_its_own_resolution() {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let Ok(mut g) = Gpu::new(instance, None) else {
            eprintln!("no graphics adapter: not checked");
            return;
        };
        g.resize((8, 6));
        let mut palette = [0u8; 1024];
        for (i, e) in palette.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            e[0] = i as u8;
        }
        g.upload_palette(&palette);
        let mut clear = vec![1u8; 4 * 4];
        clear[0] = 0;
        let under = Under {
            size: (8, 8),
            pixels: (100..164).collect(),
            rect: (2, 1, 4, 4),
            clear,
        };
        let red = |g: &mut Gpu, window: (u32, u32)| -> Vec<u8> {
            g.convert_frame();
            g.scaled_to(window, true)
                .as_chunks::<4>()
                .0
                .iter()
                .map(|p| p[0])
                .collect()
        };
        // twice as large, each picture pixel is a window pixel, but where the frame lies over it and outside the rect
        g.upload_frame(&[7; 48], Some(&under));
        let out = red(&mut g, (16, 12));
        assert_eq!(take_failure(), None);
        for (i, &c) in out.iter().enumerate() {
            let (x, y) = (i % 16, i / 16);
            let inside = (4..12).contains(&x) && (2..10).contains(&y) && !(x < 6 && y < 4);
            let want = if inside {
                100 + (y - 2) * 8 + x - 4
            } else {
                7
            };
            assert_eq!(c as usize, want, "at {x}, {y}");
        }
        // at the frame's own size a window pixel is the mean of four
        let out = red(&mut g, (8, 6));
        assert!((122..=123).contains(&out[2 * 8 + 3]));
        g.upload_frame(&[7; 48], None);
        assert!(red(&mut g, (16, 12)).iter().all(|&c| c == 7));
    }
}
