// The effects pass (fxpass.rs). Places and sizes are in pixels of the frame, but for `m`, which is the map's picture. The picture may be
// finer: `fine.x` of its pixels to one of the frame's, each way. Whole numbers are its own pixels, `at_frame` gives the frame's. What is
// soft anyway (the water's surface, the bend, the shadows on the sea's bed, smoke, flares, glow) is drawn at the frame's size or half of it.

struct Params {
    // in the picture's own pixels
    view: vec4<i32>,
    // the map's pixel at the view's corner; the map's size in pixels
    camera: vec4<f32>,
    // time, caustics, the size of a caustic cell, surf
    water: vec4<f32>,
    // the surf's reach, wakes or not, a shore or not, whether the water is drawn
    more: vec4<f32>,
    // strength, 1 / levels, lights or not, rings or not
    glow: vec4<f32>,
    // the frame's size in its pixels, and that in pixels of the field of what casts shadows
    size: vec4<f32>,
    // the picture's middle as it is shown, and as it is; the turn back, made smaller: its cosine and sine
    pivot: vec4<f32>,
    // and whether there are flares, and whether the picture's pixels stay whole
    turn: vec4<f32>,
    // the sea's height, whether there is a relief and models, the highest model
    shape: vec4<f32>,
    // strength, softness, whether the sun casts them and the lights do
    shadow: vec4<f32>,
    // the relief's size in cells, marks or not, smoke or not
    land: vec4<f32>,
    // the picture's pixels to one of the frame's; the frame's to one of the waves'; how much longer the steps to a light are; whether the
    // water has all of its detail
    fine: vec4<f32>,
    // the pixels of the web to a cell; whether a glow is asked for, not only that of the holograms and trails; how much of the coast is
    // drawn as clear shallows
    web: vec4<f32>,
    // the turn of the hues, saturation, contrast, and whether the picture is graded; a colour over all of it, and how much of it
    grade: vec4<f32>,
    flash: vec4<f32>,
    // how crowded the picture is with rings and with lights: 0 with few, 1 with many
    crowd: vec4<f32>,
}

@group(0) @binding(0) var<uniform> u: Params;
@group(0) @binding(1) var smooth_wrap: sampler;
@group(0) @binding(2) var smooth_clamp: sampler;
@group(0) @binding(3) var mask_tex: texture_2d<u32>;
@group(0) @binding(4) var scene_tex: texture_2d<f32>;
@group(0) @binding(5) var shore_tex: texture_2d<f32>;
@group(0) @binding(6) var open_tex: texture_2d<f32>;
@group(0) @binding(7) var web_tex: texture_2d<f32>;
@group(0) @binding(8) var noise_tex: texture_2d<f32>;
@group(0) @binding(9) var surface_tex: texture_2d<f32>;
@group(0) @binding(10) var bend_tex: texture_2d<f32>;
@group(0) @binding(11) var light_tex: texture_2d<f32>;
@group(0) @binding(12) var glow_tex: texture_2d<f32>;
@group(0) @binding(13) var from_tex: texture_2d<f32>;

@group(0) @binding(14) var relief_tex: texture_2d<f32>;
@group(0) @binding(15) var model_tex: texture_2d<u32>;
@group(0) @binding(16) var cast_tex: texture_2d<f32>;
@group(0) @binding(17) var reach_tex: texture_2d<f32>;
@group(0) @binding(18) var shape_tex: texture_2d<f32>;
@group(0) @binding(19) var shade_tex: texture_2d<f32>;
@group(0) @binding(20) var mark_tex: texture_2d<f32>;
@group(0) @binding(21) var smoke_tex: texture_2d<f32>;
@group(0) @binding(22) var shine_tex: texture_2d<f32>;

@group(0) @binding(25) var flare_tex: texture_2d<f32>;
@group(0) @binding(26) var bed_tex: texture_2d<f32>;
@group(0) @binding(27) var web_light_tex: texture_2d<f32>;
@group(0) @binding(28) var wave_tex: texture_2d<f32>;
// the colours of the map's own beaches, and how flat they are; those of its water, and how much it is clear water
@group(0) @binding(29) var beach_tex: texture_2d<f32>;
@group(0) @binding(30) var sea_tex: texture_2d<f32>;
@group(0) @binding(23) var index_tex: texture_2d<u32>;
@group(0) @binding(24) var palette_tex: texture_2d<u32>;

const TAU = 6.2831853;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4<f32>(p * 2.0 - 1.0, 0.0, 1.0);
}

fn place(p: vec2<f32>) -> vec4<f32> {
    return vec4<f32>(p.x / u.size.x * 2.0 - 1.0, 1.0 - p.y / u.size.y * 2.0, 0.0, 1.0);
}

// The view's corner in the frame.
fn origin() -> vec2<f32> {
    return vec2<f32>(u.view.xy) / u.fine.x;
}

fn at_frame(pos: vec2<f32>) -> vec2<f32> {
    return pos / u.fine.x;
}

fn corner(i: u32) -> vec2<f32> {
    return vec2<f32>(f32(i & 1u), f32((i >> 1u) & 1u)) * 2.0 - 1.0;
}

fn mask_at(p: vec2<i32>) -> u32 {
    if (any(p < u.view.xy) || any(p >= u.view.zw)) {
        return 0u;
    }
    return textureLoad(mask_tex, p, 0).r;
}

fn top_of(c: vec3<f32>) -> f32 {
    return max(c.r, max(c.g, c.b));
}

fn luma(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.299, 0.587, 0.114));
}

// Under the gray of the fog of war an effect is faint and gray.
fn dimmed(c: vec3<f32>, seen: u32) -> vec3<f32> {
    if (seen == 1u) {
        return mix(c, vec3<f32>(luma(c)), 0.8) * 0.25;
    }
    return c;
}

// A colour as the fog of war shows it where nothing sees the place now: the mean of its three parts, as the game's gray table has it.
fn as_seen(c: vec3<f32>, seen: u32) -> vec3<f32> {
    return select(c, vec3<f32>((c.r + c.g + c.b) / 3.0), seen == 1u);
}

// ---- the web: a tile of 24 by 24 cells of two moving fields of points, and for each how far the nearest edge between two of its
// cells is. The lines are drawn from it where the tile is read, as wide in pixels whatever the size of a cell.

const CELLS = 24;

fn hash(c: vec2<i32>, salt: u32) -> vec2<f32> {
    let w = vec2<u32>((c % CELLS + CELLS) % CELLS);
    var v = vec2<u32>(w.x + salt * 57u, w.y + salt * 131u) * 1664525u + 1013904223u;
    v.x += v.y * 1664525u;
    v.y += v.x * 1664525u;
    v ^= v >> vec2<u32>(16u);
    v.x += v.y * 1664525u;
    v.y += v.x * 1664525u;
    v ^= v >> vec2<u32>(16u);
    return vec2<f32>(v & vec2<u32>(0xffffu)) / 65535.0;
}

fn cells(p: vec2<f32>, salt: u32, t: f32) -> vec2<f32> {
    let base = vec2<i32>(floor(p));
    var f1 = 9.0;
    var f2 = 9.0;
    for (var j = -1; j <= 1; j++) {
        for (var i = -1; i <= 1; i++) {
            let c = base + vec2<i32>(i, j);
            let h = hash(c, salt);
            let q = vec2<f32>(c) + 0.5 + 0.42 * sin(t * (0.8 + 0.9 * h.yx) + TAU * h) - p;
            let d = length(q);
            f2 = min(f2, max(f1, d));
            f1 = min(f1, d);
        }
    }
    return vec2<f32>(f1, f2 - f1);
}

@fragment
fn web(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let p = pos.xy / u.web.x;
    let t = u.water.x;
    // whole numbers of waves over the tile, so that it still repeats
    let k = TAU / f32(CELLS);
    let a = p + 0.20 * sin(k * (p.yx * vec2<f32>(9.0, 7.0) + vec2<f32>(4.0, 8.0) * p) + vec2<f32>(t * 0.6, -t * 0.5));
    let b = p + 0.20 * sin(k * (p.yx * vec2<f32>(-7.0, 8.0) + vec2<f32>(6.0, -4.0) * p) + vec2<f32>(-t * 0.55, t * 0.65));
    let one = cells(a, 1u, t);
    let two = cells(b, 2u, t * 1.13);
    return vec4<f32>(one.y, two.y, one.x, two.x);
}

// ---- the water's surface: its height in pixels, and foam from 0 to 1 and more

fn map_at(p: vec2<f32>) -> vec2<f32> {
    return u.camera.xy + p - origin();
}

fn shore(m: vec2<f32>) -> vec2<f32> {
    if (u.more.z == 0.0 || any(m < vec2<f32>(0.0)) || any(m >= u.camera.zw)) {
        return vec2<f32>(-999.0);
    }
    return textureSampleLevel(shore_tex, smooth_clamp, m / u.camera.zw, 0.0).rg;
}

fn noise(p: vec2<f32>) -> vec4<f32> {
    return textureSampleLevel(noise_tex, smooth_wrap, p, 0.0);
}

const RUN_UP = 7.0;

@fragment
fn surf(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let m = map_at(pos.xy);
    let s = shore(m);
    let reach = max(u.more.x, 8.0);
    if (u.water.w <= 0.0 || s.x < -RUN_UP - 4.0 || s.x > reach + 8.0) {
        return vec4<f32>(0.0);
    }
    let t = u.water.x;
    let coarse = noise(m / 620.0);
    let fine = noise(m / 97.0 + vec2<f32>(0.0, t * 0.006));
    let open = textureSampleLevel(open_tex, smooth_clamp, m / u.camera.zw, 0.0).r;
    let power = u.water.w * mix(0.12, 1.0, open);
    let d = s.x + (fine.x - 0.5) * 9.0 + (noise(m / 31.0).y - 0.5) * 2.5;
    // Waves are nearer to each other, and slower, close to the shore. A wave is a band of `q` between two whole numbers, its
    // steep front on the shore's side.
    let along = (coarse.x + coarse.y) * 2.6 + fine.z * 0.35;
    let q = 2.6 * pow(clamp(d, 0.0, reach) / reach, 0.8) + t / 4.6 + along;
    let k = floor(q);
    let f = q - k;
    let part = smoothstep(0.36, 0.60, noise(m / 390.0 + vec2<f32>(k * 0.37, k * 0.61)).z);
    let near = smoothstep(reach, reach * 0.3, d);
    let crest = smoothstep(0.0, 0.26, f) * (1.0 - smoothstep(0.26, 0.85, f));
    let on_water = smoothstep(-1.0, 3.0, d);
    let height = crest * near * (0.35 + 0.65 * part) * on_water * power * 3.6;
    let breaking = smoothstep(reach * 0.55, reach * 0.16, d + (fine.y - 0.5) * reach * 0.25) * part;
    let front = smoothstep(0.08, 0.17, f) * (1.0 - smoothstep(0.22, 0.38, f));
    let wash = smoothstep(0.14, 0.24, f) * (1.0 - smoothstep(0.3, 0.95, f));
    var foam = breaking * on_water * (front * 0.95 + wash * 0.5);
    // the wave that reaches the shore runs up it and back, and leaves lace that dissolves
    let q0 = t / 4.6 + along;
    let part0 = smoothstep(0.30, 0.60, noise(m / 390.0 + vec2<f32>(floor(q0) * 0.37, floor(q0) * 0.61)).z);
    let f0 = q0 - floor(q0);
    let run = sin(3.14159 * pow(f0, 0.55)) * (0.35 + 0.65 * part0);
    let flat_shore = 1.0 - smoothstep(6.0, 14.0, -s.y);
    let edge = -RUN_UP * run * flat_shore + 1.0;
    let line = bump(d - edge - 1.2, 1.5) * (0.35 + 0.65 * run);
    let lace = smoothstep(edge - 0.5, edge + 1.5, d) * (1.0 - smoothstep(edge + 4.0, edge + 15.0, d)) * (1.0 - f0) * 0.6;
    foam = max(foam, (line + lace) * (0.45 + 0.55 * part0));
    return vec4<f32>(height, foam * power, 0.0, 0.0);
}

