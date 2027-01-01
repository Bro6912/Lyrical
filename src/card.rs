//! The small card that a right-click on the tray icon opens: the song, the themes and the rest.

use crate::{
    Pictures, desktop,
    gfx::{Face, Gfx, Tools},
    media::Command,
    palette::{Palette, Rgb, mix},
    panel::{Action, Area, BACK, Controls, DIM, INK, clock, fit, rows_of},
    scenes,
    song::Song,
    surface::Surface,
    tray,
};
use std::{
    cell::RefCell,
    f32::consts::{PI, TAU},
    time::Instant,
};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
        Graphics::{
            Direct2D::ID2D1Bitmap,
            Dwm::{DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmSetWindowAttribute},
            Gdi::ValidateRect,
            Imaging::IWICBitmapSource,
        },
        System::LibraryLoader::GetModuleHandleW,
        UI::{HiDpi::GetDpiForWindow, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
    core::{Interface, Result, w},
};

/// The card's width, before the monitor's scaling.
pub const WIDE: f32 = 344.0;
const EDGE: f32 = 16.0;
const RIGHT: f32 = WIDE - EDGE;
/// Where the themes start, and what a row of them takes.
const THEMES: f32 = 204.0;
const HEAD: f32 = 44.0;
const ROW: f32 = 30.0;
const TILE: f32 = 58.0;

/// The card's height, with the themes folded away or not.
pub fn tall(open: bool) -> f32 {
    THEMES + HEAD + if open { scenes::NAMES.len().div_ceil(2) as f32 * ROW + 8.0 } else { 0.0 } + 10.0 + TILE + EDGE
}

/// What the card shows.
pub struct Now<'a> {
    pub song: &'a Song,
    /// The words being sung, or what there is to say instead.
    pub words: &'a str,
    /// The player's name, or nothing.
    pub source: &'a str,
    pub playing: bool,
    pub pos: f64,
    pub pal: Palette,
    pub cover: Option<&'a ID2D1Bitmap>,
    pub blur: Option<&'a ID2D1Bitmap>,
    pub scene: usize,
    /// The wallpaper is put away.
    pub held: bool,
}

/// Part of a circle, from one angle to another, in turns.
fn arc(g: &Gfx, x: f32, y: f32, r: f32, from: f32, to: f32, c: Rgb) {
    let at = |k: f32| {
        let (s, c) = ((from + (to - from) * k) * TAU).sin_cos();
        (x + s * r, y - c * r)
    };
    for i in 0..20 {
        let (a, b) = (at(i as f32 / 20.0), at((i as f32 + 1.2) / 20.0));
        g.line(a.0, a.1, b.0, b.1, 2.0, c, 1.0);
    }
}

fn eye(g: &Gfx, x: f32, y: f32, shut: bool, c: Rgb, back: Rgb) {
    let lid = |k: f32, side: f32| (x - 11.0 + 22.0 * k, y - side * 7.0 * (k * PI).sin());
    let points: Vec<(f32, f32)> = (0..=12).map(|i| lid(i as f32 / 12.0, 1.0)).chain((0..=12).rev().map(|i| lid(i as f32 / 12.0, -1.0))).collect();
    g.shape(&points, c, 1.0);
    g.disc(x, y, 4.6, back, 1.0);
    g.disc(x, y, 2.2, c, 1.0);
    if shut {
        g.line(x - 9.0, y + 9.0, x + 9.0, y - 9.0, 5.0, back, 1.0);
        g.line(x - 9.0, y + 9.0, x + 9.0, y - 9.0, 2.0, c, 1.0);
    }
}

