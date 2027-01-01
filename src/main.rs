#![windows_subsystem = "windows"]
//! Lyrical: a live lyrics wallpaper.
//!
//! `lyrical --shots <folder>` saves a picture of every scene, with sample lines.
//! `lyrical --quiet` starts in the tray without opening the window.
//! `lyrical --check` reports what is playing and whether lyrics were found.
//! `lyrical --find <title> <artist> <seconds>` reports which sources have a song.

mod card;
mod desktop;
mod gfx;
mod latin;
mod lyrics;
mod media;
mod meter;
mod mine;
mod more;
mod palette;
mod panel;
mod places;
mod prefs;
mod scenes;
mod song;
mod surface;
mod tray;
mod worlds;

use gfx::{Gfx, Tools};
use palette::Palette;
use prefs::Prefs;
use std::{
    cell::RefCell,
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Foundation::{ERROR_ALREADY_EXISTS, GetLastError, HWND, LPARAM, LRESULT, RECT, WPARAM},
        Graphics::{
            Direct2D::ID2D1Bitmap,
            Imaging::IWICBitmapSource,
        },
        System::{
            Com::{COINIT_APARTMENTTHREADED, CoInitializeEx},
            LibraryLoader::GetModuleHandleW,
            Threading::CreateMutexW,
        },
        UI::{
            HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext},
            WindowsAndMessaging::*,
        },
    },
    core::{Interface, Result, w},
};

/// Shared with the window procedure, which only ever runs on the main thread.
pub struct App {
    pub prefs: Prefs,
    pub media: media::Shared,
    /// The windows must be made again: another monitor, or Explorer restarted.
    pub rebuild: bool,
    pub photo_changed: bool,
    /// Goes up when the user's own lyrics change.
    pub mine: u32,
    /// The user has put the wallpaper away for now.
    pub held: bool,
    /// Show the tray's card.
    pub card: bool,
    /// Show the app window.
    pub open: bool,
    /// Make the app window again, for a monitor with other scaling.
    pub reopen: bool,
}

thread_local! {
    pub static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

pub fn with_app<T>(f: impl FnOnce(&mut App) -> T) -> Option<T> {
    APP.with(|a| a.try_borrow_mut().ok().and_then(|mut a| a.as_mut().map(f)))
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_ERASEBKGND => LRESULT(1),
        // Clicks belong to the desktop.
        WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
        _ => unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    }
}

#[derive(Default)]
pub struct Pictures {
    cover: Option<IWICBitmapSource>,
    blur: Option<IWICBitmapSource>,
    photo: Option<IWICBitmapSource>,
    pal: Palette,
}

impl Pictures {
    fn set_cover(&mut self, tools: &Tools, bytes: Option<&[u8]>) {
        (self.cover, self.blur, self.pal) = (None, None, Palette::default());
        let Some(c) = bytes.and_then(|b| tools.decode(b).ok()) else { return };
        if let Ok((_, px)) = tools.tiny(&c, 28) {
            self.pal = Palette::from_bgra(&px);
        }
        self.blur = tools.tiny(&c, 10).ok().map(|t| t.0);
        self.cover = Some(c);
    }
}

/// One monitor's wallpaper.
struct Screen<'a> {
    hwnd: HWND,
    area: RECT,
    surface: surface::Surface,
    g: Gfx<'a>,
    cover: Option<ID2D1Bitmap>,
    blur: Option<ID2D1Bitmap>,
    photo: Option<ID2D1Bitmap>,
}

