//! Rainy Window, Arcade and Cassette.

use crate::{
    gfx::{Face, Gfx, Glass},
    more::{size_for, upcoming},
    palette::{Rgb, mix},
    panel::{clock, fit},
    scenes::{BLACK, Frame, WHITE, dice, ease, wrap},
    worlds::gone,
};
use std::f32::consts::TAU;

/// A fogged window at night. Words are wiped into the fog, and the city shows through them.
pub fn rain(g: &Gfx, f: &Frame) {
    let ((w, h), p, t) = (g.size(), f.pal, f.time);
    let u = h / 1080.0;
    // The city is out of focus, so a small picture of it is enough.
    let (pw, ph) = ((w / h * 270.0).round().max(150.0), 270.0);
    let Some((page, _)) = g.page(2, pw as u32, ph as u32) else { return };
    page.paint(|g| city(g, f, pw, ph));
    g.blit(&page, (0.0, 0.0, pw, ph), (0.0, 0.0, w, h), false);
    let Some(glass) = g.glass(&page, w, h) else { return };
    // The fog is thickest where the words go.
    let mist = mix([0.70, 0.75, 0.86], p.second, 0.15);
    g.fade(0.0, 0.0, w, h * 0.45, (mist, 0.44), (mist, 0.60));
    g.fade(0.0, h * 0.45, w, h * 0.55, (mist, 0.60), (mist, 0.34));

    let (line, next) = f.line();
    let (at, size, step, tall) = wrap(g, &line.words, Face::Hand, 142.0 * u, w * 0.78, 2, true);
    let (left, top) = (w * 0.11, h * 0.45 - tall / 2.0);
    for (i, (word, q)) in line.words.iter().zip(&at).enumerate() {
        let (x, y) = (left + q.x, top + q.y);
        g.text_glass(&glass, word, Face::Hand, size, x, y, 0.13);
        // A finger writes it from left to right.
        let k = f.sung(&line, i, 0.45);
        if k > 0.0 {
            g.inside(x - 10.0 * u, y - size * 0.3, (q.w + 20.0 * u) * k, size * 2.0, || {
                // Water pushed aside catches the light along the lower edge.
                g.text(word, Face::Hand, size, x + 1.5 * u, y + 3.0 * u, WHITE, 0.30);
                g.text_glass(&glass, word, Face::Hand, size, x, y, 1.0);
            });
        }
        // Water gathers under some letters and runs down.
        let since = (f.pos - line.at[i]) as f32 - 0.5;
        if since > 0.0 && line.start >= 0.0 {
            let id = i as u32 * 7 + line.words.len() as u32 * 31;
            let long = (since * (16.0 + dice(id) * 22.0)).min(50.0 + dice(id + 1) * 90.0) * u;
            let (dx, dy) = (x + q.w * (0.15 + 0.7 * dice(id + 2)), y + step * 0.84);
            g.line_glass(&glass, dx, dy, dx, dy + long, 4.5 * u, 0.55 * (since * 2.0).min(1.0));
            bead(g, &glass, dx, dy + long, 5.5 * u);
        }
    }
    // The line before mists over, and the next one is only just there.
    if let Some((l, _)) = gone(&f.song.lines, f.pos).first() {
        let since = (f.pos - line.start) as f32;
        let text = l.words.join(" ");
        let small = size_for(g, &text, Face::Hand, 54.0 * u, w * 0.7);
        let a = (since / 0.8).clamp(0.0, 1.0) * (0.55 - since * 0.07).max(0.16);
        g.text_glass(&glass, &text, Face::Hand, small, w / 2.0 - g.measure(&text, Face::Hand, small).0 / 2.0, h * 0.115, a);
    }
    if let Some(text) = upcoming(next) {
        let small = size_for(g, &text, Face::Hand, 54.0 * u, w * 0.7);
        g.text_glass(&glass, &text, Face::Hand, small, w / 2.0 - g.measure(&text, Face::Hand, small).0 / 2.0, h * 0.725, 0.34);
    }

    // Rain clings to the glass, and some of it runs, faster when the sound is loud.
    for n in 0..120 {
        let (x, y) = (dice(n + 40) * w, dice(n + 340) * h * 0.9);
        let r = (1.4 + dice(n + 640).powi(4) * 8.0) * u;
        // Only the large ones are worth drawing with care.
        if r > 4.0 * u {
            bead(g, &glass, x, y, r);
        } else {
            g.disc(x, y, r, BLACK, 0.45);
        }
    }
    let wet = g.keep(2, t, |old, dt| old.unwrap_or(t) + dt * (0.5 + f.level * 1.8));
    for n in 0..18 {
        let go = wet * (0.045 + dice(n + 900) * 0.07) + dice(n + 930) * 9.0;
        let (trip, k) = (go as u32 % 1000, go.fract());
        let id = n * 53 + trip * 17;
        let (x, long) = (dice(id + 960) * w, (90.0 + dice(id + 970) * 230.0) * u);
        // It sticks, then slips.
        let y = (k + 0.018 * (k * 40.0 + n as f32).sin()) * (h + long * 2.0) - long * 0.3;
        let wide = (4.5 + dice(id + 980) * 4.5) * u;
        for i in 0..5 {
            // The trail closes up again as the fog returns.
            let (near, far) = (i as f32 / 5.0, (i + 1) as f32 / 5.0);
            g.line_glass(&glass, x, y - long * far, x, y - long * near, wide * (1.3 - near * 0.7), 0.42 * (1.0 - near));
        }
        bead(g, &glass, x, y, wide);
    }

    // The frame, and a warm cup on the sill.
    let wood = mix([0.085, 0.07, 0.10], p.deep, 0.3);
    let sill = h * 0.912;
    g.bar(0.0, 0.0, w, 26.0 * u, wood, 1.0);
    g.bar(0.0, 0.0, 30.0 * u, h, wood, 1.0);
    g.bar(w - 30.0 * u, 0.0, 30.0 * u, h, wood, 1.0);
    g.bar(0.0, sill, w, h - sill, wood, 1.0);
    g.bar(0.0, sill, w, 9.0 * u, mix(wood, WHITE, 0.14), 1.0);
    let (cx, cy, cup) = (w * 0.86, sill - 98.0 * u, mix(p.main, [0.80, 0.36, 0.28], 0.35));
    for n in 0..8 {
        let k = (t * 0.10 + n as f32 / 8.0).fract();
        let drift = (k * 7.0 + n as f32 * 0.4 + t * 0.3).sin() * 16.0 * u * k;
        g.glow(cx + drift, cy - k * 170.0 * u, (16.0 + k * 34.0) * u, (26.0 + k * 40.0) * u, WHITE, 0.17 * (k * 4.0).min(1.0) * (1.0 - k));
    }
    g.ring(cx + 62.0 * u, cy + 48.0 * u, 26.0 * u, 13.0 * u, mix(cup, BLACK, 0.12), 1.0);
    g.pill(cx - 56.0 * u, cy, 112.0 * u, 106.0 * u, 15.0 * u, cup, 1.0);
    g.bar(cx - 56.0 * u, cy + 24.0 * u, 112.0 * u, 11.0 * u, mix(cup, WHITE, 0.28), 1.0);
    let y = sill + 34.0 * u;
    g.text(&f.credit(), Face::Plain, 25.0 * u, 120.0 * u, y, p.text, 0.82);
    if f.song.duration > 0.0 {
        let x = 160.0 * u + g.measure(&f.credit(), Face::Plain, 25.0 * u).0;
        let wide = (cx - 120.0 * u - x).max(0.0);
        g.pill(x, y + 16.0 * u, wide, 5.0 * u, 2.5 * u, WHITE, 0.14);
        g.pill(x, y + 16.0 * u, wide * (f.pos / f.song.duration).clamp(0.0, 1.0) as f32, 5.0 * u, 2.5 * u, p.main, 1.0);
    }
}

