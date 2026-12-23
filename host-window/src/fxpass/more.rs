//! The effects pass's second part (`fx_more.wgsl`): hot air, trails of vapour, stains in the ground, wind over the grass and holograms of
//! units being built. `FxPass::draw` calls its steps where they belong among its own; one that nothing asks for isn't called, and nothing
//! here is made before the first frame that asks for something.

use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

use wgpu::util::{BufferInitDescriptor, DeviceExt};
use wgpu::{TextureFormat as F, TextureUsages as U};

use super::{upload_rows, HDR};
use crate::fx::{FxFrame, Light, Mark, MarkKind, Trail};
use crate::gpu::{tex, view};

/// The frame's pixels to one of the field's, each way.
const FIELD: u32 = 4;
/// The ways that waves in the grass may run: a wind between two of them is a blend of both, as waves that turned with it would jump far
/// from the map's corner.
const WAYS: f32 = 16.0;
/// The lights that a trail takes light from, at most.
const LAMPS: usize = 48;
/// The least half width of a trail as it is drawn: its picture is half as large as the frame.
const THIN: f32 = 2.4;
const VERTEX: usize = 13;

/// What a frame asks for of this part.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Asks {
    pub any: bool,
    /// The shape of what each pixel shows is needed.
    pub shape: bool,
    pub land: bool,
    pub bend: bool,
    pub smoke: bool,
    pub glow: bool,
}

impl Asks {
    pub fn of(fx: &FxFrame) -> Asks {
        let builds = fx.built.is_some() && fx.builds.iter().any(|b| b.strength > 0.0);
        let land = builds || windy(fx) || fx.gusts.iter().any(|g| g.strength > 0.0) || fx.marks.iter().any(stain);
        let smoke = !fx.trails.is_empty();
        let bend = fx.hazes.iter().any(|h| h.strength > 0.0 && h.radius > 0.0);
        Asks { any: land || smoke || bend, shape: land || smoke, land, bend, smoke, glow: builds || fx.trails.iter().any(hot) }
    }
}

fn windy(fx: &FxFrame) -> bool {
    fx.wind.is_some_and(|w| w.strength > 0.0 && w.heading.is_finite() && w.time.is_finite())
}

fn stain(m: &Mark) -> bool {
    m.kind.stains() && m.alpha > 0.0 && m.half > 0.0
}

/// Its colour is brighter than the screen can show: it glows.
fn hot(t: &Trail) -> bool {
    t.rgb.iter().any(|c| *c > 1.0)
}

/// For the keys of `vapour`, of which a frame has thousands: nobody chooses them to be alike.
#[derive(Default)]
struct Quick(u64);