struct WakeOut {
    @builtin(position) pos: vec4<f32>,
    // across from -1 to 1, along in pixels from the boat, the half width in pixels
    @location(0) at: vec3<f32>,
    // height and foam
    @location(1) how: vec2<f32>,
    @location(2) p: vec2<f32>,
}

@vertex
fn wake_vs(@location(0) p: vec2<f32>, @location(1) at: vec3<f32>, @location(2) how: vec2<f32>) -> WakeOut {
    return WakeOut(place(p), at, how, p);
}

fn bump(x: f32, w: f32) -> f32 {
    return exp(-x * x / (w * w));
}

// The height adds up over the wakes, and of the foam, in the last number, the most counts.
@fragment
fn wake_fs(i: WakeOut) -> @location(0) vec4<f32> {
    let v = abs(i.at.x);
    let along = i.at.y;
    let half = max(i.at.z, 1.0);
    let m = map_at(i.p);
    // the noise is the map's, so that the water stays where the boat left it
    let n = noise(m / 150.0);
    let fine = noise(m / 58.0 + n.zw * 0.10);
    // of three sizes that share no rhythm, and turned from the ways that boats mostly go
    let turned = vec2<f32>(0.80 * m.x - 0.60 * m.y, 0.60 * m.x + 0.80 * m.y);
    let broad = noise(turned / 610.0);
    let clumps = noise(turned.yx / 233.0 + broad.xy * 0.35);
    let left = i.how.y;
    if (i.how.x <= 0.0) {
        // Churned water: dense behind the boat, then holes in it, then patches that thin out.
        let edge = v + (clumps.x - 0.5) * 0.75 + (fine.y - 0.5) * 0.75;
        let body = (1.0 - smoothstep(0.22, 0.85, edge)) * (1.0 - smoothstep(0.85, 1.0, v));
        let grain = fine.w * 0.52 + clumps.y * 0.28 + broad.z * 0.20;
        let holes = smoothstep(0.66 - left * 0.36, 0.92 - left * 0.34, grain + 0.06);
        return vec4<f32>((fine.z - 0.5) * 1.6 * body * left, 0.0, 0.0, body * holes * (0.25 + 0.75 * left));
    }
    // The V of a whole boat: two soft arms near its edges, each a row of short crests that lie across it, and faint waves between them.
    let x = v * half;
    let wide = clamp(half * 0.17, 1.4, 8.0);
    let at = max(half - wide * 2.1, 0.0) + (n.x - 0.5) * wide * 1.5;
    // steeper on the outside
    let off = (x - at) / wide;
    let arm = exp(-off * off * select(0.45, 1.3, off > 0.0));
    let pitch = 7.0 + min(half, 60.0) * 0.12;
    let crest = 0.5 + 0.5 * cos((along * 0.62 - x * 0.9) * TAU / pitch + (n.z - 0.5) * 5.0);
    let broken = arm * (0.30 + 0.70 * crest) * (0.55 + 0.75 * smoothstep(0.30, 0.70, n.y));
    let bow = along + v * v * half * 0.7 + (n.z - 0.5) * 22.0;
    let across = cos(bow * TAU / (pitch * 1.9)) * max(1.0 - v * v * 1.7, 0.0) * 0.20 * smoothstep(0.35, 0.65, n.w);
    let rim = 1.0 - smoothstep(0.88, 1.0, v);
    let height = i.how.x * (broken * 1.25 - 0.22 * bump(v, 0.45) + across) * rim * min(1.2 + half * 0.16, 4.2);
    let flecks = smoothstep(0.80 - left * 0.70, 1.10 - left * 0.60, fine.w * 0.45 + n.y * 0.25 + crest * 0.30 + 0.10);
    return vec4<f32>(height, 0.0, 0.0, left * arm * flecks * rim);
}

// ---- the water over the terrain

fn ground_at(p: vec2<i32>) -> bool {
    let m = mask_at(p);
    return (m & 4u) != 0u && (m & 3u) != 0u;
}

// The terrain's own pixel, and not one of a unit's that happens to have the terrain's colour: most of its neighbours are too.
fn is_ground(p: vec2<i32>) -> bool {
    if (!ground_at(p)) {
        return false;
    }
    let k = i32(u.fine.x);
    return u32(ground_at(p + vec2<i32>(k, 0))) + u32(ground_at(p - vec2<i32>(k, 0)))
        + u32(ground_at(p + vec2<i32>(0, k))) + u32(ground_at(p - vec2<i32>(0, k))) >= 2u;
}

// A place of the frame, kept in the view, for what is drawn at the frame's size.
fn held_in(at: vec2<f32>) -> vec2<f32> {
    return clamp(at, origin() + 0.5, vec2<f32>(u.view.zw) / u.fine.x - 0.5);
}

fn water_at(at: vec2<f32>) -> vec2<f32> {
    if (u.fine.x * u.fine.y == 1.0) {
        let w = textureLoad(surface_tex, vec2<i32>(held_in(at)), 0);
        return vec2<f32>(w.r, max(w.g, w.a));
    }
    let w = textureSampleLevel(surface_tex, smooth_clamp, held_in(at) / u.size.xy, 0.0);
    return vec2<f32>(w.r, max(w.g, w.a));
}

fn bed_at(at: vec2<f32>) -> f32 {
    if (u.fine.x * u.fine.y == 1.0) {
        return textureLoad(bed_tex, vec2<i32>(held_in(round(at - 0.5) + 0.5)), 0).r;
    }
    return textureSampleLevel(bed_tex, smooth_clamp, held_in(at) / u.size.xy, 0.0).r;
}

fn bend_at(at: vec2<f32>) -> vec4<f32> {
    if (u.fine.x == 1.0) {
        return textureLoad(bend_tex, vec2<i32>(at), 0);
    }
    return textureSampleLevel(bend_tex, smooth_clamp, held_in(at) / u.size.xy, 0.0);
}

// The picture at a place between pixels, from those of the terrain only.
fn terrain_near(at: vec2<f32>, here: vec3<f32>) -> vec3<f32> {
    let base = floor(at - 0.5);
    let t = at - 0.5 - base;
    var sum = vec3<f32>(0.0);
    var all_ = 0.0;
    for (var i = 0u; i < 4u; i++) {
        let o = vec2<f32>(f32(i & 1u), f32(i >> 1u));
        let p = vec2<i32>(base + o);
        let w = mix(1.0 - t.x, t.x, o.x) * mix(1.0 - t.y, t.y, o.y);
        if (ground_at(p)) {
            sum += w * textureLoad(scene_tex, p, 0).rgb;
            all_ += w;
        }
    }
    if (all_ < 0.05) {
        return here;
    }
    return sum / all_;
}

// A filament over an edge `e` pixels away: a bright thread a pixel or two wide, which is as thin as can move without a shimmer, in a
// faint halo. Red falls off first, so that the halo is of the water's colour.
fn filament(e: f32) -> vec3<f32> {
    return 0.62 * exp(-e * e * vec3<f32>(1.5, 1.15, 1.0)) + 0.17 * exp(-e * vec3<f32>(0.75, 0.52, 0.45));
}

// How far a place is out on the deep sea, 0 in the shallows and 1 over the deep.
fn far_out(s: vec2<f32>) -> f32 {
    return smoothstep(0.22, 0.85, clamp(s.x / 230.0, 0.0, 1.0) * 0.72 + clamp(s.y / 75.0, 0.0, 1.0) * 0.28);
}

// The distance and depth, the depth away from the shore taken from a little to the side, so that no edge of the heights' grid shows.
fn soft_shore(m: vec2<f32>, s: vec2<f32>) -> vec2<f32> {
    if (s.x < 12.0) {
        return s;
    }
    let to = (noise(m / 420.0).zw - 0.5) * 170.0 + (noise(m / 120.0).xy - 0.5) * 60.0;
    let there = shore(m + to * smoothstep(12.0, 70.0, s.x));
    return vec2<f32>(s.x, mix(s.y, max(there.y, 0.0), smoothstep(12.0, 50.0, s.x)));
}

struct Waves {
    // the light of the caustics, and how dark the bed is
    @location(0) web: vec4<f32>,
    // the surface's slope and height, and how much foam covers it
    @location(1) wave: vec4<f32>,
}

