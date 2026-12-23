// The effects pass's second part (fxpass/more.rs): hot air, trails of vapour, stains in the ground, grass in the wind and holograms of
// units being built. Places are in pixels of the frame; the picture has `u.cam.w` of its own pixels to one of them, each way.

struct Params {
    // in the picture's own pixels
    view: vec4<i32>,
    // the map's pixel at the view's corner, the time in seconds, the picture's pixels to one of the frame's
    cam: vec4<f32>,
    // the frame's size, and that of the field's texture in the frame's pixels
    size: vec4<f32>,
    // the ways of two winds that are blended; each across is (-y, x)
    winds: vec4<f32>,
    // how much of the second, the wind's strength and time, whether there are gusts
    how: vec4<f32>,
    // stains or not, wind or gusts or not
    has: vec4<f32>,
}

@group(0) @binding(0) var<uniform> u: Params;
@group(0) @binding(1) var smooth_wrap: sampler;
@group(0) @binding(2) var smooth_clamp: sampler;
@group(0) @binding(3) var mask_tex: texture_2d<u32>;
@group(0) @binding(4) var scene_tex: texture_2d<f32>;
@group(0) @binding(5) var shape_tex: texture_2d<f32>;
@group(0) @binding(6) var noise_tex: texture_2d<f32>;
@group(0) @binding(7) var field_tex: texture_2d<f32>;
@group(0) @binding(8) var stain_tex: texture_2d<f32>;
@group(0) @binding(9) var built_tex: texture_2d<u32>;
@group(0) @binding(10) var palette_tex: texture_2d<u32>;

const TAU = 6.2831853;
const GROUND = 0.0;
const MODEL = 2.0;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4<f32>(p * 2.0 - 1.0, 0.0, 1.0);
}

// Where a place of the frame is on a target that stands for `size` of its pixels.
fn place(p: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    return vec4<f32>(p.x / size.x * 2.0 - 1.0, 1.0 - p.y / size.y * 2.0, 0.0, 1.0);
}

fn corner(i: u32) -> vec2<f32> {
    return vec2<f32>(f32(i & 1u), f32((i >> 1u) & 1u)) * 2.0 - 1.0;
}

fn map_at(at: vec2<f32>) -> vec2<f32> {
    return u.cam.xy + at - vec2<f32>(u.view.xy) / u.cam.w;
}

fn noise(p: vec2<f32>) -> vec4<f32> {
    return textureSampleLevel(noise_tex, smooth_wrap, p, 0.0);
}

fn luma(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.299, 0.587, 0.114));
}

fn top_of(c: vec3<f32>) -> f32 {
    return max(c.r, max(c.g, c.b));
}

fn bump(x: f32, w: f32) -> f32 {
    return exp(-x * x / (w * w));
}

fn mask_at(p: vec2<i32>) -> u32 {
    if (any(p < u.view.xy) || any(p >= u.view.zw)) {
        return 0u;
    }
    return textureLoad(mask_tex, p, 0).r;
}

fn ground_at(p: vec2<i32>) -> bool {
    let m = mask_at(p);
    return (m & 4u) != 0u && (m & 3u) != 0u;
}

// The terrain's own pixel, and not one of a unit's in the terrain's colour: most of its neighbours are too.
fn is_ground(p: vec2<i32>) -> bool {
    if (!ground_at(p)) {
        return false;
    }
    let k = i32(u.cam.w);
    return u32(ground_at(p + vec2<i32>(k, 0))) + u32(ground_at(p - vec2<i32>(k, 0)))
        + u32(ground_at(p + vec2<i32>(0, k))) + u32(ground_at(p - vec2<i32>(0, k))) >= 2u;
}

// ---- the field, a quarter of the frame's size: the gusts' push in its first two numbers, added up; the most of the hot air's strength,
// and its height, in the others

struct FieldOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) off: vec2<f32>,
    // radius, width, strength, height
    @location(1) @interpolate(flat) how: vec4<f32>,
}