fn bead(g: &Gfx, glass: &Glass, x: f32, y: f32, r: f32) {
    g.drop_glass(glass, x, y, r, 0.85);
    g.disc(x + r * 0.12, y + r * 0.62, r * 0.48, WHITE, 0.24);
    g.disc(x - r * 0.3, y - r * 0.5, r * 0.26, WHITE, 0.80);
}

/// The city, far out of focus, with its nearest lights as soft discs.
fn city(g: &Gfx, f: &Frame, w: f32, h: f32) {
    let (p, t) = (f.pal, f.time);
    // Tiny first, so stretching it blurs it.
    let (tw, th) = ((w * 0.3).round(), (h * 0.3).round());
    if let Some((tiny, _)) = g.page(4, tw as u32, th as u32) {
        tiny.paint(|q| q.scaled(0.0, 0.0, 0.3, w + 4.0, h + 4.0, || towers(q, f, w, h)));
        g.blit(&tiny, (0.0, 0.0, tw, th), (0.0, 0.0, w, h), false);
    }
    let lamps = [mix(p.main, [1.0, 0.62, 0.30], 0.4), [1.0, 0.80, 0.46], mix(p.second, WHITE, 0.30), [1.0, 0.36, 0.40], mix(p.main, WHITE, 0.25)];
    for n in 0..52 {
        let x = (dice(n + 1200) * 1.1 + t * 0.0012 * (dice(n + 1300) - 0.5)).rem_euclid(1.1) * w - w * 0.05;
        let y = h * (0.40 + dice(n + 1400) * 0.58);
        let r = (4.0 + dice(n + 1500) * 11.0) * (1.0 + f.level * 0.16);
        // Fainter behind the words, so they stay easy to read.
        let a = (0.20 + dice(n + 1600) * 0.34 + 0.06 * (t * 0.6 + n as f32).sin()) * if y < h * 0.66 { 0.5 } else { 1.0 };
        g.disc(x, y, r, lamps[n as usize % lamps.len()], a);
    }
}

