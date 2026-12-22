//! The palette and the tables derived from it.

pub struct Tables {
    pub pal: Vec<u8>,      // 1024 bytes
    pub blend: Vec<u8>,    // 65536
    pub shade: Vec<u8>,    // 32 * 256
    pub light: Vec<u8>,    // 32 * 256
    pub gray: Vec<u8>,     // 256
    pub tint: Vec<u8>,     // 256
}

struct Order {
    idx: [u8; 256],
    sum: [i32; 256],
}

fn nearest(pal: &[u8], ord: &Order, r: i32, g: i32, b: i32) -> u8 {
    let s = r + g + b;
    let mut best: Option<(i32, u8)> = None;
    let mut first_above: Option<u8> = None;
    for p in 0..256 {
        let sum = ord.sum[p];
        if sum > s + 40 {
            if first_above.is_none() {
                first_above = Some(ord.idx[p]);
            }
            break;
        }
        if sum < s - 40 {
            continue;
        }
        let i = ord.idx[p] as usize;
        let dr = pal[4 * i] as i32 - r;
        let dg = pal[4 * i + 1] as i32 - g;
        let db = pal[4 * i + 2] as i32 - b;
        let d = dr * dr + dg * dg + db * db;
        match best {
            Some((bd, _)) if d >= bd => {}
            _ => best = Some((d, ord.idx[p])),
        }
    }
    match best {
        Some((_, i)) => i,
        None => first_above.unwrap_or(0),
    }
}

impl Tables {
    pub fn new(pal: Vec<u8>) -> Tables {
        let mut ord = Order { idx: [0; 256], sum: [0; 256] };
        for p in 0..256 {
            ord.idx[p] = p as u8;
            ord.sum[p] = pal[4 * p] as i32 + pal[4 * p + 1] as i32 + pal[4 * p + 2] as i32;
        }
        for k in 0..256 {
            for j in k + 1..256 {
                if ord.sum[k] > ord.sum[j] {
                    ord.sum.swap(k, j);
                    ord.idx.swap(k, j);
                }
            }
        }
        let mut blend = vec![0u8; 65536];
        for a in 0..256usize {
            for b in 0..256usize {
                blend[a * 256 + b] = if a == b {
                    a as u8
                } else if b < a {
                    blend[b * 256 + a]
                } else {
                    let r = (pal[4 * a] as i32 + pal[4 * b] as i32) / 2;
                    let g = (pal[4 * a + 1] as i32 + pal[4 * b + 1] as i32) / 2;
                    let bl = (pal[4 * a + 2] as i32 + pal[4 * b + 2] as i32) / 2;
                    nearest(&pal, &ord, r, g, bl)
                };
            }
        }
        let mut light = vec![0u8; 8192];
        for r in 0..32usize {
            let f = 1.0f64 + (r as f64) * 0.03333333333333333f64;
            for i in 0..256usize {
                let c = |k: usize| -> i32 { ((pal[4 * i + k] as f64 * f) as i32).min(255) };
                light[r * 256 + i] = nearest(&pal, &ord, c(0), c(1), c(2));
            }
        }
        let mut shade = vec![0u8; 8192];
        let mut gfac = 0.0f64;
        for r in 0..32usize {
            if r > 0 {
                gfac += 0.06875f64;
            }
            for i in 0..256usize {
                let c = |k: usize| -> i32 { ((pal[4 * i + k] as f64 * gfac) as i32).min(255) };
                shade[r * 256 + i] = nearest(&pal, &ord, c(0), c(1), c(2));
            }
        }
        let mut gray = vec![0u8; 256];
        let mut tint = vec![0u8; 256];
        for i in 0..256usize {
            let g = (pal[4 * i] as i32 + pal[4 * i + 1] as i32 + pal[4 * i + 2] as i32) / 3;
            gray[i] = nearest(&pal, &ord, g, g, g);
            let b = if pal[4 * i + 2] as i32 / 2 + 60 > 255 { 255 } else { pal[4 * i + 2] as i32 / 2 + 50 };
            tint[i] = nearest(&pal, &ord, pal[4 * i] as i32 / 2, pal[4 * i + 1] as i32 / 2, b);
        }
        Tables { pal, blend, shade, light, gray, tint }
    }
}