// What the water does at a place of the map, whatever the picture shows there. It has a size of its own: a pixel is `fine.y` of the
// frame's.
@fragment
fn waves(@builtin(position) pos: vec4<f32>) -> Waves {
    let at = pos.xy * u.fine.y;
    let m = map_at(at);
    let s = shore(m);
    let t = u.water.x;
    let wet = smoothstep(-1.0, 1.5, s.x);
    var slope = vec2<f32>(0.0);
    if (wet > 0.0) {
        slope = 0.5 * vec2<f32>(
            water_at(at + vec2<f32>(1.0, 0.0)).x - water_at(at - vec2<f32>(1.0, 0.0)).x,
            water_at(at + vec2<f32>(0.0, 1.0)).x - water_at(at - vec2<f32>(0.0, 1.0)).x) * wet;
    }
    // the shadows on the bed, seen through the waves: these bend them the more the deeper the bed is
    var dark = 0.0;
    if (u.shadow.z != 0.0) {
        let ripple = sin(m.yx * vec2<f32>(0.21, 0.17) + t * vec2<f32>(1.3, 1.1)) + 0.6 * sin(m.xy * vec2<f32>(0.13, 0.19) - t * vec2<f32>(0.9, 1.2));
        dark = bed_at(at + (ripple * 0.9 - slope * 5.0) * clamp(s.y / 20.0, 0.0, 1.6));
    }
    if (s.x < -RUN_UP - 8.0) {
        return Waves(vec4<f32>(0.0, 0.0, 0.0, dark), vec4<f32>(0.0));
    }
    let here = water_at(at);
    let far = far_out(soft_shore(m, s));
    var light = vec3<f32>(0.0);
    // caustics: sharp in the shallows, wide and faint where it is deep
    if (u.water.y > 0.0 && wet > 0.0) {
        // two fine webs that drift over each other, and a larger faint one under them
        let cell = max(u.water.z, 6.0);
        let tile = f32(CELLS);
        var sway = (noise(m / 410.0).xy - 0.5) * 30.0 + slope * 4.0;
        if (u.fine.w != 0.0) {
            sway += (noise(m / 120.0 + t * 0.008).zy - 0.5) * 7.0;
        }
        let turned = vec2<f32>(0.809 * m.x - 0.588 * m.y, 0.588 * m.x + 0.809 * m.y);
        let ea = textureSampleLevel(web_tex, smooth_wrap, (m + sway + vec2<f32>(4.0, 2.2) * t) / (cell * tile), 0.0).r * cell * 0.5;
        let eb = textureSampleLevel(web_tex, smooth_wrap, (turned - sway - vec2<f32>(2.8, -3.6) * t) / (cell * 1.31 * tile), 0.0).g * cell * 0.655;
        // each web is strong where a slow field says so, so that one gives way to the other, and a quicker one flickers
        let turn = noise(m / 340.0 + vec2<f32>(t * 0.011, -t * 0.007));
        let flicker = noise(m / 71.0 + vec2<f32>(t * 0.07, t * 0.055));
        var web = filament(ea) * smoothstep(0.18, 0.62, turn.x) * (0.45 + 1.1 * flicker.y);
        web += filament(eb) * (1.0 - smoothstep(0.30, 0.75, turn.x)) * (0.40 + 1.0 * flicker.z);
        if (u.fine.w != 0.0) {
            let wide = vec2<f32>(0.914 * m.x + 0.407 * m.y, -0.407 * m.x + 0.914 * m.y);
            let ec = textureSampleLevel(web_tex, smooth_wrap, (wide + sway * 1.6 + vec2<f32>(-1.9, 2.6) * t) / (cell * 2.6 * tile), 0.0).r * cell * 1.3;
            web += filament(ec * 0.45) * 0.22 * (0.4 + turn.z);
        }
        // Bright where the water is shallow, and next to none over the deep. Large patches that drift have less or none.
        let drift = noise(m / 830.0 + vec2<f32>(t * 0.0035, -t * 0.002)).x * 0.6 + noise(m / 370.0 + vec2<f32>(-t * 0.005, t * 0.004)).w * 0.4;
        let patches = 0.10 + 1.15 * smoothstep(0.38, 0.60, drift);
        let amount = web * u.water.y * patches * mix(0.95, 0.05, far) * smoothstep(0.0, 5.0, s.x) * wet * (1.0 - 0.92 * smoothstep(0.05, 0.6, dark));
        // held as it grows: more of it fills the web in and doesn't whiten it
        light = amount / (1.0 + 0.45 * amount);
    }
    if (u.water.y > 0.0 && wet > 0.0) {
        // the deep has a slow swell in place of the web: broad bands, lighter and darker, that bend and fade
        let w = noise(m / 1300.0 + t * 0.002).xy - 0.5;
        let a = vec2<f32>(0.86 * m.x + 0.51 * m.y, 0.86 * m.y - 0.51 * m.x) + w * 130.0;
        let b = noise(vec2<f32>(a.x / 330.0 - t * 0.018, a.y / 1150.0)).x + noise(vec2<f32>(a.x / 145.0 - t * 0.026, a.y / 560.0 + 0.4)).z * 0.55 - 0.775;
        light += vec3<f32>(0.22, 0.26, 0.30) * b * far * min(0.55 + 0.45 * u.water.y, 1.4);
    }
    var foam = 0.0;
    if (here.y > 0.003) {
        // foam: whole where there is much, a lace of bubbles where there is little
        let bub = textureSampleLevel(web_tex, smooth_wrap, m / 222.0 + vec2<f32>(t * 0.004, 0.0), 0.0);
        let lace = 1.0 - smoothstep(0.0, 0.5, min(bub.r, bub.g * 1.3));
        let level = lace * 0.55 + noise(m / 23.0).w * 0.45;
        let cover = smoothstep(1.02 - here.y * 1.15, 1.32 - here.y * 1.0, level + 0.28);
        foam = clamp(cover, 0.0, 1.0) * min(0.35 + here.y, 0.92);
        // the air under it makes the water lighter around it
        light += vec3<f32>(0.10, 0.34, 0.36) * min(here.y, 0.8) * wet;
    }
    return Waves(vec4<f32>(light, dark), vec4<f32>(slope, here.x, foam));
}

// The coast in the map's own colours: wet ground, clear water with the ground showing through it, then the water's own colour, which
// gets deeper far out. `c` is the picture there, `mean` that without its grain. The painted shore isn't quite where the heights have
// it, so what is painted as water on low ground near the shore becomes wet ground too. Under the gray of the fog of war the picture is
// gray, and so is the coast: the same colours, each as the gray of the game's table.
fn coast(c: vec3<f32>, mean: vec3<f32>, m: vec2<f32>, shape: vec2<f32>, p: vec2<i32>, seen: u32) -> vec3<f32> {
    let s = soft_shore(m, shape);
    let uv = m / u.camera.zw;
    let sea = textureSampleLevel(sea_tex, smooth_clamp, uv, 0.0);
    let part = u.web.z * sea.a;
    if (part <= 0.0) {
        return c;
    }
    let beach = textureSampleLevel(beach_tex, smooth_clamp, uv, 0.0);
    let n = noise(m / 150.0);
    let f = noise(m / 43.0);
    let d = s.x + ((n.x - 0.5) * 26.0 + (f.y - 0.5) * 12.0) * smoothstep(-26.0, 30.0, s.x);
    // more than grain is the edge of what is painted there
    let shown_beach = as_seen(beach.rgb, seen);
    let shown_sea = as_seen(sea.rgb, seen);
    let grain = clamp(c - mean, vec3<f32>(-0.07), vec3<f32>(0.07));
    // ground under water: a little of its hue goes, so that a meadow's shore isn't a meadow
    let ground = mix(beach.rgb, luma(beach.rgb) * vec3<f32>(1.10, 1.0, 0.82), 0.35 * (1.0 - smoothstep(0.55, 0.8, luma(beach.rgb))));
    let wet_ground = ground * vec3<f32>(0.80, 0.80, 0.79);
    if (d <= 0.0) {
        let low = (1.0 - smoothstep(10.0, 22.0, -s.y)) * smoothstep(-50.0, -34.0, s.x);
        let way = shown_sea - shown_beach;
        let is_water = smoothstep(0.12, 0.32, dot(mean - shown_beach, way) / max(dot(way, way), 0.002)) * low;
        // the wet rim, uneven, and only where the shore is flat
        let wander = (n.z - 0.5) * 14.0 + (f.x - 0.5) * 10.0;
        let rim = smoothstep(-11.0, -1.0, d + wander) * low * mix(0.45, 1.0, beach.a);
        var land = c;
        if (is_water > 0.0) {
            // the ground from a little further inland, where it is ground there
            let up = vec2<f32>(shore(m + vec2<f32>(8.0, 0.0)).x - shore(m - vec2<f32>(8.0, 0.0)).x, shore(m + vec2<f32>(0.0, 8.0)).x - shore(m - vec2<f32>(0.0, 8.0)).x);
            let q = p - vec2<i32>(normalize(up + vec2<f32>(1e-4)) * 28.0 * u.fine.x);
            var there = shown_beach;
            // and seen as well as this place is
            if (ground_at(q) && (mask_at(q) & 3u) == seen) {
                let found = textureLoad(scene_tex, q, 0).rgb;
                there = mix(found, there, smoothstep(0.12, 0.32, dot(found - shown_beach, way) / max(dot(way, way), 0.002)));
            }
            land = mix(c, there, is_water);
        }
        return mix(c, land * mix(vec3<f32>(1.0), as_seen(vec3<f32>(0.78, 0.79, 0.81), seen), rim), part);
    }
    // how much water the light goes through: cliffs drop off at once
    let way = d * mix(1.9, 1.0, beach.a) + clamp(s.y - 12.0, 0.0, 40.0) * 0.35;
    let through = exp(-way / vec3<f32>(15.0, 38.0, 46.0));
    let own = sea.rgb;
    let shallow = min(own * vec3<f32>(0.95, 1.45, 1.22) + vec3<f32>(0.03, 0.13, 0.10), vec3<f32>(1.0));
    let body = mix(shallow, own, smoothstep(8.0, 95.0, way + (n.w - 0.5) * 22.0));
    let clean = as_seen(wet_ground * through + body * (1.0 - through), seen);
    // out of the shallows the map's own painting comes back
    let near = 1.0 - smoothstep(80.0, 250.0, way);
    let deeper = mix(vec3<f32>(1.0), as_seen(vec3<f32>(0.66, 0.74, 0.86), seen), far_out(s) * (0.75 + 0.5 * (n.y - 0.5)));
    // Specks and faint edges in the painting go into the sea's own colour; what stands out from it more, as a reef does, stays.
    let off = abs(mean - shown_sea);
    let calm = mix(shown_sea, mean, smoothstep(0.07, 0.17, max(off.r, max(off.g, off.b))));
    let open = mix(mean, calm, 0.92);
    return mix(c, mix(open, clean, 0.94 * near) * deeper + grain * mix(0.10, 0.45, near), part);
}