@vertex
fn field_vs(@builtin(vertex_index) i: u32, @location(0) at: vec4<f32>, @location(1) more: vec2<f32>) -> FieldOut {
    let off = corner(i) * (at.z + at.w);
    return FieldOut(place(at.xy + off, u.size.zw), off, vec4<f32>(at.zw, more));
}

@fragment
fn gust_fs(i: FieldOut) -> @location(0) vec4<f32> {
    let r = length(i.off);
    let x = (r - i.how.x) / max(i.how.y, 1.0);
    if (abs(x) >= 1.0 || r < 0.01) {
        return vec4<f32>(0.0);
    }
    // steep in front, and long behind
    let band = select((1.0 - x * x) * (1.0 - x * x), 1.0 - smoothstep(0.0, 0.7, x), x > 0.0);
    return vec4<f32>(i.off / r * band * i.how.z, 0.0, 0.0);
}

@fragment
fn heat_fs(i: FieldOut) -> @location(0) vec4<f32> {
    let r = length(i.off) / max(i.how.x, 1.0);
    if (r >= 1.0) {
        return vec4<f32>(0.0);
    }
    let v = (1.0 - r * r) * (1.0 - r * r);
    return vec4<f32>(0.0, 0.0, v * i.how.z, i.how.w + 1024.0);
}

fn field_at(at: vec2<f32>) -> vec4<f32> {
    return textureSampleLevel(field_tex, smooth_clamp, at / u.size.zw, 0.0);
}

// The offsets, in pixels of the frame: columns of air that rise, the larger ones slower. They are the map's, so that they stay where
// they are as the view goes along.
@fragment
fn haze(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let f = field_at(pos.xy);
    if (f.z < 0.03) {
        return vec4<f32>(0.0);
    }
    let s = textureLoad(shape_tex, vec2<i32>(pos.xy * u.cam.w), 0);
    // what is far over the hot air is nearer to the eye than it
    let part = f.z * (1.0 - select(0.0, smoothstep(16.0, 48.0, s.z - (f.w - 1024.0)), s.w == MODEL));
    let m = map_at(pos.xy);
    let t = u.cam.z;
    let slow = noise(vec2<f32>(m.x / 150.0, (m.y + t * 34.0) / 230.0));
    let sway = (slow.zw - 0.5) * 0.10;
    let quick = noise(vec2<f32>(m.x / 78.0, (m.y + t * 61.0) / 130.0) + sway);
    let off = (slow.xy - 0.5) * 3.4 + (quick.yz - 0.5) * 3.0;
    return vec4<f32>(off / (1.0 + length(off)) * vec2<f32>(1.0, 0.85) * part, 0.0, 0.0);
}

// ---- stains, at half the frame's size: soot, singed ground, oil, and how thin the oil is

struct StainOut {
    @builtin(position) pos: vec4<f32>,
    // from its middle, in its radii
    @location(0) off: vec2<f32>,
    // radius, alpha, kind, and what makes it differ
    @location(1) @interpolate(flat) how: vec4<f32>,
    @location(2) at: vec2<f32>,
}

const REACH = 2.2;
const POOL = 1.6;

@vertex
fn stain_vs(@builtin(vertex_index) i: u32, @location(0) at: vec4<f32>, @location(1) kind: vec2<f32>) -> StainOut {
    let c = corner(i) * select(REACH, POOL, kind.x > 0.5);
    let p = at.xy + c * at.z;
    return StainOut(place(p, u.size.xy), c, vec4<f32>(at.zw, kind), p);
}