impl<'a> Screen<'a> {
    fn new(tools: &'a Tools, spot: &desktop::Spot, area: RECT, pics: &Pictures) -> Result<Self> {
        unsafe {
            let hwnd = CreateWindowExW(
                WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                w!("LyricalScreen"),
                w!("Lyrical"),
                WS_POPUP,
                area.left,
                area.top,
                area.right - area.left,
                area.bottom - area.top,
                None,
                None,
                Some(GetModuleHandleW(None)?.into()),
                None,
            )?;
            let make = || {
                desktop::settle(hwnd, spot, area)?;
                let (w, h) = ((area.right - area.left) as u32, (area.bottom - area.top) as u32);
                let surface = surface::Surface::new(&tools.d2d, hwnd, w, h)?;
                let g = Gfx::new(tools, surface.draw.cast()?)?;
                Ok((surface, g))
            };
            match make() {
                Ok((surface, g)) => {
                    let mut s = Screen { hwnd, area, surface, g, cover: None, blur: None, photo: None };
                    s.load(pics);
                    Ok(s)
                }
                Err(e) => {
                    _ = DestroyWindow(hwnd);
                    Err(e)
                }
            }
        }
    }

    fn load(&mut self, p: &Pictures) {
        let up = |b: &Option<IWICBitmapSource>| b.as_ref().and_then(|b| self.g.bitmap(b).ok());
        (self.cover, self.blur, self.photo) = (up(&p.cover), up(&p.blur), up(&p.photo));
    }
}

impl Drop for Screen<'_> {
    fn drop(&mut self) {
        unsafe { _ = DestroyWindow(self.hwnd) };
    }
}

fn screens<'a>(tools: &'a Tools, pics: &Pictures) -> Vec<Screen<'a>> {
    let Ok(spot) = desktop::spot() else { return Vec::new() };
    desktop::monitors().into_iter().filter_map(|r| Screen::new(tools, &spot, r, pics).ok()).collect()
}

