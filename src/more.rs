//! The second set of wallpapers.

use crate::{
    gfx::{Face, Gfx},
    palette::{Rgb, mix},
    scenes::{BLACK, Frame, WHITE, dice, ease, wrap},
    song::Line,
};
use std::f32::consts::TAU;
use windows::Win32::System::SystemInformation::GetLocalTime;

/// The largest size, up to `most`, at which the text is no wider than `width`.
pub fn size_for(g: &Gfx, s: &str, face: Face, most: f32, width: f32) -> f32 {
    let w = g.measure(s, face, most).0;
    if w > width { most * width / w } else { most }
}

pub fn upcoming(next: Option<&Line>) -> Option<String> {
    next.filter(|n| !n.words.is_empty()).map(|n| n.words.join(" "))
}

/// Toy letters that snap onto a fridge door.
pub fn magnets(g: &Gfx, f: &Frame) {
    const TOYS: [Rgb; 6] = [[0.90, 0.25, 0.24], [0.16, 0.47, 0.86], [0.98, 0.72, 0.12], [0.18, 0.65, 0.38], [0.95, 0.47, 0.16], [0.56, 0.33, 0.77]];
    let ((w, h), p) = (g.size(), f.pal);
    let u = h / 1080.0;
    let door = mix([0.90, 0.92, 0.91], p.main, 0.14);
    g.fade(0.0, 0.0, w, h, (mix(door, WHITE, 0.4), 1.0), (mix(door, BLACK, 0.12), 1.0));
    g.bar(0.0, h * 0.80, w, 5.0 * u, mix(door, BLACK, 0.35), 1.0);
    g.bar(0.0, h * 0.80 + 5.0 * u, w, 4.0 * u, WHITE, 0.6);
    let hx = w - 120.0 * u;
    g.pill(hx + 10.0 * u, h * 0.24 + 14.0 * u, 44.0 * u, h * 0.42, 22.0 * u, BLACK, 0.16);
    g.pill(hx, h * 0.24, 44.0 * u, h * 0.42, 22.0 * u, mix(door, BLACK, 0.22), 1.0);
    g.pill(hx + 8.0 * u, h * 0.25, 10.0 * u, h * 0.40, 5.0 * u, WHITE, 0.55);

    // The cover, held up by a magnet.
    let (cx, cy, s) = (210.0 * u, 200.0 * u, 230.0 * u);
    g.turned(-4.0, cx, cy, || {
        g.bar(cx - s / 2.0 + 6.0 * u, cy - s / 2.0 + 9.0 * u, s, s, BLACK, 0.18);
        g.bar(cx - s / 2.0, cy - s / 2.0, s, s, WHITE, 1.0);
        let i = s - 22.0 * u;
        match f.cover {
            Some(b) => g.cover(b, cx - i / 2.0, cy - i / 2.0, i, i, 1.0),
            None => g.bar(cx - i / 2.0, cy - i / 2.0, i, i, p.main, 1.0),
        }
        g.disc(cx, cy - s / 2.0 + 8.0 * u, 17.0 * u, TOYS[0], 1.0);
        g.disc(cx - 5.0 * u, cy - s / 2.0 + 3.0 * u, 5.0 * u, WHITE, 0.5);
    });

    let (line, next) = f.line();
    let (at, size, _, tall) = wrap(g, &line.words, Face::Loud, 142.0 * u, w * 0.66, 3, true);
    let (left, top) = (w * 0.17, h * 0.46 - tall / 2.0);
    let mut n = 0;
    for (i, (word, q)) in line.words.iter().zip(&at).enumerate() {
        let mut x = left + q.x;
        for c in word.chars() {
            let s = c.to_string();
            let wide = g.measure(&s, Face::Loud, size).0;
            let since = ((f.pos - line.at[i]) as f32 / 0.28 - dice(n) * 0.35).clamp(0.0, 1.0);
            let k = ease(since);
            let mid = (x + wide / 2.0, top + q.y + size * 0.62 + (dice(n + 77) - 0.5) * 10.0 * u);
            g.turned((dice(n + 31) - 0.5) * 17.0 + (1.0 - k) * 25.0, mid.0, mid.1, || {
                let lift = (1.0 - k) * 46.0 * u;
                g.text_mid(&s, Face::Loud, size, mid.0 + 4.0 * u + lift * 0.4, mid.1 + 7.0 * u, BLACK, 0.24 * k);
                let ink = TOYS[(dice(n + 13) * 5.99) as usize];
                g.text_mid(&s, Face::Loud, size, mid.0, mid.1 - lift, mix(ink, BLACK, 0.30), k);
                g.text_mid(&s, Face::Loud, size, mid.0 - 1.5 * u, mid.1 - lift - 3.0 * u, ink, k);
            });
            x += wide;
            n += 1;
        }
    }
    let dark = mix(p.deep, BLACK, 0.2);
    if let Some(s) = upcoming(next) {
        g.text_mid(&s, Face::Plain, 28.0 * u, w / 2.0, h * 0.87, dark, 0.55);
    }
    g.text_mid(&f.credit(), Face::Plain, 21.0 * u, w / 2.0, h * 0.93, dark, 0.8);
}