@fragment
fn stain_fs(i: StainOut) -> @location(0) vec4<f32> {
    let r = length(i.off);
    let alpha = clamp(i.how.y, 0.0, 1.0);
    let m = map_at(i.at);
    if (i.how.z > 0.5) {
        // a pool with an uneven edge, and drops around it
        if (r >= POOL) {
            return vec4<f32>(0.0);
        }
        let n = noise(i.off * 0.16 + i.how.w * vec2<f32>(7.31, 3.77));
        let edge = r * (1.0 + (n.x - 0.5) * 1.25) + (n.y - 0.5) * 0.22;
        let soft = max(2.0 / max(i.how.x, 2.0), 0.05);
        let pool = 1.0 - smoothstep(0.92 - soft, 0.92 + soft, edge);
        let drops = smoothstep(0.66, 0.70, noise(m / 58.0 + i.how.w).w) * (1.0 - smoothstep(1.05, 1.5, r));
        let thin = smoothstep(0.35, 0.9, edge) * pool;
        return vec4<f32>(0.0, 0.0, max(pool, drops * 0.8) * (1.0 - smoothstep(1.4, POOL, r)), thin) * alpha;
    }
    if (r >= REACH) {
        return vec4<f32>(0.0);
    }
    let way = i.off / max(r, 0.001);
    let ray = noise(way * 0.36 + i.how.w * vec2<f32>(5.13, 9.71));
    let grain = noise(m / 74.0);
    let rough = r + (grain.x - 0.5) * 0.55 + (ray.y - 0.5) * 0.35;
    let core = 1.0 - smoothstep(0.30, 1.05, rough);
    // rays: the farther out, the fewer, and the thinner
    let least = mix(0.40, 0.86, clamp((r - 0.5) / 1.6, 0.0, 1.0));
    let rays = smoothstep(least, least + 0.13, ray.x * 0.8 + ray.w * 0.2 + (grain.z - 0.5) * 0.12) * (1.0 - smoothstep(1.1, REACH, r)) * smoothstep(0.2, 0.7, r);
    let singed = (1.0 - smoothstep(0.7, 1.7, rough)) * 0.75;
    return vec4<f32>(max(core * 0.92, rays * 0.72), max(singed, rays * 0.5), 0.0, 0.0) * alpha;
}

// ---- the ground with them, and the wind over its grass. Only the light on a pixel changes: none is moved or blended with another.

// From -0.5 to 0.5, with nothing in common between neighbours.
fn speck_at(m: vec2<i32>) -> f32 {
    var h = u32(m.x) * 0x9e3779b1u ^ u32(m.y) * 0x85ebca6bu;
    h = (h ^ (h >> 15u)) * 0x2c1b3c6du;
    h = (h ^ (h >> 12u)) * 0x297a2d39u;
    return f32((h ^ (h >> 15u)) & 0xffffu) / 65535.0 - 0.5;
}

fn green(c: vec3<f32>) -> f32 {
    let g = max(c.g, 0.004);
    return smoothstep(-0.02, 0.07, (g - c.r) / g) * smoothstep(0.08, 0.24, (g - c.b) / g) * smoothstep(0.03, 0.09, g);
}

// Light and shade that run along a way: long fronts, with ripples on them.
fn waves(m: vec2<f32>, way: vec2<f32>, t: f32) -> f32 {
    let q = vec2<f32>(dot(m, way), dot(m, vec2<f32>(-way.y, way.x)));
    let big = noise(vec2<f32>((q.x - t * 74.0) / 700.0, q.y / 1150.0));
    let ripple = noise(vec2<f32>((q.x - t * 98.0) / 235.0, q.y / 610.0) + big.zw * 0.06);
    let v = (big.x - 0.5) * 1.7 + (ripple.y - 0.5) * 1.5;
    return smoothstep(0.02, 0.42, v) - 0.75 * smoothstep(0.02, 0.5, -v);
}

