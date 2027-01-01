//! The tray icon, and what each setting does.

use crate::{media, mine, scenes, with_app};
use std::sync::OnceLock;
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        System::{LibraryLoader::GetModuleHandleW, Registry::*},
        UI::{
            Controls::Dialogs::{GetOpenFileNameW, OFN_FILEMUSTEXIST, OFN_NOCHANGEDIR, OPENFILENAMEW},
            Shell::*,
            WindowsAndMessaging::*,
        },
    },
    core::{PCWSTR, PWSTR, Result, w},
};

const CALL: u32 = WM_APP + 1;
/// Sent by a second copy of the app, so that this one shows its window.
pub const OPEN: u32 = WM_APP + 2;
pub const WINDOW: usize = 207;
pub const WORDS: usize = 208;
/// Takes the wallpaper away, or brings it back.
pub const HOLD: usize = 209;
pub const RELOAD: usize = 210;
/// Lyrics for the song that is playing: from a file, from the clipboard, or none of one's own.
pub const MINE_FILE: usize = 211;
pub const MINE_PASTE: usize = 212;
pub const MINE_REMOVE: usize = 213;
/// Turns the source at a place in the list on or off, or moves it up.
pub const SOURCE: usize = 300;
pub const SOURCE_UP: usize = 320;
/// Writes Japanese lyrics in English letters, or not.
pub const LATIN: usize = 214;
pub const SCENE: usize = 100;
pub const EARLIER: usize = 200;
pub const LATER: usize = 201;
pub const RESET: usize = 202;
pub const PHOTO: usize = 203;
pub const PAUSE: usize = 204;
pub const STARTUP: usize = 205;
pub const QUIT: usize = 206;

static TASKBAR_CREATED: OnceLock<u32> = OnceLock::new();

pub struct Tray(HWND);

impl Tray {
    pub fn new() -> Result<Self> {
        unsafe {
            let inst = GetModuleHandleW(None)?.into();
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst, lpszClassName: w!("LyricalTray"), ..Default::default() });
            TASKBAR_CREATED.get_or_init(|| RegisterWindowMessageW(w!("TaskbarCreated")));
            // A real hidden window, not a message-only one: those get no broadcasts.
            let hwnd = CreateWindowExW(WS_EX_TOOLWINDOW, w!("LyricalTray"), w!("Lyrical"), WS_POPUP, 0, 0, 0, 0, None, None, Some(inst), None)?;
            add(hwnd);
            Ok(Tray(hwnd))
        }
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        unsafe {
            _ = Shell_NotifyIconW(NIM_DELETE, &data(self.0));
            _ = DestroyWindow(self.0);
        }
    }
}

fn data(hwnd: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: hwnd, uID: 1, ..Default::default() }
}

/// The icon built into the exe, at one of the sizes Windows asks for.
pub fn icon(size: SYSTEM_METRICS_INDEX) -> Result<HICON> {
    unsafe {
        let n = GetSystemMetrics(size);
        // Number 1 in build.rs.
        let h = LoadImageW(Some(GetModuleHandleW(None)?.into()), PCWSTR(1 as _), IMAGE_ICON, n, n, LR_DEFAULTCOLOR)?;
        Ok(HICON(h.0))
    }
}

fn add(hwnd: HWND) {
    let mut d = data(hwnd);
    d.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    d.uCallbackMessage = CALL;
    d.hIcon = icon(SM_CXSMICON).unwrap_or_default();
    for (to, from) in d.szTip.iter_mut().zip("Lyrical".encode_utf16()) {
        *to = from;
    }
    unsafe { _ = Shell_NotifyIconW(NIM_ADD, &d) };
}

const RUN: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const NAME: PCWSTR = w!("Lyrical");

/// Opens the list of programs that start with Windows, for as long as `work` takes.
fn with_startup_list<T>(rights: REG_SAM_FLAGS, work: impl FnOnce(HKEY) -> T) -> Option<T> {
    let mut list = HKEY::default();
    unsafe {
        RegOpenKeyExW(HKEY_CURRENT_USER, RUN, None, rights, &mut list).ok().ok()?;
        let out = work(list);
        _ = RegCloseKey(list);
        Some(out)
    }
}

pub fn starts_with_windows() -> bool {
    with_startup_list(KEY_QUERY_VALUE, |list| unsafe { RegQueryValueExW(list, NAME, None, None, None, None) }.is_ok()).unwrap_or(false)
}

fn set_startup(on: bool) {
    // In quotes, as the path may have spaces.
    let line = std::env::current_exe().map(|exe| format!("\"{}\" --quiet\0", exe.display())).unwrap_or_default();
    with_startup_list(KEY_SET_VALUE, |list| unsafe {
        if on && !line.is_empty() {
            let bytes: Vec<u8> = line.encode_utf16().flat_map(u16::to_le_bytes).collect();
            _ = RegSetValueExW(list, NAME, None, REG_SZ, Some(&bytes));
        } else {
            _ = RegDeleteValueW(list, NAME);
        }
    });
}

