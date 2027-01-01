//! The app's window: what is playing, live previews of the scenes, and the settings.

use crate::{
    Pictures,
    gfx::{Face, Gfx, Tools},
    lyrics::Source,
    media::Command,
    palette::{Palette, Rgb, mix},
    prefs::Prefs,
    scenes,
    song::Song,
    surface::Surface,
    tray,
};
use std::cell::RefCell;
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
        Graphics::{
            Direct2D::ID2D1Bitmap,
            Dwm::{DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute},
            Gdi::ValidateRect,
            Imaging::IWICBitmapSource,
        },
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            HiDpi::{AdjustWindowRectExForDpi, GetDpiForWindow},
            Input::KeyboardAndMouse::*,
            WindowsAndMessaging::*,
        },
    },
    core::{BOOL, Interface, Result, w},
};

/// The window's inside, before the monitor's scaling.
pub const SIZE: (f32, f32) = (1120.0, 760.0);
const STYLE: WINDOW_STYLE = WINDOW_STYLE(WS_OVERLAPPED.0 | WS_CAPTION.0 | WS_SYSMENU.0 | WS_MINIMIZEBOX.0);

pub const BACK: Rgb = [0.063, 0.067, 0.082];
pub const INK: Rgb = [0.95, 0.95, 0.97];
pub const DIM: Rgb = [0.63, 0.65, 0.70];

/// What the window shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Page {
    Scenes,
    Lyrics,
    Settings,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    /// Anything the tray menu can do too, by its number there.
    Menu(usize),
    Player(Command),
    Page(Page),
    /// Folds the themes in or out, on the tray's card.
    Themes,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Area {
    pub fn has(&self, (x, y): (f32, f32)) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }
}

/// What the user did since the last frame. Filled in by the window procedure.
#[derive(Clone, Default)]
pub struct Input {
    mouse: Option<(f32, f32)>,
    clicked: Option<(f32, f32)>,
    keys: Vec<u16>,
    wheel: f32,
    close: bool,
}

thread_local! {
    static INPUT: RefCell<Input> = RefCell::default();
}

pub struct View<'a> {
    pub song: &'a Song,
    pub status: &'a str,
    pub playing: bool,
    pub pos: f64,
    pub time: f32,
    pub level: f32,
    pub pal: Palette,
    pub prefs: &'a Prefs,
    pub startup: bool,
    /// Where the lyrics on show came from.
    pub from: Option<Source>,
    /// How far the scenes are scrolled.
    pub scroll: f32,
    pub page: Page,
    /// The scene under the mouse, and when it got there. Its preview moves.
    pub hover: Option<(usize, f32)>,
    /// Scenes that were moving a frame ago, which may have to come to rest.
    pub moved: [Option<usize>; 2],
    /// Every preview is out of date, as after a new cover.
    pub stale: bool,
    pub cover: Option<&'a ID2D1Bitmap>,
    pub blur: Option<&'a ID2D1Bitmap>,
    pub photo: Option<&'a ID2D1Bitmap>,
}

/// Collects the things that can be pressed while they are drawn.
pub struct Controls<'a, 'b> {
    pub g: &'a Gfx<'b>,
    pub mouse: Option<(f32, f32)>,
    pub focus: Option<usize>,
    pub accent: Rgb,
    pub raised: Rgb,
    pub back: Rgb,
    pub hits: Vec<(Area, Action)>,
}

impl Controls<'_, '_> {
    /// Registers a control and says whether the mouse is on it. Draws the keyboard's focus ring.
    pub fn add(&mut self, a: Area, act: Action, round: f32) -> bool {
        if self.focus == Some(self.hits.len()) {
            self.g.outline(a.x - 4.0, a.y - 4.0, a.w + 8.0, a.h + 8.0, round + 4.0, 2.0, INK, 0.95);
        }
        self.hits.push((a, act));
        self.mouse.is_some_and(|m| a.has(m))
    }

    fn button(&mut self, a: Area, text: &str, act: Action) {
        let hot = self.add(a, act, 8.0);
        self.g.pill(a.x, a.y, a.w, a.h, 8.0, if hot { mix(self.raised, INK, 0.16) } else { self.raised }, 1.0);
        self.g.text_mid(text, Face::Plain, 14.0, a.x + a.w / 2.0, a.y + a.h / 2.0, INK, 1.0);
    }

    fn switch(&mut self, x: f32, y: f32, on: bool, act: Action) {
        let a = Area { x, y, w: 46.0, h: 26.0 };
        let hot = self.add(a, act, 13.0);
        let track = if on { self.accent } else { mix(self.raised, INK, 0.16) };
        self.g.pill(a.x, a.y, a.w, a.h, 13.0, if hot { mix(track, INK, 0.15) } else { track }, 1.0);
        let knob = if on { a.x + a.w - 13.0 } else { a.x + 13.0 };
        self.g.disc(knob, a.y + 13.0, 9.0, if on { self.back } else { INK }, 1.0);
    }