@fragment
fn land(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let p = vec2<i32>(pos.xy);
    let base = textureLoad(scene_tex, p, 0);
    if (u.has.x + u.has.y == 0.0) {
        return base;
    }
    var c = base.rgb;
    let grass = select(0.0, green(c), u.has.y != 0.0);
    let at = pos.xy / u.cam.w;
    var stain = vec4<f32>(0.0);
    if (u.has.x != 0.0) {
        stain = textureSampleLevel(stain_tex, smooth_clamp, at / u.size.xy, 0.0);
    }
    if (grass + stain.r + stain.g + stain.b < 0.004 || !is_ground(p) || textureLoad(shape_tex, p, 0).w != GROUND) {
        return base;
    }
    let gray = (mask_at(p) & 3u) == 1u;
    let part = select(1.0, 0.4, gray);
    let m = map_at(at);
    let grain = noise(floor(m) / 61.0);
    // another number for each pixel of the map, so that an edge is as crisp as the ground is
    let speck = speck_at(vec2<i32>(floor(m)));
    if (grass > 0.0) {
        var push = vec2<f32>(0.0);
        if (u.how.w != 0.0) {
            push = field_at(at).xy;
        }
        let hard = length(push);
        push *= min(1.0, 2.0 / max(hard, 0.001));
        var light = 0.0;
        if (u.how.y > 0.0) {
            // a gust pushes the waves before it
            let q = m - push * 46.0;
            light = waves(q, u.winds.xy, u.how.z);
            if (u.how.x > 0.0) {
                light = mix(light, waves(q, u.winds.zw, u.how.z), u.how.x);
            }
            light *= min(u.how.y, 2.0) * 0.15;
        }
        // grass laid flat shows its bright side, in streaks
        light += (1.0 - exp(-hard * 1.1)) * 0.40 * (0.25 + 1.2 * smoothstep(0.32, 0.68, grain.w));
        c *= 1.0 + light * (0.55 + 0.9 * grain.y + 0.7 * speck) * grass * part * (1.0 - stain.r);
    }
    if (stain.r + stain.g > 0.004) {
        // the soft stain is made ragged pixel by pixel, where it is neither whole nor none
        let soot = smoothstep(0.10, 0.80, stain.r + (grain.x + grain.w - 1.0 + speck * 0.9) * 2.2 * stain.r * (1.0 - stain.r)) * part;
        let singed = clamp(stain.g * (0.65 + 0.7 * grain.z + speck * 0.6), 0.0, 1.0) * part;
        c = mix(c, vec3<f32>(luma(c)) * vec3<f32>(0.92, 0.76, 0.56), singed * select(0.62, 0.0, gray));
        c = mix(c, c * vec3<f32>(0.17, 0.16, 0.16) + 0.004, soot * 0.95);
    }
    if (stain.b > 0.004) {
        let oil = smoothstep(0.15, 0.75, stain.b + speck * 1.4 * stain.b * (1.0 - stain.b)) * part;
        c = mix(c, c * vec3<f32>(0.24, 0.22, 0.23) + 0.004, oil * 0.92);
        if (!gray) {
            // the sky on it, and the colours of a thin film where it thins out
            let slick = noise(m / 190.0);
            let film = 0.5 + 0.5 * cos(TAU * (slick.x * 3.0 + stain.a * 1.3 + vec3<f32>(0.0, 0.33, 0.67)));
            let shine = smoothstep(0.50, 0.78, slick.z);
            c += oil * (film * vec3<f32>(0.11, 0.095, 0.13) * (0.10 + stain.a * 0.8) * smoothstep(0.36, 0.66, slick.y) + vec3<f32>(0.075, 0.09, 0.11) * shine);
        }
    }
    return vec4<f32>(max(c, vec3<f32>(0.0)), 1.0);
}

// ---- trails of vapour, premultiplied, at half the frame's size

struct TrailOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) at: vec2<f32>,
    // across from -1 to 1, half the width, height, alpha
    @location(1) how: vec4<f32>,
    // its colour, and the sun on it
    @location(2) rgb: vec4<f32>,
    @location(3) light: vec3<f32>,
}

@vertex
fn trail_vs(@location(0) at: vec2<f32>, @location(1) how: vec4<f32>, @location(2) rgb: vec4<f32>, @location(3) light: vec3<f32>) -> TrailOut {
    return TrailOut(place(at, u.size.xy), at, how, rgb, light);
}

