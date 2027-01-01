//! The wallpapers. Each one draws a whole frame from the song and the clock.

use crate::{
    gfx::{Face, Gfx},
    more, places, worlds,
    palette::{Palette, Rgb, mix},
    song::{Line, Song},
};
use std::f32::consts::TAU;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap;

pub const NAMES: [&str; 22] = [
    "Aurora", "Orbit", "Skyline", "Tide", "Departures", "My photo", "Magnets", "Marquee", "Blueprint", "Pulse", "Typewriter", "Dial",
    "Fireflies", "Lanterns", "Patchwork", "Stargazer", "Source", "Campy", "Texty", "Rainy Window", "Arcade", "Cassette",
];
/// A sentence on each, for the window.
pub const ABOUT: [&str; NAMES.len()] = [
    "Slow curtains of light in the colours of the cover.",
    "The cover spins like a record while the words circle it.",
    "A city at night with the lyrics lit above the rooftops.",
    "Words float on the waves as the sun goes down.",
    "A station board that flips each line into place.",
    "Your own picture, with the lyrics over it.",
    "Toy letters snap onto the fridge door.",
    "A theatre sign puts up one big word at a time.",
    "Words are drafted on blue paper and measured as they are sung.",
    "A glowing trace of the sound, with words that jump to it.",
    "Every line is struck onto paper, key by key.",
    "A real clock that lights up second by second.",
    "Fireflies gather to light each word in a night meadow.",
    "Each word is let go in a paper lantern over a lake.",
    "Every word is a scrap of cloth, sewn onto denim.",
    "An open night sky where each word names the next star of a real constellation.",
    "The song as a small Rust program, typed out while its terminal plays it.",
    "A pixel singer by the fire, whose words drift up over the hills.",
    "Lyrics arrive as messages from two sides, with the next line waiting as a draft.",
    "Words wiped into a fogged window, with the city lights showing through.",
    "A small ship blasts each word into light, wave after wave.",
    "The reels wind through the song while the words are penned on the label.",
];
pub const PHOTO: usize = 5;
/// Words take a moment to light up, so they start this many seconds early.
pub const LEAD: f64 = 0.1;

/// The song as a scene should show it: whole lines, unless the user or the scene wants single words.
pub fn timed(scene: usize, words: bool, song: &Song) -> Song {
    match scene {
        // Marquee has room for one word only.
        7 => song.clone(),
        _ if words => song.clone(),
        // Typewriter, Source and Campy type, letter after letter. Stargazer draws from star to star.
        // The last three write or shoot word after word.
        10 | 15 | 16 | 17 | 19..=21 => song.by_line(0.025),
        _ => song.by_line(0.008),
    }
}

pub const WHITE: Rgb = [1.0; 3];
pub const BLACK: Rgb = [0.0; 3];

pub struct Frame<'a> {
    pub song: &'a Song,
    /// Where the song is, in seconds.
    pub pos: f64,
    /// Seconds the wallpaper has run, for movement that never stops.
    pub time: f32,
    pub level: f32,
    pub pal: Palette,
    pub cover: Option<&'a ID2D1Bitmap>,
    pub blur: Option<&'a ID2D1Bitmap>,
    pub photo: Option<&'a ID2D1Bitmap>,
}

impl Frame<'_> {
    /// What to write now: the line being sung, or the title as if already sung.
    pub fn line(&self) -> (Line, Option<&Line>) {
        let (now, next) = self.song.at(self.pos);
        let title = || Line::new(-100.0, -99.0, if self.song.title.is_empty() { "Play a song" } else { &self.song.title });
        (now.cloned().unwrap_or_else(title), next)
    }

    /// 0 before word `i` is sung, 1 a moment after.
    pub fn sung(&self, l: &Line, i: usize, over: f64) -> f32 {
        ease(((self.pos - l.at[i]) / over).clamp(0.0, 1.0) as f32)
    }

    pub fn credit(&self) -> String {
        match (self.song.title.as_str(), self.song.artist.as_str()) {
            (t, "") => t.to_owned(),
            (t, a) => format!("{t}  ·  {a}"),
        }
    }
}