    /// Two side-by-side choices, one lit. `right` is whether the right one is chosen.
    /// The unlit half is the button: clicking it sends `act`, which flips the choice.
    fn choice(&mut self, x: f32, y: f32, w: f32, labels: [&str; 2], right: bool, act: Action) {
        let (h, half) = (34.0, w / 2.0);
        self.g.pill(x, y, w, h, 8.0, mix(self.raised, INK, 0.16), 1.0);
        let unlit = Area { x: if right { x } else { x + half }, y, w: half, h };
        let hot = self.add(unlit, act, 8.0);
        let lit = if right { x + half } else { x };
        self.g.pill(lit + 3.0, y + 3.0, half - 6.0, h - 6.0, 6.0, self.accent, 1.0);
        for (i, label) in labels.iter().enumerate() {
            let chosen = (i == 1) == right;
            let c = if chosen { self.back } else if hot { mix(INK, self.accent, 0.4) } else { INK };
            self.g.text_mid(label, Face::Plain, 13.0, x + half * i as f32 + half / 2.0, y + h / 2.0, c, 1.0);
        }
    }
}

/// Shortens text until it fits.
pub fn fit(g: &Gfx, s: &str, face: Face, size: f32, width: f32) -> String {
    if g.measure(s, face, size).0 <= width {
        return s.to_owned();
    }
    let mut c: Vec<char> = s.chars().collect();
    while c.pop().is_some() {
        let t = format!("{}…", c.iter().collect::<String>().trim_end());
        if g.measure(&t, face, size).0 <= width {
            return t;
        }
    }
    String::new()
}

pub fn clock(s: f64) -> String {
    let s = s.max(0.0) as u32;
    format!("{}:{:02}", s / 60, s % 60)
}

/// Breaks text into rows no wider than `width`.
pub fn rows_of(g: &Gfx, s: &str, face: Face, size: f32, width: f32) -> Vec<String> {
    let mut rows = vec![String::new()];
    for word in s.split(' ') {
        let last = rows.last_mut().unwrap();
        let longer = if last.is_empty() { word.to_owned() } else { format!("{last} {word}") };
        if last.is_empty() || g.measure(&longer, face, size).0 <= width {
            *last = longer;
        } else {
            rows.push(word.to_owned());
        }
    }
    rows
}

/// Draws the window and returns everything in it that can be pressed.
pub fn draw(g: &Gfx, v: &View, mouse: Option<(f32, f32)>, focus: Option<usize>) -> Vec<(f32, f32, f32, f32, Action)> {
    let back = mix(mix(v.pal.deep, BACK, 0.55), [0.0; 3], 0.30);
    let mut c = Controls { g, mouse, focus, accent: mix(v.pal.main, INK, 0.08), raised: mix(back, INK, 0.10), back, hits: Vec::new() };
    g.clear(back);
    // The cover lights the top of the window.
    match v.blur {
        Some(b) => g.cover(b, 0.0, 0.0, SIZE.0, 440.0, 0.40),
        None => g.glow(SIZE.0 * 0.3, 0.0, 700.0, 420.0, c.accent, 0.22),
    }
    g.fade(0.0, 0.0, SIZE.0, 441.0, (back, 0.30), (back, 1.0));
    header(g, v, &mut c);
    match v.page {
        Page::Scenes => {
            stage(g, v, &mut c);
            gallery(g, v, &mut c);
        }
        Page::Lyrics => sources(g, v, &mut c),
        Page::Settings => settings(g, v, &mut c),
    }
    player(g, v, &mut c);
    c.hits.into_iter().map(|(a, act)| (a.x, a.y, a.w, a.h, act)).collect()
}

const EDGE: f32 = 32.0;
const RIGHT: f32 = SIZE.0 - EDGE;

fn header(g: &Gfx, v: &View, c: &mut Controls) {
    g.text("Lyrical", Face::Loud, 24.0, EDGE, 16.0, INK, 1.0);
    let mut x = 150.0;
    for (name, page) in [("Scenes", Page::Scenes), ("Lyrics", Page::Lyrics), ("Settings", Page::Settings)] {
        let w = g.measure(name, Face::Plain, 15.0).0;
        let hot = c.add(Area { x: x - 10.0, y: 14.0, w: w + 20.0, h: 38.0 }, Action::Page(page), 6.0);
        let on = v.page == page;
        g.text(name, Face::Plain, 15.0, x, 23.0, if on || hot { INK } else { DIM }, 1.0);
        if on {
            g.pill(x, 47.0, w, 3.0, 1.5, c.accent, 1.0);
        }
        x += w + 30.0;
    }
    let status = fit(g, v.status, Face::Plain, 13.0, 420.0);
    let (w, h) = g.measure(&status, Face::Plain, 13.0);
    g.text(&status, Face::Plain, 13.0, RIGHT - w, 33.0 - h / 2.0, INK, 0.85);
    g.disc(RIGHT - w - 14.0, 33.5, 4.5, if v.song.lines.is_empty() { DIM } else { [0.42, 0.85, 0.55] }, 1.0);
}

