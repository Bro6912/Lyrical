//! Stargazer, Source, Campy and Texty.

use crate::{
    gfx::{Face, Gfx},
    more::{size_for, upcoming},
    palette::{Rgb, mix},
    panel::{fit, rows_of},
    scenes::{BLACK, Frame, WHITE, dice, ease, wrap},
    song::Line,
};
use std::f32::consts::TAU;

/// Hours of right ascension, degrees of declination, and the star it is joined to.
type Star = (f32, f32, usize);

struct Figure {
    name: &'static str,
    stars: &'static [Star],
    /// Joins beyond the one each star has.
    extra: &'static [(usize, usize)],
}

/// Fewest stars first. Positions are the real ones.
const SKY: [Figure; 8] = [
    Figure { name: "ARIES", stars: &[(2.833, 27.26, 0), (2.120, 23.46, 0), (1.911, 20.81, 1), (1.892, 19.29, 2)], extra: &[] },
    Figure {
        name: "CASSIOPEIA",
        stars: &[(1.906, 63.67, 0), (1.430, 60.24, 0), (0.945, 60.72, 1), (0.675, 56.54, 2), (0.153, 59.15, 3)],
        extra: &[],
    },
    Figure {
        name: "LYRA",
        stars: &[(18.616, 38.78, 0), (18.746, 37.60, 0), (18.835, 33.36, 1), (18.982, 32.69, 2), (18.908, 36.90, 3)],
        extra: &[(1, 4)],
    },
    Figure {
        name: "CYGNUS",
        stars: &[(20.690, 45.28, 0), (20.370, 40.26, 0), (20.770, 33.97, 1), (19.750, 45.13, 1), (19.940, 35.08, 1), (19.512, 27.96, 4)],
        extra: &[],
    },
    Figure {
        name: "URSA MAJOR",
        stars: &[
            (13.792, 49.31, 0), (13.399, 54.93, 0), (12.900, 55.96, 1), (12.257, 57.03, 2), (11.897, 53.69, 3), (11.031, 56.38, 4), (11.062, 61.75, 5),
        ],
        extra: &[(3, 6)],
    },
    Figure {
        name: "ORION",
        stars: &[
            (5.919, 7.41, 0), (5.419, 6.35, 0), (5.533, -0.30, 1), (5.604, -1.20, 2), (5.679, -1.94, 3), (5.796, -9.67, 4), (5.242, -8.20, 5),
        ],
        extra: &[(0, 4), (2, 6)],
    },
    Figure {
        name: "LEO",
        stars: &[
            (9.764, 23.77, 0), (9.879, 26.01, 0), (10.278, 23.42, 1), (10.333, 19.84, 2), (10.122, 16.76, 3), (10.139, 11.97, 4), (11.237, 15.43, 5),
            (11.818, 14.57, 6), (11.235, 20.52, 7),
        ],
        extra: &[(3, 8), (6, 8)],
    },
    Figure {
        name: "SCORPIUS",
        stars: &[
            (16.091, -19.81, 0), (16.005, -22.62, 0), (15.981, -26.11, 1), (16.490, -26.43, 1), (16.598, -28.22, 3), (16.836, -34.29, 4),
            (16.864, -38.05, 5), (16.910, -42.36, 6), (17.203, -43.24, 7), (17.622, -43.00, 8), (17.793, -40.13, 9), (17.708, -39.03, 10),
            (17.560, -37.10, 11),
        ],
        extra: &[],
    },
];

/// A figure with a star for every word, if there is one.
fn figure(words: usize, seed: u32) -> &'static Figure {
    let least = SKY.iter().map(|s| s.stars.len()).find(|n| *n >= words).unwrap_or(13);
    let fit: Vec<_> = SKY.iter().filter(|s| (least..=least + 1).contains(&s.stars.len())).collect();
    fit[(dice(seed) * 0.999 * fit.len() as f32) as usize]
}

/// The figure's stars as seen from the ground, centred, filling a box of the given size.
fn plot(s: &Figure, w: f32, h: f32) -> Vec<(f32, f32)> {
    let n = s.stars.len() as f32;
    let ra0 = s.stars.iter().map(|p| p.0).sum::<f32>() / n * TAU / 24.0;
    let de0 = (s.stars.iter().map(|p| p.1).sum::<f32>() / n).to_radians();
    let flat: Vec<(f32, f32)> = s
        .stars
        .iter()
        .map(|p| {
            let (a, d) = (p.0 * TAU / 24.0 - ra0, p.1.to_radians());
            let k = 2.0 / (1.0 + de0.sin() * d.sin() + de0.cos() * d.cos() * a.cos());
            // East is on the left when looking up.
            (-k * d.cos() * a.sin(), -k * (de0.cos() * d.sin() - de0.sin() * d.cos() * a.cos()))
        })
        .collect();
    let span = |f: fn(&(f32, f32)) -> f32| flat.iter().map(f).fold((f32::MAX, f32::MIN), |m, v| (m.0.min(v), m.1.max(v)));
    let (x, y) = (span(|p| p.0), span(|p| p.1));
    let k = (w / (x.1 - x.0)).min(h / (y.1 - y.0));
    flat.iter().map(|p| ((p.0 - (x.0 + x.1) / 2.0) * k, (p.1 - (y.0 + y.1) / 2.0) * k)).collect()
}