pub fn ease(t: f32) -> f32 {
    1.0 - (1.0 - t).powi(3)
}

/// A steady pseudo-random number from 0 to 1.
pub fn dice(n: u32) -> f32 {
    let mut x = n.wrapping_mul(0x9E37_79B9) ^ 0x5bd1_e995;
    x = (x ^ (x >> 15)).wrapping_mul(0x85eb_ca6b);
    x = (x ^ (x >> 13)).wrapping_mul(0xc2b2_ae35);
    ((x ^ (x >> 16)) & 0xffff) as f32 / 65535.0
}

pub struct Placed {
    pub x: f32,
    pub y: f32,
    pub w: f32,
}

/// Wraps words into rows, shrinking them until they fit. Positions are top left
/// corners from (0, 0); also gives the size used, the row height and the total height.
pub fn wrap(g: &Gfx, words: &[String], face: Face, mut size: f32, width: f32, rows: usize, centred: bool) -> (Vec<Placed>, f32, f32, f32) {
    loop {
        let gap = size * 0.27;
        let step = size * 1.12;
        let (mut out, mut row, mut x, mut first) = (Vec::with_capacity(words.len()), 0, 0.0, 0);
        let mut widest: f32 = 0.0;
        let centre = |out: &mut Vec<Placed>, first: usize, end: f32| {
            if centred {
                out[first..].iter_mut().for_each(|p| p.x += (width - end) / 2.0);
            }
        };
        for word in words {
            let w = g.measure(word, face, size).0;
            widest = widest.max(w);
            if x > 0.0 && x + w > width {
                centre(&mut out, first, x - gap);
                (x, first, row) = (0.0, out.len(), row + 1);
            }
            out.push(Placed { x, y: row as f32 * step, w });
            x += w + gap;
        }
        centre(&mut out, first, x - gap);
        if (row < rows && widest <= width) || size < 14.0 {
            return (out, size, step, (row + 1) as f32 * step);
        }
        size *= 0.9;
    }
}

pub fn draw(scene: usize, g: &Gfx, f: &Frame) {
    match scene {
        1 => orbit(g, f),
        2 => skyline(g, f),
        3 => tide(g, f),
        4 => departures(g, f),
        PHOTO => photo(g, f),
        6 => more::magnets(g, f),
        7 => more::marquee(g, f),
        8 => more::blueprint(g, f),
        9 => more::pulse(g, f),
        10 => more::typewriter(g, f),
        11 => more::dial(g, f),
        12 => more::fireflies(g, f),
        13 => more::lanterns(g, f),
        14 => more::patchwork(g, f),
        15 => worlds::stargazer(g, f),
        16 => worlds::source(g, f),
        17 => worlds::campy(g, f),
        18 => worlds::penpal(g, f),
        19 => places::rain(g, f),
        20 => places::arcade(g, f),
        21 => places::cassette(g, f),
        _ => aurora(g, f),
    }
}