fn towers(g: &Gfx, f: &Frame, w: f32, h: f32) {
    let (p, t) = (f.pal, f.time);
    let night = mix(p.deep, [0.03, 0.04, 0.11], 0.6);
    g.clear(night);
    g.fade(0.0, h * 0.2, w, h * 0.8, (night, 1.0), (mix(night, p.main, 0.42), 1.0));
    let many = (w / 27.0) as u32 + 2;
    for i in 0..many {
        let (x, tall) = (i as f32 * 27.0 - 10.0, h * (0.26 + dice(i + 20) * 0.46));
        let wall = mix(mix(night, p.second, 0.12 + 0.08 * (i % 2) as f32), BLACK, 0.35);
        g.bar(x, h - tall, 29.0, tall, wall, 1.0);
        for n in 0..(tall / 10.0) as u32 * 3 {
            let id = i * 97 + n * 5;
            if dice(id) > 0.66 {
                // Now and then a light goes on or off.
                let on = (t * 0.05 + dice(id + 1) * 30.0).sin() > -0.7;
                let c = if dice(id + 2) > 0.35 { [1.0, 0.76, 0.42] } else { mix(p.second, WHITE, 0.45) };
                g.bar(x + 4.0 + (n % 3) as f32 * 8.0, h - tall + 6.0 + (n / 3) as f32 * 10.0, 5.0, 6.0, c, if on { 0.62 } else { 0.08 });
            }
        }
    }
}

const SHIP: [&str; 11] = [
    "......w......",
    "......w......",
    ".....www.....",
    ".....wcw.....",
    "....wwcww....",
    "....wwwww....",
    "..r.wwwww.r..",
    ".ww.wwwww.ww.",
    "wwwwwwwwwwwww",
    "www.wrrrw.www",
    "w....r.r....w",
];
const CRAB: [&str; 8] = ["..g....g..", "...g..g...", "..gggggg..", ".gg.gg.gg.", "gggggggggg", "g.gggggg.g", "g.g....g.g", "...gg.gg.."];

fn sprite(g: &Gfx, art: &[&str], x: f32, y: f32, dot: f32, ink: impl Fn(char) -> Rgb) {
    for (r, row) in art.iter().enumerate() {
        for (c, at) in row.chars().enumerate().filter(|(_, at)| *at != '.') {
            g.bar(x + c as f32 * dot, y + r as f32 * dot, dot, dot, ink(at), 1.0);
        }
    }
}