/// Draws the card and returns everything on it that can be pressed.
pub fn draw(g: &Gfx, n: &Now, open: bool, mouse: Option<(f32, f32)>, focus: Option<usize>) -> Vec<(Area, Action)> {
    let back = mix(mix(n.pal.deep, BACK, 0.45), INK, 0.02);
    let mut c = Controls { g, mouse, focus, accent: mix(n.pal.main, INK, 0.08), raised: mix(back, INK, 0.09), back, hits: Vec::new() };
    let none = n.song.title.is_empty();
    g.clear(back);
    // The cover colours the upper half.
    match n.blur {
        Some(b) => g.cover(b, 0.0, 0.0, WIDE, 200.0, 0.55),
        None => g.glow(60.0, 20.0, 260.0, 190.0, c.accent, 0.30),
    }
    g.fade(0.0, 0.0, WIDE, 201.0, (back, 0.35), (back, 1.0));

    // The record is the play button. It turns with the song.
    let (rx, ry, r) = (60.0, 62.0, 42.0);
    let hot = c.add(Area { x: rx - r, y: ry - r, w: 2.0 * r, h: 2.0 * r }, Action::Player(Command::Toggle), r);
    g.disc(rx, ry, r, [0.03, 0.03, 0.035], 1.0);
    match n.cover {
        Some(b) => g.round_cover(b, rx, ry, r - 5.0, (n.pos * 24.0 % 360.0) as f32),
        None => g.disc(rx, ry, r - 5.0, if none { c.raised } else { c.accent }, 1.0),
    }
    for k in [0.62, 0.80] {
        g.ring(rx, ry, r * k, 1.0, [0.0; 3], 0.22);
    }
    g.disc(rx, ry, 17.0, back, if hot { 1.0 } else { 0.86 });
    let mark = if none { DIM } else if hot { c.accent } else { INK };
    if n.playing {
        g.pill(rx - 6.5, ry - 7.0, 4.5, 14.0, 1.5, mark, 1.0);
        g.pill(rx + 2.0, ry - 7.0, 4.5, 14.0, 1.5, mark, 1.0);
    } else {
        g.shape(&[(rx - 4.5, ry - 8.0), (rx + 8.5, ry), (rx - 4.5, ry + 8.0)], mark, 1.0);
    }

    let x = 118.0;
    let (title, by) = match (n.song.title.as_str(), n.song.artist.as_str()) {
        ("", _) => ("Nothing playing", n.source.to_owned()),
        (t, a) => (t, [a, n.source].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("  ·  ")),
    };
    g.text(&fit(g, title, Face::Loud, 17.0, RIGHT - x), Face::Loud, 17.0, x, 22.0, INK, 1.0);
    g.text(&fit(g, &by, Face::Plain, 13.0, RIGHT - x), Face::Plain, 13.0, x, 47.0, mix(DIM, INK, 0.35), 1.0);
    for (i, cmd) in [Command::Previous, Command::Next].into_iter().enumerate() {
        let (bx, side) = (x + 17.0 + i as f32 * 42.0, if i == 0 { -1.0 } else { 1.0 });
        let hot = c.add(Area { x: bx - 17.0, y: 72.0, w: 34.0, h: 28.0 }, Action::Player(cmd), 14.0);
        g.pill(bx - 17.0, 72.0, 34.0, 28.0, 14.0, INK, if hot { 0.24 } else { 0.12 });
        // Two arrow heads, one after the other.
        for d in [-5.0, 2.0] {
            let at = bx + d * side;
            g.shape(&[(at - side * 1.0, 80.5), (at + side * 6.0, 86.0), (at - side * 1.0, 91.5)], if none { DIM } else { INK }, 1.0);
        }
    }
    let long = n.song.duration;
    if long > 0.0 && !none {
        let time = format!("{} / {}", clock(n.pos.clamp(0.0, long)), clock(long));
        let (w, h) = g.measure(&time, Face::Plain, 12.0);
        g.text(&time, Face::Plain, 12.0, RIGHT - w, 86.0 - h / 2.0, mix(DIM, INK, 0.35), 1.0);
    }

    // The words being sung, in two rows at most.
    let rows = rows_of(g, n.words, Face::Loud, 16.0, RIGHT - EDGE);
    let first = rows[0].clone();
    let rest = rows[1..].join(" ");
    let y = if rest.is_empty() { 131.0 } else { 119.0 };
    for (i, row) in [first, rest].iter().enumerate() {
        g.text(&fit(g, row, Face::Loud, 16.0, RIGHT - EDGE), Face::Loud, 16.0, EDGE, y + i as f32 * 23.0, if n.song.lines.is_empty() { DIM } else { mix(c.accent, INK, 0.55) }, 1.0);
    }

    // The song so far is a wave, as in the app's icon; what is left is a flat line.
    let (y, done) = (184.0, if long > 0.0 { (n.pos / long).clamp(0.0, 1.0) as f32 } else { 0.0 });
    let here = EDGE + (RIGHT - EDGE) * done;
    g.pill(here, y - 1.0, RIGHT - here, 2.0, 1.0, INK, 0.20);
    let wave = |x: f32| {
        let calm = ((x - EDGE) / 14.0).min((here - x) / 14.0).clamp(0.0, 1.0);
        y + calm * 4.5 * (x * 0.17 - n.pos as f32 * 2.2).sin()
    };
    let mut at = EDGE;
    while at < here {
        let to = (at + 3.0).min(here);
        g.line(at, wave(at), to + 0.3, wave(to + 0.3), 3.0, c.accent, 1.0);
        at = to;
    }
    if done > 0.0 {
        g.disc(here, y, 5.0, INK, 1.0);
    }

    // The themes, folded away until they are asked for.
    let deep = tall(open) - THEMES - 10.0 - TILE - EDGE;
    g.pill(EDGE, THEMES, RIGHT - EDGE, deep, 12.0, c.raised, 1.0);
    let hot = c.add(Area { x: EDGE, y: THEMES, w: RIGHT - EDGE, h: HEAD }, Action::Themes, 12.0);
    let mid = THEMES + HEAD / 2.0;
    let (w, h) = g.measure("Theme", Face::Plain, 13.0);
    g.text("Theme", Face::Plain, 13.0, EDGE + 14.0, mid - h / 2.0, DIM, 1.0);
    let name = scenes::NAMES[n.scene.min(scenes::NAMES.len() - 1)];
    g.text(name, Face::Loud, 14.0, EDGE + 24.0 + w, mid - g.measure(name, Face::Loud, 14.0).1 / 2.0, INK, 1.0);
    let (ax, tip) = (RIGHT - 20.0, if open { -3.0 } else { 3.0 });
    for side in [-1.0, 1.0] {
        g.line(ax + side * 6.0, mid - tip, ax - side * 0.6, mid + tip, 2.0, if hot { c.accent } else { INK }, 1.0);
    }
    if open {
        let half = (RIGHT - EDGE - 12.0) / 2.0;
        let deep = scenes::NAMES.len().div_ceil(2);
        for (i, name) in scenes::NAMES.iter().enumerate() {
            let a = Area { x: EDGE + 6.0 + (i / deep) as f32 * half, y: THEMES + HEAD + (i % deep) as f32 * ROW, w: half, h: ROW };
            let hot = c.add(a, Action::Menu(tray::SCENE + i), 8.0);
            let on = i == n.scene;
            if on || hot {
                g.pill(a.x + 1.0, a.y + 1.0, a.w - 2.0, a.h - 2.0, 8.0, if on { c.accent } else { INK }, if on { 1.0 } else { 0.10 });
            }
            let h = g.measure(name, Face::Plain, 13.0).1;
            g.text(name, Face::Plain, 13.0, a.x + 10.0, a.y + (ROW - h) / 2.0, if on { back } else { INK }, if on || hot { 1.0 } else { 0.80 });
        }
    }

    let (y, w) = (tall(open) - EDGE - TILE, (RIGHT - EDGE - 24.0) / 4.0);
    let tiles = [("Open", tray::WINDOW), (if n.held { "Show" } else { "Hide" }, tray::HOLD), ("Reload", tray::RELOAD), ("Quit", tray::QUIT)];
    for (i, (name, id)) in tiles.into_iter().enumerate() {
        let a = Area { x: EDGE + i as f32 * (w + 8.0), y, w, h: TILE };
        let hot = c.add(a, Action::Menu(id), 12.0);
        let face = if hot { mix(c.raised, INK, 0.12) } else { c.raised };
        g.pill(a.x, a.y, a.w, a.h, 12.0, face, 1.0);
        let (mx, my) = (a.x + w / 2.0, y + 23.0);
        let ink = if hot { c.accent } else { INK };
        match id {
            tray::WINDOW => {
                g.outline(mx - 10.0, my - 8.0, 20.0, 16.0, 3.0, 2.0, ink, 1.0);
                g.bar(mx - 9.0, my - 5.0, 18.0, 2.0, ink, 1.0);
            }
            tray::HOLD => eye(g, mx, my, !n.held, ink, face),
            tray::RELOAD => {
                arc(g, mx, my, 8.0, 0.14, 0.92, ink);
                g.shape(&[(mx - 5.5, my - 11.5), (mx + 2.5, my - 7.6), (mx - 4.0, my - 2.0)], ink, 1.0);
            }
            _ => {
                arc(g, mx, my + 1.0, 8.0, 0.12, 0.88, ink);
                g.line(mx, my - 10.0, mx, my - 1.0, 2.0, ink, 1.0);
            }
        }
        g.text_mid(name, Face::Plain, 12.0, mx, y + 45.0, mix(DIM, INK, 0.4), 1.0);
    }
    c.hits
}