@fragment
fn water(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let p = vec2<i32>(pos.xy);
    let base = textureLoad(scene_tex, p, 0).rgb;
    if (!is_ground(p)) {
        return vec4<f32>(base, 1.0);
    }
    let at = at_frame(pos.xy);
    let m = map_at(at);
    let s = shore(m);
    let seen = mask_at(p) & 3u;
    var web = vec4<f32>(0.0);
    var wave = vec4<f32>(0.0);
    if (u.fine.x * u.fine.y == 1.0) {
        web = textureLoad(web_light_tex, p, 0);
        wave = textureLoad(wave_tex, p, 0);
    } else {
        let half = 0.5 * u.fine.y;
        let uv = clamp(at, origin() + half, vec2<f32>(u.view.zw) / u.fine.x - half) / (vec2<f32>(textureDimensions(wave_tex)) * u.fine.y);
        web = textureSampleLevel(web_light_tex, smooth_clamp, uv, 0.0);
        wave = textureSampleLevel(wave_tex, smooth_clamp, uv, 0.0);
    }
    var under = vec3<f32>(1.0);
    if (web.a > 0.0 && textureLoad(shape_tex, p, 0).w == WATER) {
        under = sunk(web.a, s.y, seen);
    }
    let beach = u.web.z > 0.0;
    if (s.x < select(-RUN_UP - 4.0, -50.0, beach)) {
        return vec4<f32>(base * under, 1.0);
    }
    let slope = wave.xy;
    let wet = smoothstep(-1.0, 1.5, s.x);
    var c = base;
    if (wet > 0.0) {
        let steep = length(slope);
        if (steep > 0.004) {
            c = terrain_near(pos.xy - slope * min(6.0, 5.0 / max(steep, 0.01)) * u.fine.x, base);
        }
    }
    if (wet > 0.0 || beach) {
        var mean = c;
        if (u.water.y > 0.0 || beach) {
            // The map's water is painted with grain as fine as the web: it is calmed, so that the web can be seen on it.
            var sum = c;
            var all_ = 1.0;
            for (var i = 0; i < select(4, 8, u.fine.w != 0.0); i++) {
                let o = i32(u.fine.x) * vec2<i32>(array<i32, 8>(1, -1, 0, 0, 2, -2, 2, -2)[i], array<i32, 8>(0, 0, 1, -1, 2, 2, -2, -2)[i]);
                if (ground_at(p + o)) {
                    sum += textureLoad(scene_tex, p + o, 0).rgb;
                    all_ += 1.0;
                }
            }
            mean = sum / all_;
            c = mix(c, mean, 0.72 * min(u.water.y, 1.0) * wet);
        }
        if (beach) {
            c = coast(c, mean, m, s, p, seen);
        }
    }
    if (wet > 0.0) {
        c *= under;
        c += dimmed((c * 0.75 + vec3<f32>(0.05, 0.11, 0.12)) * web.rgb, seen);
        // the light on the slopes, from the top left as the game's
        let toward = dot(slope, vec2<f32>(0.62, 0.78));
        let lit = clamp(toward * 1.4, -0.28, 0.9);
        let normal = normalize(vec3<f32>(-slope * 1.3, 1.0));
        let glint = pow(max(dot(normal, normalize(vec3<f32>(-0.36, -0.46, 0.92))), 0.0), 90.0);
        let still = pow(normalize(vec3<f32>(-0.36, -0.46, 0.92)).z, 90.0);
        let shine = max(glint - still, 0.0);
        c += dimmed(c * lit * 0.8 + vec3<f32>(0.10, 0.15, 0.17) * max(lit, 0.0) + vec3<f32>(0.75, 0.85, 0.9) * shine * 0.55, seen);
        // light comes through the thin water of a crest
        c += dimmed((c * 0.35 + vec3<f32>(0.01, 0.05, 0.05)) * clamp(wave.z * 0.28, 0.0, 1.0) * wet, seen);
        c = max(c, vec3<f32>(0.0));
    } else {
        c *= under;
    }
    if (wave.w > 0.0) {
        let white = vec3<f32>(0.90, 0.96, 0.98) * (0.86 + 0.2 * noise(m / 23.0).w);
        c = mix(c, select(white, vec3<f32>(luma(white)) * 0.6, seen == 1u), wave.w * select(1.0, 0.3, seen == 1u));
    }
    return vec4<f32>(c, 1.0);
}

// ---- rings and lights

struct RingOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) off: vec2<f32>,
    @location(1) @interpolate(flat) ring: vec3<f32>,
}

@vertex
fn ring_vs(@builtin(vertex_index) i: u32, @location(0) at: vec2<f32>, @location(1) ring: vec3<f32>) -> RingOut {
    let off = corner(i) * (ring.x + ring.y);
    return RingOut(place(at + off), off, ring);
}

@fragment
fn ring_fs(i: RingOut) -> @location(0) vec4<f32> {
    return ring_at(i);
}

fn ring_at(i: RingOut) -> vec4<f32> {
    let r = length(i.off);
    let x = (r - i.ring.x) / max(i.ring.y, 1.0);
    if (abs(x) >= 1.0 || r < 0.001) {
        return vec4<f32>(0.0);
    }
    let w = (1.0 - x * x) * (1.0 - x * x);
    let strong = clamp(i.ring.z / 6.0, 0.0, 1.5);
    let lead = bump(x - 0.42, 0.16) * 0.20 * strong;
    let trail = bump(x + 0.35, 0.30) * 0.07 * strong;
    return vec4<f32>(-i.off / r * i.ring.z * w, lead, trail);
}

struct Many {
    @location(0) bend: vec4<f32>,
    // the bends by the square of their strength, the sum of the squares, and that of the strengths, in steps of 16 pixels
    @location(1) by: vec4<f32>,
}

@fragment
fn many_fs(i: RingOut) -> Many {
    let b = ring_at(i);
    let v = b.xy / 16.0;
    let s = dot(v, v);
    return Many(b, vec4<f32>(v * s, s, sqrt(s)));
}

// With many rings in the picture the strongest at a place has it, and bends it by few pixels, so that what stands there can be told.
@fragment
fn calm(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let p = vec2<i32>(pos.xy);
    let b = textureLoad(from_tex, p, 0);
    let by = textureLoad(bend_tex, p, 0);
    let c = u.crowd.x * mix(0.85, 1.0, smoothstep(1.2, 2.5, by.w * by.w / max(by.z, 0.000001)));
    if (by.z <= 0.0) {
        return b;
    }
    let mean = by.xy / by.z * 16.0;
    let held = mean / sqrt(1.0 + dot(mean, mean) / 7.0);
    return mix(b, vec4<f32>(held, min(b.z, 0.08), min(b.w, 0.08)), c);
}

// ---- the shape of what each pixel shows. Places are in map axes from the view's corner: x to the right, y up, z down the
// screen; the point (x, y, z) shows in row z - y / 2.

const GROUND = 0.0;
const WATER = 1.0;
const MODEL = 2.0;

// The ground's height, the mean of those around, and the sun past the hills.
fn relief(xz: vec2<f32>) -> vec3<f32> {
    return textureSampleLevel(relief_tex, smooth_clamp, ((xz + u.camera.xy) / 16.0 + 0.5) / u.land.xy, 0.0).rgb;
}

// The x and z of the normal, the height, and what it is.
@fragment
fn shape(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let at = at_frame(pos.xy) - origin();
    if (u.shape.z != 0.0) {
        let m = textureLoad(model_tex, vec2<i32>(pos.xy) - u.view.xy, 0).r;
        if ((m & 0xffu) != 0x80u) {
            let n = vec2<f32>(f32(extractBits(i32(m), 0u, 8u)), f32(extractBits(i32(m), 8u, 8u))) / 127.0;
            return vec4<f32>(n, f32(m >> 16u) / 16.0, MODEL);
        }
    }
    if (u.shape.y == 0.0) {
        return vec4<f32>(0.0);
    }
    var h = relief(at).x;
    for (var i = 0; i < 6; i++) {
        h = mix(h, relief(vec2<f32>(at.x, at.y + h * 0.5)).x, 0.8);
    }
    if (h < u.shape.x) {
        return vec4<f32>(0.0, 0.0, u.shape.x, WATER);
    }
    let q = vec2<f32>(at.x, at.y + h * 0.5);
    let d = 11.0;
    let slope = vec2<f32>(relief(q + vec2<f32>(d, 0.0)).y - relief(q - vec2<f32>(d, 0.0)).y, relief(q + vec2<f32>(0.0, d)).y - relief(q - vec2<f32>(0.0, d)).y) / (2.0 * d);
    return vec4<f32>(-slope / sqrt(1.0 + dot(slope, slope)), h, GROUND);
}

fn normal_of(s: vec4<f32>) -> vec3<f32> {
    return vec3<f32>(s.x, sqrt(max(1.0 - s.x * s.x - s.y * s.y, 0.0)), s.y);
}

fn point_of(pos: vec2<f32>, h: f32) -> vec3<f32> {
    let at = pos - origin();
    return vec3<f32>(at.x, h, at.y + h * 0.5);
}

// How much of the way at `t` from a place is hidden by what flies: a thin plate at its top. It is apart from what stands, or a plane
// over a tank would be joined to it by a wall. A step may go past the plate: it is looked for as wide as the step is, and then read
// where the way meets it.
fn plate(from_: vec3<f32>, way: vec3<f32>, t: f32, step: f32, before: f32, wide: f32, size: vec2<f32>) -> f32 {
    let q = from_ + way * t;
    let near = textureSampleLevel(cast_tex, smooth_clamp, q.xz / size, log2(max(max((t + before) * wide, 1.0), step)));
    if (near.b <= 0.01) {
        return 0.0;
    }
    // of two at different heights the mean is neither's: no further off than the next step
    let t2 = clamp((near.a / near.b - 1.0 - from_.y) / way.y, max(t - step, 1.0), t + step);
    let r = max((t2 + before) * wide, 1.0);
    let p = from_ + way * t2;
    let f = textureSampleLevel(cast_tex, smooth_clamp, p.xz / size, log2(r));
    if (f.b <= 0.01) {
        return 0.0;
    }
    // only one over the place: what flies doesn't shade its own upper side
    let over = smoothstep(3.0, 8.0, f.a / f.b - from_.y);
    return f.b * over * (1.0 - smoothstep(FLYER, FLYER * 2.0 + r, abs(f.a / f.b - p.y)));
}

// How much of a light beyond is hidden from a place by the models, 0 to 1. `way` is the way to it, 1 long across the map; `far` how
// far to look; `wide` how fast the light's cone widens. Things are read as wide as the cone is there, so an edge near by is hard and
// one far off is soft. `before` is how far the light still goes after the place.
fn hidden(from_: vec3<f32>, way: vec3<f32>, far: f32, wide: f32, steps: i32, before: f32) -> f32 {
    var most = 0.0;
    var t = 1.6;
    let size = vec2<f32>(textureDimensions(cast_tex)) * 2.0;
    for (var i = 0; i < steps; i++) {
        if (t > far) {
            break;
        }
        let q = from_ + way * t;
        if (q.y > u.shape.w + 4.0 + t * 0.15 || most > 0.985 || any(q.xz < vec2<f32>(0.0)) || any(q.xz > size)) {
            break;
        }
        let r = max((t + before) * wide, 1.0);
        let c = textureSampleLevel(cast_tex, smooth_clamp, q.xz / size, log2(r));
        let edge = 0.8 + max(t * wide, 1.0);
        let step = max(1.7, t * 0.1) * u.fine.z;
        // what stands is there from its top down
        if (c.r > 0.01) {
            most = max(most, c.r * smoothstep(0.6, 0.6 + edge, c.g / c.r - q.y));
        }
        most = max(most, plate(from_, way, t, step, before, wide, size));
        t += step;
    }
    return most;
}

const SUN = vec3<f32>(-0.8, 1.0, 0.25);
// How thick what flies is taken to be, in pixels: only its upper side is seen.
const FLYER = 6.0;

// The part of the sun that reaches each pixel.
@fragment
fn shade(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let s = textureLoad(shape_tex, vec2<i32>(pos.xy), 0);
    let n = normal_of(s);
    if (s.w == WATER) {
        // its shadows are on the bed
        return vec4<f32>(1.0);
    }
    let at = at_frame(pos.xy);
    let p = point_of(at, s.z);
    var sun = 1.0;
    if (u.shape.y != 0.0 && s.w != MODEL) {
        sun = mix(1.0, relief(p.xz).z, 0.6);
    }
    let block = vec2<i32>(at - origin()) / 16;
    if (u.shape.z != 0.0 && textureLoad(reach_tex, block, 0).r > 0.0) {
        if (s.w == MODEL && dot(n, SUN) <= -0.25) {
            // turned from the sun: nothing else makes it darker
            return vec4<f32>(0.0, 0.0, 0.0, 1.0);
        }
        let way = SUN / length(SUN.xz);
        let soft = 0.018 * u.shadow.y;
        sun *= 1.0 - hidden(p + n * select(0.0, 1.5, s.w == MODEL), way, 420.0, soft, 48, 0.0);
        if (s.w == MODEL) {
            // a side turned from the sun is in its own shadow
            sun = min(sun, smoothstep(-0.25, 0.15, dot(n, SUN)));
        } else {
            // the ground is darker close to what stands on it
            let c = textureSampleLevel(cast_tex, smooth_clamp, p.xz / (vec2<f32>(textureDimensions(cast_tex)) * 2.0), 2.6);
            sun *= 1.0 - 0.35 * c.r;
        }
    }
    return vec4<f32>(sun, 0.0, 0.0, 1.0);
}