/// A theatre front that puts up one word at a time.
pub fn marquee(g: &Gfx, f: &Frame) {
    let ((w, h), p, t) = (g.size(), f.pal, f.time);
    let u = h / 1080.0;
    let brick = mix(mix(p.deep, p.main, 0.10), BLACK, 0.25);
    g.clear(mix(brick, BLACK, 0.45));
    let (bw, bh) = (116.0 * u, 46.0 * u);
    for r in 0..(h / bh) as u32 + 1 {
        for c in 0..(w / bw) as u32 + 2 {
            let x = (c as f32 - if r % 2 == 0 { 0.0 } else { 0.5 }) * bw;
            g.bar(x, r as f32 * bh, bw - 4.0 * u, bh - 4.0 * u, mix(brick, BLACK, dice(r * 91 + c) * 0.35), 1.0);
        }
    }
    let (sw, sh) = (1420.0 * u, 520.0 * u);
    let (x, y) = ((w - sw) / 2.0, h * 0.20);
    let warm = mix(p.main, [1.0, 0.86, 0.58], 0.6);
    g.glow(w / 2.0, y + sh / 2.0, sw * 0.80, sh * 1.25, warm, 0.34 + f.level * 0.16);
    g.pill(x, y, sw, sh, 26.0 * u, mix(p.main, BLACK, 0.48), 1.0);
    let edge = 58.0 * u;
    g.bar(x + edge, y + edge, sw - 2.0 * edge, sh - 2.0 * edge, mix([1.0, 0.97, 0.90], warm, 0.15), 1.0);
    g.glow(w / 2.0, y + sh / 2.0, sw * 0.42, sh * 0.42, WHITE, 0.55);

    // The bulbs run round the frame, faster when the sound hits.
    let (across, down) = (30, 11);
    let round = 2 * (across + down);
    for i in 0..round {
        let (l, r, a, b) = (x + edge / 2.0, x + sw - edge / 2.0, y + edge / 2.0, y + sh - edge / 2.0);
        let (bx, by) = if i < across {
            (l + (r - l) * i as f32 / across as f32, a)
        } else if i < across + down {
            (r, a + (b - a) * (i - across) as f32 / down as f32)
        } else if i < 2 * across + down {
            (r - (r - l) * (i - across - down) as f32 / across as f32, b)
        } else {
            (l, b - (b - a) * (i - 2 * across - down) as f32 / down as f32)
        };
        let lit = if (i + (t * 6.0) as i32) % 3 == 0 { 0.35 } else { 1.0 };
        g.glow(bx, by, 30.0 * u, 30.0 * u, warm, 0.55 * lit);
        g.disc(bx, by, 10.5 * u, mix(mix(p.main, BLACK, 0.3), [1.0, 0.95, 0.80], lit), 1.0);
    }

    let (line, _) = f.line();
    let i = line.at.iter().rposition(|a| *a <= f.pos).unwrap_or(0);
    if let Some(word) = line.words.get(i) {
        let k = f.sung(&line, i, 0.16);
        let word = word.to_uppercase();
        let size = size_for(g, &word, Face::Loud, 270.0 * u, sw - 2.0 * edge - 110.0 * u);
        g.text_mid(&word, Face::Loud, size, w / 2.0, y + sh / 2.0 + (1.0 - k) * 26.0 * u, [0.09, 0.07, 0.08], 0.2 + 0.8 * k);
    }

    // The whole line on the board beneath.
    let (at, size, _, tall) = wrap(g, &line.words, Face::Plain, 42.0 * u, sw * 0.86, 2, true);
    let top = y + sh + 60.0 * u;
    g.pill(x + 70.0 * u, top - 22.0 * u, sw - 140.0 * u, tall + 44.0 * u, 10.0 * u, [0.07, 0.06, 0.07], 0.94);
    for (i, (word, q)) in line.words.iter().zip(&at).enumerate() {
        g.text(word, Face::Plain, size, (w - sw * 0.86) / 2.0 + q.x, top + q.y, warm, 0.35 + 0.65 * f.sung(&line, i, 0.2));
    }
    g.text_mid(&f.credit(), Face::Plain, 21.0 * u, w / 2.0, h * 0.94, p.text, 0.75);
}

/// Words drafted on blue paper, each measured as it is sung.
pub fn blueprint(g: &Gfx, f: &Frame) {
    let ((w, h), p) = (g.size(), f.pal);
    let u = h / 1080.0;
    let paper = mix([0.06, 0.20, 0.40], p.second, 0.22);
    let chalk = mix([0.86, 0.94, 1.0], p.text, 0.3);
    g.clear(paper);
    g.glow(w * 0.4, h * 0.4, w * 0.7, h * 0.9, WHITE, 0.07);
    let step = 40.0 * u;
    for i in 0..(w / step) as u32 + 1 {
        g.bar(i as f32 * step, 0.0, 1.0 * u, h, chalk, if i % 5 == 0 { 0.15 } else { 0.06 });
    }
    for i in 0..(h / step) as u32 + 1 {
        g.bar(0.0, i as f32 * step, w, 1.0 * u, chalk, if i % 5 == 0 { 0.15 } else { 0.06 });
    }
    g.outline(36.0 * u, 36.0 * u, w - 72.0 * u, h - 72.0 * u, 0.0, 3.0 * u, chalk, 0.75);

    let (line, next) = f.line();
    let (at, size, step, tall) = wrap(g, &line.words, Face::Loud, 122.0 * u, w * 0.78, 3, false);
    let open = 1.42; // room above each row for the measurements
    let (left, top) = (w * 0.10, h * 0.42 - tall * open / 2.0);
    for (i, (word, q)) in line.words.iter().zip(&at).enumerate() {
        let k = f.sung(&line, i, 0.4);
        let (x, y) = (left + q.x, top + q.y * open);
        g.bar(x, y + size * 1.02, q.w, 1.5 * u, chalk, 0.30);
        g.text(word, Face::Loud, size, x, y, chalk, 0.16 + 0.84 * k);
        if k > 0.0 {
            let (ly, end) = (y + size * 0.02, x + q.w * k);
            g.line(x, ly, end, ly, 2.0 * u, chalk, 0.85);
            for e in [x, end] {
                g.line(e, ly - 11.0 * u, e, ly + 11.0 * u, 2.0 * u, chalk, 0.85);
                g.line(e - 6.0 * u, ly + 6.0 * u, e + 6.0 * u, ly - 6.0 * u, 2.0 * u, chalk, 0.85);
            }
            let size = format!("{:.0}", q.w / u * k);
            g.text_mid(&size, Face::Mono, 19.0 * u, x + q.w / 2.0, ly - 16.0 * u, chalk, 0.9 * k);
        }
    }
    let base = top + (at.last().map_or(0.0, |q| q.y) + step) * open;
    if let Some(s) = upcoming(next) {
        g.text(&s, Face::Mono, 27.0 * u, left, base + 18.0 * u, chalk, 0.55);
    }

    // The title block every drawing has.
    let (bw, bh) = (560.0 * u, 156.0 * u);
    let (x, y) = (w - 36.0 * u - bw, h - 36.0 * u - bh);
    g.bar(x, y, bw, bh, paper, 1.0);
    g.outline(x, y, bw, bh, 0.0, 3.0 * u, chalk, 0.75);
    g.bar(x, y + 82.0 * u, bw, 2.0 * u, chalk, 0.6);
    let (title, artist) = (if f.song.title.is_empty() { "Untitled" } else { &f.song.title }, &f.song.artist);
    g.text("TITLE", Face::Mono, 15.0 * u, x + 16.0 * u, y + 10.0 * u, chalk, 0.6);
    g.text(title, Face::Mono, size_for(g, title, Face::Mono, 30.0 * u, bw - 32.0 * u), x + 16.0 * u, y + 34.0 * u, chalk, 1.0);
    g.text("DRAWN BY", Face::Mono, 15.0 * u, x + 16.0 * u, y + 90.0 * u, chalk, 0.6);
    g.text(artist, Face::Mono, size_for(g, artist, Face::Mono, 24.0 * u, bw - 32.0 * u), x + 16.0 * u, y + 112.0 * u, chalk, 1.0);
}