/// An open night sky. Each word names the next star of a real constellation.
pub fn stargazer(g: &Gfx, f: &Frame) {
    let ((w, h), p, t) = (g.size(), f.pal, f.time);
    let u = h / 1080.0;
    let brass = mix([0.86, 0.69, 0.42], p.main, 0.25);
    let night = mix(p.deep, [0.03, 0.05, 0.11], 0.55);
    g.fade(0.0, 0.0, w, h, (mix(night, BLACK, 0.55), 1.0), (mix(night, p.second, 0.22), 1.0));
    let (cx, cy) = (w / 2.0, h * 0.41);
    g.glow(cx, cy, w * 0.52, h * 0.66, p.second, 0.26 + 0.06 * f.level);
    for n in 0..230 {
        let blink = 0.55 + 0.45 * (t * (0.4 + dice(n + 40)) + n as f32).sin();
        g.disc(dice(n + 300) * w, dice(n + 600) * h, (0.7 + dice(n + 900) * 1.5) * u, WHITE, 0.5 * blink);
    }

    let (line, _) = f.line();
    let count = line.words.len().max(1);
    let fig = figure(count, (line.start.abs() * 10.0) as u32);
    let stars: Vec<(f32, f32)> = plot(fig, 1080.0 * u, 640.0 * u).iter().map(|s| (cx + s.0, cy + s.1)).collect();
    // A line with more words than stars puts several at some of them.
    let used = count.min(stars.len());
    let share: Vec<(usize, String)> = (0..used)
        .map(|i| (i * count / used, (i + 1) * count / used))
        .map(|(a, b)| (a, line.words.get(a..b).unwrap_or_default().join(" ")))
        .collect();
    let lit = |i: usize| if i < used && !line.words.is_empty() { f.sung(&line, share[i].0, 0.35) } else { 0.0 };

    let joins: Vec<(usize, usize)> = fig.stars.iter().enumerate().skip(1).map(|(i, s)| (s.2, i)).chain(fig.extra.iter().copied()).collect();
    for &(a, b) in &joins {
        let (from, to) = (stars[a], stars[b]);
        let (dx, dy) = (to.0 - from.0, to.1 - from.1);
        let n = (dx.hypot(dy) / (13.0 * u)).max(1.0);
        for i in 1..n as u32 {
            g.disc(from.0 + dx * i as f32 / n, from.1 + dy * i as f32 / n, 1.3 * u, WHITE, 0.28);
        }
        let k = lit(a.max(b));
        if k > 0.0 {
            g.line(from.0, from.1, from.0 + dx * k, from.1 + dy * k, 2.6 * u, brass, 0.95);
        }
    }
    let size = 48.0 * u;
    let (mx, my, mr, wide) = (w * 0.115, h * 0.20, 92.0 * u, w * 0.20);
    let mut taken: Vec<[f32; 4]> = stars.iter().map(|s| [s.0 - 9.0 * u, s.1 - 9.0 * u, s.0 + 9.0 * u, s.1 + 9.0 * u]).collect();
    // The moon and its caption.
    taken.push([mx - wide / 2.0, my - mr, mx + wide / 2.0, my + mr * 2.1]);
    let now = share.iter().rposition(|s| line.at.get(s.0).is_some_and(|a| *a <= f.pos));
    for (i, s) in stars.iter().enumerate() {
        let k = lit(i);
        let hot = if now == Some(i) { 1.0 } else { 0.0 };
        g.glow(s.0, s.1, (26.0 + 34.0 * hot) * u, (26.0 + 34.0 * hot) * u, mix(brass, WHITE, 0.4), 0.18 + 0.4 * k + 0.3 * hot * f.level);
        g.disc(s.0, s.1, (4.0 + 4.0 * k) * u, mix(WHITE, brass, 0.2), 0.45 + 0.55 * k);
        let Some((_, words)) = share.get(i) else { continue };
        let (tw, th) = g.measure(words, Face::Serif, size);
        // Beside the star, away from the middle, unless another word or a line is there.
        let (off, right) = (17.0 * u, s.0 >= cx);
        let sides = [(s.0 + off, s.1 - th / 2.0), (s.0 - off - tw, s.1 - th / 2.0)];
        let spots = [sides[!right as usize], sides[right as usize], (s.0 - tw / 2.0, s.1 - th - off * 0.6), (s.0 - tw / 2.0, s.1 + off * 0.6),
            (s.0 + off * 0.5, s.1 - th), (s.0 - off * 0.5 - tw, s.1 - th), (s.0 + off * 0.5, s.1), (s.0 - off * 0.5 - tw, s.1)];
        let clash = |q: &(f32, f32)| {
            let pad = 7.0 * u;
            taken.iter().any(|b| q.0 < b[2] && q.0 + tw > b[0] && q.1 + pad < b[3] && q.1 + th - pad > b[1])
        };
        // How much of the lines would run through the word.
        let struck = |q: &(f32, f32)| {
            let through = |a: (f32, f32), b: (f32, f32)| {
                (0..=60).filter(|n| {
                    let k = *n as f32 / 60.0;
                    let (x, y) = (a.0 + (b.0 - a.0) * k, a.1 + (b.1 - a.1) * k);
                    x > q.0 && x < q.0 + tw && y > q.1 + th * 0.2 && y < q.1 + th * 0.85
                }).count()
            };
            joins.iter().map(|j| through(stars[j.0], stars[j.1])).sum::<usize>()
        };
        let q = *spots.iter().min_by_key(|q| struck(q) + if clash(q) { 1000 } else { 0 }).unwrap();
        taken.push([q.0, q.1, q.0 + tw, q.1 + th]);
        g.text(words, Face::Serif, size, q.0 + 2.0 * u, q.1 + 2.0 * u, BLACK, 0.7 * k);
        g.text(words, Face::Serif, size, q.0, q.1, if hot > 0.0 { mix(brass, WHITE, 0.35) } else { WHITE }, 0.14 + 0.86 * k);
    }

    // The constellation's name, and the line written out so it is easy to follow.
    g.text_mid(fig.name, Face::Serif, 23.0 * u, cx, h * 0.80, brass, 0.85);
    let (at, size, _, tall) = wrap(g, &line.words, Face::Serif, 44.0 * u, w * 0.62, 2, true);
    for (i, (word, q)) in line.words.iter().zip(&at).enumerate() {
        g.text(word, Face::Serif, size, w * 0.19 + q.x, h * 0.895 - tall / 2.0 + q.y, WHITE, 0.30 + 0.70 * f.sung(&line, i, 0.3));
    }

    // The cover is the moon.
    g.glow(mx, my, mr * 2.3, mr * 2.3, brass, 0.25);
    match f.cover {
        Some(b) => g.round_cover(b, mx, my, mr, 0.0),
        None => g.disc(mx, my, mr, mix(brass, WHITE, 0.35), 1.0),
    }
    for (s, size, y, a) in [(&f.song.title, 28.0, 1.38, 0.95), (&f.song.artist, 21.0, 1.80, 0.65)] {
        g.text_mid(s, Face::Serif, size_for(g, s, Face::Serif, size * u, wide), mx, my + mr * y, WHITE, a);
    }
}