impl Hasher for Quick {
    fn finish(&self) -> u64 {
        self.0 ^ self.0 >> 29
    }
    fn write(&mut self, bytes: &[u8]) {
        bytes.iter().for_each(|b| self.write_u32(*b as u32));
    }
    fn write_u32(&mut self, v: u32) {
        self.0 = (self.0.rotate_left(23) ^ v as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    }
}

/// The pieces that end at a place (the first two, each with which of its ends that is), and how many there are.
type Joints = HashMap<(u32, u32), ([(usize, usize); 2], usize), BuildHasherDefault<Quick>>;

/// The ribbons as triangles, for each vertex: x, y; across, half width, height, alpha; colour, the sun on it; the lights on it. Two
/// pieces with an end at one place share one cross-section there, in whichever order they come.
fn vapour(trails: &[Trail], lights: &[Light]) -> Vec<f32> {
    let strong = |l: &Light| l.rgb.iter().fold(0.0, |a: f32, b| a.max(*b)) * l.radius;
    let mut by: Vec<&Light> = lights.iter().filter(|l| strong(l) > 0.0).collect();
    by.sort_by(|a, b| strong(b).total_cmp(&strong(a)));
    by.truncate(LAMPS);
    let falls = |at: [f32; 2], h: f32, half: f32| {
        let mut sum = [0f32; 3];
        for l in &by {
            let d = [l.at[0] - at[0], l.at[1] - at[1], (l.h - h) * 0.5];
            let far = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
            // most are too far away
            if far >= (l.radius + half) * (l.radius + half) {
                continue;
            }
            let far = far.sqrt();
            let k = (1.0 - (far - half).max(0.0) / l.radius).max(0.0).powi(2);
            (0..3).for_each(|c| sum[c] += l.rgb[c] * k);
        }
        sum
    };
    let key = |p: [f32; 2]| ((p[0] + 0.0).to_bits(), (p[1] + 0.0).to_bits());
    let way = |t: &Trail| {
        let d = [t.b[0] - t.a[0], t.b[1] - t.a[1]];
        let l = (d[0] * d[0] + d[1] * d[1]).sqrt();
        (l > 1e-3).then(|| [d[0] / l, d[1] / l])
    };
    let mut joints: Joints = HashMap::with_capacity_and_hasher(trails.len() + 1, Default::default());
    for (i, t) in trails.iter().enumerate().filter(|(_, t)| way(t).is_some()) {
        for (e, p) in [t.a, t.b].into_iter().enumerate() {
            let j = joints.entry(key(p)).or_insert(([(0, 0); 2], 0));
            if j.1 < 2 {
                j.0[j.1] = (i, e);
            }
            j.1 += 1;
        }
    }
    let mut out = Vec::with_capacity(trails.len() * VERTEX * 7);
    for (i, t) in trails.iter().enumerate() {
        let Some(d) = way(t) else { continue };
        let ends = [t.a, t.b];
        // the way across at an end: square to the mean of the two directions that meet there
        let side = |e: usize| {
            let own = [-d[1], d[0]];
            let (of, 2) = joints[&key(ends[e])] else { return own };
            let (j, f) = if of[0] == (i, e) { of[1] } else { of[0] };
            let Some(o) = way(&trails[j]).filter(|_| j != i) else { return own };
            let o = if f == e { [-o[0], -o[1]] } else { o };
            let s = [d[0] + o[0], d[1] + o[1]];
            let l = (s[0] * s[0] + s[1] * s[1]).sqrt();
            // half of it is the cosine of half the turn: the ribbon keeps its width in a bend, and a sharp one is no bend
            if l < 1.2 {
                return own;
            }
            [-s[1] / l * 2.0 / l, s[0] / l * 2.0 / l]
        };
        let lit = |e: usize| falls(ends[e], t.height[e], t.half[e]);
        let sides = [side(0), side(1)];
        let lights = [lit(0), lit(1)];
        let mut put = |e: usize, along: f32, v: f32, alpha: f32| {
            let half = t.half[e].max(THIN);
            // one that is drawn wider is fainter
            let alpha = if t.half[e] < half { alpha * (t.half[e] / half).max(0.0).powf(0.7) } else { alpha };
            let s = sides[e];
            let at = [ends[e][0] + s[0] * half * v + d[0] * along, ends[e][1] + s[1] * half * v + d[1] * along];
            let sun = -(s[0] * 0.75 + s[1] * 0.66) * v;
            let one: [f32; VERTEX] = [at[0], at[1], v, half, t.height[e], alpha, t.rgb[0], t.rgb[1], t.rgb[2], sun, lights[e][0], lights[e][1], lights[e][2]];
            out.extend_from_slice(&one);
        };
        for (e, v) in [(0, -1.0), (0, 1.0), (1, -1.0), (1, -1.0), (0, 1.0), (1, 1.0)] {
            put(e, 0.0, v, t.alpha[e]);
        }
        // an end where nothing goes on fades out
        for (e, sign) in [(0usize, -1.0f32), (1, 1.0)] {
            if joints[&key(ends[e])].1 == 1 && t.alpha[e] > 0.01 {
                let far = sign * t.half[e].max(THIN) * 0.8;
                for (along, v) in [(0.0, -1.0), (0.0, 1.0), (far, -1.0), (far, -1.0), (0.0, 1.0), (far, 1.0)] {
                    put(e, along, v, if along == 0.0 { t.alpha[e] } else { 0.0 });
                }
            }
        }
    }
    out
}

/// What makes a mark differ from others: it is the map's place, so that it keeps its look as the view goes along.
fn seed(m: &Mark, corner: [f32; 2]) -> f32 {
    // to a few pixels, as a place on the frame comes from sums that aren't exact
    let [x, y] = [m.a[0] + corner[0], m.a[1] + corner[1]].map(|v| (v / 4.0).round() as i32 as u32);
    let mut h = x.wrapping_mul(0x9e37_79b1) ^ y.wrapping_mul(0x85eb_ca6b);
    h = (h ^ h >> 15).wrapping_mul(0x2c1b_3c6d);
    h = (h ^ h >> 12).wrapping_mul(0x297a_2d39);
    ((h ^ h >> 15) & 0xffff) as f32 / 65536.0
}

/// The two ways next to a heading, and how much of the second.
fn winds(heading: f32) -> ([f32; 4], f32) {
    let at = (heading / std::f32::consts::TAU).rem_euclid(1.0) * WAYS;
    let way = |i: f32| (i / WAYS * std::f32::consts::TAU).sin_cos();
    let (a, b) = (way(at.floor()), way(at.floor() + 1.0));
    let t = at.fract();
    ([a.1, a.0, b.1, b.0], t * t * (3.0 - 2.0 * t))
}

struct Step<'a> {
    pipe: &'static str,
    on: &'a wgpu::Texture,
    clear: bool,
    scissor: [u32; 4],
    reads: &'a [(u32, &'a wgpu::Texture)],
    /// The vertex buffer, the vertices and the instances.
    of: Option<(&'a wgpu::Buffer, u32, u32)>,
}