/// The chosen scene, large and live, with what is most often changed beside it.
fn stage(g: &Gfx, v: &View, c: &mut Controls) {
    let (y, w, h) = (72.0, 576.0, 324.0);
    let sample;
    let (song, pos) = if v.song.title.is_empty() {
        sample = Song::demo();
        (&sample, v.time as f64 % sample.duration)
    } else {
        (v.song, v.pos + v.prefs.offset + scenes::LEAD)
    };
    let f = scenes::Frame { song, pos, time: v.time, level: v.level, pal: v.pal, cover: v.cover, blur: v.blur, photo: v.photo };
    g.bar(EDGE - 1.0, y - 1.0, w + 2.0, h + 2.0, INK, 0.16);
    g.scaled(EDGE, y, w / 1920.0, 1920.0, 1080.0, || scenes::draw(v.prefs.scene, g, &f));

    let (x, n) = (EDGE + w + 36.0, scenes::NAMES.len());
    let scene = v.prefs.scene.min(n - 1);
    g.text("On your desktop", Face::Plain, 13.0, x, 76.0, mix(c.accent, INK, 0.35), 1.0);
    g.text(scenes::NAMES[scene], Face::Loud, 42.0, x - 2.0, 90.0, INK, 1.0);
    for (i, row) in rows_of(g, scenes::ABOUT[scene], Face::Plain, 15.0, RIGHT - x).iter().enumerate() {
        g.text(row, Face::Plain, 15.0, x, 152.0 + i as f32 * 22.0, mix(DIM, INK, 0.35), 1.0);
    }
    c.button(Area { x, y: 214.0, w: 108.0, h: 34.0 }, "Previous", Action::Menu(tray::SCENE + (scene + n - 1) % n));
    c.button(Area { x: x + 118.0, y: 214.0, w: 108.0, h: 34.0 }, "Next", Action::Menu(tray::SCENE + (scene + 1) % n));
    if scene == scenes::PHOTO {
        c.button(Area { x: x + 236.0, y: 214.0, w: 132.0, h: 34.0 }, "Choose photo", Action::Menu(tray::PHOTO));
    }
    g.bar(x, 278.0, RIGHT - x, 1.0, INK, 0.12);
    g.text("Lyric timing", Face::Plain, 15.0, x, 296.0, INK, 1.0);
    g.text("Move the words if they come too soon or too late.", Face::Plain, 13.0, x, 318.0, DIM, 1.0);
    timing(v, c, x, 350.0);
}

fn timing(v: &View, c: &mut Controls, x: f32, y: f32) {
    let o = v.prefs.offset;
    c.button(Area { x, y, w: 84.0, h: 34.0 }, "Later", Action::Menu(tray::LATER));
    // Pressing the number puts it back to zero.
    let hot = c.add(Area { x: x + 94.0, y, w: 116.0, h: 34.0 }, Action::Menu(tray::RESET), 8.0);
    let text = if o == 0.0 { "On time".into() } else if hot { "Reset".into() } else { format!("{:.2} s {}", o.abs(), if o > 0.0 { "early" } else { "late" }) };
    c.g.text_mid(&text, Face::Plain, 14.0, x + 152.0, y + 17.0, if o == 0.0 { DIM } else { mix(c.accent, INK, 0.35) }, 1.0);
    c.button(Area { x: x + 220.0, y, w: 84.0, h: 34.0 }, "Earlier", Action::Menu(tray::EARLIER));
}

const COLUMNS: usize = 6;
const WIDE: f32 = 166.0;
const CARD: f32 = 120.0;
const ROW: f32 = CARD + 12.0;
/// The gallery shows two rows; the rest is reached by scrolling.
const SEEN: f32 = ROW + CARD;

fn farthest() -> f32 {
    (scenes::NAMES.len().div_ceil(COLUMNS) as f32 * ROW - 12.0 - SEEN).max(0.0)
}

/// The scroll nearest to `from` that has all of scene `i` in sight.
fn showing(i: usize, from: f32) -> f32 {
    let y = (i / COLUMNS) as f32 * ROW;
    from.clamp((y + CARD - SEEN).max(0.0), y.min(farthest()))
}