#[derive(Clone, Default)]
struct Input {
    mouse: Option<(f32, f32)>,
    clicked: Option<(f32, f32)>,
    keys: Vec<u16>,
}

thread_local! {
    static INPUT: RefCell<Input> = RefCell::default();
}

/// The open card. Dropping it closes it.
pub struct Card<'a> {
    hwnd: HWND,
    surface: Surface,
    g: Gfx<'a>,
    scale: f32,
    pub cover: Option<ID2D1Bitmap>,
    pub blur: Option<ID2D1Bitmap>,
    /// Where the mouse was when it opened.
    at: (i32, i32),
    /// Shows the themes.
    themes: bool,
    focus: Option<usize>,
    opened: Instant,
    /// It has been the window in front, so losing that place closes it.
    fronted: bool,
}

fn pixels(scale: f32, themes: bool) -> (i32, i32) {
    ((WIDE * scale).round() as i32, (tall(themes) * scale).round() as i32)
}

/// Where a card of `size` goes: above the mouse, but all of it on the free part of the screen.
fn place(mouse: (i32, i32), size: (i32, i32), free: RECT, gap: i32) -> (i32, i32) {
    let fit = |at: i32, long: i32, from: i32, to: i32| at.min(to - long - gap).max(from + gap);
    (fit(mouse.0 - size.0 / 2, size.0, free.left, free.right), fit(mouse.1 - size.1, size.1, free.top, free.bottom))
}