fn slug(s: &str) -> String {
    let mut out = String::new();
    for c in s.to_lowercase().chars() {
        if c.is_alphanumeric() {
            out.push(c);
        } else if !out.is_empty() && !out.ends_with('_') {
            out.push('_');
        }
    }
    let short: String = out.chars().take(18).collect();
    // Cut where a word ends, the name would keep the line after it.
    let short = short.trim_end_matches('_');
    if short.is_empty() { "song".into() } else { short.into() }
}

fn clock(s: f64) -> String {
    format!("{}:{:02}", s.max(0.0) as u32 / 60, s.max(0.0) as u32 % 60)
}

/// The song written as a small Rust program, in an editor with its terminal running.
pub fn source(g: &Gfx, f: &Frame) {
    let ((w, h), p) = (g.size(), f.pal);
    let u = h / 1080.0;
    g.fade(0.0, 0.0, w, h, (mix(p.main, BLACK, 0.45), 1.0), (mix(p.second, BLACK, 0.55), 1.0));
    g.glow(w * 0.15, h * 0.1, w * 0.5, h * 0.7, p.main, 0.35 + 0.2 * f.level);
    g.glow(w * 0.9, h * 0.95, w * 0.5, h * 0.7, p.second, 0.35);

    let (x, y, ww, wh) = (90.0 * u, 70.0 * u, w - 180.0 * u, h - 150.0 * u);
    let back = mix(mix(p.deep, [0.09, 0.09, 0.12], 0.75), BLACK, 0.1);
    let (side, bar, foot) = (300.0 * u, 58.0 * u, 176.0 * u);
    g.pill(x - 8.0 * u, y + 10.0 * u, ww + 16.0 * u, wh + 10.0 * u, 26.0 * u, BLACK, 0.30);
    g.pill(x, y, ww, wh, 18.0 * u, back, 1.0);
    let (keyword, call, string) = (mix(p.main, WHITE, 0.30), mix([0.98, 0.80, 0.45], WHITE, 0.1), mix([0.56, 0.86, 0.66], p.second, 0.12));
    let (plain, dim) = ([0.86, 0.87, 0.91], [0.50, 0.52, 0.60]);
    let mono = |s: &str, size: f32, x: f32, y: f32, c: Rgb, a: f32| g.text(s, Face::Mono, size * u, x, y, c, a);

    // Files on the left. The open one is the song.
    g.bar(x + side, y, 1.5 * u, wh - foot, WHITE, 0.08);
    let file = format!("{}.nilu", slug(&f.song.title));
    let art = side - 60.0 * u;
    match f.cover {
        Some(b) => g.cover(b, x + 30.0 * u, y + 30.0 * u, art, art, 1.0),
        None => g.bar(x + 30.0 * u, y + 30.0 * u, art, art, p.main, 0.8),
    }
    let list = y + art + 62.0 * u;
    let folder = format!("{}/", slug(&f.song.artist));
    mono(&folder, 24.0, x + 30.0 * u, list, dim, 1.0);
    g.bar(x, list + 36.0 * u, side, 42.0 * u, p.main, 0.20);
    mono(&file, 24.0 * (side - 80.0 * u).min(g.measure(&file, Face::Mono, 24.0 * u).0) / g.measure(&file, Face::Mono, 24.0 * u).0.max(1.0), x + 54.0 * u, list + 43.0 * u, plain, 1.0);
    mono("cover.png", 24.0, x + 54.0 * u, list + 86.0 * u, dim, 1.0);
    g.bar(x + side, y + bar, ww - side, 1.5 * u, WHITE, 0.08);
    mono(&file, 23.0, x + side + 34.0 * u, y + 17.0 * u, plain, 0.95);
    g.bar(x + side, y + bar - 3.0 * u, g.measure(&file, Face::Mono, 23.0 * u).0 + 68.0 * u, 3.0 * u, p.main, 1.0);

    // Rows: two of opening, the function, then one for each line of the song.
    let own;
    let lines: &[Line] = if f.song.lines.is_empty() {
        own = [f.line().0];
        &own
    } else {
        &f.song.lines
    };
    let count = lines.partition_point(|l| l.start <= f.pos);
    const HEAD: usize = 3;
    const KEEP: f32 = 6.0; // rows kept above the one being typed
    let (row, step) = (HEAD + count.max(1) - 1, 62.0 * u);
    let since = count.checked_sub(1).map_or(1.0, |i| ((f.pos - lines[i].start) / 0.25).clamp(0.0, 1.0) as f32);
    let from = (row as f32 - 1.0 - KEEP).max(0.0);
    let scroll = from + ((row as f32 - KEEP).max(0.0) - from) * ease(since);
    let (left, top, tall) = (x + side + 110.0 * u, y + bar + 14.0 * u, wh - bar - foot - 14.0 * u);
    let map = x + ww - 150.0 * u;
    let room = map - left - 30.0 * u;
    g.inside(x + side, top, ww - side, tall, || {
        g.bar(x + side + 2.0 * u, top + (row as f32 - scroll) * step, ww - side - 2.0 * u, step, WHITE, 0.045);
        for n in scroll as usize..(HEAD + lines.len() + 1).min(scroll as usize + 14) {
            let ry = top + (n as f32 - scroll) * step + 11.0 * u;
            let near = if n == row { 1.0 } else { 0.72 };
            let number = (n + 1).to_string();
            let nw = g.measure(&number, Face::Mono, 26.0 * u).0;
            mono(&number, 26.0, left - 34.0 * u - nw, ry + 4.0 * u, if n == row { plain } else { dim }, 0.8);
            let put = |parts: &[(&str, Rgb)], size: f32, a: f32| {
                let mut px = left;
                for (s, c) in parts {
                    g.text(s, Face::Mono, size, px, ry, *c, a);
                    px += g.measure(s, Face::Mono, size).0;
                }
                px
            };
            let big = 33.0 * u;
            match n {
                0 => _ = put(&[("use ", keyword), (&slug(&f.song.artist), plain), ("::", dim), ("sing", call), (";", dim)], big, near),
                1 => {}
                2 => _ = put(&[("fn ", keyword), ("main", call), ("() {", dim)], big, near),
                _ if n == HEAD + lines.len() => _ = put(&[("}", dim)], big, near),
                _ => {
                    let l = &lines[n - HEAD];
                    let full = l.words.join(" ");
                    if full.is_empty() {
                        if n <= row {
                            put(&[("    // instrumental", dim)], big, near);
                        }
                        continue;
                    }
                    let size = size_for(g, &format!("    sing(\"{full}\");"), Face::Mono, big, room);
                    if n > row || count == 0 {
                        // The editor's guess at what comes next.
                        if n <= row + 1 {
                            put(&[("    sing(\"", dim), (&full, dim), ("\");", dim)], size, 0.42);
                        }
                        continue;
                    }
                    let mut typed = String::new();
                    for (word, at) in l.words.iter().zip(&l.at) {
                        let n = ((f.pos - at) / 0.025).max(0.0) as usize;
                        if n > 0 {
                            if !typed.is_empty() {
                                typed.push(' ');
                            }
                            typed.extend(word.chars().take(n));
                        }
                    }
                    let open = put(&[("    ", dim), ("sing", call), ("(", dim), ("\"", string), (&typed, string)], size, near);
                    g.text("\");", Face::Mono, size, open, ry, dim, near);
                    if n == row && (f.time * 2.2).fract() < 0.6 {
                        g.bar(open, ry - 1.0 * u, 3.5 * u, 40.0 * u, p.main, 1.0);
                    }
                }
            }
        }
    });

    // The whole song in miniature, filled in as far as it has been sung.
    let gap = ((tall - 20.0 * u) / lines.len() as f32).min(11.0 * u);
    for (i, l) in lines.iter().enumerate() {
        let long = (l.words.iter().map(|w| w.chars().count() + 1).sum::<usize>() as f32 * 2.0).min(112.0) * u;
        let sung = i < count;
        g.bar(map + 14.0 * u, top + 6.0 * u + i as f32 * gap, long, gap * 0.45, if i + 1 == count { p.main } else { string }, if i + 1 == count { 1.0 } else if sung { 0.55 } else { 0.16 });
    }

    // The terminal plays it.
    let (tx, ty) = (x + 30.0 * u, y + wh - foot);
    g.bar(x, ty, ww, 1.5 * u, WHITE, 0.10);
    let run = format!("> cargo run --bin {}", slug(&f.song.title));
    mono(&run, 25.0, tx, ty + 24.0 * u, plain, 0.9);
    let credit = f.credit();
    g.text("  Playing ", Face::Mono, 25.0 * u, tx, ty + 66.0 * u, string, 1.0);
    let after = tx + g.measure("  Playing ", Face::Mono, 25.0 * u).0;
    g.text(&credit, Face::Mono, size_for(g, &credit, Face::Mono, 25.0 * u, ww * 0.7), after, ty + 66.0 * u, plain, 0.9);
    if f.song.duration > 0.0 {
        let part = (f.pos / f.song.duration).clamp(0.0, 1.0);
        let n = (part * 44.0) as usize;
        let meter = format!("  [{}{}] {} / {}", "=".repeat(n), " ".repeat(44 - n), clock(f.pos), clock(f.song.duration));
        mono(&meter, 25.0, tx, ty + 108.0 * u, dim, 1.0);
    }
}