fn run(quiet: bool) -> Result<()> {
    unsafe {
        let _only = CreateMutexW(None, true, w!("Local\\LyricalWallpaper"))?;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            if let Ok(first) = FindWindowW(w!("LyricalTray"), None) {
                let mut id = 0;
                GetWindowThreadProcessId(first, Some(&mut id));
                _ = AllowSetForegroundWindow(id);
                _ = PostMessageW(Some(first), tray::OPEN, WPARAM(0), LPARAM(0));
            }
            return Ok(());
        }
        let class = WNDCLASSW {
            lpfnWndProc: Some(proc),
            hInstance: GetModuleHandleW(None)?.into(),
            lpszClassName: w!("LyricalScreen"),
            ..Default::default()
        };
        RegisterClassW(&class);
    }
    let tools = Tools::new()?;
    let prefs = Prefs::load();
    let media = media::start(prefs.search(0));
    let mut pics = Pictures { photo: tools.open(&prefs.photo).ok(), ..Default::default() };
    APP.with(|a| *a.borrow_mut() = Some(App { prefs, media: media.clone(), rebuild: true, photo_changed: false, mine: 0, held: false, card: false, open: !quiet, reopen: false }));
    let _tray = tray::Tray::new()?;

    let mut meter = meter::Meter::default();
    let mut all: Vec<Screen> = Vec::new();
    let mut window: Option<panel::Panel> = None;
    let mut card: Option<card::Card> = None;
    let mut startup = tray::starts_with_windows();
    // The song as the scene shows it, and what it was made from.
    let mut shown: Option<(std::sync::Arc<song::Song>, usize, bool, song::Song)> = None;
    let (began, mut serial) = (Instant::now(), 0);
    let mut last_try = None::<Instant>;
    loop {
        let frame = Instant::now();
        let mut msg = MSG::default();
        while unsafe { PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE) }.as_bool() {
            if msg.message == WM_QUIT {
                return Ok(());
            }
            unsafe {
                _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }

        let (prefs, mine, held, rebuild, photo) = with_app(|a| (a.prefs.clone(), a.mine, a.held, std::mem::take(&mut a.rebuild), std::mem::take(&mut a.photo_changed))).unwrap();
        if photo {
            pics.photo = tools.open(&prefs.photo).ok();
            all.iter_mut().for_each(|s| s.load(&pics));
            window.iter_mut().for_each(|p| p.load(&pics));
        }
        // Explorer takes our windows down with it when it restarts.
        let lost = all.is_empty() || all.iter().any(|s| unsafe { !IsWindow(Some(s.hwnd)).as_bool() });
        if held {
            all.clear();
        } else if rebuild || (lost && last_try.is_none_or(|t| t.elapsed() > Duration::from_secs(2))) {
            last_try = Some(Instant::now());
            all.clear();
            all = screens(&tools, &pics);
        }

        let (song, cover, now, pos) = {
            let mut s = media::lock(&media);
            let search = prefs.search(mine);
            if s.search != search {
                s.search = search;
            }
            (s.song.clone(), s.cover.clone(), s.serial, s.position() + prefs.offset)
        };
        if !shown.as_ref().is_some_and(|s| std::sync::Arc::ptr_eq(&s.0, &song) && (s.1, s.2) == (prefs.scene, prefs.words)) {
            shown = Some((song.clone(), prefs.scene, prefs.words, scenes::timed(prefs.scene, prefs.words, &song)));
        }
        let song = &shown.as_ref().unwrap().3;
        if now != serial {
            serial = now;
            pics.set_cover(&tools, cover.as_ref().map(|c| c.as_slice()));
            all.iter_mut().for_each(|s| s.load(&pics));
            window.iter_mut().for_each(|p| p.load(&pics));
            card.iter_mut().for_each(|c| c.load(&pics));
        }

        let level = meter.read() as f32;
        let covered = if prefs.pause_fullscreen { desktop::fullscreen() } else { None };
        let mut broken = false;
        for s in all.iter().filter(|s| covered != Some(s.area)) {
            let f = scenes::Frame {
                song,
                pos: pos + scenes::LEAD,
                time: began.elapsed().as_secs_f32(),
                level,
                pal: pics.pal,
                cover: s.cover.as_ref(),
                blur: s.blur.as_ref(),
                photo: s.photo.as_ref(),
            };
            broken |= s.surface.paint(|| scenes::draw(prefs.scene, &s.g, &f)).is_err();
        }
        if broken {
            with_app(|a| a.rebuild = true);
        }
        let (open, reopen) = with_app(|a| (std::mem::take(&mut a.open), std::mem::take(&mut a.reopen))).unwrap();
        if reopen && window.take().is_some() || open && window.is_none() {
            startup = tray::starts_with_windows();
            window = panel::Panel::open(&tools, &pics).ok();
        } else if open {
            window.iter().for_each(|p| p.front());
        }
        if let Some(p) = &mut window {
            let (status, playing, from) = {
                let s = media::lock(&media);
                (s.status.clone(), s.playing, s.from)
            };
            let (cover, blur, photo) = (p.cover.clone(), p.blur.clone(), p.photo.clone());
            let view = panel::View {
                song, status: &status, playing, pos: pos - prefs.offset, time: began.elapsed().as_secs_f32(), level, pal: pics.pal,
                prefs: &prefs, startup, from, scroll: 0.0, page: panel::Page::Scenes, hover: None, moved: [None; 2], stale: false, cover: cover.as_ref(), blur: blur.as_ref(), photo: photo.as_ref(),
            };
            let hwnd = p.hwnd;
            match p.frame(&view) {
                Ok(Some(actions)) => {
                    for a in actions {
                        match a {
                            panel::Action::Menu(id) => tray::act(hwnd, id),
                            // The window has seen to it.
                            panel::Action::Page(_) | panel::Action::Themes => {}
                            panel::Action::Player(c) => media::lock(&media).commands.push(c),
                        }
                        startup = tray::starts_with_windows();
                    }
                }
                Ok(None) => window = None,
                // The graphics device was lost: open it afresh on the next round.
                Err(_) => {
                    window = None;
                    with_app(|a| a.open = true);
                }
            }
        }
        if with_app(|a| std::mem::take(&mut a.card)) == Some(true) {
            drop(card.take());
            card = card::Card::open(&tools, &pics).ok();
        }
        if let Some(c) = &mut card {
            let (source, status, playing) = {
                let s = media::lock(&media);
                (s.source.clone(), s.status.clone(), s.playing)
            };
            let words = match song.at(pos + scenes::LEAD).0 {
                Some(l) if !l.words.is_empty() => l.words.join(" "),
                _ if song.title.is_empty() => "Play a song to see its words here".into(),
                _ if song.lines.is_empty() => status,
                _ => "♪".into(),
            };
            let (cover, blur) = (c.cover.clone(), c.blur.clone());
            let now = card::Now {
                song, words: &words, source: &source, playing, pos: pos - prefs.offset, pal: pics.pal, cover: cover.as_ref(), blur: blur.as_ref(), scene: prefs.scene, held,
            };
            match c.frame(&now) {
                Ok(Some(actions)) => {
                    for a in actions {
                        match a {
                            panel::Action::Player(c) => media::lock(&media).commands.push(c),
                            // The card stays while themes are tried, unless one has to ask for a photo.
                            panel::Action::Menu(id) => {
                                let theme = (tray::SCENE..tray::SCENE + scenes::NAMES.len()).contains(&id);
                                if !theme || id == tray::SCENE + scenes::PHOTO && prefs.photo.is_empty() {
                                    card = None;
                                }
                                tray::act(HWND::default(), id);
                            }
                            panel::Action::Page(_) | panel::Action::Themes => {}
                        }
                    }
                }
                Ok(None) | Err(_) => card = None,
            }
        }
        // Typewriter's paper rolls at every new line, which needs more frames to look smooth.
        let at = pos + scenes::LEAD;
        let rolling = prefs.scene == 10 && song.at(at).0.is_some_and(|l| at - l.start < more::ROLL);
        let pace = if window.is_none() && card.is_none() && all.iter().all(|s| covered == Some(s.area)) { 100 } else if rolling { 16 } else { 33 };
        std::thread::sleep(Duration::from_millis(pace).saturating_sub(frame.elapsed()));
    }
}