impl<'a> Card<'a> {
    pub fn open(tools: &'a Tools, pics: &Pictures) -> Result<Self> {
        unsafe {
            let inst = GetModuleHandleW(None)?.into();
            // Registering it a second time fails, which is fine.
            RegisterClassW(&WNDCLASSW {
                lpfnWndProc: Some(proc),
                hInstance: inst,
                lpszClassName: w!("LyricalCard"),
                hCursor: LoadCursorW(None, IDC_ARROW)?,
                ..Default::default()
            });
            INPUT.set(Input::default());
            let mut at = POINT::default();
            GetCursorPos(&mut at)?;
            // Made at the mouse, so that it has that monitor's scaling.
            let hwnd = CreateWindowExW(
                WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_TOPMOST, w!("LyricalCard"), w!("Lyrical"), WS_POPUP,
                at.x, at.y, 10, 10, None, None, Some(inst), None,
            )?;
            let build = || {
                let round = DWMWCP_ROUND;
                _ = DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, (&raw const round).cast(), size_of_val(&round) as u32);
                let free = desktop::work_area(hwnd);
                // Smaller than the scaling asks for, if the themes would not fit on the screen.
                let scale = (GetDpiForWindow(hwnd) as f32 / 96.0).min((free.bottom - free.top) as f32 / (tall(true) + 24.0));
                let (w, h) = pixels(scale, false);
                let (x, y) = place((at.x, at.y), (w, h), free, (12.0 * scale) as i32);
                SetWindowPos(hwnd, Some(HWND_TOPMOST), x, y, w, h, SWP_NOACTIVATE)?;
                let surface = Surface::new(&tools.d2d, hwnd, w as u32, h as u32)?;
                let g = Gfx::new(tools, surface.draw.cast()?)?;
                Ok((surface, g, scale))
            };
            match build() {
                Ok((surface, g, scale)) => {
                    let mut c = Card { hwnd, surface, g, scale, cover: None, blur: None, at: (at.x, at.y), themes: false, focus: None, opened: Instant::now(), fronted: false };
                    c.load(pics);
                    Ok(c)
                }
                Err(e) => {
                    _ = DestroyWindow(hwnd);
                    Err(e)
                }
            }
        }
    }

    pub fn load(&mut self, p: &Pictures) {
        let up = |b: &Option<IWICBitmapSource>| b.as_ref().and_then(|b| self.g.bitmap(b).ok());
        (self.cover, self.blur) = (up(&p.cover), up(&p.blur));
    }

    /// Folds the themes in or out. The card keeps its foot where it is and grows upwards.
    fn fold(&mut self) -> Result<()> {
        self.themes = !self.themes;
        let (w, h) = pixels(self.scale, self.themes);
        let (x, y) = place(self.at, (w, h), desktop::work_area(self.hwnd), (12.0 * self.scale) as i32);
        self.surface.resize(w as u32, h as u32)?;
        unsafe { SetWindowPos(self.hwnd, None, x, y, w, h, SWP_NOZORDER | SWP_NOACTIVATE) }
    }

    /// Whether the user has turned to something else.
    fn left(&mut self) -> bool {
        unsafe {
            if GetForegroundWindow() == self.hwnd {
                self.fronted = true;
                return false;
            }
            if self.fronted {
                return true;
            }
            // Windows did not let it come to the front: wait for a click beside it.
            let (mut p, mut r) = (POINT::default(), RECT::default());
            let known = GetCursorPos(&mut p).is_ok() && GetWindowRect(self.hwnd, &mut r).is_ok();
            let beside = known && !(r.left..r.right).contains(&p.x) | !(r.top..r.bottom).contains(&p.y);
            let pressed = [VK_LBUTTON, VK_RBUTTON].iter().any(|k| GetAsyncKeyState(k.0 as i32) < 0);
            beside && pressed && self.opened.elapsed().as_millis() > 300
        }
    }

    /// Draws a frame. `Ok(None)` means the card is to close.
    pub fn frame(&mut self, n: &Now) -> Result<Option<Vec<Action>>> {
        let input = INPUT.with_borrow_mut(|i| {
            let now = i.clone();
            *i = Input { mouse: i.mouse, ..Default::default() };
            now
        });
        let to = |(x, y): (f32, f32)| (x / self.scale, y / self.scale);
        let mut hits = Vec::new();
        self.surface.paint(|| {
            let k = self.surface.width() / WIDE;
            self.g.scaled(0.0, 0.0, k, WIDE, tall(self.themes), || hits = draw(&self.g, n, self.themes, input.mouse.map(to), self.focus));
        })?;
        // Shown once there is something to see.
        if !unsafe { IsWindowVisible(self.hwnd) }.as_bool() {
            unsafe {
                _ = ShowWindow(self.hwnd, SW_SHOW);
                _ = SetForegroundWindow(self.hwnd);
            }
            return Ok(Some(Vec::new()));
        }

        let mut out: Vec<Action> = Vec::new();
        if let Some(p) = input.clicked.map(to) {
            self.focus = None;
            out.extend(hits.iter().find(|h| h.0.has(p)).map(|h| h.1));
        }
        for key in input.keys {
            let last = hits.len() - 1;
            let shift = unsafe { GetKeyState(VK_SHIFT.0 as i32) } < 0;
            match VIRTUAL_KEY(key) {
                VK_ESCAPE => return Ok(None),
                VK_RETURN | VK_SPACE => out.extend(self.focus.and_then(|f| hits.get(f)).map(|h| h.1)),
                k @ (VK_TAB | VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN) => {
                    let up = k == VK_LEFT || k == VK_UP || k == VK_TAB && shift;
                    self.focus = Some(match (self.focus, up) {
                        (None | Some(0), true) => last,
                        (Some(f), true) => f - 1,
                        (Some(f), false) if f < last => f + 1,
                        _ => 0,
                    });
                }
                _ => {}
            }
        }
        if out.contains(&Action::Themes) {
            self.fold()?;
            out.retain(|a| *a != Action::Themes);
            return Ok(Some(out));
        }
        if out.is_empty() && self.left() {
            return Ok(None);
        }
        Ok(Some(out))
    }
}