/// The traveller with a lute, one letter for each block of colour.
const BARD: [&str; 20] = [
    "....hhhh.f....",
    "...hhhhhhff...",
    ".hhhhhhhhhh...",
    "...kkssss.....",
    "...kksese.....",
    "...kkssss.....",
    "....ksss......",
    "...ccccc......",
    "..ccccccc...n.",
    "..ccccccc.nn..",
    "..cccwwwssn...",
    "..cswwwwwc....",
    "..ccwwowwc....",
    "...cwwwwc.....",
    "...cccccc.....",
    "...cccccc.....",
    "....pp.pp.....",
    "....pp.pp.....",
    "....bb.bb.....",
    "....bbbbbb....",
];

/// An old handheld game: a bard sings by the fire, and the words come up in the box.
pub fn campy(g: &Gfx, f: &Frame) {
    let (w, h) = g.size();
    // Drawn on a tiny screen, then blown up, so every block is a true pixel.
    let (pw, ph) = ((w / h * 216.0).round().max(120.0), 216.0);
    if let Some((page, _)) = g.page(1, pw as u32, ph as u32) {
        page.blocky();
        page.paint(|g| camp(g, f, pw, ph));
        g.blit(&page, (0.0, 0.0, pw, ph), (0.0, 0.0, w, h), true);
    }
}