fn gallery(g: &Gfx, v: &View, c: &mut Controls) {
    const TOP: f32 = 420.0;
    // Previews live on a sheet of their own. They stand still, but for the chosen one and the one under the mouse.
    let (tw, th) = (332.0, 187.0);
    let n = scenes::NAMES.len();
    let Some((page, fresh)) = g.page(0, tw as u32 * COLUMNS as u32, th as u32 * n.div_ceil(COLUMNS) as u32) else { return };
    let sample = Song::demo();
    g.inside(EDGE - 6.0, TOP - 6.0, RIGHT - EDGE + 12.0, SEEN + 12.0, || {
        for (i, name) in scenes::NAMES.iter().enumerate() {
            let (col, row) = ((i % COLUMNS) as f32, (i / COLUMNS) as f32);
            let (x, y) = (EDGE + col * (WIDE + 12.0), TOP + row * ROW - v.scroll);
            // Only the part in sight can be pressed. All are listed, so the keyboard reaches them.
            let (from, to) = (y.max(TOP - 6.0), (y + CARD).min(TOP + SEEN + 6.0));
            let hot = c.add(Area { x, y: from, w: WIDE, h: (to - from).max(0.0) }, Action::Menu(tray::SCENE + i), 2.0);
            let on = v.prefs.scene == i;
            let since = v.hover.filter(|o| o.0 == i).map(|o| o.1).or(on.then_some(0.0));
            if fresh || v.stale || since.is_some() || v.moved.contains(&Some(i)) {
                // The real scene, with sample words. At rest, each shows one of the lines just sung.
                let time = 5.4 + (i % 4) as f32 * 6.0 + since.map_or(0.0, |s| v.time - s);
                let f = scenes::Frame {
                    song: &sample,
                    pos: (time as f64) % sample.duration,
                    time,
                    level: if since.is_some() { v.level } else { 0.3 },
                    pal: v.pal,
                    cover: v.cover,
                    blur: v.blur,
                    photo: v.photo,
                };
                page.paint(|p| p.scaled(col * tw, row * th, tw / 1920.0, 1920.0, 1080.0, || scenes::draw(i, p, &f)));
            }
            if to <= from {
                continue;
            }
            let tall = WIDE * 9.0 / 16.0;
            g.blit(&page, (col * tw, row * th, tw, 186.0), (x, y, WIDE, tall), false);
            if on {
                g.outline(x - 1.5, y - 1.5, WIDE + 3.0, tall + 3.0, 2.0, 3.0, c.accent, 1.0);
            } else {
                g.outline(x, y, WIDE, tall, 0.0, 1.0, INK, if hot { 0.7 } else { 0.14 });
            }
            g.text(name, Face::Plain, 13.0, x, y + tall + 5.0, if on { mix(c.accent, INK, 0.35) } else if hot { INK } else { DIM }, 1.0);
        }
    });
    if farthest() > 0.0 {
        let long = SEEN * SEEN / (SEEN + farthest());
        g.pill(RIGHT + 14.0, TOP, 4.0, SEEN, 2.0, INK, 0.07);
        g.pill(RIGHT + 14.0, TOP + (SEEN - long) * v.scroll / farthest(), 4.0, long, 2.0, INK, 0.40);
    }
}

/// Previous, play or pause, and next, around a point. `none` greys them out.
fn transport(g: &Gfx, c: &mut Controls, none: bool, playing: bool, mx: f32, mid: f32) {
    let faint = mix(DIM, c.back, 0.6);
    let tone = |hot: bool| if none { faint } else if hot { INK } else { mix(INK, DIM, 0.5) };
    for (side, cmd) in [(-1.0, Command::Previous), (1.0, Command::Next)] {
        let bx = mx + side * 52.0;
        let hot = c.add(Area { x: bx - 18.0, y: mid - 18.0, w: 36.0, h: 36.0 }, Action::Player(cmd), 18.0);
        g.shape(&[(bx - side * 7.0, mid - 8.0), (bx + side * 5.0, mid), (bx - side * 7.0, mid + 8.0)], tone(hot), 1.0);
        g.bar(bx + side * 7.0 - 1.5, mid - 8.0, 3.0, 16.0, tone(hot), 1.0);
    }
    let hot = c.add(Area { x: mx - 22.0, y: mid - 22.0, w: 44.0, h: 44.0 }, Action::Player(Command::Toggle), 22.0);
    let disc = if none { c.raised } else { INK };
    g.disc(mx, mid, 22.0, if hot { mix(disc, c.accent, 0.35) } else { disc }, 1.0);
    let mark = if none { DIM } else { c.back };
    if playing {
        g.bar(mx - 7.0, mid - 8.0, 5.0, 16.0, mark, 1.0);
        g.bar(mx + 2.0, mid - 8.0, 5.0, 16.0, mark, 1.0);
    } else {
        g.shape(&[(mx - 5.0, mid - 9.0), (mx + 10.0, mid), (mx - 5.0, mid + 9.0)], mark, 1.0);
    }
}