/// Draws every scene off screen, so they can be checked without a player.
fn shots(dir: &str) -> Result<()> {
    let tools = Tools::new()?;
    let song = song::Song::demo();
    for (i, name) in scenes::NAMES.iter().enumerate() {
        for (n, pos) in [2.2, 11.5, 20.5].into_iter().enumerate() {
            let (sheet, rt) = tools.sheet(1920, 1080)?;
            let g = Gfx::new(&tools, rt.clone())?;
            let f = scenes::Frame {
                song: &song, pos, time: 40.0 + pos as f32, level: 0.5, pal: Palette::default(), cover: None, blur: None, photo: None,
            };
            unsafe {
                rt.BeginDraw();
                scenes::draw(i, &g, &f);
                rt.EndDraw(None, None)?;
            }
            tools.save_png(&sheet, &format!("{dir}\\{}-{n}.png", name.replace(' ', "-").to_lowercase()))?;
        }
    }
    for (name, song, scene, focus) in [("window", &song, 0, None), ("window-idle", &song::Song::default(), 16, Some(22)), ("window-settings", &song, 0, None), ("window-lyrics", &song, 0, None)] {
        let (sheet, rt) = tools.sheet(panel::SIZE.0 as u32, panel::SIZE.1 as u32)?;
        let g = Gfx::new(&tools, rt.clone())?;
        let prefs = Prefs { scene, offset: if scene == 0 { 0.5 } else { 0.0 }, ..Default::default() };
        let v = panel::View {
            song, status: if scene == 0 { "Lyrics synced" } else { "Nothing is playing" }, playing: scene == 0, pos: 9.0, time: 33.0, level: 0.4,
            pal: Palette::default(), prefs: &prefs, startup: false, scroll: if scene == 0 { 0.0 } else { 264.0 }, from: Some(lyrics::Source::Mine),
            page: match name {
                "window-settings" => panel::Page::Settings,
                "window-lyrics" => panel::Page::Lyrics,
                _ => panel::Page::Scenes,
            }, hover: None, moved: [None; 2], stale: false, cover: None, blur: None, photo: None,
        };
        unsafe {
            rt.BeginDraw();
            panel::draw(&g, &v, None, focus);
            rt.EndDraw(None, None)?;
        }
        tools.save_png(&sheet, &format!("{dir}\\{name}.png"))?;
    }
    for (name, song, open) in [("card", &song, false), ("card-themes", &song, true), ("card-idle", &song::Song::default(), false)] {
        let (sheet, rt) = tools.sheet(card::WIDE as u32 * 2, card::tall(open) as u32 * 2)?;
        let g = Gfx::new(&tools, rt.clone())?;
        let on = name != "card-idle";
        let now = card::Now {
            song, words: if on { "Every word lights up when its moment arrives" } else { "Play a song to see its words here" }, source: if on { "Spotify" } else { "" },
            playing: on, pos: 9.0, pal: Palette::default(), cover: None, blur: None, scene: 15, held: !on,
        };
        unsafe {
            rt.BeginDraw();
            g.scaled(0.0, 0.0, 2.0, card::WIDE, card::tall(open), || _ = card::draw(&g, &now, open, open.then_some((230.0, 350.0)), None));
            rt.EndDraw(None, None)?;
        }
        tools.save_png(&sheet, &format!("{dir}\\{name}.png"))?;
    }
    Ok(())
}