/// The lines sung before the one at `pos`, newest first, each with its place: 0 is the lowest,
/// and -1 is still in the box. They move up by one when a new line starts.
pub fn gone(lines: &[Line], pos: f64) -> Vec<(&Line, f32)> {
    let count = lines.partition_point(|l| l.start <= pos);
    let Some(now) = count.checked_sub(1).map(|i| &lines[i]) else { return Vec::new() };
    let before = &lines[..count - 1];
    // After a pause the last line has already left the box.
    let moving = before.last().is_some_and(|l| !l.words.is_empty());
    let long = (now.end - now.start).clamp(0.05, 0.7);
    let step = if moving { ease(((pos - now.start) / long).clamp(0.0, 1.0) as f32) } else { 1.0 };
    before.iter().rev().filter(|l| !l.words.is_empty()).take(4).enumerate().map(|(i, l)| (l, i as f32 - 1.0 + step)).collect()
}

fn camp(g: &Gfx, f: &Frame, w: f32, h: f32) {
    let (p, t) = (f.pal, f.time);
    let dusk = mix(p.deep, [0.10, 0.08, 0.22], 0.5);
    let warm = mix(p.main, [1.0, 0.62, 0.25], 0.5);
    let land = 138.0;
    // The sky in flat bands, as few colours allow.
    for i in 0..8 {
        let k = i as f32 / 7.0;
        g.bar(0.0, k * 112.0, w, 20.0, mix(mix(dusk, BLACK, 0.35), mix(p.second, p.main, k), k * 0.60), 1.0);
    }
    for n in 0..46 {
        if (t * (0.3 + dice(n)) + n as f32).sin() > -0.5 {
            g.bar((dice(n + 100) * w).floor(), (dice(n + 200) * 74.0).floor(), 1.0, 1.0, WHITE, 0.75);
        }
    }
    let (mx, my) = ((w * 0.80).floor(), 40.0);
    g.disc(mx, my, 16.0, [0.97, 0.93, 0.80], 1.0);
    for (x, y, r) in [(-5.0, -4.0, 3.0), (5.0, 3.0, 4.0), (-3.0, 7.0, 2.0)] {
        g.disc(mx + x, my + y, r, [0.86, 0.80, 0.66], 1.0);
    }
    // Hills in steps, two rows of them.
    for (row, (base, tall, pace)) in [(98.0, 26.0, 0.021), (118.0, 15.0, 0.035)].into_iter().enumerate() {
        let c = mix(mix(dusk, p.second, 0.32), BLACK, 0.15 + row as f32 * 0.25);
        for i in 0..(w / 2.0) as u32 + 1 {
            let x = i as f32 * 2.0;
            let y = base - ((x * pace + row as f32 * 2.0).sin() * tall + (x * pace * 2.7).sin() * tall * 0.35);
            g.bar(x, (y / 2.0).round() * 2.0, 2.0, land, c, 1.0);
        }
    }
    let grass = mix(mix([0.16, 0.30, 0.20], p.deep, 0.35), BLACK, 0.15);
    g.bar(0.0, land - 4.0, w, h, grass, 1.0);
    for n in 0..90 {
        let (x, y) = ((dice(n + 500) * w / 2.0).floor() * 2.0, land - 4.0 + (dice(n + 600) * 14.0).floor());
        g.bar(x, y, 2.0, 1.0, mix(grass, WHITE, 0.22), 1.0);
    }
    // Pines at both sides.
    for (x, s) in [(18.0, 1.0f32), (46.0, 0.75), (w - 24.0, 1.1), (w - 58.0, 0.7), (w - 84.0, 0.85)] {
        let foot = land + 2.0;
        g.bar(x - 2.0, foot - 8.0, 4.0, 8.0, [0.20, 0.13, 0.12], 1.0);
        for i in 0..(24.0 * s) as u32 {
            let wide = ((i % 8) as f32 + (i / 8) as f32 * 3.0 + 2.0) * 2.0;
            g.bar(x - wide / 2.0, foot - 8.0 - (24.0 * s).floor() * 2.0 + i as f32 * 2.0, wide, 2.0, mix(grass, BLACK, 0.45), 1.0);
        }
    }

    // The fire, higher when the sound is.
    let (fx, fy) = ((w * 0.56).floor(), land + 4.0);
    for (r, a) in [(44.0, 0.10), (30.0, 0.14)] {
        g.disc(fx, fy - 6.0, r + (t * 9.0).sin().round() * 2.0, warm, a);
    }
    for i in 0..9 {
        let d = (i as f32 - 4.0).abs();
        let tall = ((5.0 - d) * (2.4 + f.level * 2.6) + dice(i + (t * 9.0) as u32 * 13) * 5.0).round();
        let x = fx - 9.0 + i as f32 * 2.0;
        g.bar(x, fy - tall, 2.0, tall, [0.93, 0.36, 0.18], 1.0);
        g.bar(x, fy - (tall * 0.55).round(), 2.0, (tall * 0.55).round(), [1.0, 0.80, 0.32], 1.0);
    }
    g.bar(fx - 12.0, fy, 24.0, 3.0, [0.36, 0.21, 0.14], 1.0);
    g.bar(fx - 8.0, fy + 3.0, 16.0, 2.0, [0.25, 0.14, 0.11], 1.0);

    let (line, next) = f.line();
    let singing = line.start >= 0.0;
    let bob = if singing && (t * 3.5).fract() < 0.5 { 1.0 } else { 0.0 };
    let (bx, by) = ((w * 0.42).floor(), land + 6.0 - 40.0);
    for (r, row) in BARD.iter().enumerate() {
        for (c, dot) in row.chars().enumerate() {
            let ink = match dot {
                'h' => mix(p.main, BLACK, 0.25),
                'f' => [0.96, 0.90, 0.70],
                'k' => [0.32, 0.18, 0.13],
                's' => [0.93, 0.72, 0.56],
                'c' => mix(p.second, [0.20, 0.35, 0.62], 0.4),
                'w' => [0.80, 0.50, 0.24],
                'o' | 'b' => [0.22, 0.13, 0.12],
                'n' => [0.55, 0.33, 0.18],
                'p' => [0.30, 0.27, 0.36],
                '.' => continue,
                _ => [0.12, 0.09, 0.12],
            };
            let lift = if r < 14 { bob } else { 0.0 };
            g.bar(bx + c as f32 * 2.0, by + r as f32 * 2.0 + lift, 2.0, 2.0, ink, 1.0);
        }
    }
    // Notes drift up from the lute while there are words.
    if singing {
        for n in 0..3 {
            let k = (t * 0.45 + n as f32 / 3.0).fract();
            let x = (bx + 30.0 + n as f32 * 7.0 + (k * 8.0).sin() * 4.0).round();
            let y = (by + 12.0 - k * 40.0).round();
            g.bar(x, y, 3.0, 3.0, warm, 1.0 - k);
            g.bar(x + 2.0, y - 6.0, 1.0, 7.0, warm, 1.0 - k);
            g.bar(x + 2.0, y - 6.0, 4.0, 2.0, warm, 1.0 - k);
        }
    }

    // Top left: the quest and how much of the song is left.
    let cream = [0.97, 0.94, 0.85];
    let coal = mix(dusk, BLACK, 0.62);
    let title = if f.song.title.is_empty() { "Waiting for a song" } else { &f.song.title };
    let size = [11.0, 9.0].into_iter().find(|s| g.measure(title, Face::Pixel, *s).0 < 170.0).unwrap_or(8.0);
    let wide = g.measure(title, Face::Pixel, size).0.clamp(82.0, w - 40.0).round() + 14.0;
    g.bar(8.0, 8.0, wide, 28.0, coal, 1.0);
    g.bar(8.0, 8.0, wide, 1.0, cream, 1.0);
    g.bar(8.0, 35.0, wide, 1.0, cream, 1.0);
    g.text(title, Face::Pixel, size, 15.0, 11.0, cream, 1.0);
    let left = if f.song.duration > 0.0 { 1.0 - (f.pos / f.song.duration).clamp(0.0, 1.0) as f32 } else { 1.0 };
    for i in 0..10 {
        g.bar(15.0 + i as f32 * 8.0, 27.0, 6.0, 4.0, if (i as f32) < left * 10.0 { warm } else { mix(coal, WHITE, 0.18) }, 1.0);
    }

    // The last three lines float up over the hills, and fade. They start where the words in
    // the box do, which also keeps them clear of a taskbar at the side.
    let left = 24.0;
    let mut foot = h - 76.0;
    for (i, (l, place)) in gone(&f.song.lines, f.pos).into_iter().enumerate() {
        let mut rows = rows_of(g, &l.words.join(" "), Face::Pixel, 9.0, bx - 12.0 - left);
        rows.truncate(2);
        let tall = rows.len() as f32 * 10.0;
        if i == 0 {
            // The newest is still on its way out of the box, and the others make room for it.
            foot -= place.min(0.0) * (tall + 4.0);
        }
        let a = if place < 0.0 { 1.0 + place } else { 1.0 - place / 3.0 } * 0.5;
        for (n, row) in rows.iter().enumerate().filter(|_| a > 0.02) {
            let y = (foot - tall).round() + n as f32 * 10.0;
            g.text(row, Face::Pixel, 9.0, left + 1.0, y + 1.0, coal, a);
            g.text(row, Face::Pixel, 9.0, left, y, cream, a);
        }
        foot -= tall + 4.0;
    }

    // The box, with notched corners.
    let (x, y, bw, bh) = (10.0, h - 66.0, w - 20.0, 58.0);
    g.bar(x + 2.0, y, bw - 4.0, bh, cream, 1.0);
    g.bar(x, y + 2.0, bw, bh - 4.0, cream, 1.0);
    g.bar(x + 2.0, y + 2.0, bw - 4.0, bh - 4.0, coal, 1.0);
    let name = if f.song.artist.is_empty() { "Campy" } else { &f.song.artist };
    let nw = g.measure(name, Face::Pixel, 10.0).0.min(bw - 40.0).round();
    g.bar(x + 10.0, y - 8.0, nw + 12.0, 15.0, warm, 1.0);
    g.inside(x + 10.0, y - 8.0, nw + 12.0, 15.0, || g.text(name, Face::Pixel, 10.0, x + 16.0, y - 7.0, coal, 1.0));

    // Words are laid out whole, so none jumps to the next row half typed.
    let room = bw - 30.0;
    let mut spots = Vec::new();
    let mut size = 16.0;
    for (try_size, rows) in [(16.0, 1), (13.0, 2), (8.0, 3), (7.0, 4)] {
        size = try_size;
        spots.clear();
        let (mut cx, mut row) = (0.0, 0);
        for word in &line.words {
            let ww = g.measure(word, Face::Pixel, size).0.ceil();
            if cx > 0.0 && cx + ww > room {
                (cx, row) = (0.0, row + 1);
            }
            spots.push((cx, row));
            cx += ww + (size * 0.36).round();
        }
        if row < rows {
            break;
        }
    }
    for ((word, at), (cx, row)) in line.words.iter().zip(&line.at).zip(&spots) {
        let n = ((f.pos - at) / 0.025).max(0.0) as usize;
        let shown: String = word.chars().take(n).collect();
        g.text(&shown, Face::Pixel, size, x + 14.0 + cx, y + 8.0 + *row as f32 * (size * 1.3).round(), cream, 1.0);
    }
    // What comes next waits at the bottom, in grey.
    if let Some(s) = upcoming(next) {
        g.text(&fit(g, &s, Face::Pixel, 9.0, bw - 48.0), Face::Pixel, 9.0, x + 14.0, y + bh - 15.0, mix(coal, cream, 0.42), 1.0);
    }
    if line.at.last().is_some_and(|a| f.pos > a + 0.5) && (t * 1.6).fract() < 0.6 {
        for i in 0..4 {
            g.bar(x + bw - 18.0 + i as f32, y + bh - 11.0 + i as f32, 7.0 - i as f32 * 2.0, 1.0, warm, 1.0);
        }
    }
}