fn player(g: &Gfx, v: &View, c: &mut Controls) {
    let (top, mid) = (SIZE.1 - 74.0, SIZE.1 - 37.0);
    g.bar(0.0, top, SIZE.0, 74.0, mix(c.back, [0.0; 3], 0.35), 1.0);
    g.bar(0.0, top, SIZE.0, 1.0, INK, 0.08);
    match v.cover {
        Some(b) => g.cover(b, EDGE, mid - 24.0, 48.0, 48.0, 1.0),
        None => {
            g.bar(EDGE, mid - 24.0, 48.0, 48.0, c.raised, 1.0);
            for (i, k) in [0.5, 1.0, 0.7].into_iter().enumerate() {
                let h = 22.0 * k * (1.0 + 0.15 * (v.time * 1.6 + i as f32).sin());
                g.pill(EDGE + 14.0 + i as f32 * 8.0, mid - h / 2.0, 4.0, h, 2.0, c.accent, 1.0);
            }
        }
    }
    let none = v.song.title.is_empty();
    let title = if none { "Nothing playing" } else { &v.song.title };
    let artist = if none { "Play a song to begin" } else { &v.song.artist };
    g.text(&fit(g, title, Face::Plain, 15.0, 330.0), Face::Plain, 15.0, 94.0, mid - 21.0, INK, 1.0);
    g.text(&fit(g, artist, Face::Plain, 13.0, 330.0), Face::Plain, 13.0, 94.0, mid + 2.0, DIM, 1.0);

    transport(g, c, none, v.playing, SIZE.0 / 2.0, mid);

    let (x, long) = (680.0, v.song.duration);
    let wide = RIGHT - x - 96.0;
    g.pill(x + 48.0, mid - 2.0, wide, 4.0, 2.0, INK, 0.16);
    if long > 0.0 {
        let pos = v.pos.clamp(0.0, long);
        g.pill(x + 48.0, mid - 2.0, (wide * (pos / long) as f32).max(4.0), 4.0, 2.0, c.accent, 1.0);
        let th = g.measure("0", Face::Plain, 12.0).1;
        let now = clock(pos);
        g.text(&now, Face::Plain, 12.0, x + 36.0 - g.measure(&now, Face::Plain, 12.0).0, mid - th / 2.0, DIM, 1.0);
        g.text(&clock(long), Face::Plain, 12.0, x + 60.0 + wide, mid - th / 2.0, DIM, 1.0);
    }
}

/// Where lyrics are looked for, first to last.
fn sources(g: &Gfx, v: &View, c: &mut Controls) {
    g.text("Lyrics", Face::Loud, 42.0, EDGE - 2.0, 78.0, INK, 1.0);
    for (i, &(s, on)) in v.prefs.sources.iter().enumerate() {
        let y = 160.0 + i as f32 * 84.0;
        let (mid, seen) = (y + 42.0, if on { 1.0 } else { 0.5 });
        g.bar(EDGE, y, RIGHT - EDGE, 1.0, INK, 0.12);
        g.text(&(i + 1).to_string(), Face::Plain, 18.0, EDGE, y + 16.0, DIM, seen);
        g.text(s.name(), Face::Plain, 18.0, EDGE + 32.0, y + 16.0, INK, seen);
        g.text(&fit(g, s.about(), Face::Plain, 14.0, 560.0), Face::Plain, 14.0, EDGE + 32.0, y + 44.0, DIM, seen);
        if v.from == Some(s) && on {
            let x = EDGE + 32.0 + g.measure(s.name(), Face::Plain, 18.0).0 + 14.0;
            g.pill(x, y + 17.0, 78.0, 22.0, 6.0, c.accent, 1.0);
            g.text_mid("This song", Face::Plain, 12.0, x + 39.0, y + 28.0, c.back, 1.0);
        }
        if s == Source::Mine {
            let x = RIGHT - 404.0;
            if v.from == Some(s) {
                c.button(Area { x: x + 18.0, y: mid - 17.0, w: 84.0, h: 34.0 }, "Remove", Action::Menu(tray::MINE_REMOVE));
            }
            c.button(Area { x: x + 110.0, y: mid - 17.0, w: 84.0, h: 34.0 }, "Add file", Action::Menu(tray::MINE_FILE));
            c.button(Area { x: x + 202.0, y: mid - 17.0, w: 70.0, h: 34.0 }, "Paste", Action::Menu(tray::MINE_PASTE));
        }
        if i > 0 {
            c.button(Area { x: RIGHT - 124.0, y: mid - 17.0, w: 60.0, h: 34.0 }, "Up", Action::Menu(tray::SOURCE_UP + i));
        }
        c.switch(RIGHT - 46.0, mid - 13.0, on, Action::Menu(tray::SOURCE + i));
    }
    let y = 160.0 + v.prefs.sources.len() as f32 * 84.0;
    g.bar(EDGE, y, RIGHT - EDGE, 1.0, INK, 0.12);
    let how = if v.prefs.words {
        "Searched from the top. Word by word is on, so sources with real word times for the song are preferred."
    } else {
        "Searched from the top, until one has the song."
    };
    g.text(how, Face::Plain, 14.0, EDGE, y + 18.0, DIM, 1.0);
}