/// An oscilloscope whose trace is the sound, with the words riding above it.
pub fn pulse(g: &Gfx, f: &Frame) {
    let ((w, h), p, t) = (g.size(), f.pal, f.time);
    let u = h / 1080.0;
    let beam = mix(p.main, WHITE, 0.12);
    g.clear(mix(p.deep, BLACK, 0.6));
    g.glow(w / 2.0, h * 0.62, w * 0.62, h * 0.55, p.main, 0.10 + f.level * 0.14);
    let step = 96.0 * u;
    for i in 0..(w / step) as u32 + 1 {
        g.bar(i as f32 * step, 0.0, 1.0 * u, h, beam, 0.08);
    }
    for i in 0..(h / step) as u32 + 1 {
        g.bar(0.0, i as f32 * step, w, 1.0 * u, beam, 0.08);
    }

    let mid = h * 0.70;
    let height = (16.0 + 150.0 * f.level) * u;
    let trace = |i: usize| {
        let s = i as f32 / 150.0;
        let hump = (s * TAU / 2.0).sin().powi(2);
        let wave = (s * 41.0 + t * 7.0).sin() * 0.55 + (s * 93.0 - t * 11.0).sin() * 0.30 + (s * 17.0 + t * 3.0).sin() * 0.35;
        (s * w, mid + wave * hump * height)
    };
    for i in 0..150 {
        let (a, b) = (trace(i), trace(i + 1));
        for (wide, alpha) in [(20.0, 0.07), (9.0, 0.18), (3.5, 1.0)] {
            g.line(a.0, a.1, b.0, b.1, wide * u, beam, alpha);
        }
    }

    let (line, next) = f.line();
    let (at, size, _, tall) = wrap(g, &line.words, Face::Loud, 128.0 * u, w * 0.82, 2, true);
    let top = h * 0.36 - tall / 2.0;
    let now = line.at.iter().rposition(|a| *a <= f.pos);
    for (i, (word, q)) in line.words.iter().zip(&at).enumerate() {
        let k = f.sung(&line, i, 0.22);
        // The word being sung jumps with the sound.
        let hop = if now == Some(i) && line.start >= 0.0 { f.level * 34.0 * u } else { 0.0 };
        let (x, y) = (w * 0.09 + q.x, top + q.y - hop);
        if now == Some(i) {
            g.glow(x + q.w / 2.0, y + size * 0.65, q.w * 0.8, size * 0.9, beam, 0.22 + 0.3 * f.level);
        }
        g.text(word, Face::Loud, size, x, y, if now == Some(i) { mix(beam, WHITE, 0.45) } else { p.text }, 0.18 + 0.82 * k);
    }
    if let Some(s) = upcoming(next) {
        g.text_mid(&s, Face::Plain, 28.0 * u, w / 2.0, h * 0.90, p.text, 0.45);
    }
    g.text(&f.credit(), Face::Plain, 21.0 * u, 60.0 * u, 50.0 * u, p.text, 0.7);
}

/// How far the paper has rolled up for a new line, from 0 to 1. Starts and stops gently.
pub fn roll(since: f64, long: f64) -> f32 {
    let t = (since / (long * 0.8).clamp(0.05, ROLL)).clamp(0.0, 1.0) as f32;
    t * t * (3.0 - 2.0 * t)
}
/// Seconds the paper takes to roll up.
pub const ROLL: f64 = 0.6;