/// Slow curtains of light in the cover's colours, with large words low on the left.
fn aurora(g: &Gfx, f: &Frame) {
    let ((w, h), p, t) = (g.size(), f.pal, f.time);
    let u = h / 1080.0;
    g.clear(p.deep);
    for i in 0..6 {
        let n = i as f32;
        let x = w * (0.5 + 0.48 * (t * (0.035 + n * 0.008) + n * 1.9).sin());
        let y = h * (0.30 + 0.24 * (t * (0.05 - n * 0.005) + n * 2.7).cos());
        let c = if i % 2 == 0 { p.main } else { p.second };
        let swell = 1.0 + f.level * 0.12;
        g.glow(x, y, w * 0.34 * swell, h * (0.42 + 0.05 * n) * swell, c, 0.30 + f.level * 0.10);
    }
    for i in 0..70 {
        let y = (dice(i) + t * 0.004 * (0.4 + dice(i + 500))).fract();
        let blink = 0.5 + 0.5 * (t * (0.5 + dice(i + 900)) + i as f32).sin();
        g.disc(dice(i + 200) * w, (1.0 - y) * h, (0.8 + dice(i + 700) * 1.6) * u, p.text, 0.12 + 0.3 * blink);
    }
    g.fade(0.0, h * 0.45, w, h * 0.55, (p.deep, 0.0), (p.deep, 0.9));

    let (line, next) = f.line();
    let (at, size, _, tall) = wrap(g, &line.words, Face::Loud, 118.0 * u, w * 0.74, 3, false);
    let (left, top) = (w * 0.075, h * 0.775 - tall);
    for (i, (word, q)) in line.words.iter().zip(&at).enumerate() {
        let k = f.sung(&line, i, 0.35);
        g.text(word, Face::Loud, size, left + q.x, top + q.y + (1.0 - k) * 10.0 * u, p.text, 0.22 + 0.78 * k);
    }
    if let Some(n) = next.filter(|n| !n.words.is_empty()) {
        g.text(&n.words.join(" "), Face::Plain, 30.0 * u, left, h * 0.83, p.text, 0.5);
    }
    g.text(&f.credit(), Face::Plain, 21.0 * u, left, h * 0.90, mix(p.main, WHITE, 0.35), 0.85);
}

/// The cover spins as a record, and the line travels around it.
fn orbit(g: &Gfx, f: &Frame) {
    let ((w, h), p, t) = (g.size(), f.pal, f.time);
    let (u, cx, cy) = (h / 1080.0, w / 2.0, h / 2.0);
    g.clear(p.deep);
    if let Some(b) = f.blur {
        g.cover(b, 0.0, 0.0, w, h, 0.35);
    }
    g.glow(cx, cy, h * (0.85 + f.level * 0.08), h * (0.85 + f.level * 0.08), p.main, 0.22);

    let r = 215.0 * u * (1.0 + f.level * 0.025);
    for i in 0..3 {
        let grow = i as f32 / 3.0;
        g.ring(cx, cy, r + (190.0 + grow * 210.0) * u, 1.5 * u, p.text, 0.16 - grow * 0.1);
        let a = t * (0.16 - grow * 0.09) + i as f32 * 2.2;
        let far = r + (190.0 + grow * 210.0) * u;
        g.disc(cx + far * a.cos(), cy + far * a.sin(), (7.0 + 5.0 * f.level) * u, p.second, 0.95);
    }
    g.disc(cx, cy, r * 1.28, [0.04, 0.04, 0.05], 0.96);
    for i in 0..9 {
        g.ring(cx, cy, r * (1.03 + i as f32 * 0.027), 1.0 * u, WHITE, 0.07);
    }
    match f.cover {
        Some(b) => g.round_cover(b, cx, cy, r, (t * 12.0) % 360.0),
        None => g.disc(cx, cy, r, p.main, 1.0),
    }
    g.disc(cx, cy, r * 0.09, p.deep, 1.0);

    // Letters stand on a circle, the middle of the line at the top.
    let (line, next) = f.line();
    let around = r * 1.28 + 78.0 * u;
    let mut size = 74.0 * u;
    let letters = |size: f32| -> Vec<(String, usize, f32)> {
        let mut out = Vec::new();
        for (i, word) in line.words.iter().enumerate() {
            out.extend(word.chars().map(|c| (c.to_string(), i, g.measure(&c.to_string(), Face::Loud, size).0 + size * 0.03)));
            out.push((String::new(), i, size * 0.32));
        }
        out.pop();
        out
    };
    let mut row = letters(size);
    while row.iter().map(|l| l.2).sum::<f32>() > around * TAU * 0.86 && size > 16.0 {
        size *= 0.92;
        row = letters(size);
    }
    let full: f32 = row.iter().map(|l| l.2).sum();
    let mut x = -full / 2.0;
    for (s, i, wide) in &row {
        if !s.is_empty() {
            let deg = ((x + wide / 2.0) / around).to_degrees();
            let k = f.sung(&line, *i, 0.3);
            g.turned(deg, cx, cy, || g.text_mid(s, Face::Loud, size, cx, cy - around - (1.0 - k) * 8.0 * u, mix(p.text, WHITE, k), 0.25 + 0.75 * k));
        }
        x += wide;
    }
    if let Some(n) = next.filter(|n| !n.words.is_empty()) {
        g.text_mid(&n.words.join(" "), Face::Plain, 28.0 * u, cx, h * 0.93, p.text, 0.5);
    }
    g.text(&f.credit(), Face::Plain, 20.0 * u, 60.0 * u, 50.0 * u, p.text, 0.65);
}