// The way to the sun under water, 1 long across the map: the light is bent down where it comes in, by a third.
const SUNK = vec3<f32>(-0.9545, 1.811, 0.2983);

// How dark the bed of the sea is by what floats, flies and dives over it, for the pixel that shows it. The light is followed from the
// bed to the surface, and on from there. It is so for all pixels, those of a hull and of the beach too: the waves show the bed from beside.
@fragment
fn bed(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let at = pos.xy - origin();
    let sea = u.shape.x;
    // the hills' shade on the water
    let sun = mix(1.0, relief(vec2<f32>(at.x, at.y + sea * 0.5)).z, 0.6);
    let block = vec2<i32>(at) / 16;
    if (u.shape.z == 0.0 || textureLoad(reach_tex, block, 0).r == 0.0) {
        return vec4<f32>(1.0 - sun);
    }
    var h = relief(at).x;
    for (var i = 0; i < 5; i++) {
        h = mix(h, relief(vec2<f32>(at.x, at.y + h * 0.5)).x, 0.8);
    }
    if (h > sea + 12.0) {
        return vec4<f32>(0.0);
    }
    let deep = max(sea - h, 0.0);
    let from_ = vec3<f32>(at.x, min(h, sea), at.y + h * 0.5);
    let soft = 0.018 * u.shadow.y;
    let size = vec2<f32>(textureDimensions(cast_tex)) * 2.0;
    let far = deep / SUNK.y;
    var most = 0.0;
    // what is under water: from the bed up
    var t = 2.0;
    for (var i = 0; i < 16; i++) {
        if (t > far || most > 0.985) {
            break;
        }
        let step = max(2.2, t * 0.12) * u.fine.z;
        most = max(most, plate(from_, SUNK, t, step, 0.0, soft * 2.5, size));
        t += step;
    }
    // and what is over it. The water scatters the light, so an edge is softer the deeper the bed is.
    let top = from_ + SUNK * far;
    most = max(most, hidden(vec3<f32>(top.x, sea, top.z), SUN / length(SUN.xz), 420.0, soft, 40, far * 1.1));
    let c = textureSampleLevel(cast_tex, smooth_clamp, top.xz / size, 2.6);
    let near = 0.35 * c.r * (1.0 - smoothstep(0.0, 24.0, deep));
    // light comes in from all around under water: less is missing where it is deep, and never none
    let left = mix(0.66, 1.0, exp(-deep / 60.0));
    return vec4<f32>(1.0 - sun * (1.0 - most * left) * (1.0 - near));
}

// What the bed's shadow leaves of the picture: bluer the deeper it is, as the red is lost first.
fn sunk(dark: f32, deep: f32, seen: u32) -> vec3<f32> {
    let hue = mix(vec3<f32>(0.36, 0.40, 0.50), vec3<f32>(0.34, 0.50, 0.66), clamp(deep / 60.0, 0.0, 1.0));
    return mix(vec3<f32>(1.0), hue, dark * mix(u.shadow.x, 1.0, 0.5 * step(0.001, u.shadow.x)) * select(1.0, 0.4, seen == 1u));
}

struct LightOut {
    @builtin(position) pos: vec4<f32>,
    // its place in map axes from the view's corner, and its radius
    @location(0) @interpolate(flat) at: vec4<f32>,
    // its colour, and whether it casts shadows
    @location(1) @interpolate(flat) rgb: vec4<f32>,
}

@vertex
fn light_vs(@builtin(vertex_index) i: u32, @location(0) at: vec4<f32>, @location(1) rgb: vec4<f32>) -> LightOut {
    // A light is as large as what gives it: one at the ground is a ball that stands out of it.
    let up = 5.0 + at.w * 0.10;
    let p = vec4<f32>(at.xy - origin(), 0.0, 0.0);
    // a ball's picture is a little higher than wide, as a row is half a step up
    let off = corner(i) * vec2<f32>(1.0, 1.12) * at.w - vec2<f32>(0.0, up * 0.5);
    return LightOut(place(at.xy + off), vec4<f32>(p.x, at.z + up, p.y + at.z * 0.5, at.w), rgb);
}

struct Lit {
    // what falls on the surface, and what it throws back like a mirror
    @location(0) falls: vec4<f32>,
    @location(1) shine: vec4<f32>,
}

// The way to the eye: the points that show in one pixel are along it.
const EYE = vec3<f32>(0.0, 0.8944272, 0.4472136);

@fragment
fn light_fs(i: LightOut) -> Lit {
    let s = textureLoad(shape_tex, vec2<i32>(i.pos.xy), 0);
    let p = point_of(at_frame(i.pos.xy), s.z);
    let to = i.at.xyz - p;
    let far = length(to);
    let x = max(1.0 - far / max(i.at.w, 1.0), 0.0);
    if (x <= 0.0) {
        return Lit(vec4<f32>(0.0), vec4<f32>(0.0));
    }
    let way = to / max(far, 0.01);
    let n = normal_of(s);
    let turned = dot(n, way);
    // it ends softly, and its middle is more than a flat disc when many are laid over each other
    var falls = x * x * (0.4 + 0.6 * x);
    var shine = 0.0;
    if (s.w == MODEL) {
        falls *= max((turned + 0.06) / 1.06, 0.0) * 1.25;
        let mid = normalize(way + EYE);
        shine = (pow(max(dot(n, mid), 0.0), 26.0) + 0.25 * pow(max(dot(n, mid), 0.0), 6.0)) * smoothstep(0.0, 0.2, turned) * x;
    } else if (s.w == WATER) {
        falls *= max((turned + 0.6) / 1.6, 0.0);
        shine = pow(max(dot(n, normalize(way + EYE)), 0.0), 60.0) * x * 0.5;
    } else {
        falls *= max((turned + 0.25) / 1.25, 0.0) * 1.1;
    }
    if (i.rgb.w != 0.0 && falls + shine > 0.004) {
        let across = max(length(to.xz), 0.5);
        // up to a little short of the light, which the thing that gives it may stand around
        let lit = 1.0 - hidden(p + n * 1.5, to / across, across - 7.0, 0.036 * u.shadow.y, 22, 0.0) * u.shadow.x;
        falls *= lit;
        shine *= lit;
    }
    return Lit(vec4<f32>(i.rgb.rgb * falls, 0.0), vec4<f32>(i.rgb.rgb * shine, 0.0));
}

// The next smaller size of the models that cast shadows.
@fragment
fn halve(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    // all of the larger one is on the smaller, also when its side is odd: they are read by the same places
    let size = max(textureDimensions(from_tex) / 2u, vec2<u32>(1u));
    return textureSampleLevel(from_tex, smooth_clamp, pos.xy / vec2<f32>(size), 0.0);
}

// ---- marks in the ground: how deep, and the light on the rim

struct MarkOut {
    @builtin(position) pos: vec4<f32>,
    // along from `a` and across, in pixels
    @location(0) at: vec2<f32>,
    // length, half width, phase, alpha
    @location(1) @interpolate(flat) how: vec4<f32>,
    // the way to the sun, along and across; what kind
    @location(2) @interpolate(flat) sun: vec3<f32>,
}

@vertex
fn mark_vs(@builtin(vertex_index) i: u32, @location(0) ends: vec4<f32>, @location(1) how: vec4<f32>) -> MarkOut {
    let d = ends.zw - ends.xy;
    let l = length(d);
    let along = select(vec2<f32>(1.0, 0.0), d / max(l, 0.001), l > 0.001);
    let across = vec2<f32>(-along.y, along.x);
    let c = corner(i);
    var at = vec2<f32>(select(l + 2.0, -2.0, c.x < 0.0), c.y * (how.x + 2.0));
    if (how.w == 3.0) {
        at = c * how.x * CRATER;
    }
    let sun = vec2<f32>(-0.954, 0.298);
    return MarkOut(place(ends.xy + along * at.x + across * at.y), at, vec4<f32>(l, how.xyz), vec3<f32>(dot(sun, along), dot(sun, across), how.w));
}

fn oval(p: vec2<f32>, mid: vec2<f32>, r: vec2<f32>) -> f32 {
    let q = (p - mid) / max(r, vec2<f32>(0.4));
    return 1.0 - smoothstep(0.65, 1.25, length(q));
}

fn pressed(at: vec2<f32>, how: vec4<f32>, kind: f32) -> f32 {
    let v = abs(at.y);
    if (kind == 2.0) {
        // a sole and a heel
        let sole = oval(at, vec2<f32>(how.x * 0.66, 0.0), vec2<f32>(how.x * 0.36, how.y));
        let heel = oval(at, vec2<f32>(how.x * 0.14, 0.0), vec2<f32>(how.x * 0.18, how.y * 0.75));
        return max(sole, heel);
    }
    let in_ = (1.0 - smoothstep(how.y - 0.6, how.y + 0.6, v)) * smoothstep(-0.5, 0.5, at.x) * (1.0 - smoothstep(how.x - 0.5, how.x + 0.5, at.x));
    if (kind == 1.0) {
        return in_ * (0.6 + 0.25 * bump(v, how.y * 0.5));
    }
    // the tread's bars
    let bar = 0.5 + 0.5 * cos((how.z + at.x) * TAU / 3.0);
    let edge = bump(v - how.y * 0.72, max(how.y * 0.22, 0.7));
    return in_ * (0.34 + 0.22 * bar + 0.20 * edge);
}

// A crater's quad, in its radii.
const CRATER = 2.3;

// The height of a crater at a place in its radii from its middle, in its depth: a bowl, a rim thrown up around it, and lumps. The noise
// is the map's, so no two are the same.
fn dish(p: vec2<f32>, m: vec2<f32>) -> f32 {
    let n = noise(m * 0.0043);
    let f = noise(m * 0.017);
    let r = length(p) * (1.0 + (n.x - 0.5) * 0.24 + (f.y - 0.5) * 0.12);
    let b = min(r / 0.84, 1.0);
    let ledge = 0.10 * smoothstep(0.42, 0.50, r) * (1.0 - smoothstep(0.60, 0.80, r));
    let rim = 0.46 * bump(r - 0.93, 0.12) * (0.7 + 0.6 * n.y);
    let lumps = (f.z - 0.5) * 0.15 * (1.0 - smoothstep(0.85, 1.6, r)) * smoothstep(0.15, 0.6, r);
    return -(1.0 - b * b) * (1.0 - 0.25 * b) + ledge + rim + lumps;
}

// Its slope to the right and down, as steep as it is drawn.
fn dish_slope(at: vec2<f32>, m: vec2<f32>, radius: f32) -> vec2<f32> {
    let d = max(0.025, 1.0 / radius);
    let p = at / radius;
    let x = dish(p + vec2<f32>(d, 0.0), m + vec2<f32>(d * radius, 0.0)) - dish(p - vec2<f32>(d, 0.0), m - vec2<f32>(d * radius, 0.0));
    let y = dish(p + vec2<f32>(0.0, d), m + vec2<f32>(0.0, d * radius)) - dish(p - vec2<f32>(0.0, d), m - vec2<f32>(0.0, d * radius));
    return vec2<f32>(x, y) / (2.0 * d) * 0.58;
}