/// Lines struck onto paper, with the earlier ones scrolled up above.
pub fn typewriter(g: &Gfx, f: &Frame) {
    let ((w, h), p) = (g.size(), f.pal);
    let u = h / 1080.0;
    let desk = mix(mix(p.deep, [0.20, 0.13, 0.09], 0.5), BLACK, 0.2);
    g.clear(desk);
    g.glow(w / 2.0, h * 0.35, w * 0.65, h * 0.95, mix(p.main, [1.0, 0.85, 0.6], 0.6), 0.30);

    let (line, _) = f.line();
    let (pw, size) = (1240.0 * u, 56.0 * u);
    let room = pw - 200.0 * u;
    let count = f.song.lines.partition_point(|l| l.start <= f.pos);
    let now = size_for(g, &line.words.join(" "), Face::Type, size, room);

    // The paper never moves sideways: so much of the screen sliding about is hard to look at.
    let (x, foot) = ((w - pw) / 2.0, h * 0.80);
    g.bar(x + 14.0 * u, 0.0, pw, foot, BLACK, 0.28);
    g.bar(x, 0.0, pw, foot, [0.955, 0.94, 0.895], 1.0);
    g.bar(x + 62.0 * u, 0.0, 2.0 * u, foot, [0.85, 0.42, 0.40], 0.45);
    let ink = [0.13, 0.12, 0.14];
    let base = foot - 160.0 * u;
    // How far down the lines still are, from 1 to 0, as the last one makes room for this one.
    let before = count.checked_sub(2).and_then(|i| f.song.lines.get(i));
    let low = if before.is_some_and(|l| !l.words.is_empty()) { 1.0 - roll(f.pos - line.start, line.end - line.start) } else { 0.0 };
    let earlier = f.song.lines[..count.saturating_sub(1)].iter().rev().filter(|l| !l.words.is_empty());
    for (n, l) in earlier.take(6).enumerate() {
        let s = l.words.join(" ");
        let size = size_for(g, &s, Face::Type, size, room);
        let up = n as f32 + 1.0 - low;
        let a = if up < 1.0 { 0.90 - 0.28 * up } else { 0.69 - 0.07 * up };
        g.text(&s, Face::Type, size, x + 100.0 * u, base - up * 96.0 * u, ink, a);
    }
    // Letters soak in one after another, and the guide glides along with them.
    let (mut cx, mut pen) = (x + 100.0 * u, x + 100.0 * u);
    let gap = g.measure("0", Face::Type, now).0;
    for (i, word) in line.words.iter().enumerate() {
        for (n, c) in word.chars().enumerate() {
            let k = ((f.pos - line.at[i] - n as f64 * 0.025) / 0.16).clamp(0.0, 1.0) as f32;
            let s = c.to_string();
            let wide = g.measure(&s, Face::Type, now).0;
            if k > 0.0 {
                g.text(&s, Face::Type, now, cx, base + low * 96.0 * u, ink, 0.90 * k);
            }
            pen += k * (wide + if n == 0 && i > 0 { gap } else { 0.0 });
            cx += wide;
        }
        cx += gap;
    }

    let bar = h * 0.80;
    g.fade(0.0, bar - 34.0 * u, w, 34.0 * u, (BLACK, 0.0), (BLACK, 0.35));
    g.pill(w * 0.07, bar, w * 0.86, 104.0 * u, 52.0 * u, [0.10, 0.10, 0.115], 1.0);
    g.pill(w * 0.09, bar + 14.0 * u, w * 0.82, 14.0 * u, 7.0 * u, WHITE, 0.10);
    for side in [w * 0.07, w * 0.93] {
        g.disc(side, bar + 52.0 * u, 64.0 * u, [0.16, 0.16, 0.18], 1.0);
        g.ring(side, bar + 52.0 * u, 50.0 * u, 4.0 * u, mix(p.main, WHITE, 0.2), 0.8);
    }
    // The guide shows where the next letter lands.
    g.shape(&[(pen - 12.0 * u, bar + 4.0 * u), (pen + 12.0 * u, bar + 4.0 * u), (pen, bar - 20.0 * u)], p.main, 1.0);
    g.text_mid(&f.credit(), Face::Plain, 22.0 * u, w / 2.0, h * 0.945, p.text, 0.8);
}

/// A wall clock whose second hand lights the marks it passes, with the words beside it.
pub fn dial(g: &Gfx, f: &Frame) {
    let ((w, h), p) = (g.size(), f.pal);
    let u = h / 1080.0;
    g.clear(p.deep);
    if let Some(b) = f.blur {
        g.cover(b, 0.0, 0.0, w, h, 0.38);
    }
    g.bar(0.0, 0.0, w, h, BLACK, 0.22);
    let (cx, cy, r) = (w * 0.255, h * 0.5, 325.0 * u);
    g.glow(cx, cy, r * 1.7, r * 1.7, p.main, 0.22 + 0.12 * f.level);
    g.disc(cx, cy, r, mix(p.deep, BLACK, 0.35), 0.92);

    let now = unsafe { GetLocalTime() };
    let second = now.wSecond as f32 + now.wMilliseconds as f32 / 1000.0;
    for i in 0..60 {
        let a = i as f32 / 60.0 * TAU;
        let (s, c) = a.sin_cos();
        let big = i % 5 == 0;
        let (from, to) = (r * if big { 0.84 } else { 0.89 }, r * 0.945);
        // The second hand lights each mark as it gets there.
        let lit = second >= i as f32;
        g.line(cx + s * from, cy - c * from, cx + s * to, cy - c * to, if big { 7.0 } else { 3.5 } * u, if lit { p.main } else { p.text }, if lit { 1.0 } else { 0.25 });
    }
    let minute = now.wMinute as f32 + second / 60.0;
    let hour = (now.wHour % 12) as f32 + minute / 60.0;
    let hand = |turn: f32, long: f32, back: f32, wide: f32, c: Rgb| {
        let (s, k) = (turn * TAU).sin_cos();
        g.line(cx - s * r * back, cy + k * r * back, cx + s * r * long, cy - k * r * long, wide * u, c, 1.0);
    };
    hand(hour / 12.0, 0.46, 0.08, 17.0, p.text);
    hand(minute / 60.0, 0.70, 0.08, 11.0, p.text);
    hand(second / 60.0, 0.78, 0.16, 4.0, p.main);
    g.disc(cx, cy, 17.0 * u, p.main, 1.0);
    g.disc(cx, cy, 6.0 * u, p.deep, 1.0);

    let (line, next) = f.line();
    let (at, size, _, tall) = wrap(g, &line.words, Face::Loud, 108.0 * u, w * 0.45, 4, false);
    let (left, top) = (w * 0.49, h * 0.48 - tall / 2.0);
    for (i, (word, q)) in line.words.iter().zip(&at).enumerate() {
        let k = f.sung(&line, i, 0.35);
        g.text(word, Face::Loud, size, left + q.x + (1.0 - k) * 12.0 * u, top + q.y, p.text, 0.20 + 0.80 * k);
    }
    if let Some(s) = upcoming(next) {
        g.text(&s, Face::Plain, size_for(g, &s, Face::Plain, 30.0 * u, w * 0.45), left, top + tall + 34.0 * u, p.text, 0.5);
    }
    // How far the song is.
    if f.song.duration > 0.0 {
        let part = (f.pos / f.song.duration).clamp(0.0, 1.0) as f32;
        g.bar(left, h * 0.88, w * 0.45, 4.0 * u, p.text, 0.18);
        g.bar(left, h * 0.88, w * 0.45 * part, 4.0 * u, p.main, 1.0);
    }
    let credit = f.credit();
    g.text(&credit, Face::Plain, size_for(g, &credit, Face::Plain, 22.0 * u, w * 0.45), left, h * 0.90, mix(p.main, WHITE, 0.35), 0.9);
}