fn settings(g: &Gfx, v: &View, c: &mut Controls) {
    let file = v.prefs.photo.rsplit(['\\', '/']).next().unwrap_or_default();
    let photo = if file.is_empty() { "Used by the My photo scene. None chosen yet." } else { file };
    g.text("Settings", Face::Loud, 42.0, EDGE - 2.0, 78.0, INK, 1.0);
    let rows = [
        ("Lyric timing", "Move the words if they come too soon or too late."),
        ("Lyric mode", "Light up whole lines, or each word. Word times are estimated if no source has them."),
        ("Japanese in English letters", "Shows how the words sound, so you can read along. Asks NetEase for the readings."),
        ("Your photo", photo),
        ("Pause behind fullscreen apps", "Rests while a game or a video fills the screen."),
        ("Start with Windows", "Opens quietly in the tray when you sign in."),
        ("Quit Lyrical", "Closing this window leaves the wallpaper running. This stops it."),
    ];
    for (i, (name, about)) in rows.into_iter().enumerate() {
        let y = 146.0 + i as f32 * 76.0;
        let mid = y + 38.0;
        g.bar(EDGE, y, RIGHT - EDGE, 1.0, INK, 0.12);
        g.text(name, Face::Plain, 18.0, EDGE, y + 12.0, INK, 1.0);
        g.text(&fit(g, about, Face::Plain, 14.0, 640.0), Face::Plain, 14.0, EDGE, y + 40.0, DIM, 1.0);
        match i {
            0 => timing(v, c, RIGHT - 304.0, mid - 17.0),
            1 => c.choice(RIGHT - 240.0, mid - 17.0, 240.0, ["Line by line", "Word by word"], v.prefs.words, Action::Menu(tray::WORDS)),
            2 => c.switch(RIGHT - 46.0, mid - 13.0, v.prefs.latin, Action::Menu(tray::LATIN)),
            3 => c.button(Area { x: RIGHT - 132.0, y: mid - 17.0, w: 132.0, h: 34.0 }, "Choose photo", Action::Menu(tray::PHOTO)),
            4 => c.switch(RIGHT - 46.0, mid - 13.0, v.prefs.pause_fullscreen, Action::Menu(tray::PAUSE)),
            5 => c.switch(RIGHT - 46.0, mid - 13.0, v.startup, Action::Menu(tray::STARTUP)),
            _ => c.button(Area { x: RIGHT - 84.0, y: mid - 17.0, w: 84.0, h: 34.0 }, "Quit", Action::Menu(tray::QUIT)),
        }
    }
}

/// The open window. Dropping it closes it.
pub struct Panel<'a> {
    pub hwnd: HWND,
    surface: Surface,
    g: Gfx<'a>,
    scale: f32,
    pub cover: Option<ID2D1Bitmap>,
    pub blur: Option<ID2D1Bitmap>,
    pub photo: Option<ID2D1Bitmap>,
    focus: Option<usize>,
    scroll: f32,
    aim: f32,
    page: Page,
    hover: Option<(usize, f32)>,
    moved: [Option<usize>; 2],
    stale: bool,
}

fn pixels(scale: f32) -> (i32, i32) {
    ((SIZE.0 * scale).round() as i32, (SIZE.1 * scale).round() as i32)
}