// A crater's part of the marks: dark where it is burnt or turned from the sun, and light on what faces it.
fn crater(at: vec2<f32>, pos: vec2<f32>, radius: f32) -> vec2<f32> {
    let m = map_at(pos);
    let slope = dish_slope(at, m, radius);
    let sun = normalize(SUN);
    let facing = dot(normalize(vec3<f32>(-slope.x, 1.0, -slope.y)), sun) / sun.y - 1.0;
    let r = length(at) / radius;
    let grain = noise(m * 0.021);
    // soot in the bowl, and rays of it thrown out
    let way = at / max(length(at), 0.01);
    let ray = noise(way * 0.33 + (m - at) * 0.0007);
    let rays = smoothstep(0.46, 0.78, ray.x * 0.7 + ray.w * 0.3) * smoothstep(0.55, 0.95, r) * (1.0 - smoothstep(1.0, 2.2, r + (grain.x - 0.5) * 0.5));
    let soot = (1.0 - smoothstep(0.35, 1.45, r + (grain.y - 0.5) * 0.5)) * (0.30 + 0.22 * grain.z);
    let dark = soot + rays * 0.42 + clamp(-facing, 0.0, 1.0) * 0.72;
    return vec2<f32>(min(dark, 0.94), min(max(facing, 0.0) * 2.0, 1.0));
}

// The craters in the shape of the ground, for the lights: what is added to the normal.
@fragment
fn crater_fs(i: MarkOut) -> @location(0) vec4<f32> {
    let p = vec2<i32>(i.pos.xy);
    if (!is_ground(p) || (u.shape.z != 0.0 && (textureLoad(model_tex, p - u.view.xy, 0).r & 0xffu) != 0x80u)) {
        discard;
    }
    let slope = dish_slope(i.at, map_at(at_frame(i.pos.xy)), max(i.how.y, 1.0));
    return vec4<f32>(-slope / sqrt(1.0 + dot(slope, slope)) * clamp(i.how.w, 0.0, 1.0), 0.0, 0.0);
}

@fragment
fn mark_fs(i: MarkOut) -> @location(0) vec4<f32> {
    if (i.sun.z == 3.0) {
        return vec4<f32>(crater(i.at, at_frame(i.pos.xy), max(i.how.y, 1.0)), 0.0, 0.0) * clamp(i.how.w, 0.0, 1.0);
    }
    let deep = pressed(i.at, i.how, i.sun.z);
    // the wall of the mark that faces the sun is the one away from it: it is deeper on its sunny side
    let rim = max(pressed(i.at + i.sun.xy * 1.3, i.how, i.sun.z) - deep, 0.0);
    return vec4<f32>(deep * 0.65, rim * 0.5, 0.0, 0.0) * clamp(i.how.w, 0.0, 1.0);
}

// ---- smoke

struct PuffOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) off: vec2<f32>,
    // height, radius, seed, alpha
    @location(1) @interpolate(flat) how: vec4<f32>,
    @location(2) @interpolate(flat) rgb: vec3<f32>,
    @location(3) @interpolate(flat) light: vec3<f32>,
    @location(4) @interpolate(flat) way: vec2<f32>,
}

// The smoke is drawn at half the size.
@vertex
fn puff_vs(@builtin(vertex_index) i: u32, @location(0) at: vec4<f32>, @location(1) rgb: vec4<f32>, @location(2) light: vec4<f32>, @location(3) way: vec2<f32>) -> PuffOut {
    let c = corner(i) * 1.15;
    return PuffOut(place(at.xy + c * at.w), c, vec4<f32>(at.z, at.w, light.w, rgb.w), rgb.rgb, light.rgb, way);
}

@fragment
fn puff_fs(i: PuffOut) -> @location(0) vec4<f32> {
    let r = length(i.off);
    let seed = fract(sin(i.how.z * vec3<f32>(12.9898, 78.233, 37.719)) * 43758.547);
    let a = seed.x * TAU;
    let turned = vec2<f32>(cos(a) * i.off.x - sin(a) * i.off.y, sin(a) * i.off.x + cos(a) * i.off.y);
    let n = noise(turned * 0.13 + seed.yz);
    let fine = noise(turned * 0.31 + seed.zx + n.xy * 0.08);
    let lumps = n.z * 0.62 + fine.w * 0.38;
    let body = smoothstep(0.0, 0.5, 1.0 - r + (lumps - 0.5) * 1.05);
    var alpha = body * (1.0 - smoothstep(0.85, 1.15, r)) * i.how.w;
    // behind what is nearer to the eye
    let s = textureLoad(shape_tex, vec2<i32>(i.pos.xy * 2.0 * u.fine.x), 0);
    alpha *= 1.0 - smoothstep(4.0, 26.0, s.z - i.how.x - i.how.y * 0.5) * select(0.0, 1.0, s.w == MODEL);
    if (alpha < 0.002) {
        return vec4<f32>(0.0);
    }
    // a ball, with lumps
    let normal = normalize(vec3<f32>(i.off + (fine.xy - 0.5) * 0.9 + (n.xy - 0.5) * 0.7, 0.75));
    let sun = 0.62 + 0.5 * dot(normal, normalize(vec3<f32>(-0.62, -0.55, 0.6))) * (0.6 + 0.4 * lumps);
    let from_light = 0.45 + 0.55 * dot(normal.xy, i.way);
    let c = i.rgb * sun + i.light * max(from_light, 0.0) * (i.rgb * 0.8 + 0.12);
    return vec4<f32>(c / (1.0 + 0.25 * top_of(c)) * alpha, alpha);
}

// ---- wreckage: plates with six sides, drawn from the lowest up into the picture and its shape, so that they are lit and shaded as
// the models are

struct ShardOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) @interpolate(flat) normal: vec3<f32>,
    @location(1) h: f32,
    @location(2) @interpolate(flat) rgb: vec4<f32>,
}

struct ShardAt {
    // from its middle, on the map's axes
    p: vec3<f32>,
    n: vec3<f32>,
}

fn turned_by(v: vec3<f32>, a: vec3<f32>) -> vec3<f32> {
    let s = sin(a);
    let c = cos(a);
    let x = vec3<f32>(v.x, c.x * v.y - s.x * v.z, s.x * v.y + c.x * v.z);
    let y = vec3<f32>(c.y * x.x + s.y * x.z, x.y, -s.y * x.x + c.y * x.z);
    return vec3<f32>(c.z * y.x - s.z * y.y, s.z * y.x + c.z * y.y, y.z);
}

fn shard_corner(i: u32, size: f32, turn: vec4<f32>, least: f32) -> ShardAt {
    let face = i / 6u;
    var corners = array<u32, 6>(0u, 1u, 2u, 2u, 1u, 3u);
    let k = corners[i % 6u];
    let axis = face / 2u;
    let side = f32(face & 1u) * 2.0 - 1.0;
    let a = f32(k & 1u) * 2.0 - 1.0;
    let b = f32(k >> 1u) * 2.0 - 1.0;
    var n = vec3<f32>(side, 0.0, 0.0);
    var v = vec3<f32>(side, a, b);
    if (axis == 1u) {
        n = vec3<f32>(0.0, side, 0.0);
        v = vec3<f32>(b, side, a);
    } else if (axis == 2u) {
        n = vec3<f32>(0.0, 0.0, side);
        v = vec3<f32>(a, b, side);
    }
    // torn: each of its four corners is as far out as chance has it
    let id = turn.w * 41.0 + v.x * 2.3 + v.z * 5.1;
    let torn = 0.55 + 0.45 * fract(sin(vec2<f32>(id, id + 7.7)) * 4375.85);
    let half = vec3<f32>(size * 0.5 * torn.x, max(size * 0.05, 0.4), size * 0.34 * torn.y);
    return ShardAt(turned_by(v * max(half, vec3<f32>(least, 0.4, least)), turn.xyz), turned_by(n, turn.xyz));
}

@vertex
fn shard_vs(@builtin(vertex_index) i: u32, @location(0) at: vec4<f32>, @location(1) turn: vec4<f32>, @location(2) rgb: vec4<f32>) -> ShardOut {
    let c = shard_corner(i, at.w, turn, 0.6);
    if (dot(c.n, EYE) <= 0.0) {
        return ShardOut(vec4<f32>(2.0, 2.0, 0.0, 1.0), c.n, 0.0, rgb);
    }
    return ShardOut(place(at.xy + vec2<f32>(c.p.x, c.p.z - c.p.y * 0.5)), c.n, at.z + c.p.y, rgb);
}

// Whether a picture of an explosion hides what flies at a pixel: how far off either is isn't known, so the explosion is the nearer one.
// Most of the pixels around are to be its own: those spread along its edge hide nothing, and a gap in it shows nothing.
fn in_blast(p: vec2<i32>) -> bool {
    let k = i32(u.fine.x);
    var n = 0u;
    for (var i = 0; i < 9; i++) {
        n += (mask_at(p + vec2<i32>(i % 3 - 1, i / 3 - 1) * k) >> 6u) & 1u;
    }
    return n > 4u;
}

fn shard_seen(p: vec2<i32>, h: f32) -> u32 {
    let tag = mask_at(p);
    let seen = tag & 3u;
    if (seen == 0u || (tag & 128u) != 0u || in_blast(p)) {
        return 0u;
    }
    if (u.shape.z == 0.0) {
        return seen;
    }
    // a model that is higher at this pixel is nearer to the eye
    let m = textureLoad(model_tex, p - u.view.xy, 0).r;
    return select(seen, 0u, (m & 0xffu) != 0x80u && f32(m >> 16u) / 16.0 > h + 2.0);
}

fn glowing(heat: f32) -> vec3<f32> {
    return mix(vec3<f32>(0.85, 0.10, 0.02), vec3<f32>(1.0, 0.72, 0.30), heat) * heat;
}

struct ShardPixel {
    @location(0) colour: vec4<f32>,
    @location(1) shape: vec4<f32>,
}

@fragment
fn shard_fs(i: ShardOut) -> ShardPixel {
    let seen = shard_seen(vec2<i32>(i.pos.xy), i.h);
    if (seen == 0u) {
        discard;
    }
    let sun = normalize(SUN);
    let shine = pow(max(dot(i.normal, normalize(sun + EYE)), 0.0), 24.0);
    var c = i.rgb.rgb * (0.40 + 0.75 * max(dot(i.normal, sun), 0.0)) + 0.35 * shine;
    c = c * (1.0 - 0.5 * i.rgb.w) + glowing(i.rgb.w) * 1.3;
    if (seen == 1u) {
        c = vec3<f32>(luma(c) * 0.45);
    }
    return ShardPixel(vec4<f32>(c, 1.0), vec4<f32>(i.normal.xz, i.h, MODEL));
}