/// A bright conversation. Lines are sent from both sides, and the next one waits as a draft.
pub fn penpal(g: &Gfx, f: &Frame) {
    let ((w, h), p, t) = (g.size(), f.pal, f.time);
    let u = h / 1080.0;
    let paper = mix([0.965, 0.955, 0.94], p.main, 0.10);
    let ink = mix(p.deep, BLACK, 0.45);
    g.clear(paper);
    g.glow(w * 0.10, h * 0.15, w * 0.45, h * 0.8, p.main, 0.20 + 0.08 * f.level);
    g.glow(w * 0.95, h * 0.95, w * 0.45, h * 0.7, p.second, 0.22);

    // Who is writing.
    let (cx, cy, r) = (w * 0.165, h * 0.36, 148.0 * u);
    g.ring(cx, cy, r + (16.0 + 12.0 * f.level) * u, 5.0 * u, p.main, 0.55);
    match f.cover {
        Some(b) => g.round_cover(b, cx, cy, r, 0.0),
        None => g.disc(cx, cy, r, p.main, 1.0),
    }
    g.disc(cx + r * 0.72, cy + r * 0.72, 25.0 * u, paper, 1.0);
    g.disc(cx + r * 0.72, cy + r * 0.72, 17.0 * u, [0.25, 0.74, 0.44], 1.0);
    let wide = w * 0.25;
    let artist = if f.song.artist.is_empty() { "Nobody yet" } else { &f.song.artist };
    g.text_mid(artist, Face::Loud, size_for(g, artist, Face::Loud, 46.0 * u, wide), cx, cy + r + 70.0 * u, ink, 1.0);
    g.text_mid(&f.song.title, Face::Plain, size_for(g, &f.song.title, Face::Plain, 27.0 * u, wide), cx, cy + r + 118.0 * u, ink, 0.65);

    let own;
    let all: &[Line] = if f.song.lines.is_empty() {
        own = [f.line().0];
        &own
    } else {
        &f.song.lines
    };
    let count = all.partition_point(|l| l.start <= f.pos);
    let (left, right, foot) = (w * 0.34, w - 110.0 * u, h - 176.0 * u);
    let tone = |c: Rgb| if c[0] * 0.3 + c[1] * 0.59 + c[2] * 0.11 > 0.55 { ink } else { WHITE };
    let sent = mix(p.main, BLACK, 0.06);
    let mut y = foot;
    for (back, (i, l)) in all[..count].iter().enumerate().rev().filter(|(_, l)| !l.words.is_empty()).take(9).enumerate() {
        // One to open, then two from each side in turn.
        let pair = i.div_ceil(2);
        let mine = pair % 2 == 1;
        let (at, size, step, tall) = wrap(g, &l.words, Face::Plain, 46.0 * u, (right - left) * 0.70, 3, false);
        let inner = at.iter().map(|q| q.x + q.w).fold(0.0, f32::max);
        let (bw, bh) = (inner + 64.0 * u, tall + 36.0 * u);
        let since = (f.pos - l.start) as f32;
        let k = if back == 0 { ease((since / 0.28).clamp(0.0, 1.0)) } else { 1.0 };
        let follows = i > 0 && pair == (i - 1).div_ceil(2);
        y -= bh * k;
        if y + bh < 0.0 {
            break;
        }
        let x = if mine { right - bw } else { left };
        // Older ones sink into the paper. Mixing keeps the overlapping corner from showing.
        let (a, faded) = (k, (back as f32 * 0.09).min(0.75));
        let fill = mix(if mine { sent } else { WHITE }, paper, faded);
        g.pill(x + 2.0 * u, y + 6.0 * u, bw, bh, 34.0 * u, ink, 0.09 * a);
        g.pill(x, y, bw, bh, 34.0 * u, fill, a);
        // The corner by the sender is square on the last of a pair.
        if i % 2 == 0 || back == 0 {
            let q = 30.0 * u;
            g.pill(if mine { x + bw - q } else { x }, y + bh - q, q, q, 7.0 * u, fill, a);
        }
        for (n, (word, q)) in l.words.iter().zip(&at).enumerate() {
            let s = if back == 0 { f.sung(l, n, 0.25) } else { 1.0 };
            g.text(word, Face::Plain, size, x + 32.0 * u + q.x, y + 16.0 * u + q.y + (step - size * 1.12) / 2.0, if mine { tone(sent) } else { ink }, a * (1.0 - faded) * (0.22 + 0.78 * s));
        }
        // Some get a heart once they have been read.
        let read = ((f.pos - l.end) as f32 / 0.3).clamp(0.0, 1.0);
        if dice(i as u32 + 70) > 0.62 && read > 0.0 {
            let (hx, hy, s) = (if mine { x + 4.0 * u } else { x + bw - 4.0 * u }, y + bh - 6.0 * u, 9.0 * ease(read) * u);
            g.disc(hx, hy, s * 2.5, paper, 1.0);
            let red = [0.90, 0.27, 0.35];
            g.disc(hx - s * 0.52, hy - s * 0.3, s * 0.68, red, a);
            g.disc(hx + s * 0.52, hy - s * 0.3, s * 0.68, red, a);
            g.shape(&[(hx - s * 1.10, hy + s * 0.05), (hx + s * 1.10, hy + s * 0.05), (hx, hy + s * 1.25)], red, a);
        }
        y -= if follows { 12.0 } else { 34.0 } * u * k;
    }

    // The next line, ready to send. Dots run while nobody is singing.
    let (by, bh) = (h - 136.0 * u, 80.0 * u);
    g.pill(left, by, right - left, bh, 40.0 * u, WHITE, 0.92);
    g.outline(left, by, right - left, bh, 40.0 * u, 2.0 * u, ink, 0.10);
    match upcoming(all.get(count)) {
        Some(s) => {
            let size = size_for(g, &s, Face::Plain, 30.0 * u, right - left - 170.0 * u);
            let th = g.measure(&s, Face::Plain, size).1;
            g.text(&s, Face::Plain, size, left + 38.0 * u, by + (bh - th) / 2.0, ink, 0.45);
        }
        None => (0..3).for_each(|i| {
            let up = (t * 5.0 - i as f32 * 0.8).sin().max(0.0) * 8.0 * u;
            g.disc(left + (52.0 + i as f32 * 26.0) * u, by + bh / 2.0 - up, 7.0 * u, ink, 0.45);
        }),
    }
    let (sx, sy) = (right - 40.0 * u, by + 40.0 * u);
    g.disc(sx, sy, 30.0 * u, sent, 1.0);
    g.shape(&[(sx - 11.0 * u, sy - 14.0 * u), (sx + 17.0 * u, sy), (sx - 11.0 * u, sy + 14.0 * u), (sx - 5.0 * u, sy)], tone(sent), 1.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn figures_have_room_for_the_words() {
        for words in 1..=40 {
            for seed in 0..30 {
                assert!(figure(words, seed).stars.len() >= words.min(13));
            }
        }
    }

    #[test]
    fn figures_are_joined_and_fill_their_box() {
        for s in &SKY {
            assert!(s.stars.iter().enumerate().skip(1).all(|(i, p)| p.2 < i), "{}", s.name);
            assert!(s.extra.iter().all(|e| e.0 < s.stars.len() && e.1 < s.stars.len()));
            assert!(plot(s, 600.0, 400.0).iter().all(|p| p.0.abs() <= 300.1 && p.1.abs() <= 200.1));
        }
    }

    #[test]
    fn slugs() {
        assert_eq!((slug("Sample  Track!"), slug("???")), ("sample_track".into(), "song".into()));
        assert_eq!(slug("One two three four five"), "one_two_three_four");
    }

    #[test]
    fn sung_lines_move_up_once() {
        let l = |start: f64, text: &str| Line::new(start, start + 5.0, text);
        let lines = [l(0.0, "a"), l(5.0, "b"), l(10.0, ""), l(15.0, "c"), l(20.0, "d"), l(25.0, "e")];
        let at = |pos| gone(&lines, pos).into_iter().map(|(l, p)| (l.words[0].clone(), p)).collect::<Vec<_>>();
        assert!(at(-1.0).is_empty() && at(2.0).is_empty());
        assert_eq!(at(5.0), [("a".into(), -1.0)]);
        assert_eq!(at(9.0), [("a".into(), 0.0)]);
        // In the pause the last line leaves the box, and stays put when the next one starts.
        assert_eq!(at(14.0), [("b".into(), 0.0), ("a".into(), 1.0)]);
        assert_eq!(at(15.0), at(14.0));
        assert_eq!(at(29.0), [("d".into(), 0.0), ("c".into(), 1.0), ("b".into(), 2.0), ("a".into(), 3.0)]);
    }

    #[test]
    fn the_bard_is_in_even_rows() {
        assert!(BARD.iter().all(|r| r.chars().count() == 14));
    }
}
