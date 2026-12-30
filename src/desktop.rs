//! Finds the place between the desktop icons and the wallpaper, and the monitors.

use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, POINT, RECT, WPARAM},
        Graphics::Gdi::{
            EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow, ScreenToClient,
        },
        UI::WindowsAndMessaging::*,
    },
    core::{BOOL, Result, w},
};

pub struct Spot {
    pub parent: HWND,
    /// The icons, when they share our parent: we go right beneath them.
    pub icons: Option<HWND>,
}

pub fn spot() -> Result<Spot> {
    unsafe {
        let progman = FindWindowW(w!("Progman"), None)?;
        // Asks Explorer to split the wallpaper from the icons. Harmless if it already did.
        for p in [0, 1] {
            SendMessageTimeoutW(progman, 0x052C, WPARAM(0xD), LPARAM(p), SMTO_NORMAL, 1000, None);
        }
        // Windows 11 24H2 and later keep the icons inside Progman.
        if let Ok(icons) = FindWindowExW(Some(progman), None, w!("SHELLDLL_DefView"), None) {
            return Ok(Spot { parent: progman, icons: Some(icons) });
        }
        // Before that, the wallpaper is the WorkerW behind the one with the icons.
        let mut at = None;
        while let Ok(worker) = FindWindowExW(None, at, w!("WorkerW"), None) {
            if FindWindowExW(Some(worker), None, w!("SHELLDLL_DefView"), None).is_ok() {
                let parent = FindWindowExW(None, Some(worker), w!("WorkerW"), None)?;
                return Ok(Spot { parent, icons: None });
            }
            at = Some(worker);
        }
        Ok(Spot { parent: progman, icons: None })
    }
}

/// Moves a window onto the desktop, covering `screen`.
pub fn settle(hwnd: HWND, spot: &Spot, screen: RECT) -> Result<()> {
    unsafe {
        SetWindowLongPtrW(hwnd, GWL_STYLE, (WS_CHILD | WS_CLIPSIBLINGS).0 as isize);
        SetParent(hwnd, Some(spot.parent))?;
        let mut p = POINT { x: screen.left, y: screen.top };
        _ = ScreenToClient(spot.parent, &mut p);
        let (w, h) = (screen.right - screen.left, screen.bottom - screen.top);
        SetWindowPos(hwnd, Some(spot.icons.unwrap_or(HWND_TOP)), p.x, p.y, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_FRAMECHANGED)
    }
}

pub fn monitors() -> Vec<RECT> {
    unsafe extern "system" fn each(_: HMONITOR, _: HDC, r: *mut RECT, out: LPARAM) -> BOOL {
        unsafe { (*(out.0 as *mut Vec<RECT>)).push(*r) };
        true.into()
    }
    let mut out: Vec<RECT> = Vec::new();
    unsafe { _ = EnumDisplayMonitors(None, None, Some(each), LPARAM(&raw mut out as isize)) };
    out
}

/// The monitor that a fullscreen game or video covers right now.
pub fn fullscreen() -> Option<RECT> {
    unsafe {
        let top = GetForegroundWindow();
        if top.is_invalid() {
            return None;
        }
        let mut name = [0u16; 64];
        let n = GetClassNameW(top, &mut name) as usize;
        if ["Progman", "WorkerW", "XamlExplorerHostIslandWindow"].contains(&String::from_utf16_lossy(&name[..n]).as_str()) {
            return None;
        }
        let mut r = RECT::default();
        GetWindowRect(top, &mut r).ok()?;
        let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        if !GetMonitorInfoW(MonitorFromWindow(top, MONITOR_DEFAULTTONEAREST), &mut m).as_bool() {
            return None;
        }
        let s = m.rcMonitor;
        // A maximised window has a caption; a fullscreen one has none.
        let caption = GetWindowLongPtrW(top, GWL_STYLE) as u32 & WS_CAPTION.0 == WS_CAPTION.0;
        (!caption && r.left <= s.left && r.top <= s.top && r.right >= s.right && r.bottom >= s.bottom).then_some(s)
    }
}

/// The part of a window's monitor that the taskbar leaves free.
pub fn work_area(hwnd: HWND) -> RECT {
    let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    unsafe { _ = GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut m) };
    m.rcWork
}