/// An old arcade machine: a ship blasts every word into light.
pub fn arcade(g: &Gfx, f: &Frame) {
    let (w, h) = g.size();
    let (pw, ph) = ((w / h * 216.0).round().max(120.0), 216.0);
    let Some((page, _)) = g.page(3, pw as u32, ph as u32) else { return };
    page.blocky();
    page.paint(|g| space(g, f, pw, ph));
    g.blit(&page, (0.0, 0.0, pw, ph), (0.0, 0.0, w, h), true);
    let dot = h / ph;
    for i in 0..ph as u32 {
        g.bar(0.0, (i as f32 + 0.68) * dot, w, dot * 0.32, BLACK, 0.16);
    }
}

/// Small capitals with a clear pixel between them.
fn spaced(g: &Gfx, s: &str, mut x: f32, y: f32, c: Rgb) {
    for letter in s.chars() {
        let one = letter.to_string();
        g.text(&one, Face::Pixel, 9.0, x, y, c, 1.0);
        x += g.measure(&one, Face::Pixel, 9.0).0.ceil() + 1.0;
    }
}

fn spaced_width(g: &Gfx, s: &str) -> f32 {
    s.chars().map(|c| g.measure(&c.to_string(), Face::Pixel, 9.0).0.ceil() + 1.0).sum()
}

/// Where each block of a line goes: its left edge, row and width. Rows are centred.
fn blocks(wide: &[f32], room: f32) -> Vec<(f32, usize, f32)> {
    const GAP: f32 = 5.0;
    let mut rows: Vec<Vec<f32>> = vec![Vec::new()];
    let long = |r: &[f32]| r.iter().sum::<f32>() + GAP * r.len().saturating_sub(1) as f32;
    for &w in wide {
        let last = rows.last_mut().unwrap();
        if !last.is_empty() && long(last) + GAP + w > room {
            rows.push(vec![w]);
        } else {
            last.push(w);
        }
    }
    let mut out = Vec::with_capacity(wide.len());
    for (n, row) in rows.iter().enumerate() {
        let mut x = ((room - long(row)) / 2.0).floor();
        for &w in row {
            out.push((x, n, w));
            x += w + GAP;
        }
    }
    out
}