// How much of what is behind it a trail hides.
fn trail_at(i: TrailOut, fine: vec4<f32>, n: vec4<f32>, wide: f32) -> f32 {
    let v = abs(i.how.x);
    // the wider it is, the more it is torn; a thin one is a clean line
    let torn = v + ((n.x - 0.5) * 0.9 + (fine.y - 0.5) * 0.6) * wide;
    let body = (1.0 - smoothstep(0.12, 0.95, torn)) * (1.0 - smoothstep(0.7, 1.0, v));
    var alpha = body * i.how.w * mix(1.0, 0.55 + 0.9 * fine.x, 0.4 + 0.5 * wide);
    let s = textureLoad(shape_tex, vec2<i32>(i.pos.xy * 2.0 * u.cam.w), 0);
    if (s.w == MODEL) {
        alpha *= 1.0 - smoothstep(2.0, 10.0, s.z - i.how.z - i.how.y);
    }
    return clamp(alpha, 0.0, 1.0);
}

@fragment
fn trail_fs(i: TrailOut) -> @location(0) vec4<f32> {
    let m = map_at(i.at) + vec2<f32>(0.0, i.how.z * 0.5);
    let n = noise(m / 118.0 + vec2<f32>(u.cam.z * 0.006, -u.cam.z * 0.004));
    let fine = noise(m / 41.0 + n.zw * 0.10);
    let wide = smoothstep(2.0, 9.0, i.how.y);
    let alpha = trail_at(i, fine, n, wide);
    if (alpha < 0.002) {
        return vec4<f32>(0.0);
    }
    let sun = 0.86 + 0.24 * i.rgb.w + 0.35 * (fine.z - 0.5) * wide;
    let c = i.rgb.rgb * sun + i.light * (i.rgb.rgb * 0.8 + 0.12);
    return vec4<f32>(c / (1.0 + 0.25 * max(top_of(c) - 0.6, 0.0)), 1.0) * alpha;
}

// What a colour brighter than the screen can show adds to the glow.
@fragment
fn trail_hot(i: TrailOut) -> @location(0) vec4<f32> {
    let over = top_of(i.rgb.rgb) - 1.0;
    let seen = mask_at(vec2<i32>(i.pos.xy * 2.0 * u.cam.w)) & 3u;
    if (over <= 0.0 || seen == 0u) {
        return vec4<f32>(0.0);
    }
    let alpha = trail_at(i, vec4<f32>(0.5), vec4<f32>(0.5), 0.0);
    let c = i.rgb.rgb / (over + 1.0) * min(over, 3.0) * alpha;
    return vec4<f32>(select(c, vec3<f32>(luma(c)) * 0.25, seen == 1u), 0.0);
}

// ---- holograms

struct HoloOut {
    @builtin(position) pos: vec4<f32>,
    // foot, top, progress, strength
    @location(0) @interpolate(flat) how: vec4<f32>,
    // its colour and number
    @location(1) @interpolate(flat) rgb: vec4<f32>,
}

@vertex
fn holo_vs(@builtin(vertex_index) i: u32, @location(0) area: vec4<f32>, @location(1) how: vec4<f32>, @location(2) rgb: vec4<f32>) -> HoloOut {
    return HoloOut(place(mix(area.xy, area.zw, corner(i) * 0.5 + 0.5), u.size.xy), how, rgb);
}

fn number_at(p: vec2<i32>) -> u32 {
    if (any(p < u.view.xy) || any(p >= u.view.zw)) {
        return 0u;
    }
    return textureLoad(built_tex, p, 0).r;
}

struct Holo {
    // how much of an edge it is, a scan line, the bright front, and whether it is still to be built
    edge: f32,
    line: f32,
    front: f32,
    above: f32,
}