/// A city at night whose windows follow the sound, under a neon sign.
fn skyline(g: &Gfx, f: &Frame) {
    let ((w, h), p, t) = (g.size(), f.pal, f.time);
    let u = h / 1080.0;
    g.fade(0.0, 0.0, w, h, (mix(p.deep, BLACK, 0.45), 1.0), (mix(p.deep, p.second, 0.55), 1.0));
    for i in 0..110 {
        let blink = 0.55 + 0.45 * (t * (0.4 + dice(i)) + i as f32 * 1.3).sin();
        g.disc(dice(i + 40) * w, dice(i + 90) * h * 0.6, (0.7 + dice(i + 10)) * u, WHITE, 0.5 * blink);
    }
    let (mx, my, mr) = (w * 0.86, h * 0.17, 82.0 * u);
    g.glow(mx, my, mr * 3.2, mr * 3.2, p.main, 0.28 + f.level * 0.14);
    match f.cover {
        Some(b) => g.round_cover(b, mx, my, mr, 0.0),
        None => g.disc(mx, my, mr, mix(p.main, WHITE, 0.5), 1.0),
    }

    for layer in 0..3u32 {
        let near = layer as f32 / 2.0;
        let wall = mix(mix(p.deep, p.second, 0.42), mix(p.deep, BLACK, 0.55), near);
        let lamp = mix(p.main, [1.0, 0.86, 0.55], 0.55);
        let (mut x, mut n) = (-20.0 * u, layer * 1000);
        while x < w {
            let wide = (70.0 + dice(n) * 90.0) * u * (0.8 + near * 0.4);
            // The front row bobs like the bars of an equaliser.
            let bob = f.level * near * 34.0 * (0.3 + 0.7 * (t * 5.0 + n as f32 * 1.7).sin().abs());
            let tall = (330.0 - near * 130.0 + dice(n + 300) * 190.0 + bob) * u;
            let top = h - tall;
            g.bar(x, top, wide - 3.0 * u, tall, wall, 1.0);
            if dice(n + 600) > 0.7 {
                g.bar(x + wide * 0.48, top - 34.0 * u, 3.0 * u, 34.0 * u, wall, 1.0);
                g.disc(x + wide * 0.48 + 1.5 * u, top - 34.0 * u, 3.0 * u, p.main, 0.4 + 0.6 * (t * 2.0 + n as f32).sin().max(0.0));
            }
            if layer > 0 {
                let (pitch_x, pitch_y) = (17.0 * u, 24.0 * u);
                let cols = ((wide - 16.0 * u) / pitch_x) as u32;
                for r in 0..((tall / pitch_y) as u32).min(18) {
                    for c in 0..cols {
                        let id = n * 977 + r * 31 + c;
                        // Each window has its own threshold, and changes its mind now and then.
                        let mood = dice(id.wrapping_add((t * 0.12 + dice(id) * 9.0) as u32 * 7919));
                        if mood < 0.30 + f.level * 0.30 {
                            g.bar(x + 9.0 * u + c as f32 * pitch_x, top + 13.0 * u + r as f32 * pitch_y, 8.0 * u, 12.0 * u, lamp, 0.25 + near * 0.45);
                        }
                    }
                }
            }
            x += wide;
            n += 1;
        }
    }

    let (line, _) = f.line();
    let (at, size, step, tall) = wrap(g, &line.words, Face::Loud, 104.0 * u, w * 0.62, 3, true);
    let (left, top) = (w * 0.13, h * 0.34 - tall / 2.0);
    for (i, (word, q)) in line.words.iter().zip(&at).enumerate() {
        let k = f.sung(&line, i, 0.3);
        // A tube stutters as it is switched on.
        let k = if k > 0.0 && k < 0.8 { k * if (t * 28.0).sin() > 0.0 { 1.0 } else { 0.35 } } else { k };
        let (x, y) = (left + q.x, top + q.y);
        g.glow(x + q.w / 2.0, y + step * 0.55, q.w * 0.75 + 40.0 * u, step * 0.95, p.main, k * (0.36 + 0.2 * f.level));
        for (dx, dy) in [(-2.0, 0.0), (2.0, 0.0), (0.0, -2.0), (0.0, 2.0)] {
            g.text(word, Face::Loud, size, x + dx * u, y + dy * u, p.main, 0.10 + 0.6 * k);
        }
        g.text(word, Face::Loud, size, x, y, mix(mix(p.deep, p.main, 0.35), WHITE, k * 0.92), 0.55 + 0.45 * k);
    }
    g.text(&f.credit(), Face::Plain, 21.0 * u, 60.0 * u, 50.0 * u, p.text, 0.7);
}