fn space(g: &Gfx, f: &Frame, w: f32, h: f32) {
    let (p, t) = (f.pal, f.time);
    let void = mix(mix(p.deep, [0.04, 0.03, 0.10], 0.6), BLACK, 0.45);
    let (hot, cool) = (mix(p.main, [1.0, 0.36, 0.60], 0.25), mix(mix(p.second, [0.35, 0.85, 1.0], 0.5), WHITE, 0.15));
    let (gold, cream) = ([1.0, 0.80, 0.36], [0.98, 0.95, 0.86]);
    g.clear(void);
    for n in 0..110 {
        let near = 1.0 + (n % 3) as f32;
        let y = (dice(n + 100) * h + t * near * 4.0).rem_euclid(h);
        g.bar((dice(n) * w).floor(), y.floor(), 1.0, if n % 3 == 2 { 2.0 } else { 1.0 }, if n % 9 == 0 { hot } else { WHITE }, 0.22 * near);
    }
    // A ringed planet, in bands.
    let (mx, my, r) = ((w * 0.15).floor(), 184.0, 27.0f32);
    for i in -27..27 {
        let y = i as f32;
        let half = (r * r - y * y).sqrt().floor();
        let band = mix(mix(void, p.second, 0.72), hot, if (i + 40) % 11 < 4 { 0.12 } else { 0.42 });
        g.bar(mx - half, my + y, half * 2.0, 1.0, band, 1.0);
    }
    for i in -42..42 {
        g.bar(mx + i as f32, (my + 3.0 - i as f32 * 0.24).round(), 1.0, 2.0, mix(gold, void, 0.35), 1.0);
    }

    let (line, next) = f.line();
    let singing = line.start >= 0.0;
    // The words as blocks, as large as fit in three rows.
    let room = w - 56.0;
    let lay = |size: f32| blocks(&line.words.iter().map(|s| g.measure(s, Face::Pixel, size).0.ceil() + 12.0).collect::<Vec<_>>(), room);
    let (size, at) = [19.0, 16.0, 13.0, 11.0, 9.0, 8.0].into_iter().map(|s| (s, lay(s))).find(|(_, b)| b.iter().all(|b| b.1 < 3 && b.2 <= room)).unwrap_or_else(|| (8.0, lay(8.0)));
    let (deep, rows) = ((size * 1.25).round() + 6.0, at.last().map_or(1, |b| b.1 + 1));
    let top = (100.0 - rows as f32 * (deep + 5.0) / 2.0).round();
    let nose = h - 42.0;
    let fell = if singing { ((1.0 - ease(((f.pos - line.start) / 0.35).clamp(0.0, 1.0) as f32)) * -34.0).round() } else { 0.0 };

    // Visitors march under the words, a step at a time.
    for n in 0..5u32 {
        let beat = (t * 1.6) as u32 % 24;
        let step = if beat < 12 { beat } else { 24 - beat } as f32 * 3.0;
        let x = (w * 0.10 + n as f32 * (w * 0.8 - 36.0) / 4.0 + step - 10.0).floor();
        sprite(g, &CRAB, x, 148.0 + (beat % 2) as f32, 1.0, |_| mix(if n % 2 == 0 { cool } else { hot }, void, 0.35));
    }

    for (i, (word, &(x, row, wide))) in line.words.iter().zip(&at).enumerate() {
        let (x, y) = (x + 28.0, top + row as f32 * (deep + 5.0) + fell);
        let since = (f.pos - line.at[i]) as f32;
        let lit = since >= 0.0;
        let (edge, body, ink) = match since {
            s if (0.0..0.07).contains(&s) && singing => (WHITE, WHITE, hot),
            _ if lit => (gold, mix(hot, BLACK, 0.12), cream),
            _ => (mix(void, cool, 0.34), mix(void, cool, 0.11), mix(void, cool, 0.66)),
        };
        g.bar(x + 2.0, y, wide - 4.0, deep, edge, 1.0);
        g.bar(x, y + 2.0, wide, deep - 4.0, edge, 1.0);
        g.bar(x + 2.0, y + 2.0, wide - 4.0, deep - 4.0, body, 1.0);
        let (tw, th) = g.measure(word, Face::Pixel, size);
        g.text(word, Face::Pixel, size, (x + (wide - tw) / 2.0).round(), (y + (deep - th) / 2.0).round(), ink, 1.0);
        let mid = (x + wide / 2.0).round();
        if singing && (-0.20..0.0).contains(&since) {
            let y = nose + (y + deep - nose) * (1.0 + since / 0.20);
            g.bar(mid - 1.0, y.round(), 2.0, 8.0, cool, 1.0);
        }
        if singing && (0.0..0.5).contains(&since) {
            let k = since / 0.5;
            for n in 0..14u32 {
                let a = n as f32 / 14.0 * TAU + dice(n + i as u32 * 20);
                let far = 5.0 + k * (10.0 + dice(n + 70) * 16.0);
                g.bar((mid + a.cos() * (far + wide * 0.4)).round(), (y + deep / 2.0 + a.sin() * (far + 3.0)).round(), 2.0, 2.0, [gold, hot, cool][n as usize % 3], 1.0 - k);
            }
        }
    }

    // The ship glides to the word that comes next.
    let aim = at.iter().zip(&line.at).find(|(_, s)| **s > f.pos - 0.04).map(|(b, _)| b).or(at.last()).filter(|_| singing);
    let aim = aim.map_or(w / 2.0 + (t * 0.5).sin() * w * 0.16, |b| b.0 + 28.0 + b.2 / 2.0);
    let x = g.keep(3, t, |old, dt| old.map_or(aim, |x| x + (aim - x) * (1.0 - (-dt * 11.0).exp()))).round();
    let flame = (4.0 + f.level * 9.0 + dice((t * 14.0) as u32) * 3.0).round();
    g.bar(x - 3.0, nose + 21.0, 2.0, flame, gold, 1.0);
    g.bar(x + 1.0, nose + 21.0, 2.0, flame, gold, 1.0);
    g.bar(x - 1.0, nose + 21.0, 2.0, (flame * 0.6).round(), cream, 1.0);
    sprite(g, &SHIP, x - 13.0, nose, 2.0, |c| match c {
        'c' => cool,
        'r' => hot,
        _ => [0.91, 0.93, 1.0],
    });

    // The top: a point for every word, the song, and the wave that is coming.
    let hits: usize = f.song.lines.iter().take_while(|l| l.start <= f.pos).map(|l| l.at.iter().filter(|a| **a <= f.pos).count()).sum();
    spaced(g, &format!("SCORE {:05}", hits * 10), 24.0, 7.0, gold);
    let title = if f.song.title.is_empty() { "INSERT SONG".to_owned() } else { fit(g, &f.song.title.to_uppercase(), Face::Pixel, 9.0, w * 0.45) };
    spaced(g, &title, w - 24.0 - spaced_width(g, &title), 7.0, cool);
    g.bar(24.0, 21.0, w - 48.0, 2.0, mix(void, WHITE, 0.16), 1.0);
    if f.song.duration > 0.0 {
        g.bar(24.0, 21.0, ((w - 48.0) * (f.pos / f.song.duration).clamp(0.0, 1.0) as f32).round(), 2.0, hot, 1.0);
    }
    if let Some(text) = upcoming(next) {
        g.text("NEXT", Face::Pixel, 8.0, 24.0, 28.0, mix(void, hot, 0.75), 1.0);
        g.text(&fit(g, &text, Face::Pixel, 9.0, w - 84.0), Face::Pixel, 9.0, 52.0, 27.0, mix(void, WHITE, 0.46), 1.0);
    }
}

