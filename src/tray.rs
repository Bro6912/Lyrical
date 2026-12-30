//! The tray icon and its menu, and what each setting does.

use crate::{media, scenes, with_app};
use std::sync::OnceLock;
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM},
        System::{LibraryLoader::GetModuleHandleW, Registry::*},
        UI::{
            Controls::Dialogs::{GetOpenFileNameW, OFN_FILEMUSTEXIST, OFN_NOCHANGEDIR, OPENFILENAMEW},
            Shell::*,
            WindowsAndMessaging::*,
        },
    },
    core::{HSTRING, PCWSTR, PWSTR, Result, w},
};

const CALL: u32 = WM_APP + 1;
/// Sent by a second copy of the app, so that this one shows its window.
pub const OPEN: u32 = WM_APP + 2;
const WINDOW: usize = 207;
pub const WORDS: usize = 208;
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

pub fn starts_with_windows() -> bool {
    unsafe { RegGetValueW(HKEY_CURRENT_USER, RUN, NAME, RRF_RT_REG_SZ, None, None, None).is_ok() }
}

fn set_startup(on: bool) {
    unsafe {
        if !on {
            _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, NAME);
        } else if let Ok(exe) = std::env::current_exe() {
            let v: Vec<u16> = format!("\"{}\" --quiet\0", exe.display()).encode_utf16().collect();
            _ = RegSetKeyValueW(HKEY_CURRENT_USER, RUN, NAME, REG_SZ.0, Some(v.as_ptr().cast()), (v.len() * 2) as u32);
        }
    }
}

fn choose_photo(hwnd: HWND) -> Option<String> {
    let mut path = [0u16; 1024];
    let mut o = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: hwnd,
        lpstrFilter: w!("Pictures\0*.jpg;*.jpeg;*.png;*.bmp;*.webp\0"),
        lpstrFile: PWSTR(path.as_mut_ptr()),
        nMaxFile: path.len() as u32,
        lpstrTitle: w!("Choose a wallpaper photo"),
        Flags: OFN_FILEMUSTEXIST | OFN_NOCHANGEDIR,
        ..Default::default()
    };
    unsafe { GetOpenFileNameW(&mut o) }.as_bool().then(|| {
        let n = path.iter().position(|&c| c == 0).unwrap_or(path.len());
        String::from_utf16_lossy(&path[..n])
    })
}

fn menu(hwnd: HWND) -> Result<()> {
    let Some((prefs, title, status)) = with_app(|a| {
        let s = media::lock(&a.media);
        (a.prefs.clone(), s.song.title.clone(), s.status.clone())
    }) else {
        return Ok(());
    };
    unsafe {
        let m = CreatePopupMenu()?;
        let item = |flags: MENU_ITEM_FLAGS, id: usize, text: &str| AppendMenuW(m, flags, id, &HSTRING::from(text.replace('&', "&&")));
        let tick = |on: bool| if on { MF_CHECKED } else { MF_UNCHECKED };
        let line = || AppendMenuW(m, MF_SEPARATOR, 0, None);
        item(MF_STRING, WINDOW, "Open Lyrical")?;
        SetMenuDefaultItem(m, WINDOW as u32, 0)?;
        line()?;
        if !title.is_empty() {
            item(MF_GRAYED, 0, &title.chars().take(48).collect::<String>())?;
        }
        item(MF_GRAYED, 0, &status)?;
        line()?;
        for (i, name) in scenes::NAMES.iter().enumerate() {
            item(tick(i == prefs.scene), SCENE + i, name)?;
        }
        item(MF_STRING, PHOTO, "Choose photo...")?;
        line()?;
        item(MF_STRING, EARLIER, "Lyrics earlier")?;
        item(MF_STRING, LATER, "Lyrics later")?;
        item(MF_STRING, RESET, &format!("Reset timing ({:+.2} s)", prefs.offset))?;
        item(tick(prefs.words), WORDS, "Word by word")?;
        line()?;
        item(tick(prefs.pause_fullscreen), PAUSE, "Pause while something is fullscreen")?;
        item(tick(starts_with_windows()), STARTUP, "Start with Windows")?;
        item(MF_STRING, QUIT, "Quit Lyrical")?;

        let mut p = POINT::default();
        GetCursorPos(&mut p)?;
        // Without this the menu stays open when the user clicks elsewhere.
        _ = SetForegroundWindow(hwnd);
        let picked = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON, p.x, p.y, None, hwnd, None).0 as usize;
        DestroyMenu(m)?;
        act(hwnd, picked);
    }
    Ok(())
}

pub fn act(hwnd: HWND, id: usize) {
    let photo = || choose_photo(hwnd);
    let mut chosen = None;
    match id {
        0 => return,
        WINDOW => {
            with_app(|a| a.open = true);
            return;
        }
        QUIT => return unsafe { PostQuitMessage(0) },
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
            WORDS => p.words = !p.words,
            PAUSE => p.pause_fullscreen = !p.pause_fullscreen,
            _ if (SCENE..SCENE + scenes::NAMES.len()).contains(&id) => p.scene = id - SCENE,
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
        CALL if lp.0 as u32 == WM_RBUTTONUP => _ = menu(hwnd),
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