/// Says what the app can see, without a window. Prints no lyrics, only how many lines there are.
fn check() {
    let media = media::start(Prefs::load().search(0));
    for _ in 0..40 {
        std::thread::sleep(Duration::from_millis(500));
        if media::lock(&media).song.lines.len() > 0 {
            break;
        }
    }
    let s = media::lock(&media);
    let cover = s.cover.as_ref().map_or(0, |c| c.len());
    println!("song found: {}\nplaying: {}\nposition: {:.1} of {:.1} s\ncover: {cover} bytes", !s.song.title.is_empty(), s.playing, s.position(), s.song.duration);
    println!("status: {}\ntimed lines: {}\nline showing now: {}", s.status, s.song.lines.len(), s.song.at(s.position()).0.is_some());
}

/// Asks every source for one song. Prints no lyrics, only how many lines and words have times.
fn find(title: &str, artist: &str, seconds: f64) {
    for from in lyrics::Source::ALL {
        let how = lyrics::Search { sources: vec![from], latin: true, ..Default::default() };
        let said = match lyrics::find(title, artist, seconds, &how) {
            Ok(Some(f)) => format!("{} lines, {}{}, first at {:.1} s", f.lines.len(), if f.exact { "words timed" } else { "lines timed" }, f.latin.map_or(String::new(), |left| format!(", Japanese in English letters but for {left}")), f.lines.iter().find(|l| !l.words.is_empty()).map_or(0.0, |l| l.start)),
            Ok(None) => "does not have it".into(),
            Err(e) => format!("failed: {e}"),
        };
        println!("{}: {said}", from.name());
    }
}

fn main() {
    unsafe {
        _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
    let args: Vec<String> = std::env::args().collect();
    let done = match args.get(1).map(String::as_str) {
        Some("--shots") => shots(args.get(2).map_or(".", String::as_str)),
        Some("--check") => {
            check();
            Ok(())
        }
        Some("--find") => {
            let arg = |n: usize| args.get(n).map_or("", String::as_str);
            find(arg(2), arg(3), arg(4).parse().unwrap_or(0.0));
            Ok(())
        }
        other => run(other == Some("--quiet")),
    };
    if let Err(e) = done {
        if let Ok(exe) = std::env::current_exe() {
            _ = std::fs::write(exe.with_file_name("lyrical-error.txt"), e.to_string());
        }
        std::process::exit(1);
    }
}