impl Drop for Card<'_> {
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
            // WM_MOUSELEAVE, which the crate files under Controls.
            0x02A3 => tell(&|i| i.mouse = None),
            WM_LBUTTONUP => tell(&|i| i.clicked = Some(point())),
            WM_KEYDOWN => tell(&|i| i.keys.push(wp.0 as u16)),
            WM_ERASEBKGND => return LRESULT(1),
            WM_PAINT => _ = ValidateRect(Some(hwnd), None),
            _ => return DefWindowProcW(hwnd, msg, wp, lp),
        }
    }
    LRESULT(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_theme_can_be_pressed() {
        unsafe { _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED) };
        let tools = Tools::new().unwrap();
        let (_sheet, rt) = tools.sheet(WIDE as u32, tall(true) as u32).unwrap();
        let g = Gfx::new(&tools, rt.clone()).unwrap();
        let song = Song::demo();
        let now = Now { song: &song, words: "One line", source: "", playing: true, pos: 3.0, pal: Palette::default(), cover: None, blur: None, scene: 2, held: false };
        unsafe { rt.BeginDraw() };
        let (folded, open) = (draw(&g, &now, false, None, None), draw(&g, &now, true, None, None));
        unsafe { rt.EndDraw(None, None).unwrap() };
        assert_eq!(folded.len() + scenes::NAMES.len(), open.len());
        for (hits, high) in [(&folded, tall(false)), (&open, tall(true))] {
            for (i, (a, _)) in hits.iter().enumerate() {
                assert!(a.x >= 0.0 && a.y >= 0.0 && a.x + a.w <= WIDE && a.y + a.h <= high);
                assert!(hits[..i].iter().all(|(b, _)| a.x >= b.x + b.w - 0.1 || b.x >= a.x + a.w - 0.1 || a.y >= b.y + b.h - 0.1 || b.y >= a.y + a.h - 0.1));
            }
        }
    }

    #[test]
    fn stays_on_the_screen() {
        let free = RECT { left: 0, top: 0, right: 1920, bottom: 1032 };
        // In the corner, over a taskbar at the bottom.
        assert_eq!(place((1900, 1060), (320, 362), free, 12), (1588, 658));
        // A taskbar at the top.
        let free = RECT { left: 1920, top: 48, right: 3840, bottom: 1080 };
        assert_eq!(place((1930, 20), (320, 362), free, 12), (1932, 60));
    }
}