/// A meadow at night. Fireflies fly in and light each word as it is sung.
pub fn fireflies(g: &Gfx, f: &Frame) {
    let ((w, h), p, t) = (g.size(), f.pal, f.time);
    let u = h / 1080.0;
    let night = mix(p.deep, [0.03, 0.09, 0.09], 0.5);
    g.fade(0.0, 0.0, w, h, (mix(night, BLACK, 0.45), 1.0), (mix(night, p.second, 0.35), 1.0));
    let fly = mix([0.93, 1.0, 0.48], p.main, 0.18);
    // Hills, far to near.
    for n in 0..3 {
        let k = n as f32;
        let mut pts: Vec<(f32, f32)> = (0..=40)
            .map(|i| i as f32 / 40.0)
            .map(|s| (s * w, h * (0.66 + k * 0.085) + ((s * (5.0 + k * 2.0) + k * 2.3).sin() * 42.0 + (s * 13.0 + k).sin() * 12.0) * u))
            .collect();
        pts.extend([(w, h), (0.0, h)]);
        g.shape(&pts, mix(mix(night, p.second, 0.26), mix(night, BLACK, 0.55), (k + 1.0) / 3.0), 1.0);
    }

    let wander = |n: u32| {
        let (a, b) = (dice(n) * TAU, dice(n + 400) * TAU);
        let pace = 0.10 + dice(n + 800) * 0.16;
        (
            w * (dice(n + 1200) + 0.07 * (t * pace + a).sin() + 0.03 * (t * pace * 2.7 + b).cos()),
            h * (0.30 + dice(n + 1600) * 0.58 + 0.06 * (t * pace * 1.4 + b).sin()),
        )
    };
    let spark = |x: f32, y: f32, a: f32, r: f32| {
        g.glow(x, y, 26.0 * r * u, 26.0 * r * u, fly, 0.55 * a);
        g.disc(x, y, 3.6 * r * u, mix(fly, WHITE, 0.5), a);
    };
    for n in 0..48 {
        let (x, y) = wander(n);
        spark(x, y, 0.25 + 0.75 * (t * (0.8 + dice(n + 50)) + n as f32).sin().max(0.0), 0.7 + dice(n + 90) * 0.5);
    }

    let (line, next) = f.line();
    let (at, size, _, tall) = wrap(g, &line.words, Face::Loud, 124.0 * u, w * 0.78, 3, true);
    let top = h * 0.36 - tall / 2.0;
    for (i, (word, q)) in line.words.iter().zip(&at).enumerate() {
        let k = f.sung(&line, i, 0.6);
        let (x, y) = (w * 0.11 + q.x, top + q.y);
        g.glow(x + q.w / 2.0, y + size * 0.65, q.w * 0.72 + 30.0 * u, size * 0.95, fly, k * (0.20 + 0.14 * f.level));
        g.text(word, Face::Loud, size, x, y, mix(mix(night, WHITE, 0.45), mix(fly, WHITE, 0.55), k), 0.26 + 0.74 * k);
        // They set off a little early, so as to arrive on time.
        let come = ease((((f.pos - line.at[i]) as f32 + 0.55) / 0.7).clamp(0.0, 1.0));
        if come > 0.0 && line.start >= 0.0 {
            for j in 0..5 {
                let n = 100 + i as u32 * 7 + j;
                let (fx, fy) = wander(n);
                let (tx, ty) = (x + q.w * (j as f32 + 0.5) / 5.0, y + size * (0.16 + dice(n) * 0.12) + (t * 3.0 + j as f32 * 1.4).sin() * 7.0 * u);
                spark(fx + (tx - fx) * come, fy + (ty - fy) * come, 0.9, 0.8);
            }
        }
    }

    // Grass in front, leaning with the wind.
    let blade = mix(night, BLACK, 0.72);
    for n in 0..150 {
        let x = n as f32 / 149.0 * w + (dice(n + 3000) - 0.5) * 16.0 * u;
        let tall = (60.0 + dice(n + 3300) * 120.0) * u;
        let lean = ((t * 0.8 + x / w * 7.0).sin() * 13.0 + (dice(n + 3600) - 0.5) * 42.0) * u;
        g.shape(&[(x - 5.0 * u, h), (x + 5.0 * u, h), (x + lean, h - tall)], blade, 1.0);
    }
    if let Some(s) = upcoming(next) {
        g.text_mid(&s, Face::Plain, 28.0 * u, w / 2.0, h * 0.63, p.text, 0.45);
    }
    g.text(&f.credit(), Face::Plain, 21.0 * u, 60.0 * u, 50.0 * u, p.text, 0.7);
}