impl<'a> Panel<'a> {
    pub fn open(tools: &'a Tools, pics: &Pictures) -> Result<Self> {
        unsafe {
            let inst = GetModuleHandleW(None)?.into();
            let icon = tray::icon(SM_CXICON).unwrap_or_default();
            // Registering it a second time fails, which is fine.
            RegisterClassW(&WNDCLASSW {
                lpfnWndProc: Some(proc),
                hInstance: inst,
                lpszClassName: w!("LyricalPanel"),
                hCursor: LoadCursorW(None, IDC_ARROW)?,
                hIcon: icon,
                ..Default::default()
            });
            INPUT.set(Input::default());
            let hwnd = CreateWindowExW(
                WS_EX_NOREDIRECTIONBITMAP, w!("LyricalPanel"), w!("Lyrical"), STYLE,
                CW_USEDEFAULT, CW_USEDEFAULT, 400, 300, None, None, Some(inst), None,
            )?;
            // The title bar has its own, drawn for that size.
            if let Ok(small) = tray::icon(SM_CXSMICON) {
                SendMessageW(hwnd, WM_SETICON, Some(WPARAM(ICON_SMALL as usize)), Some(LPARAM(small.0 as isize)));
            }
            let build = || {
                let dark = BOOL::from(true);
                _ = DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, (&raw const dark).cast(), size_of::<BOOL>() as u32);
                let dpi = GetDpiForWindow(hwnd);
                let area = crate::desktop::work_area(hwnd);
                // Smaller than the scaling asks for, if the screen has no room for it.
                let room = ((area.right - area.left) as f32 / (SIZE.0 + 20.0)).min((area.bottom - area.top) as f32 / (SIZE.1 + 45.0));
                let scale = (dpi as f32 / 96.0).min(room);
                let (w, h) = pixels(scale);
                let mut r = RECT { left: 0, top: 0, right: w, bottom: h };
                AdjustWindowRectExForDpi(&mut r, STYLE, false, WS_EX_NOREDIRECTIONBITMAP, dpi)?;
                let (fw, fh) = (r.right - r.left, r.bottom - r.top);
                let (x, y) = ((area.left + area.right - fw) / 2, (area.top + area.bottom - fh) / 2);
                SetWindowPos(hwnd, None, x, y, fw, fh, SWP_NOZORDER | SWP_NOACTIVATE)?;
                let surface = Surface::new(&tools.d2d, hwnd, w as u32, h as u32)?;
                let g = Gfx::new(tools, surface.draw.cast()?)?;
                Ok((surface, g, scale))
            };
            match build() {
                Ok((surface, g, scale)) => {
                    let mut p = Panel { hwnd, surface, g, scale, cover: None, blur: None, photo: None, focus: None, scroll: 0.0, aim: 0.0, page: Page::Scenes, hover: None, moved: [None; 2], stale: true };
                    p.load(pics);
                    _ = ShowWindow(hwnd, SW_SHOWNORMAL);
                    p.front();
                    Ok(p)
                }
                Err(e) => {
                    _ = DestroyWindow(hwnd);
                    Err(e)
                }
            }
        }
    }

    pub fn front(&self) {
        unsafe {
            if IsIconic(self.hwnd).as_bool() {
                _ = ShowWindow(self.hwnd, SW_RESTORE);
            }
            _ = SetForegroundWindow(self.hwnd);
        }
    }

    pub fn load(&mut self, p: &Pictures) {
        self.stale = true;
        let up = |b: &Option<IWICBitmapSource>| b.as_ref().and_then(|b| self.g.bitmap(b).ok());
        (self.cover, self.blur, self.photo) = (up(&p.cover), up(&p.blur), up(&p.photo));
    }

    /// Draws a frame. `Ok(None)` means the user closed the window.
    pub fn frame(&mut self, v: &View) -> Result<Option<Vec<Action>>> {
        let input = INPUT.with_borrow_mut(|i| {
            let now = i.clone();
            *i = Input { mouse: i.mouse, ..Default::default() };
            now
        });
        if input.close {
            return Ok(None);
        }
        if unsafe { IsIconic(self.hwnd) }.as_bool() {
            return Ok(Some(Vec::new()));
        }
        self.aim = (self.aim - input.wheel * ROW * 0.6).clamp(0.0, farthest());
        self.scroll += (self.aim - self.scroll) * 0.35;
        if (self.aim - self.scroll).abs() < 0.5 {
            self.scroll = self.aim;
        }
        let v = &View { scroll: self.scroll, page: self.page, hover: self.hover, moved: self.moved, stale: self.stale, ..*v };
        let to = |(x, y): (f32, f32)| (x / self.scale, y / self.scale);
        let mut hits = Vec::new();
        self.surface.paint(|| {
            let k = self.surface.width() / SIZE.0;
            self.g.scaled(0.0, 0.0, k, SIZE.0, SIZE.1, || hits = draw(&self.g, v, input.mouse.map(to), self.focus));
        })?;

        if self.page == Page::Scenes {
            (self.moved, self.stale) = ([self.hover.map(|o| o.0), Some(v.prefs.scene)], false);
            let on = input.mouse.map(to).and_then(|p| {
                hits.iter().filter(|h| Area { x: h.0, y: h.1, w: h.2, h: h.3 }.has(p)).find_map(|h| match h.4 {
                    // The buttons beside the large preview choose scenes too.
                    Action::Menu(id) if h.1 > 400.0 => id.checked_sub(tray::SCENE).filter(|i| *i < scenes::NAMES.len()),
                    _ => None,
                })
            });
            if on != self.hover.map(|o| o.0) {
                self.hover = on.map(|i| (i, v.time));
            }
        }

        let mut out = Vec::new();
        if let Some(p) = input.clicked.map(to) {
            self.focus = None;
            out.extend(hits.iter().find(|h| Area { x: h.0, y: h.1, w: h.2, h: h.3 }.has(p)).map(|h| h.4));
        }
        for key in input.keys {
            let n = hits.len();
            let back = unsafe { GetKeyState(VK_SHIFT.0 as i32) } < 0;
            match VIRTUAL_KEY(key) {
                VK_ESCAPE => return Ok(None),
                VK_RETURN | VK_SPACE => out.extend(self.focus.and_then(|f| hits.get(f)).map(|h| h.4)),
                VK_TAB | VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN => {
                    let back = if VIRTUAL_KEY(key) == VK_TAB { back } else { [VK_LEFT, VK_UP].contains(&VIRTUAL_KEY(key)) };
                    self.focus = Some(match self.focus {
                        None => if back { n - 1 } else { 0 },
                        Some(f) => (f + if back { n - 1 } else { 1 }) % n,
                    });
                    if let Some((.., Action::Menu(id))) = self.focus.and_then(|f| hits.get(f))
                        && let Some(i) = id.checked_sub(tray::SCENE).filter(|i| *i < scenes::NAMES.len())
                    {
                        self.aim = showing(i, self.aim);
                    }
                }
                _ => {}
            }
        }
        out.retain(|a| {
            if let Action::Page(p) = *a {
                self.page = p;
                // The gallery has to be drawn afresh on the way back.
                self.stale = true;
            }
            !matches!(a, Action::Page(_))
        });
        Ok(Some(out))
    }
}