fn holo_at(p: vec2<i32>, how: vec4<f32>, number: u32) -> Holo {
    let s = textureLoad(shape_tex, p, 0);
    let tall = max(how.y - how.x, 1.0);
    let up = select(0.0, s.z - how.x, s.w == MODEL);
    let over = up - how.z * tall;
    let k = i32(u.cam.w);
    var edge = 0.0;
    for (var i = 0; i < 4; i++) {
        let q = p + k * array<vec2<i32>, 4>(vec2<i32>(1, 0), vec2<i32>(0, 1), vec2<i32>(-1, 0), vec2<i32>(0, -1))[i];
        if (number_at(q) != number) {
            edge = 1.0;
        } else if (i < 2) {
            let o = textureLoad(shape_tex, q, 0);
            edge = max(edge, 0.75 * max(smoothstep(0.25, 0.5, distance(o.xy, s.xy)), smoothstep(3.5, 6.0, abs(o.z - s.z))));
        }
    }
    let row = map_at((vec2<f32>(p) + 0.5) / u.cam.w).y;
    let line = step(fract((row + u.cam.z * 9.0) / 4.0), 0.27);
    let sweep = bump(fract(row / 90.0 + u.cam.z * 0.55) - 0.5, 0.06);
    // the front is there while it is built; a roof that it goes through at once isn't all of it
    let on = step(0.001, how.z) * step(how.z, 0.999);
    return Holo(edge, line * 0.45 + sweep * 0.9, bump(over, 1.7) * on * mix(0.30, 1.0, smoothstep(0.15, 0.5, length(s.xy))), smoothstep(-0.5, 0.5, over) * step(how.z, 0.999));
}

fn light_of(h: Holo) -> f32 {
    return h.above * (h.edge * 0.85 + h.line * 0.30) + (1.0 - h.above) * h.edge * 0.10 + h.front * 1.7;
}

@fragment
fn holo(i: HoloOut) -> @location(0) vec4<f32> {
    let p = vec2<i32>(i.pos.xy);
    let number = u32(i.rgb.w);
    let own = textureLoad(built_tex, p, 0).rg;
    let seen = mask_at(p) & 3u;
    if (own.r != number || seen == 0u) {
        discard;
    }
    let base = textureLoad(scene_tex, p, 0).rgb;
    let behind = vec3<f32>(textureLoad(palette_tex, vec2<i32>(i32(own.g), 0), 0).rgb) / 255.0;
    let h = holo_at(p, i.how, number);
    let hue = i.rgb.rgb / max(top_of(i.rgb.rgb), 1.0);
    // glass: what is behind it, a little darker, with the model's own light and shade in the hologram's colour
    let glass = behind * 0.62 + hue * (0.05 + 0.34 * luma(base));
    var c = mix(base, glass, h.above);
    var add = i.rgb.rgb * light_of(h) + vec3<f32>(0.55) * h.front;
    if (seen == 1u) {
        c = vec3<f32>(luma(c));
        add = vec3<f32>(luma(add)) * 0.25;
    }
    c += add * max(1.0 - 0.35 * c, vec3<f32>(0.0));
    return vec4<f32>(mix(base, c, clamp(i.how.w, 0.0, 1.0)), 1.0);
}

// What it adds to the glow, whose picture is half as large as the frame.
@fragment
fn holo_glow(i: HoloOut) -> @location(0) vec4<f32> {
    let k = i32(u.cam.w);
    let first = vec2<i32>(i.pos.xy) * 2 * k;
    let number = u32(i.rgb.w);
    var sum = vec3<f32>(0.0);
    var most = vec3<f32>(0.0);
    for (var j = 0; j < 4; j++) {
        let p = first + k * vec2<i32>(j & 1, j >> 1u) + k / 2;
        let seen = mask_at(p) & 3u;
        if (seen == 0u || number_at(p) != number) {
            continue;
        }
        var light = i.rgb.rgb * light_of(holo_at(p, i.how, number)) * i.how.w;
        if (seen == 1u) {
            light = vec3<f32>(luma(light)) * 0.25;
        }
        sum += light * 0.25;
        most = max(most, light);
    }
    return vec4<f32>(mix(sum, most, 0.5) * 0.8, 0.0);
}