// What a hot one adds to the glow, whose picture is half as large.
@fragment
fn shard_hot(i: ShardOut) -> @location(0) vec4<f32> {
    let seen = shard_seen(vec2<i32>(i.pos.xy * 2.0 * u.fine.x), i.h);
    if (seen == 0u || i.rgb.w <= 0.02) {
        discard;
    }
    return vec4<f32>(dimmed(glowing(i.rgb.w) * 1.5, seen), 0.0);
}

struct PlateOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) h: f32,
}

// Among what flies in the field of what casts shadows: a texel is two pixels, and none is too small for one.
@vertex
fn plate_vs(@builtin(vertex_index) i: u32, @location(0) at: vec4<f32>, @location(1) turn: vec4<f32>) -> PlateOut {
    let c = shard_corner(i, at.w, turn, 1.2);
    let p = (at.xy - origin() + vec2<f32>(0.0, at.z * 0.5) + c.p.xz) / u.size.zw;
    return PlateOut(vec4<f32>(p.x * 2.0 - 1.0, 1.0 - p.y * 2.0, 0.0, 1.0), at.z + c.p.y);
}

@fragment
fn plate_fs(i: PlateOut) -> @location(0) vec4<f32> {
    return vec4<f32>(0.0, 0.0, 1.0, i.h);
}

// ---- cartridge cases: flat pictures that face the eye, each seen from its side, over the picture and the wreckage

struct CaseOut {
    @builtin(position) pos: vec4<f32>,
    // from its middle, along it to its mouth and across it
    @location(0) at: vec2<f32>,
    @location(1) @interpolate(flat) rgb: vec4<f32>,
    // half its length, half its thickness, and its height
    @location(2) @interpolate(flat) size: vec3<f32>,
    @location(3) @interpolate(flat) along: vec2<f32>,
}

@vertex
fn case_vs(@builtin(vertex_index) i: u32, @location(0) at: vec4<f32>, @location(1) rgb: vec4<f32>, @location(2) how: vec2<f32>) -> CaseOut {
    let along = vec2<f32>(cos(how.x), sin(how.x));
    // a small one is still seen
    let size = vec2<f32>(at.w * 0.5, max(at.w * how.y * 0.5, 0.75));
    let p = corner(i) * size;
    return CaseOut(place(at.xy + along * p.x + vec2<f32>(-along.y, along.x) * p.y), p, rgb, vec3<f32>(size, at.z), along);
}

// Along it from its base, how far across it (its edges are at -1 and 1), and whether it is in the groove.
fn case_outline(i: CaseOut) -> vec3<f32> {
    let long = i.size.x * 2.0;
    let x = i.at.x + i.size.x;
    let slim = 1.0 - smoothstep(0.30, 0.42, i.size.y / i.size.x);
    // the rim, the groove above it, the body and the neck, which a thick one hardly has: that is a gun's
    let rim = max(0.08 * long, 1.0);
    let groove = x >= rim && x < rim + 0.06 * long;
    var half = mix(0.90, 0.82, x / long) - mix(0.04, 0.26, slim) * smoothstep(0.66, 0.78, x / long);
    half = select(select(half, 0.80, groove), 1.0, x < rim);
    return vec3<f32>(x, i.at.y / max(half * i.size.y, 0.75), select(0.0, 1.0, groove));
}

@fragment
fn case_fs(i: CaseOut) -> @location(0) vec4<f32> {
    let long = i.size.x * 2.0;
    let o = case_outline(i);
    let x = o.x;
    let v = o.y;
    if (abs(v) > 1.0) {
        discard;
    }
    let seen = shard_seen(vec2<i32>(i.pos.xy), i.size.z);
    if (seen == 0u) {
        discard;
    }
    // round, of polished metal: a bright line along it, on the side of the light
    let n = vec3<f32>(vec2<f32>(-i.along.y, i.along.x) * v, sqrt(1.0 - v * v));
    let light = normalize(vec3<f32>(-0.55, -0.60, 0.75));
    let shine = pow(max(dot(n, normalize(light + vec3<f32>(0.0, 0.0, 1.0))), 0.0), 14.0);
    var c = i.rgb.rgb * (0.18 + 0.85 * max(dot(n, light), 0.0)) + vec3<f32>(1.0, 0.93, 0.72) * 0.7 * shine;
    if (o.z != 0.0) {
        c *= 0.5;
    }
    // the open mouth
    if (long - x < max(0.10 * long, 1.0) * sqrt(1.0 - 0.8 * v * v)) {
        c = i.rgb.rgb * 0.10;
    }
    if (seen == 1u) {
        c = vec3<f32>(luma(c) * 0.45);
    }
    return vec4<f32>(c, 1.0) * i.rgb.w;
}

// Its shape, so that the ground's marks and shadows and the water's colour are not laid over it. A shape can't be half there: as a
// case fades, more and more of its pixels (always the same ones, whatever its turn) are again what is under it.
@fragment
fn case_shape(i: CaseOut) -> @location(0) vec4<f32> {
    let cell = floor(i.at * u.fine.x);
    let first = fract(sin(dot(cell, vec2<f32>(12.9898, 78.233))) * 43758.547);
    if (abs(case_outline(i).y) > 1.0 || i.rgb.w <= first || shard_seen(vec2<i32>(i.pos.xy), i.size.z) == 0u) {
        discard;
    }
    return vec4<f32>(EYE.xz, i.size.z, MODEL);
}

// The picture as it is, to draw on.
@fragment
fn keep(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    return textureLoad(scene_tex, vec2<i32>(pos.xy), 0);
}

// ---- lens flares: each of their parts is a quad of light, drawn at half the size

struct FlareOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) off: vec2<f32>,
    @location(1) @interpolate(flat) rgb: vec3<f32>,
    @location(2) @interpolate(flat) kind: f32,
}

@vertex
fn flare_vs(@builtin(vertex_index) i: u32, @location(0) at: vec4<f32>, @location(1) rgb: vec4<f32>) -> FlareOut {
    let c = corner(i);
    return FlareOut(place(at.xy + c * at.zw), c, rgb.rgb, rgb.w);
}

@fragment
fn flare_fs(i: FlareOut) -> @location(0) vec4<f32> {
    let p = i.off;
    // a lens bends red, green and blue a little differently: each has a size of its own
    let split = vec3<f32>(1.0, 1.035, 1.075);
    let r = length(p) * split;
    var v = vec3<f32>(0.0);
    if (i.kind == 0.0) {
        // the star: a hot core, a soft veil, six long rays and many fine ones
        let a = atan2(p.y, p.x) + 0.26;
        let long = pow(abs(cos(a * 3.0)), 90.0);
        let fine = pow(abs(cos(a * 11.0 + sin(a * 5.0) * 1.3)), 24.0) * (0.55 + 0.45 * sin(a * 7.0));
        v = exp(-r * r * 110.0) * 1.8 + exp(-r * 8.0) * 0.65 + (long * exp(-r * 3.0) * 1.5 + fine * exp(-r * 5.5) * 0.9) * smoothstep(vec3<f32>(0.0), vec3<f32>(0.06), r);
        v *= 1.0 - smoothstep(vec3<f32>(0.6), vec3<f32>(1.0), r);
    } else if (i.kind == 1.0) {
        // the streak
        let y = p.y * p.y;
        v = (exp(-y * 260.0) * 0.85 + exp(-y * 22.0) * 0.16 * (1.0 - y)) * pow(max(1.0 - abs(p.x) * split, vec3<f32>(0.0)), vec3<f32>(2.6));
    } else if (i.kind == 2.0) {
        // a ghost: the picture of the lens's opening, six-sided, with a lighter edge
        let q = abs(p);
        let hex = max(q.x * 0.866 + q.y * 0.5, q.y) * vec3<f32>(1.0, 1.06, 1.13);
        v = (1.0 - smoothstep(vec3<f32>(0.80), vec3<f32>(0.92), hex)) * (0.45 + 0.55 * smoothstep(vec3<f32>(0.35), vec3<f32>(0.86), hex));
    } else {
        // the halo: a thin ring of the colours in turn
        let d = (length(p) - vec3<f32>(0.90, 0.865, 0.83)) / 0.032;
        v = exp(-d * d) * (0.6 + 0.4 * sin(atan2(p.y, p.x) * 3.0 + 1.0));
    }
    return vec4<f32>(i.rgb * v, 0.0);
}

// ---- glow

@fragment
fn bright(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let side = 2 * i32(u.fine.x);
    let p = vec2<i32>(pos.xy) * side;
    var sum = vec3<f32>(0.0);
    var most = vec3<f32>(0.0);
    for (var i = 0; i < side * side; i++) {
        let q = p + vec2<i32>(i % side, i / side);
        let m = mask_at(q);
        if ((m & 8u) == 0u || (m & 3u) == 0u) {
            continue;
        }
        let c = textureLoad(scene_tex, q, 0).rgb;
        let top = top_of(c);
        // the colour keeps its hue as it is made brighter than the screen can show; a beam's is made purer, and brighter still, as
        // its line is a pixel or two wide and all of its light is in the halo
        let hue = c / max(top, 0.01);
        var light = mix(hue * hue, vec3<f32>(1.0), 0.06) * smoothstep(0.18, 0.95, top) * 1.6;
        if ((m & 16u) != 0u) {
            light = hue * hue * hue * smoothstep(0.05, 0.6, top) * 5.0;
        }
        light = dimmed(light, m & 3u);
        sum += light / f32(side * side);
        most = max(most, light);
    }
    // half of the brightest pixel's, so that a thin thing keeps its light as the picture is made smaller
    return vec4<f32>(mix(sum, most, 0.5), 1.0);
}

@fragment
fn down(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let px = 1.0 / vec2<f32>(textureDimensions(from_tex));
    let at = pos.xy * 2.0 * px;
    var c = textureSampleLevel(from_tex, smooth_clamp, at, 0.0).rgb * 0.25;
    for (var i = 0u; i < 4u; i++) {
        c += textureSampleLevel(from_tex, smooth_clamp, at + corner(i) * px, 0.0).rgb * 0.125;
        let side = select(vec2<f32>(0.0, 2.0), vec2<f32>(2.0, 0.0), i < 2u) * corner(i).x;
        c += textureSampleLevel(from_tex, smooth_clamp, at + side * px, 0.0).rgb * 0.0625;
    }
    return vec4<f32>(c, 1.0);
}

@fragment
fn up(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let px = 1.0 / vec2<f32>(textureDimensions(from_tex));
    let at = pos.xy * 0.5 * px;
    var c = textureSampleLevel(from_tex, smooth_clamp, at, 0.0).rgb * 0.25;
    for (var i = 0u; i < 4u; i++) {
        let o = corner(i);
        c += textureSampleLevel(from_tex, smooth_clamp, at + o * px, 0.0).rgb * 0.0625;
    }
    c += textureSampleLevel(from_tex, smooth_clamp, at + vec2<f32>(px.x, 0.0), 0.0).rgb * 0.125;
    c += textureSampleLevel(from_tex, smooth_clamp, at - vec2<f32>(px.x, 0.0), 0.0).rgb * 0.125;
    c += textureSampleLevel(from_tex, smooth_clamp, at + vec2<f32>(0.0, px.y), 0.0).rgb * 0.125;
    c += textureSampleLevel(from_tex, smooth_clamp, at - vec2<f32>(0.0, px.y), 0.0).rgb * 0.125;
    return vec4<f32>(c, 1.0);
}