/// Each word is let go in a paper lantern over a still lake.
pub fn lanterns(g: &Gfx, f: &Frame) {
    let ((w, h), p, t) = (g.size(), f.pal, f.time);
    let u = h / 1080.0;
    let shore = h * 0.80;
    let dusk = mix(p.deep, [0.07, 0.06, 0.16], 0.4);
    let glow = mix(p.main, [1.0, 0.68, 0.30], 0.55);
    g.fade(0.0, 0.0, w, shore, (mix(dusk, BLACK, 0.35), 1.0), (mix(dusk, p.second, 0.45), 1.0));
    g.fade(0.0, shore, w, h - shore, (mix(dusk, p.second, 0.32), 1.0), (mix(dusk, BLACK, 0.5), 1.0));

    // The ones let go long ago, and their light on the water.
    for n in 0..26 {
        let far = 0.35 + dice(n) * 0.65;
        let up = (dice(n + 60) + t * 0.007 * far).fract();
        let x = w * dice(n + 120) + (t * 0.2 + n as f32).sin() * 22.0 * u;
        let (y, s) = (shore * (1.0 - up), 17.0 * far * u);
        let a = 0.75 * (1.0 - up).min(up * 8.0).min(1.0);
        g.glow(x, y, s * 4.0, s * 4.0, glow, 0.35 * a);
        g.pill(x - s * 0.7, y - s, s * 1.4, s * 2.0, s * 0.5, mix(glow, WHITE, 0.25), a);
        g.pill(x - s * 0.9, shore + (shore - y) * 0.24, s * 1.8, 3.0 * u, 1.5 * u, glow, 0.35 * a);
    }
    let mut hills: Vec<(f32, f32)> = (0..=50)
        .map(|i| i as f32 / 50.0)
        .map(|s| (s * w, shore - (46.0 + (s * 9.0).sin() * 26.0 + (s * 21.0 + 1.0).sin() * 13.0) * u))
        .collect();
    hills.extend([(w, shore), (0.0, shore)]);
    g.shape(&hills, mix(dusk, BLACK, 0.6), 1.0);

    let (line, next) = f.line();
    let (at, size, step, tall) = wrap(g, &line.words, Face::Loud, 86.0 * u, w * 0.74, 3, true);
    let open = 1.62;
    let top = h * 0.42 - tall * open / 2.0;
    // All the light first, so that no lantern dims the one beside it.
    for pass in 0..2 {
        for (i, (word, q)) in line.words.iter().zip(&at).enumerate() {
            let k = f.sung(&line, i, 0.9);
            let since = ((f.pos - line.at[i]) as f32).clamp(0.0, 6.0);
            let sway = (t * 0.9 + i as f32 * 1.7).sin();
            let rise = if line.start >= 0.0 { since * 7.0 * u } else { 0.0 };
            let mid = (w * 0.5 + (q.x + q.w / 2.0 - w * 0.37) * 1.14 + sway * 4.0 * u, top + q.y * open + step * 0.6 + (1.0 - k) * 120.0 * u - rise);
            let (lw, lh) = (q.w + size * 0.22, size * 1.52);
            if k <= 0.0 {
                continue;
            }
            if pass == 0 {
                g.glow(mid.0, mid.1, lw * 0.85 + 50.0 * u, lh * 1.25, glow, k * (0.30 + 0.16 * f.level));
                continue;
            }
            g.turned(sway * 1.3, mid.0, mid.1, || {
                let (x, y) = (mid.0 - lw / 2.0, mid.1 - lh / 2.0);
                g.pill(x, y, lw, lh, size * 0.24, mix(glow, WHITE, 0.30), k);
                g.inside(x + size * 0.075, y, lw - size * 0.15, lh - size * 0.075, || g.glow(mid.0, mid.1 + lh * 0.45, lw * 0.6, lh * 0.75, [1.0, 0.97, 0.82], 0.75 * k));
                for e in [y - 3.0 * u, y + lh - 5.0 * u] {
                    g.pill(x + size * 0.16, e, lw - size * 0.32, 8.0 * u, 4.0 * u, mix(glow, BLACK, 0.55), k);
                }
                g.text_mid(word, Face::Loud, size, mid.0, mid.1, [0.20, 0.08, 0.06], k);
            });
        }
    }
    if let Some(s) = upcoming(next) {
        g.text_mid(&s, Face::Plain, 28.0 * u, w / 2.0, h * 0.90, p.text, 0.5);
    }
    g.text_mid(&f.credit(), Face::Plain, 21.0 * u, w / 2.0, h * 0.95, p.text, 0.75);
}

/// A row of stitches from one point to another, `k` of the way sewn.
fn sew(g: &Gfx, from: (f32, f32), to: (f32, f32), k: f32, u: f32, thread: Rgb) {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let long = dx.hypot(dy);
    let n = (long / (21.0 * u)).round().max(1.0);
    for i in 0..(n * k).ceil() as u32 {
        let (a, b) = ((i as f32 + 0.18) / n, (i as f32 + 0.78) / n);
        let at = |s: f32, off: f32| (from.0 + dx * s, from.1 + dy * s + off);
        let (p, q) = (at(a, 1.5 * u), at(b, 1.5 * u));
        g.line(p.0, p.1, q.0, q.1, 4.0 * u, BLACK, 0.30);
        let (p, q) = (at(a, 0.0), at(b, 0.0));
        g.line(p.0, p.1, q.0, q.1, 3.6 * u, thread, 1.0);
    }
}