/// Words surface from the sea as they are sung, and bob on the swell.
fn tide(g: &Gfx, f: &Frame) {
    let ((w, h), p, t) = (g.size(), f.pal, f.time);
    let u = h / 1080.0;
    let sky = mix(p.main, [1.0, 0.82, 0.66], 0.35);
    g.fade(0.0, 0.0, w, h * 0.62, (mix(p.deep, p.second, 0.55), 1.0), (sky, 1.0));
    let (sx, sy, sr) = (w * 0.5, h * 0.40, 170.0 * u);
    g.glow(sx, sy, sr * 3.0, sr * 3.0, [1.0, 0.93, 0.80], 0.45 + f.level * 0.12);
    match f.cover {
        Some(b) => g.round_cover(b, sx, sy, sr, 0.0),
        None => g.disc(sx, sy, sr, [1.0, 0.94, 0.84], 1.0),
    }

    let swell = |x: f32, n: f32| {
        let a = x / u;
        (a * (0.0042 - n * 0.0004) + t * (0.35 + n * 0.10) + n * 2.0).sin() * (13.0 + n * 5.0)
            + (a * 0.0105 - t * 0.5 + n).sin() * (4.0 + n * 1.5 + f.level * 7.0)
    };
    let water = |n: f32| {
        let base = h * (0.55 + n * 0.095);
        let mut pts: Vec<(f32, f32)> = (0..=64).map(|i| i as f32 / 64.0 * w).map(|x| (x, base + swell(x, n) * u)).collect();
        pts.extend([(w, h), (0.0, h)]);
        g.shape(&pts, mix(mix(p.second, sky, 0.30), mix(p.deep, BLACK, 0.1), (n + 0.4) / 4.4), 1.0);
    };

    let (line, next) = f.line();
    // Two rows at most: one rides behind a wave, the other in front of it.
    let (at, size, step, _) = wrap(g, &line.words, Face::Loud, 112.0 * u, w * 0.86, 2, true);
    for n in 0..5 {
        water(n as f32);
        for (i, (word, q)) in line.words.iter().zip(&at).enumerate() {
            let row = (q.y / step).round() as i32;
            if row != n - 1 {
                continue;
            }
            let k = f.sung(&line, i, 0.55);
            let mid = w * 0.07 + q.x + q.w / 2.0;
            // Rests on the next wave, which then covers its foot.
            let surface = h * (0.55 + (n as f32 + 1.0) * 0.095) + swell(mid, n as f32 + 1.0) * u;
            let y = surface - size * 0.60 + (1.0 - k) * size * 1.3;
            let tilt = (swell(mid + 40.0 * u, n as f32 + 1.0) - swell(mid - 40.0 * u, n as f32 + 1.0)) * 0.35;
            g.turned(tilt, mid, y, || g.text_mid(word, Face::Loud, size, mid, y, mix(p.text, WHITE, 0.4), k));
        }
    }
    if let Some(n) = next.filter(|n| !n.words.is_empty()) {
        g.text_mid(&n.words.join(" "), Face::Plain, 28.0 * u, w / 2.0, h * 0.945, p.text, 0.5);
    }
    g.text(&f.credit(), Face::Plain, 21.0 * u, 60.0 * u, 50.0 * u, p.text, 0.8);
}