fn choose(hwnd: HWND, kinds: PCWSTR, title: PCWSTR) -> Option<String> {
    let mut path = [0u16; 1024];
    let mut o = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: hwnd,
        lpstrFilter: kinds,
        lpstrFile: PWSTR(path.as_mut_ptr()),
        nMaxFile: path.len() as u32,
        lpstrTitle: title,
        Flags: OFN_FILEMUSTEXIST | OFN_NOCHANGEDIR,
        ..Default::default()
    };
    unsafe { GetOpenFileNameW(&mut o) }.as_bool().then(|| {
        let n = path.iter().position(|&c| c == 0).unwrap_or(path.len());
        String::from_utf16_lossy(&path[..n])
    })
}

/// Adds or removes the user's own lyrics for the song that is playing.
fn own_lyrics(hwnd: HWND, id: usize) {
    let Some(shared) = with_app(|a| a.media.clone()) else { return };
    // Before the file is chosen, as the player may go on to the next song meanwhile.
    let song = media::lock(&shared).song.clone();
    let text = match id {
        MINE_REMOVE => {
            mine::remove(&song.title, &song.artist);
            with_app(|a| a.mine += 1);
            return;
        }
        MINE_PASTE => mine::clipboard().ok_or("There is no text to paste".to_owned()),
        _ => match choose(hwnd, w!("Synced lyrics\0*.lrc;*.txt\0"), w!("Choose lyrics for the song that is playing")) {
            Some(path) => std::fs::read(path).map(|b| mine::decode(&b)).map_err(|e| format!("Could not read that file: {e}")),
            None => return,
        },
    };
    match text.and_then(|t| mine::save(&song.title, &song.artist, &t)) {
        Ok(()) => _ = with_app(|a| a.mine += 1),
        Err(e) => media::lock(&shared).status = e,
    }
}

pub fn act(hwnd: HWND, id: usize) {
    let photo = || choose(hwnd, w!("Pictures\0*.jpg;*.jpeg;*.png;*.bmp;*.webp\0"), w!("Choose a wallpaper photo"));
    let mut chosen = None;
    match id {
        0 => return,
        WINDOW => {
            with_app(|a| a.open = true);
            return;
        }
        QUIT => return unsafe { PostQuitMessage(0) },
        MINE_FILE | MINE_PASTE | MINE_REMOVE => return own_lyrics(hwnd, id),
        STARTUP => return set_startup(!starts_with_windows()),
        PHOTO => chosen = photo(),
        // The photo scene is empty until there is a photo.
        _ if id == SCENE + scenes::PHOTO && with_app(|a| a.prefs.photo.is_empty()) == Some(true) => chosen = photo(),
        _ => {}
    }
    with_app(|a| {
        let p = &mut a.prefs;
        match id {
            EARLIER => p.offset += 0.25,
            LATER => p.offset -= 0.25,
            RESET => p.offset = 0.0,
            HOLD => (a.held, a.rebuild) = (!a.held, true),
            RELOAD => (a.held, a.rebuild, a.photo_changed) = (false, true, true),
            WORDS => p.words = !p.words,
            LATIN => p.latin = !p.latin,
            _ if (SOURCE..SOURCE + p.sources.len()).contains(&id) => p.sources[id - SOURCE].1 ^= true,
            _ if (SOURCE_UP + 1..SOURCE_UP + p.sources.len()).contains(&id) => p.sources.swap(id - SOURCE_UP, id - SOURCE_UP - 1),
            PAUSE => p.pause_fullscreen = !p.pause_fullscreen,
            _ if (SCENE..SCENE + scenes::NAMES.len()).contains(&id) => {
                p.scene = id - SCENE;
                // Choosing a scene is a wish to see it.
                (a.held, a.rebuild) = (false, a.rebuild | a.held);
            }
            _ => {}
        }
        if let Some(path) = chosen {
            (p.photo, p.scene) = (path, scenes::PHOTO);
            a.photo_changed = true;
        }
        a.prefs.save();
    });
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        CALL if lp.0 as u32 == WM_LBUTTONUP => _ = with_app(|a| a.open = true),
        CALL if lp.0 as u32 == WM_RBUTTONUP => _ = with_app(|a| a.card = true),
        OPEN => _ = with_app(|a| a.open = true),
        WM_DISPLAYCHANGE => _ = with_app(|a| a.rebuild = true),
        _ if Some(&msg) == TASKBAR_CREATED.get() => {
            add(hwnd);
            with_app(|a| a.rebuild = true);
        }
        _ => return unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    }
    LRESULT(0)
}