impl Drop for Panel<'_> {
    fn drop(&mut self) {
        unsafe { _ = DestroyWindow(self.hwnd) };
    }
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let point = || ((lp.0 & 0xffff) as i16 as f32, ((lp.0 >> 16) & 0xffff) as i16 as f32);
    let tell = |f: &dyn Fn(&mut Input)| INPUT.with_borrow_mut(|i| f(i));
    unsafe {
        match msg {
            WM_MOUSEMOVE => {
                tell(&|i| i.mouse = Some(point()));
                let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
                _ = TrackMouseEvent(&mut t);
            }
            // Win32 numbers it here because the crate files it under Controls.
            0x02A3 => tell(&|i| i.mouse = None),
            WM_LBUTTONUP => tell(&|i| i.clicked = Some(point())),
            WM_MOUSEWHEEL => tell(&|i| i.wheel += ((wp.0 >> 16) & 0xffff) as i16 as f32 / 120.0),
            WM_KEYDOWN => tell(&|i| i.keys.push(wp.0 as u16)),
            WM_CLOSE => tell(&|i| i.close = true),
            WM_ERASEBKGND => return LRESULT(1),
            WM_PAINT => _ = ValidateRect(Some(hwnd), None),
            WM_DPICHANGED => {
                let r = *(lp.0 as *const RECT);
                _ = SetWindowPos(hwnd, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
                // Reopened at the right sharpness by the main loop.
                crate::with_app(|a| a.reopen = true);
            }
            _ => return DefWindowProcW(hwnd, msg, wp, lp),
        }
    }
    LRESULT(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_chosen_scene_is_in_sight() {
        for i in 0..scenes::NAMES.len() {
            for from in [0.0, farthest()] {
                let s = showing(i, from);
                let y = (i / COLUMNS) as f32 * ROW - s;
                assert!((0.0..=farthest()).contains(&s) && y >= -0.1 && y + CARD <= SEEN + 0.1);
            }
        }
    }

    /// Draws the window at several moments and compares the pixels of the previews.
    #[test]
    fn only_the_chosen_and_hovered_previews_move() {
        unsafe { _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED) };
        let tools = Tools::new().unwrap();
        let (sheet, rt) = tools.sheet(SIZE.0 as u32, SIZE.1 as u32).unwrap();
        let g = Gfx::new(&tools, rt.clone()).unwrap();
        let (song, prefs) = (Song::demo(), Prefs { scene: 0, ..Default::default() });
        let shot = |time: f32, hover: Option<(usize, f32)>, moved| {
            let v = View {
                song: &song, status: "", playing: true, pos: 3.0, time, level: time.fract(), pal: Palette::default(), prefs: &prefs, startup: false, from: None,
                scroll: 0.0, page: Page::Scenes, hover, moved, stale: false, cover: None, blur: None, photo: None,
            };
            let mut px = vec![0u8; (SIZE.0 * SIZE.1) as usize * 4];
            unsafe {
                rt.BeginDraw();
                draw(&g, &v, None, None);
                rt.EndDraw(None, None).unwrap();
                sheet.CopyPixels(std::ptr::null(), SIZE.0 as u32 * 4, &mut px).unwrap();
            }
            px
        };
        let card = |px: &[u8], i: usize| -> Vec<u8> {
            let (x, y) = (EDGE as usize + (i % COLUMNS) * 178 + 4, 424 + (i / COLUMNS) * ROW as usize);
            (y..y + 84).flat_map(|y| px[(y * SIZE.0 as usize + x) * 4..][..158 * 4].to_vec()).collect()
        };
        let first = shot(10.0, None, [None; 2]);
        let later = shot(12.3, None, [None; 2]);
        assert!(card(&first, 0) != card(&later, 0), "the chosen one moves");
        (1..12).for_each(|i| assert!(card(&first, i) == card(&later, i), "{i} should stand still"));
        let over = shot(14.6, Some((7, 12.3)), [None; 2]);
        (1..12).for_each(|i| assert_eq!(card(&first, i) == card(&over, i), i != 7, "{i} while 7 is hovered"));
        let left = shot(15.0, None, [Some(7), None]);
        assert!(card(&first, 7) == card(&left, 7), "it comes to rest again");
    }

    #[test]
    fn clocks() {
        assert_eq!((clock(0.0), clock(61.9), clock(-3.0)), ("0:00".into(), "1:01".into(), "0:00".into()));
    }

    #[test]
    fn areas_do_not_share_edges() {
        let a = Area { x: 10.0, y: 10.0, w: 5.0, h: 5.0 };
        assert!(a.has((10.0, 14.9)) && !a.has((15.0, 12.0)) && !a.has((9.9, 12.0)));
    }
}