/// The outline of cloth cut with zigzag scissors.
fn pinked(x: f32, y: f32, w: f32, h: f32, tooth: f32) -> Vec<(f32, f32)> {
    let (across, down) = ((w / tooth).round().max(2.0), (h / tooth).round().max(2.0));
    let bite = tooth * 0.42;
    let mut pts = Vec::new();
    let mut edge = |from: (f32, f32), to: (f32, f32), n: f32, inward: (f32, f32)| {
        for i in 0..n as u32 {
            for (s, deep) in [(i as f32 / n, 0.0), ((i as f32 + 0.5) / n, bite)] {
                pts.push((from.0 + (to.0 - from.0) * s + inward.0 * deep, from.1 + (to.1 - from.1) * s + inward.1 * deep));
            }
        }
    };
    let (r, b) = (x + w, y + h);
    edge((x, y), (r, y), across, (0.0, 1.0));
    edge((r, y), (r, b), down, (-1.0, 0.0));
    edge((r, b), (x, b), across, (0.0, -1.0));
    edge((x, b), (x, y), down, (1.0, 0.0));
    pts
}

/// Every word is a scrap of cloth in a type of its own, sewn onto denim as it is sung.
pub fn patchwork(g: &Gfx, f: &Frame) {
    const FACES: [Face; 5] = [Face::Loud, Face::Serif, Face::Poster, Face::Hand, Face::Type];
    let ((w, h), p) = (g.size(), f.pal);
    let u = h / 1080.0;
    let denim = mix([0.13, 0.22, 0.38], p.second, 0.16);
    let gold = [0.93, 0.66, 0.27];
    g.clear(denim);
    // The weave runs in slanted threads.
    let step = 13.0 * u;
    for i in 0..((w + h) / step) as u32 {
        let x = i as f32 * step - h;
        g.line(x, h, x + h, 0.0, 3.0 * u, if i % 2 == 0 { WHITE } else { BLACK }, 0.035 + 0.045 * dice(i));
    }
    g.glow(w * 0.5, h * 0.42, w * 0.6, h * 0.75, mix(denim, WHITE, 0.55), 0.26);
    // A seam along the foot, sewn twice.
    let seam = h * 0.775;
    g.fade(0.0, seam, w, 26.0 * u, (BLACK, 0.30), (BLACK, 0.0));
    g.bar(0.0, seam - 3.0 * u, w, 3.0 * u, mix(denim, WHITE, 0.3), 0.6);
    for y in [seam - 20.0 * u, seam - 38.0 * u] {
        sew(g, (0.0, y), (w, y), 1.0, u, gold);
    }

    let (line, next) = f.line();
    let seed = (line.start.abs() * 10.0) as u32;
    let scraps: Vec<(String, Face)> = line
        .words
        .iter()
        .enumerate()
        .map(|(i, word)| {
            // Stepping by two through five means neighbours always differ.
            let face = FACES[(seed as usize + i * 2) % FACES.len()];
            (if face == Face::Poster { word.to_uppercase() } else { word.clone() }, face)
        })
        .collect();

    // Rows of patches, shrunk until they fit above the seam.
    let room = w * 0.86;
    let mut size = 128.0 * u;
    let (rows, widths) = loop {
        let widths: Vec<f32> = scraps.iter().map(|(s, face)| g.measure(s, *face, size).0 + size * 0.62).collect();
        let mut rows: Vec<(usize, usize, f32)> = Vec::new();
        for (i, wide) in widths.iter().enumerate() {
            match rows.last_mut() {
                Some(r) if r.2 + size * 0.20 + wide <= room => *r = (r.0, i + 1, r.2 + size * 0.20 + wide),
                _ => rows.push((i, i + 1, *wide)),
            }
        }
        let fits = widths.iter().all(|x| *x <= room) && rows.len() as f32 * size * 1.82 <= h * 0.62;
        if fits || size < 16.0 * u {
            break (rows, widths);
        }
        size *= 0.92;
    };
    let (tall, pitch) = (size * 1.56, size * 1.82);
    let top = h * 0.385 - rows.len() as f32 * pitch / 2.0 + pitch / 2.0;
    let cloth = [[0.95, 0.91, 0.82], p.main, [0.79, 0.24, 0.22], [0.16, 0.17, 0.21], [0.95, 0.76, 0.30], mix(p.second, WHITE, 0.30)];
    for (r, (from, to, full)) in rows.iter().enumerate() {
        let mut x = (w - full) / 2.0;
        for i in *from..*to {
            let (wide, n) = (widths[i], seed + i as u32 * 17);
            let since = (f.pos - line.at[i]) as f32;
            let mid = (x + wide / 2.0, top + r as f32 * pitch + (dice(n) - 0.5) * size * 0.14);
            x += wide + size * 0.20;
            if since <= 0.0 {
                continue;
            }
            let k = ease((since / 0.22).min(1.0));
            let sewn = (since / 0.9).min(1.0);
            let lift = (1.0 - k) * 34.0 * u;
            let base = cloth[(seed as usize + i * 5 + i / 6) % cloth.len()];
            let dark = base[0] * 0.3 + base[1] * 0.59 + base[2] * 0.11 < 0.5;
            let (ink, trim) = if dark { ([0.97, 0.94, 0.87], gold) } else { ([0.12, 0.12, 0.16], mix(base, BLACK, 0.62)) };
            g.turned((dice(n + 5) - 0.5) * 7.0 + (1.0 - k) * 7.0, mid.0, mid.1, || {
                let (l, t) = (mid.0 - wide / 2.0, mid.1 - tall / 2.0 - lift);
                let tooth = 19.0 * u;
                g.shape(&pinked(l + 5.0 * u, t + 9.0 * u + lift, wide, tall, tooth), BLACK, 0.30 * k);
                g.shape(&pinked(l, t, wide, tall, tooth), base, k);
                // Plain, striped, dotted or checked.
                let print = if dark { WHITE } else { BLACK };
                let e = 10.0 * u;
                g.inside(l + e, t + e, wide - 2.0 * e, tall - 2.0 * e, || {
                    let gap = 27.0 * u;
                    let (cols, lines) = ((wide / gap) as u32 + 1, (tall / gap) as u32 + 1);
                    match (dice(n + 9) * 3.99) as u32 {
                        1 => (0..cols).for_each(|c| g.bar(l + c as f32 * gap, t, gap * 0.45, tall, print, 0.055 * k)),
                        2 => (0..cols * lines).for_each(|d| {
                            let (c, r) = (d % cols, d / cols);
                            let shift = if r % 2 == 0 { 0.0 } else { gap / 2.0 };
                            g.disc(l + c as f32 * gap + shift, t + r as f32 * gap + gap / 2.0, 4.2 * u, print, 0.10 * k);
                        }),
                        3 => {
                            (0..cols).for_each(|c| g.bar(l + c as f32 * gap * 2.0, t, gap, tall, print, 0.05 * k));
                            (0..lines).for_each(|r| g.bar(l, t + r as f32 * gap * 2.0, wide, gap, print, 0.05 * k));
                        }
                        _ => {}
                    }
                });
                // The thread goes round one side after another.
                let e = 19.0 * u;
                let c = [(l + e, t + e), (l + wide - e, t + e), (l + wide - e, t + tall - e), (l + e, t + tall - e)];
                for side in 0..4 {
                    let part = (sewn * 4.0 - side as f32).clamp(0.0, 1.0);
                    if part > 0.0 {
                        sew(g, c[side], c[(side + 1) % 4], part, u, trim);
                    }
                }
                let (s, face) = &scraps[i];
                g.text_mid(s, *face, size, mid.0, mid.1 - lift, ink, k);
            });
        }
    }

    // The cover in an embroidery hoop, with the title beside it.
    let (cx, cy, r) = (w - 190.0 * u, h * 0.835, 122.0 * u);
    g.disc(cx + 5.0 * u, cy + 10.0 * u, r + 15.0 * u, BLACK, 0.30);
    match f.cover {
        Some(b) => g.round_cover(b, cx, cy, r, 0.0),
        None => g.disc(cx, cy, r, p.main, 1.0),
    }
    let wood = [0.80, 0.60, 0.38];
    g.ring(cx, cy, r + 6.0 * u, 18.0 * u, wood, 1.0);
    g.ring(cx, cy, r + 6.0 * u, 2.0 * u, mix(wood, BLACK, 0.4), 0.7);
    g.pill(cx - 17.0 * u, cy - r - 32.0 * u, 34.0 * u, 22.0 * u, 5.0 * u, [0.80, 0.72, 0.50], 1.0);
    g.disc(cx + 23.0 * u, cy - r - 21.0 * u, 9.0 * u, [0.66, 0.57, 0.36], 1.0);

    let (left, width) = (70.0 * u, w * 0.70);
    let credit = f.credit();
    g.text(&credit, Face::Hand, size_for(g, &credit, Face::Hand, 32.0 * u, width), left, h * 0.875, [0.96, 0.92, 0.83], 0.95);
    if let Some(s) = upcoming(next) {
        g.text(&s, Face::Plain, size_for(g, &s, Face::Plain, 27.0 * u, width), left, h * 0.825, WHITE, 0.55);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{gfx::Tools, palette::Palette, song::Song};

    #[test]
    fn the_paper_rolls_gently() {
        assert_eq!((roll(0.0, 6.0), roll(ROLL, 6.0), roll(0.2, 0.2)), (0.0, 1.0, 1.0));
        assert!((0..60).all(|n| (roll((n + 1) as f64 / 60.0, 6.0) - roll(n as f64 / 60.0, 6.0)).abs() < 0.05));
    }

    /// Draws Typewriter sixty times a second over a new line and compares the pixels.
    #[test]
    fn the_paper_never_moves_sideways() {
        unsafe { _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED) };
        const W: usize = 960;
        const H: usize = 540;
        let tools = Tools::new().unwrap();
        let (sheet, rt) = tools.sheet(W as u32, H as u32).unwrap();
        let g = Gfx::new(&tools, rt.clone()).unwrap();
        let song = Song::demo().by_line(0.025);
        let mut last: Option<Vec<u8>> = None;
        for n in 0..108 {
            let pos = 5.8 + n as f64 / 60.0;
            let f = Frame { song: &song, pos, time: pos as f32, level: 0.5, pal: Palette::default(), cover: None, blur: None, photo: None };
            let mut px = vec![0u8; W * H * 4];
            unsafe {
                rt.BeginDraw();
                typewriter(&g, &f);
                rt.EndDraw(None, None).unwrap();
                sheet.CopyPixels(std::ptr::null(), W as u32 * 4, &mut px).unwrap();
            }
            if let Some(old) = &last {
                // The desk, the edge of the paper and its margin.
                let still = (0..H * 78 / 100).all(|y| px[y * W * 4..][..215 * 4] == old[y * W * 4..][..215 * 4]);
                assert!(still, "the paper moved at {pos:.2} s");
            }
            last = Some(px);
        }
    }
}