// ---- all of it

// The scene at a place between pixels, from those that take effects only: the interface is not bent into the world.
fn scene_near(at: vec2<f32>, here: vec3<f32>) -> vec3<f32> {
    if (u.turn.w != 0.0) {
        let p = vec2<i32>(floor(at));
        if ((mask_at(p) & 3u) == 0u) {
            return here;
        }
        return textureLoad(scene_tex, p, 0).rgb;
    }
    let base = floor(at - 0.5);
    let t = at - 0.5 - base;
    var sum = vec3<f32>(0.0);
    var all_ = 0.0;
    for (var i = 0u; i < 4u; i++) {
        let o = vec2<f32>(f32(i & 1u), f32(i >> 1u));
        let p = vec2<i32>(base + o);
        let w = mix(1.0 - t.x, t.x, o.x) * mix(1.0 - t.y, t.y, o.y);
        if ((mask_at(p) & 3u) != 0u) {
            sum += w * textureLoad(scene_tex, p, 0).rgb;
            all_ += w;
        }
    }
    if (all_ < 0.05) {
        return here;
    }
    return sum / all_;
}

@fragment
fn last(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let p = vec2<i32>(pos.xy);
    let at = at_frame(pos.xy);
    var c = textureLoad(scene_tex, p, 0).rgb;
    let seen = mask_at(p) & 3u;
    if (seen == 0u) {
        return vec4<f32>(c, 1.0);
    }
    var add = vec3<f32>(0.0);
    var moved = vec2<f32>(0.0);
    if (u.glow.w != 0.0) {
        var b = bend_at(at);
        let far = length(b.xy);
        // many rings at one place bend no farther than one can
        b = vec4<f32>(b.xy * min(1.0, 64.0 / max(far, 0.001)), min(b.z, 0.7), min(b.w, 0.3));
        if (dot(b.xy, b.xy) > 0.0025) {
            c = scene_near(pos.xy + b.xy * u.fine.x, c);
            moved = b.xy;
        }
        add += dimmed((c * 0.8 + 0.25) * b.z, seen);
        c *= 1.0 - b.w;
    }
    let uv = at / u.size.xy;
    let what = textureLoad(shape_tex, p, 0).w;
    let gives = (mask_at(p) & 8u) != 0u;
    // what a pixel shows of the picture may come from beside it
    let q = clamp(p + vec2<i32>(round(moved * u.fine.x)), u.view.xy, u.view.zw - 1);
    if (u.land.z != 0.0 && what == GROUND && is_ground(q)) {
        let k = textureLoad(mark_tex, q, 0).rg;
        c *= 1.0 - 0.80 * k.r * select(1.0, 0.5, seen == 1u);
        c *= 1.0 + 0.90 * k.g * select(1.0, 0.5, seen == 1u);
    }
    if (u.shadow.z != 0.0 && !gives) {
        let dark = (1.0 - textureLoad(shade_tex, q, 0).r) * u.shadow.x * select(1.0, 0.4, seen == 1u);
        c *= mix(vec3<f32>(1.0), select(vec3<f32>(0.36, 0.40, 0.50), vec3<f32>(0.50, 0.53, 0.60), what == MODEL), dark);
    }
    if (what == WATER && u.more.w == 0.0 && !gives) {
        // no effects of the water have laid them under it
        c *= sunk(bed_at(at + moved), 30.0, seen);
    }
    if (u.glow.z != 0.0) {
        let l = textureLoad(light_tex, p, 0).rgb;
        let many = u.crowd.y;
        let shine = textureLoad(shine_tex, p, 0).rgb * (1.0 - 0.6 * many);
        // The light multiplies what the surface is, so that its hue and texture stay; much of it is held.
        // Where many add up they colour the place more than they brighten it, so that what stands there can be seen.
        let bright = max(top_of(l), 0.0001);
        let hue = pow(l / bright, vec3<f32>(1.7));
        let held = mix(l / (1.0 + 0.22 * bright), hue * 0.55 * (1.0 - exp(-bright)), many);
        if (what == MODEL) {
            add += dimmed(held * (c * 2.6 + 0.012) + shine / (1.0 + 0.5 * top_of(shine)) * (c * 0.7 + 0.22), seen);
        } else {
            add += dimmed(held * (c * 2.3 + 0.045) + held * min(top_of(l), 1.5) * 0.10 * (1.0 - many) + shine * 0.25, seen);
        }
    }
    if (u.land.w != 0.0) {
        let k = textureSampleLevel(smoke_tex, smooth_clamp, uv, 0.0);
        let part = select(1.0, 0.45, seen == 1u);
        let body = select(k.rgb, vec3<f32>(luma(k.rgb)) * 0.7, seen == 1u);
        c = c * (1.0 - k.a * part) + body * part;
        add *= 1.0 - k.a * part;
    }
    if (u.glow.x > 0.0) {
        // raised so that a single shell has a halo, and held so that a large fire doesn't whiten all around it
        let tag = mask_at(p);
        var g = textureSampleLevel(glow_tex, smooth_clamp, uv, 0.0).rgb * u.glow.y * select(7.0, 1.2, (tag & 24u) == 8u);
        let much = top_of(g);
        g = g / (1.0 + 0.8 * much) * u.glow.x;
        if (what == MODEL && !gives) {
            // a hull in front of the light is lit by it above, and keeps its look
            g *= 0.3;
        }
        // among many fires it is a coloured rim on each, not a mist over all
        g = mix(g, pow(g / max(top_of(g), 0.0001), vec3<f32>(1.6)) * top_of(g) * 0.4, u.crowd.y);
        // On bright ground there is no room for more light: the halo shows as its hue there.
        let tint = 0.6 * (1.0 - exp(-1.6 * top_of(g))) * smoothstep(0.35, 0.95, luma(c)) * select(1.0, 0.25, seen == 1u);
        c *= 1.0 - tint * (1.0 - g / max(top_of(g), 0.0001));
        add += dimmed(g, seen);
    }
    if (u.turn.z != 0.0) {
        // it is in the lens, so over all of the world; held by its hue, so that many don't whiten the picture
        let f = textureSampleLevel(flare_tex, smooth_clamp, uv, 0.0).rgb;
        add += f / (1.0 + 0.55 * top_of(f));
    }
    // The soft end of the scale: nothing added leaves a colour as it is, and however much is added, by its hue, some of the
    // picture's contrast stays.
    add += max(c - vec3<f32>(1.0), vec3<f32>(0.0));
    let top = top_of(add);
    if (top > 0.9) {
        add *= (0.9 + 0.8 * (1.0 - exp(-(top - 0.9) / 0.8))) / top;
    }
    var out = 1.0 - (1.0 - min(c, vec3<f32>(1.0))) * exp(-add);
    if (u.web.y != 0.0 && (mask_at(p) & 16u) != 0u) {
        // a beam itself is white-hot, whatever light is around it
        let own = textureLoad(scene_tex, p, 0).rgb;
        let core = mix(own / max(top_of(own), 0.05), vec3<f32>(1.0), 0.78);
        out = mix(out, core, 0.94 * min(u.glow.x, 1.0) * select(1.0, 0.3, seen == 1u));
    }
    if (u.grade.w != 0.0) {
        out = graded(out);
    }
    return vec4<f32>(out, 1.0);
}

// The picture's colours: turned around the grays, then their saturation and contrast.
fn graded(c: vec3<f32>) -> vec3<f32> {
    let k = vec3<f32>(0.57735027);
    let s = sin(u.grade.x);
    let co = cos(u.grade.x);
    var o = c * co + cross(k, c) * s + k * dot(k, c) * (1.0 - co);
    o = mix(vec3<f32>(luma(o)), o, u.grade.y);
    o = clamp((o - 0.42) * u.grade.z + 0.42, vec3<f32>(0.0), vec3<f32>(1.0));
    return clamp(mix(o, u.flash.rgb, clamp(u.flash.a, 0.0, 1.0)), vec3<f32>(0.0), vec3<f32>(1.0));
}

// ---- the view moved as a whole

// The picture under what stays, by the frame's palette.
@fragment
fn paint(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let i = textureLoad(index_tex, vec2<i32>(pos.xy), 0).r;
    return vec4<f32>(vec3<f32>(textureLoad(palette_tex, vec2<i32>(i32(i), 0), 0).rgb) / 255.0, 1.0);
}

// The picture at a place between pixels of the view, by the Catmull-Rom spline (nine reads between pixels for its sixteen), held to
// the colours of the four pixels around, so that hard edges get no ghosts beside them. At a pixel's middle it is that pixel.
fn view_at(at: vec2<f32>) -> vec3<f32> {
    let low = vec2<f32>(u.view.xy) + 0.5;
    let high = vec2<f32>(u.view.zw) - 0.5;
    let base = floor(at - 0.5) + 0.5;
    let f = at - base;
    let w0 = f * (-0.5 + f * (1.0 - 0.5 * f));
    let w1 = 1.0 + f * f * (-2.5 + 1.5 * f);
    let w2 = f * (0.5 + f * (2.0 - 1.5 * f));
    let w3 = f * f * (-0.5 + 0.5 * f);
    let mid = w1 + w2;
    let px = 1.0 / (u.size.xy * u.fine.x);
    var x = array<vec2<f32>, 3>(clamp(base - 1.0, low, high), clamp(base + w2 / mid, low, high), clamp(base + 2.0, low, high));
    var w = array<vec2<f32>, 3>(w0, mid, w3);
    var c = vec3<f32>(0.0);
    for (var j = 0; j < 3; j++) {
        for (var i = 0; i < 3; i++) {
            c += w[i].x * w[j].y * textureSampleLevel(from_tex, smooth_clamp, vec2<f32>(x[i].x, x[j].y) * px, 0.0).rgb;
        }
    }
    let p = vec2<i32>(clamp(base, low, high));
    let q = vec2<i32>(clamp(base + 1.0, low, high));
    let a = textureLoad(from_tex, p, 0).rgb;
    let b = textureLoad(from_tex, vec2<i32>(q.x, p.y), 0).rgb;
    let d = textureLoad(from_tex, vec2<i32>(p.x, q.y), 0).rgb;
    let e = textureLoad(from_tex, q, 0).rgb;
    return clamp(c, min(min(a, b), min(d, e)), max(max(a, b), max(d, e)));
}

@fragment
fn move_view(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let p = vec2<i32>(pos.xy);
    if ((mask_at(p) & 32u) != 0u) {
        return textureLoad(scene_tex, p, 0);
    }
    let d = at_frame(pos.xy) - u.pivot.xy;
    let at = (u.pivot.zw + vec2<f32>(u.turn.x * d.x + u.turn.y * d.y, u.turn.x * d.y - u.turn.y * d.x)) * u.fine.x;
    if (u.turn.w != 0.0) {
        return vec4<f32>(textureLoad(from_tex, clamp(vec2<i32>(floor(at)), u.view.xy, u.view.zw - 1), 0).rgb, 1.0);
    }
    return vec4<f32>(view_at(at), 1.0);
}
