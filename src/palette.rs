//! Picks a scene's colours from the album cover.

pub type Rgb = [f32; 3];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    pub deep: Rgb,
    pub main: Rgb,
    pub second: Rgb,
    pub text: Rgb,
}

impl Default for Palette {
    fn default() -> Self {
        Palette { deep: [0.05, 0.08, 0.14], main: [0.93, 0.46, 0.34], second: [0.20, 0.50, 0.60], text: [1.0, 0.96, 0.90] }
    }
}

pub fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

fn from_hsv(h: f32, s: f32, v: f32) -> Rgb {
    let f = |n: f32| {
        let k = (n + h.rem_euclid(360.0) / 60.0) % 6.0;
        v - v * s * k.min(4.0 - k).clamp(0.0, 1.0)
    };
    [f(5.0), f(3.0), f(1.0)]
}

fn to_hsv([r, g, b]: Rgb) -> (f32, f32, f32) {
    let (hi, lo) = (r.max(g).max(b), r.min(g).min(b));
    let d = hi - lo;
    let h = if d == 0.0 {
        0.0
    } else if hi == r {
        60.0 * ((g - b) / d).rem_euclid(6.0)
    } else if hi == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    (h, if hi == 0.0 { 0.0 } else { d / hi }, hi)
}

impl Palette {
    /// `px` is BGRA, four bytes a pixel.
    pub fn from_bgra(px: &[u8]) -> Self {
        const N: usize = 24;
        // Per hue: weight, saturation and brightness, both weighted.
        let mut bins = [[0f32; 3]; N];
        for p in px.chunks_exact(4) {
            let (h, s, v) = to_hsv([p[2], p[1], p[0]].map(|c| c as f32 / 255.0));
            let w = s * v;
            let bin = &mut bins[(h / 15.0) as usize % N];
            *bin = [bin[0] + w, bin[1] + s * w, bin[2] + v * w];
        }
        let all: f32 = bins.iter().map(|b| b[0]).sum();
        if all < px.len() as f32 / 4.0 * 0.03 {
            // A black and white cover.
            return Palette { deep: [0.07, 0.075, 0.09], main: [0.78, 0.80, 0.84], second: [0.42, 0.45, 0.51], text: [1.0; 3] };
        }
        let best = |skip: &dyn Fn(usize) -> bool| (0..N).filter(|&i| !skip(i)).max_by(|&a, &b| bins[a][0].total_cmp(&bins[b][0])).unwrap();
        let a = best(&|_| false);
        let c = best(&|i| i.abs_diff(a).min(N - i.abs_diff(a)) < 3);
        let (h, s, v) = (a as f32 * 15.0 + 7.5, bins[a][1] / bins[a][0], bins[a][2] / bins[a][0]);
        let h2 = if bins[c][0] > all * 0.04 { c as f32 * 15.0 + 7.5 } else { h + 40.0 };
        Palette {
            deep: from_hsv(h, s.min(0.6), 0.13),
            main: from_hsv(h, (s + 0.1).min(0.8), v.max(0.8)),
            second: from_hsv(h2, s.min(0.7), 0.62),
            text: from_hsv(h, 0.08, 1.0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hsv_round_trips() {
        for c in [[1.0, 0.0, 0.0], [0.2, 0.7, 0.4], [0.3, 0.1, 0.9]] {
            let (h, s, v) = to_hsv(c);
            assert!(from_hsv(h, s, v).iter().zip(c).all(|(a, b)| (a - b).abs() < 1e-4));
        }
    }

    #[test]
    fn follows_the_cover() {
        let red = Palette::from_bgra(&[20, 20, 220, 255].repeat(50));
        assert!(red.main[0] > 0.7 && red.main[2] < 0.4);
        let grey = Palette::from_bgra(&[90, 90, 90, 255].repeat(50));
        assert!((grey.main[0] - grey.main[2]).abs() < 0.1);
    }
}