/// The things of the frame under way.
#[derive(Default)]
struct Frame {
    /// In the frame's pixels, and the picture's to one of them.
    area: [u32; 4],
    k: u32,
    /// Where hot air is.
    hot_area: [u32; 4],
    trails: Option<(wgpu::Buffer, u32)>,
    hot: bool,
    builds: Option<(wgpu::Buffer, u32)>,
    gusts: bool,
    stains: bool,
}

pub(super) struct More {
    device: wgpu::Device,
    pipes: HashMap<&'static str, wgpu::RenderPipeline>,
    params: wgpu::Buffer,
    wrap: wgpu::Sampler,
    clamp: wgpu::Sampler,
    noise: wgpu::Texture,
    blank: wgpu::Texture,
    textures: HashMap<&'static str, wgpu::Texture>,
    now: Frame,
    /// Where the tests take the time of each step.
    #[cfg(test)]
    clock: std::cell::RefCell<Option<(wgpu::QuerySet, Vec<&'static str>)>>,
}

impl More {
    /// `noise` is the tile of `noise_tile`.
    pub fn new(device: &wgpu::Device, noise: &wgpu::Texture) -> More {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("fx more"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../fx_more.wgsl").into()),
        });
        use wgpu::{BlendFactor as B, BlendOperation as O, ColorWrites as W, VertexStepMode as S};
        let six = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x2];
        let twelve = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4];
        let ribbon = wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x4, 2 => Float32x4, 3 => Float32x3];
        let blend = |src_factor, dst_factor, operation| {
            let c = wgpu::BlendComponent { src_factor, dst_factor, operation };
            Some(wgpu::BlendState { color: c, alpha: c })
        };
        let (add, most) = (blend(B::One, B::One, O::Add), blend(B::One, B::One, O::Max));
        let screen = blend(B::One, B::OneMinusSrc, O::Add);
        let over = Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING);
        let buffer = |size: usize, step, attributes| Some(wgpu::VertexBufferLayout { array_stride: size as u64 * 4, step_mode: step, attributes });
        let mut pipes = HashMap::new();
        for (name, vs, format, blend, write_mask, buffer) in [
            ("gust_fs", "field_vs", HDR, add, W::RED | W::GREEN, buffer(6, S::Instance, &six)),
            ("heat_fs", "field_vs", HDR, most, W::BLUE | W::ALPHA, buffer(6, S::Instance, &six)),
            ("haze", "vs", HDR, add, W::ALL, None),
            ("stain_fs", "stain_vs", F::Rgba8Unorm, screen, W::ALL, buffer(6, S::Instance, &six)),
            ("land", "vs", HDR, None, W::ALL, None),
            ("trail_fs", "trail_vs", HDR, over, W::ALL, buffer(VERTEX, S::Vertex, &ribbon)),
            ("trail_hot", "trail_vs", HDR, add, W::ALL, buffer(VERTEX, S::Vertex, &ribbon)),
            ("holo", "holo_vs", HDR, None, W::ALL, buffer(12, S::Instance, &twelve)),
            ("holo_glow", "holo_vs", HDR, add, W::ALL, buffer(12, S::Instance, &twelve)),
        ] {
            let strip = !matches!(vs, "vs" | "trail_vs");
            let pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(name),
                layout: None,
                vertex: wgpu::VertexState { module: &shader, entry_point: Some(vs), compilation_options: Default::default(), buffers: &[buffer] },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(name),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState { format, blend, write_mask })],
                }),
                primitive: wgpu::PrimitiveState {
                    topology: if strip { wgpu::PrimitiveTopology::TriangleStrip } else { wgpu::PrimitiveTopology::TriangleList },
                    ..Default::default()
                },
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            });
            pipes.insert(name, pipe);
        }
        let sampler = |mode| {
            device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("fx more"),
                address_mode_u: mode,
                address_mode_v: mode,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            })
        };
        More {
            pipes,
            params: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("fx more"),
                size: 96,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            wrap: sampler(wgpu::AddressMode::Repeat),
            clamp: sampler(wgpu::AddressMode::ClampToEdge),
            noise: noise.clone(),
            blank: tex(device, "fx blank", 1, 1, HDR, U::TEXTURE_BINDING | U::COPY_DST),
            textures: HashMap::new(),
            now: Frame::default(),
            #[cfg(test)]
            clock: Default::default(),
            device: device.clone(),
        }
    }

    /// The texture of that name, made anew when its size changes.
    fn keep(&mut self, name: &'static str, (w, h): (u32, u32), format: F, usage: U) {
        if !self.textures.get(name).is_some_and(|t| (t.width(), t.height()) == (w, h)) {
            self.textures.insert(name, tex(&self.device, name, w, h, format, usage | U::TEXTURE_BINDING));
        }
    }

    fn buffer(&self, v: &[f32]) -> wgpu::Buffer {
        let mut bytes = vec![0u8; v.len() * 4];
        bytes.as_chunks_mut::<4>().0.iter_mut().zip(v).for_each(|(b, v)| *b = v.to_le_bytes());
        self.device.create_buffer_init(&BufferInitDescriptor { label: Some("fx more"), contents: &bytes, usage: wgpu::BufferUsages::VERTEX })
    }

    fn step(&self, enc: &mut wgpu::CommandEncoder, s: Step<'_>) {
        let [x0, y0, x1, y1] = s.scissor;
        let nothing = x0 >= x1 || y0 >= y1 || s.of.is_some_and(|o| o.1 == 0 || o.2 == 0);
        if nothing && !s.clear {
            return;
        }
        #[cfg(not(test))]
        let timestamp_writes = None;
        #[cfg(test)]
        let mut clock = self.clock.borrow_mut();
        #[cfg(test)]
        let timestamp_writes = clock.as_mut().map(|(set, names)| {
            names.push(s.pipe);
            let n = names.len() as u32 * 2;
            wgpu::RenderPassTimestampWrites { query_set: set, beginning_of_pass_write_index: Some(n - 2), end_of_pass_write_index: Some(n - 1) }
        });
        let on = view(s.on);
        let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some(s.pipe),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &on,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: if s.clear { wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT) } else { wgpu::LoadOp::Load }, store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: None,
            timestamp_writes,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        if nothing {
            return;
        }
        let pipe = &self.pipes[s.pipe];
        let views: Vec<_> = s.reads.iter().map(|(b, t)| (*b, view(t))).collect();
        let mut entries: Vec<wgpu::BindGroupEntry<'_>> = views.iter().map(|(b, v)| wgpu::BindGroupEntry { binding: *b, resource: wgpu::BindingResource::TextureView(v) }).collect();
        entries.push(wgpu::BindGroupEntry { binding: 0, resource: self.params.as_entire_binding() });
        // the bindings a pipeline has are those its shaders use
        let (wrap, clamp) = match s.pipe {
            "haze" | "land" => (true, true),
            "stain_fs" | "trail_fs" => (true, false),
            _ => (false, false),
        };
        for (on, binding, s) in [(wrap, 1, &self.wrap), (clamp, 2, &self.clamp)] {
            if on {
                entries.push(wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::Sampler(s) });
            }
        }
        let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some(s.pipe), layout: &pipe.get_bind_group_layout(0), entries: &entries });
        pass.set_pipeline(pipe);
        pass.set_bind_group(0, &group, &[]);
        pass.set_scissor_rect(x0, y0, x1 - x0, y1 - y0);
        match s.of {
            Some((b, vertices, instances)) => {
                pass.set_vertex_buffer(0, b.slice(..));
                pass.draw(0..vertices, 0..instances);
            }
            None => pass.draw(0..3, 0..1),
        }
    }

    /// Takes a frame in, and draws what needs nothing of the picture: the field and the stains. `area` is the view in a frame of `size`,
    /// whose picture has `k` pixels to one, each way.
    pub fn begin(&mut self, queue: &wgpu::Queue, enc: &mut wgpu::CommandEncoder, fx: &FxFrame, area: [u32; 4], size: (u32, u32), k: u32) {
        let asks = Asks::of(fx);
        let (w, h) = size;
        let drawn = U::RENDER_ATTACHMENT;
        let quarter = (w.div_ceil(FIELD), h.div_ceil(FIELD));
        let corner = [(fx.camera.0 + area[0] as i32 - fx.view[0]) as f32, (fx.camera.1 + area[1] as i32 - fx.view[1]) as f32];
        let gusts: Vec<f32> = fx.gusts.iter().filter(|g| g.strength > 0.0).flat_map(|g| [g.at[0], g.at[1], g.radius, g.width.max(1.0), g.strength, 0.0]).collect();
        let hazes: Vec<_> = fx.hazes.iter().filter(|h| h.strength > 0.0 && h.radius > 0.0).collect();
        // `camera` with `view` gives the map's place of the frame's own corner
        let map = [corner[0] - area[0] as f32, corner[1] - area[1] as f32];
        let stains: Vec<f32> = fx.marks.iter().filter(|m| stain(m)).flat_map(|m| [m.a[0], m.a[1], m.half, m.alpha, (m.kind == MarkKind::Oil) as u8 as f32, seed(m, map)]).collect();
        let wind = fx.wind.filter(|_| windy(fx));
        let (ways, blend) = winds(wind.map_or(0.0, |w| w.heading));
        let flag = |on: bool| on as u8 as f32;
        let mut p: Vec<u8> = area.iter().flat_map(|v| ((v * k) as i32).to_le_bytes()).collect();
        for v in [
            [corner[0], corner[1], fx.time, k as f32],
            [w as f32, h as f32, (quarter.0 * FIELD) as f32, (quarter.1 * FIELD) as f32],
            ways,
            [blend, wind.map_or(0.0, |w| w.strength), wind.map_or(0.0, |w| w.time), flag(!gusts.is_empty())],
            [flag(!stains.is_empty()), flag(wind.is_some() || !gusts.is_empty()), 0.0, 0.0],
        ] {
            v.iter().for_each(|v| p.extend_from_slice(&v.to_le_bytes()));
        }
        queue.write_buffer(&self.params, 0, &p);
        self.now = Frame { area, k, gusts: !gusts.is_empty(), stains: !stains.is_empty(), ..Default::default() };
        if !gusts.is_empty() || asks.bend {
            self.keep("field", quarter, HDR, drawn);
            let own = [area[0] / FIELD, area[1] / FIELD, area[2].div_ceil(FIELD), area[3].div_ceil(FIELD)];
            let heat: Vec<f32> = hazes.iter().flat_map(|h| [h.at[0], h.at[1], h.radius, 0.0, h.strength, h.h]).collect();
            for (i, (pipe, v)) in [("gust_fs", &gusts), ("heat_fs", &heat)].into_iter().enumerate() {
                let b = self.buffer(if v.is_empty() { &[0.0; 6] } else { v });
                self.step(enc, Step { pipe, on: &self.textures["field"], clear: i == 0, scissor: own, reads: &[], of: Some((&b, 4, v.len() as u32 / 6)) });
            }
            let edge = |f: &dyn Fn(&crate::fx::Haze) -> f32, least: bool| hazes.iter().map(|h| f(h)).fold(if least { f32::MAX } else { f32::MIN }, |a, b| if least { a.min(b) } else { a.max(b) });
            let cut = |v: f32, i: usize| (v.max(0.0) as u32).clamp(area[i], area[i + 2]);
            self.now.hot_area = [
                cut(edge(&|h| h.at[0] - h.radius, true), 0),
                cut(edge(&|h| h.at[1] - h.radius, true), 1),
                cut(edge(&|h| h.at[0] + h.radius + 1.0, false), 0),
                cut(edge(&|h| h.at[1] + h.radius + 1.0, false), 1),
            ];
        }
        if !stains.is_empty() {
            self.keep("stain", (w.div_ceil(2), h.div_ceil(2)), F::Rgba8Unorm, drawn);
            let b = self.buffer(&stains);
            self.step(enc, Step { pipe: "stain_fs", on: &self.textures["stain"], clear: true, scissor: self.halves(), reads: &[(6, &self.noise)], of: Some((&b, 4, stains.len() as u32 / 6)) });
        }
        if asks.smoke {
            let v = vapour(&fx.trails, &fx.lights);
            self.now.trails = (!v.is_empty()).then(|| (self.buffer(&v), (v.len() / VERTEX) as u32));
            self.now.hot = fx.trails.iter().any(hot);
        }
        if asks.land {
            self.keep("land", (w * k, h * k), HDR, drawn);
        }
        let plane = fx.built.as_ref().filter(|b| b.len() == (w * k * h * k * 2) as usize);
        if let Some(plane) = plane.filter(|_| !fx.builds.is_empty()) {
            let mut v = Vec::new();
            let mut rows: Option<std::ops::Range<u32>> = None;
            for (i, b) in fx.builds.iter().enumerate().take(255) {
                let a: [u32; 4] = std::array::from_fn(|c| (b.area[c].max(0) as u32).clamp(area[c % 2], area[c % 2 + 2]));
                if a[0] >= a[2] || a[1] >= a[3] || b.strength <= 0.0 {
                    continue;
                }
                // with those next to it, which its edges look at
                let own = a[1].saturating_sub(1)..(a[3] + 1).min(h);
                rows = Some(rows.map_or(own.clone(), |r| r.start.min(own.start)..r.end.max(own.end)));
                v.extend(a.map(|v| v as f32));
                v.extend([b.foot, b.top, b.progress.clamp(0.0, 1.0), b.strength, b.rgb[0], b.rgb[1], b.rgb[2], (i + 1) as f32]);
            }
            if let Some(rows) = rows {
                self.keep("built", (w * k, h * k), F::Rg8Uint, U::COPY_DST);
                let line = (w * k * 2) as usize;
                let (y0, y1) = (rows.start * k, rows.end * k);
                upload_rows(queue, &self.textures["built"], &plane[y0 as usize * line..y1 as usize * line], y0, (w * k, y1 - y0), 2);
                self.now.builds = Some((self.buffer(&v), v.len() as u32 / 12));
            }
        }
    }

    fn halves(&self) -> [u32; 4] {
        let a = self.now.area;
        [a[0] / 2, a[1] / 2, a[2].div_ceil(2), a[3].div_ceil(2)]
    }

    /// The picture with the stains, the wind and the holograms: only its pixels in the view are there.
    pub fn land(&self, enc: &mut wgpu::CommandEncoder, scene: &wgpu::Texture, mask: &wgpu::Texture, shape: &wgpu::Texture, palette: &wgpu::Texture) -> &wgpu::Texture {
        let on = &self.textures["land"];
        let fine = self.now.area.map(|v| v * self.now.k);
        let field = if self.now.gusts { &self.textures["field"] } else { &self.blank };
        let stain = if self.now.stains { &self.textures["stain"] } else { &self.blank };
        let reads = [(3, mask), (4, scene), (5, shape), (6, &self.noise), (7, field), (8, stain)];
        self.step(enc, Step { pipe: "land", on, clear: true, scissor: fine, reads: &reads, of: None });
        if let Some((b, n)) = &self.now.builds {
            let reads = [(3, mask), (4, scene), (5, shape), (9, &self.textures["built"]), (10, palette)];
            self.step(enc, Step { pipe: "holo", on, clear: false, scissor: fine, reads: &reads, of: Some((b, 4, *n)) });
        }
        on
    }

    /// Adds the hot air's offsets to those of the rings; `clear`: there are none.
    pub fn bend(&self, enc: &mut wgpu::CommandEncoder, bend: &wgpu::Texture, shape: &wgpu::Texture, clear: bool) {
        let reads = [(5, shape), (6, &self.noise), (7, &self.textures["field"])];
        self.step(enc, Step { pipe: "haze", on: bend, clear, scissor: self.now.hot_area, reads: &reads, of: None });
    }

    /// Draws the trails on the smoke's picture, which it clears first.
    pub fn trails(&self, enc: &mut wgpu::CommandEncoder, smoke: &wgpu::Texture, shape: &wgpu::Texture) {
        let of = self.now.trails.as_ref();
        self.step(enc, Step { pipe: "trail_fs", on: smoke, clear: true, scissor: if of.is_some() { self.halves() } else { [0; 4] }, reads: &[(5, shape), (6, &self.noise)], of: of.map(|(b, n)| (b, *n, 1)) });
    }

    /// Adds the holograms' light, and that of the trails brighter than the screen can show, to what glows; `clear`: nothing else does.
    pub fn glow(&self, enc: &mut wgpu::CommandEncoder, on: &wgpu::Texture, mask: &wgpu::Texture, shape: &wgpu::Texture, clear: bool) {
        let mut clear = clear;
        if let Some((b, n)) = self.now.trails.as_ref().filter(|_| self.now.hot) {
            self.step(enc, Step { pipe: "trail_hot", on, clear, scissor: self.halves(), reads: &[(3, mask), (5, shape)], of: Some((b, *n, 1)) });
            clear = false;
        }
        let of = self.now.builds.as_ref();
        let (scissor, reads) = match self.textures.get("built") {
            Some(t) if of.is_some() => (self.halves(), [(3, mask), (5, shape), (9, t)]),
            _ => ([0; 4], [(3, mask), (5, shape), (9, mask)]),
        };
        self.step(enc, Step { pipe: "holo_glow", on, clear, scissor, reads: &reads, of: of.map(|(b, n)| (b, 4, *n)) });
    }
}

#[cfg(test)]
#[path = "more_tests.rs"]
mod tests;