/// Breaks a line into board rows of at most `cols` letters, remembering each letter's word.
fn board_rows(words: &[String], cols: usize) -> Vec<Vec<(char, usize)>> {
    let mut rows: Vec<Vec<(char, usize)>> = vec![Vec::new()];
    for (i, word) in words.iter().enumerate() {
        let letters: Vec<char> = word.to_uppercase().chars().collect();
        let row = rows.last_mut().unwrap();
        if !row.is_empty() && row.len() + 1 + letters.len() > cols {
            rows.push(Vec::new());
        } else if !row.is_empty() {
            row.push((' ', i));
        }
        for c in letters {
            if rows.last().unwrap().len() == cols {
                rows.push(Vec::new());
            }
            rows.last_mut().unwrap().push((c, i));
        }
    }
    rows
}

/// A station's split-flap board: letters rattle round, then settle on the word.
fn departures(g: &Gfx, f: &Frame) {
    const COLS: usize = 26;
    const ROWS: usize = 5;
    const FLAPS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";
    let ((w, h), p, t) = (g.size(), f.pal, f.time);
    let u = h / 1080.0;
    let wall = mix(p.deep, BLACK, 0.35);
    g.clear(wall);
    g.glow(w / 2.0, 0.0, w * 0.6, h * 0.8, p.main, 0.13 + f.level * 0.07);

    let cell = (w * 0.86 / COLS as f32).min(66.0 * u);
    let (tall, gap) = (cell * 1.52, cell * 0.09);
    let left = (w - cell * COLS as f32) / 2.0;
    let top = h * 0.30;
    let board = [0.075, 0.08, 0.09];
    g.pill(left - 34.0 * u, top - 150.0 * u, cell * COLS as f32 + 68.0 * u, tall * ROWS as f32 + 236.0 * u, 18.0 * u, board, 1.0);

    let amber = mix(p.main, [1.0, 0.80, 0.30], 0.35);
    g.text("NOW PLAYING", Face::Mono, 24.0 * u, left, top - 122.0 * u, amber, 1.0);
    let mut credit = f.credit();
    let room = cell * COLS as f32 * 0.86;
    while g.measure(&credit, Face::Plain, 36.0 * u).0 > room && credit.pop().is_some() {}
    g.text(&credit, Face::Plain, 36.0 * u, left, top - 84.0 * u, [0.93, 0.92, 0.88], 1.0);
    if f.song.duration > 0.0 {
        let s = f.pos.clamp(0.0, f.song.duration) as u32;
        let clock = format!("{}:{:02}", s / 60, s % 60);
        let wide = g.measure(&clock, Face::Mono, 36.0 * u).0;
        g.text(&clock, Face::Mono, 36.0 * u, left + cell * COLS as f32 - wide, top - 84.0 * u, amber, 1.0);
    }

    let (line, _) = f.line();
    let rows = board_rows(&line.words, COLS);
    let above = ROWS.saturating_sub(rows.len()) / 2;
    for r in 0..ROWS {
        for c in 0..COLS {
            let (x, y) = (left + c as f32 * cell + gap / 2.0, top + r as f32 * tall + gap / 2.0);
            let (cw, ch) = (cell - gap, tall - gap);
            g.pill(x, y, cw, ch, 5.0 * u, [0.145, 0.15, 0.165], 1.0);
            let id = (r * COLS + c) as u32;
            if let Some(&(letter, i)) = r.checked_sub(above).and_then(|r| rows.get(r)).and_then(|r| r.get(c))
                && letter != ' '
            {
                let since = (f.pos - line.at[i]) as f32 - dice(id) * 0.12;
                let settled = since > 0.24;
                let shown = if settled { letter } else { FLAPS[(dice(id + (t * 22.0) as u32 * 131) * 35.9) as usize] as char };
                if since > 0.0 {
                    let ink = if settled { [0.97, 0.95, 0.90] } else { amber };
                    g.text_mid(&shown.to_string(), Face::Mono, cell * 1.12, x + cw / 2.0, y + ch / 2.0, ink, if settled { 1.0 } else { 0.55 });
                }
            }
            g.bar(x, y + ch / 2.0 - 0.75 * u, cw, 1.5 * u, board, 0.55);
        }
    }
    if f.song.duration > 0.0 {
        let y = top + tall * ROWS as f32 + 40.0 * u;
        let wide = cell * COLS as f32;
        g.pill(left, y, wide, 5.0 * u, 2.5 * u, [0.2, 0.2, 0.22], 1.0);
        g.pill(left, y, wide * (f.pos / f.song.duration).clamp(0.0, 1.0) as f32, 5.0 * u, 2.5 * u, amber, 1.0);
    }
}