/// A tape deck. The reels wind from left to right through the song, and the words go on the label.
pub fn cassette(g: &Gfx, f: &Frame) {
    let ((w, h), p, t) = (g.size(), f.pal, f.time);
    // Measured on a 960 by 540 screen.
    let s = h / 540.0;
    let ox = (w - 960.0 * s) / 2.0;
    let pill = |x: f32, y: f32, w: f32, h: f32, r: f32, c: Rgb| g.pill(ox + x * s, y * s, w * s, h * s, r * s, c, 1.0);
    let bar = |x: f32, y: f32, w: f32, h: f32, c: Rgb| g.bar(ox + x * s, y * s, w * s, h * s, c, 1.0);
    let disc = |x: f32, y: f32, r: f32, c: Rgb| g.disc(ox + x * s, y * s, r * s, c, 1.0);
    let shape = |at: &[(f32, f32)], c: Rgb| g.shape(&at.iter().map(|q| (ox + q.0 * s, q.1 * s)).collect::<Vec<_>>(), c, 1.0);

    let table = mix([0.13, 0.10, 0.09], p.deep, 0.5);
    g.clear(table);
    for n in 0..70 {
        g.bar(0.0, dice(n) * h, w, s, WHITE, 0.03);
    }
    let coal = [0.075, 0.062, 0.062];
    let metal = mix([0.28, 0.255, 0.245], p.deep, 0.25);
    pill(48.0, 26.0, 864.0, 488.0, 22.0, mix(metal, BLACK, 0.25));
    pill(58.0, 36.0, 844.0, 468.0, 16.0, metal);
    pill(174.0, 54.0, 612.0, 354.0, 14.0, coal);

    // The cassette.
    let shell = mix(p.main, [0.40, 0.34, 0.36], 0.12);
    pill(198.0, 72.0, 564.0, 320.0, 16.0, mix(shell, BLACK, 0.14));
    pill(206.0, 80.0, 548.0, 302.0, 11.0, shell);
    for (x, y) in [(222.0, 96.0), (738.0, 96.0), (222.0, 366.0), (738.0, 366.0)] {
        disc(x, y, 6.0, mix(shell, BLACK, 0.34));
        g.line(ox + (x - 3.5) * s, (y - 2.6) * s, ox + (x + 3.5) * s, (y + 2.6) * s, 1.6 * s, mix(shell, BLACK, 0.68), 1.0);
    }
    let paper = [0.965, 0.93, 0.85];
    pill(240.0, 92.0, 480.0, 218.0, 8.0, paper);
    for (y, tall, c) in [(277.0, 9.0, mix(p.main, BLACK, 0.06)), (288.0, 7.0, [0.91, 0.66, 0.24]), (297.0, 5.0, mix(p.second, BLACK, 0.06))] {
        bar(240.0, y, 480.0, tall, c);
    }
    for y in [137.0, 167.5] {
        bar(262.0, y, 436.0, 1.0, mix(paper, [0.45, 0.50, 0.66], 0.30));
    }

    // The words, in pen. One large row, or two smaller ones.
    let (line, next) = f.line();
    let room = 432.0 * s;
    let one = wrap(g, &line.words, Face::Hand, 37.0 * s, room, 1, false);
    let (at, size, _, tall) = if one.1 < 27.0 * s { wrap(g, &line.words, Face::Hand, 27.0 * s, room, 2, false) } else { one };
    let (left, top) = (ox + 264.0 * s, 134.0 * s - tall * 0.60);
    let (pen, pencil) = (mix([0.13, 0.17, 0.36], p.second, 0.12), mix(paper, [0.35, 0.30, 0.28], 0.48));
    for (i, (word, q)) in line.words.iter().zip(&at).enumerate() {
        let (x, y) = (left + q.x, top + q.y);
        let k = f.sung(&line, i, 0.30);
        if k < 1.0 {
            g.text(word, Face::Hand, size, x, y, pencil, 1.0);
        }
        if k > 0.0 {
            g.inside(x - 3.0 * s, y - size * 0.3, (q.w + 6.0 * s) * k, size * 2.0, || g.text(word, Face::Hand, size, x, y, pen, 1.0));
        }
    }
    if let Some(text) = upcoming(next) {
        g.text(&fit(g, &text, Face::Hand, 13.0 * s, room), Face::Hand, 13.0 * s, left, 174.0 * s, pencil, 1.0);
    }

    // The window and the reels behind it.
    let (wx, wy, ww, wh) = (318.0, 201.0, 324.0, 68.0);
    bar(wx, wy, ww, wh, [0.17, 0.13, 0.12]);
    let part = if f.song.duration > 0.0 { (f.pos / f.song.duration).clamp(0.0, 1.0) as f32 } else { 0.0 };
    let wound = |k: f32| (34.0f32 * 34.0 + (64.0 * 64.0 - 34.0 * 34.0) * k).sqrt();
    let reels = [(376.0, wound(1.0 - part)), (584.0, wound(part))];
    let tape = [0.30, 0.18, 0.13];
    g.inside(ox + wx * s, wy * s, ww * s, wh * s, || {
        for (x, r) in reels {
            disc(x, 235.0, r, tape);
            let mut ring = r - 2.0;
            while ring > 29.0 {
                g.ring(ox + x * s, 235.0 * s, ring * s, s, [1.0, 0.86, 0.74], 0.10);
                ring -= 4.0;
            }
        }
    });
    for (x, r) in reels {
        disc(x, 235.0, 26.0, [0.95, 0.925, 0.88]);
        disc(x, 235.0, 16.0, [0.17, 0.13, 0.12]);
        // A fuller reel turns slower. They stop when the song does.
        let (cx, cy) = (ox + x * s, 235.0 * s);
        for n in 0..6 {
            let deg = (f.pos * 62.0).rem_euclid(360.0) as f32 + n as f32 * 60.0 + r * 9.0;
            g.turned(deg, cx, cy, || g.bar(cx - 2.6 * s, cy - 18.0 * s, 5.2 * s, 9.0 * s, [0.95, 0.925, 0.88], 1.0));
        }
    }
    g.outline(ox + (wx - 3.0) * s, (wy - 3.0) * s, (ww + 6.0) * s, (wh + 6.0) * s, 13.0 * s, 7.0 * s, paper, 1.0);
    g.outline(ox + wx * s, wy * s, ww * s, wh * s, 10.0 * s, 1.5 * s, mix(paper, BLACK, 0.45), 1.0);

    shape(&[(300.0, 382.0), (322.0, 324.0), (638.0, 324.0), (660.0, 382.0)], mix(shell, BLACK, 0.16));
    for x in [360.0, 420.0, 540.0, 600.0] {
        disc(x, 358.0, 8.0, coal);
    }
    bar(440.0, 371.0, 80.0, 7.0, tape);

    // Two meters follow the sound.
    for (n, x) in [84.0, 814.0].into_iter().enumerate() {
        pill(x, 72.0, 62.0, 320.0, 8.0, coal);
        let sway = 0.92 + 0.08 * (t * (5.0 + n as f32) + n as f32 * 2.0).sin();
        let on = (f.level * sway * 15.0).clamp(0.0, 15.0);
        for i in 0..15 {
            let c = [[0.45, 0.85, 0.52], [1.0, 0.76, 0.30], [1.0, 0.36, 0.30]][if i > 11 { 2 } else if i > 8 { 1 } else { 0 }];
            let a = 0.14 + 0.86 * (on - i as f32).clamp(0.0, 1.0);
            g.pill(ox + (x + 12.0) * s, (364.0 - i as f32 * 20.0) * s, 38.0 * s, 13.0 * s, 2.0 * s, c, a);
        }
    }

    // The keys, with play held down.
    let (bone, dark) = ([0.85, 0.81, 0.77], mix(metal, BLACK, 0.1));
    for i in 0..5 {
        let (x, down) = (290.0 + i as f32 * 78.0, i == 2);
        let y = if down { 436.0 } else { 430.0 };
        let c = if down { shell } else { bone };
        pill(x, y, 70.0, 50.0, 6.0, c);
        pill(x, y, 70.0, 7.0, 3.5, mix(c, WHITE, 0.45));
    }
    let arrow = |x: f32, y: f32, r: f32, c: Rgb| shape(&[(x - r * 0.6, y - r.abs()), (x + r * 0.8, y), (x - r * 0.6, y + r.abs())], c);
    bar(316.0, 450.0, 18.0, 18.0, dark);
    for (x, r) in [(396.0, -8.0), (409.0, -8.0), (552.0, 8.0), (565.0, 8.0)] {
        arrow(x, 459.0, r, dark);
    }
    arrow(480.0, 465.0, 10.0, paper);
    bar(628.0, 450.0, 6.0, 18.0, dark);
    bar(640.0, 450.0, 6.0, 18.0, dark);

    let title = if f.song.title.is_empty() { "No tape" } else { &f.song.title };
    g.text(&fit(g, title, Face::Plain, 14.0 * s, 186.0 * s), Face::Plain, 14.0 * s, ox + 86.0 * s, 434.0 * s, [0.93, 0.89, 0.84], 1.0);
    g.text(&fit(g, &f.song.artist, Face::Plain, 12.0 * s, 186.0 * s), Face::Plain, 12.0 * s, ox + 86.0 * s, 457.0 * s, [0.93, 0.89, 0.84], 0.62);
    pill(748.0, 436.0, 124.0, 38.0, 5.0, coal);
    g.text_mid(&clock(f.pos), Face::Mono, 21.0 * s, ox + 810.0 * s, 455.0 * s, [1.0, 0.71, 0.37], 1.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_stay_in_the_room() {
        let wide = [40.0, 60.0, 30.0, 80.0, 20.0];
        let at = blocks(&wide, 120.0);
        assert_eq!(at.iter().map(|b| b.1).collect::<Vec<_>>(), [0, 0, 1, 1, 2]);
        assert!(at.iter().all(|b| b.0 >= 0.0 && b.0 + b.2 <= 120.0));
        assert!(at.windows(2).all(|b| b[0].1 != b[1].1 || b[0].0 + b[0].2 < b[1].0));
        assert!(blocks(&[], 120.0).is_empty());
    }
}