/// The user's own picture, drifting slightly, with the line in the middle.
fn photo(g: &Gfx, f: &Frame) {
    let ((w, h), p, t) = (g.size(), f.pal, f.time);
    let u = h / 1080.0;
    g.clear(p.deep);
    let grow = 1.04 + 0.02 * (t * 0.07).sin();
    let (pw, ph) = (w * grow, h * grow);
    let (dx, dy) = ((pw - w) * 0.5 * (t * 0.05).sin(), (ph - h) * 0.5 * (t * 0.04).cos());
    match f.photo.or(f.blur) {
        Some(b) => g.cover(b, (w - pw) / 2.0 + dx, (h - ph) / 2.0 + dy, pw, ph, 1.0),
        None => g.glow(w / 2.0, h / 2.0, w * 0.6, h * 0.8, p.main, 0.4),
    }
    g.bar(0.0, 0.0, w, h, BLACK, 0.34);
    let (line, next) = f.line();
    let (at, size, _, tall) = wrap(g, &line.words, Face::Loud, 112.0 * u, w * 0.8, 3, true);
    let top = h / 2.0 - tall / 2.0;
    for (i, (word, q)) in line.words.iter().zip(&at).enumerate() {
        let k = f.sung(&line, i, 0.3);
        g.text(word, Face::Loud, size, w * 0.1 + q.x, top + q.y + 4.0 * u, BLACK, 0.4 * k);
        g.text(word, Face::Loud, size, w * 0.1 + q.x, top + q.y, WHITE, 0.32 + 0.68 * k);
    }
    if let Some(n) = next.filter(|n| !n.words.is_empty()) {
        g.text_mid(&n.words.join(" "), Face::Plain, 30.0 * u, w / 2.0, top + tall + 68.0 * u, WHITE, 0.6);
    }
    g.text_mid(&f.credit(), Face::Plain, 21.0 * u, w / 2.0, h * 0.92, WHITE, 0.75);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn board_wraps_between_words() {
        let words: Vec<String> = ["two", "sample", "words"].map(String::from).into();
        let rows: Vec<String> = board_rows(&words, 10).iter().map(|r| r.iter().map(|c| c.0).collect()).collect();
        assert_eq!(rows, ["TWO SAMPLE", "WORDS"]);
        assert_eq!(board_rows(&["abcdefgh".into()], 3).len(), 3);
    }

    #[test]
    fn dice_stay_in_range() {
        assert!((0..5000).map(dice).all(|d| (0.0..=1.0).contains(&d)));
    }
}
