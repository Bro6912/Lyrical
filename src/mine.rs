//! Lyrics the user brought along: `.lrc` files in a folder beside the exe, one for each song.

use crate::song::parse_lrc;
use std::{fs, path::PathBuf};
use windows::Win32::{
    Foundation::HGLOBAL,
    System::{
        DataExchange::{CloseClipboard, GetClipboardData, OpenClipboard},
        Memory::{GlobalLock, GlobalSize, GlobalUnlock},
    },
};

fn file(title: &str, artist: &str) -> Option<PathBuf> {
    let name: String = format!("{artist} - {title}").chars().map(|c| if c.is_control() || r#"<>:"/\|?*"#.contains(c) { '_' } else { c }).take(120).collect();
    Some(std::env::current_exe().ok()?.with_file_name("lyrics").join(format!("{}.lrc", name.trim())))
}

/// Text files come in several encodings.
pub fn decode(bytes: &[u8]) -> String {
    let wide = |two: fn([u8; 2]) -> u16| String::from_utf16_lossy(&bytes[2..].chunks_exact(2).map(|b| two([b[0], b[1]])).collect::<Vec<_>>());
    match bytes {
        [0xff, 0xfe, ..] => wide(u16::from_le_bytes),
        [0xfe, 0xff, ..] => wide(u16::from_be_bytes),
        _ => String::from_utf8_lossy(bytes).trim_start_matches('\u{feff}').to_owned(),
    }
}

pub fn load(title: &str, artist: &str) -> Option<String> {
    Some(decode(&fs::read(file(title, artist)?).ok()?))
}

/// Keeps `text` as the lyrics of this song. Says what is wrong if it cannot.
pub fn save(title: &str, artist: &str, text: &str) -> Result<(), String> {
    if title.is_empty() {
        return Err("Play the song first, then add its lyrics".into());
    }
    if parse_lrc(text, 0.0).iter().all(|l| l.words.is_empty()) {
        return Err("Those lyrics have no times, like [00:12.00]".into());
    }
    let to = file(title, artist).ok_or("Could not find the app's folder")?;
    to.parent().map_or(Ok(()), fs::create_dir_all).and_then(|_| fs::write(&to, text)).map_err(|e| format!("Could not keep the lyrics: {e}"))
}

pub fn remove(title: &str, artist: &str) {
    if let Some(f) = file(title, artist) {
        _ = fs::remove_file(f);
    }
}

pub fn clipboard() -> Option<String> {
    const TEXT: u32 = 13; // CF_UNICODETEXT
    unsafe {
        OpenClipboard(None).ok()?;
        let read = || {
            let h = HGLOBAL(GetClipboardData(TEXT).ok()?.0);
            let p = GlobalLock(h) as *const u16;
            if p.is_null() {
                return None;
            }
            let all = std::slice::from_raw_parts(p, GlobalSize(h) / 2);
            let text = String::from_utf16_lossy(&all[..all.iter().position(|&c| c == 0).unwrap_or(all.len())]);
            _ = GlobalUnlock(h);
            Some(text)
        };
        let text = read();
        _ = CloseClipboard();
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_usual_encodings() {
        assert_eq!(decode(b"\xef\xbb\xbf[00:01.00]a"), "[00:01.00]a");
        assert_eq!(decode(&[0xff, 0xfe, b'h', 0, b'i', 0]), "hi");
        assert_eq!(decode(&[0xfe, 0xff, 0, b'h', 0, b'i']), "hi");
    }

    #[test]
    fn file_names_are_safe() {
        let f = file("a/b: c?", r"..\x").unwrap();
        assert_eq!(f.file_name().unwrap(), ".._x - a_b_ c_.lrc");
        assert_eq!(f.parent().unwrap().file_name().unwrap(), "lyrics");
    }

    #[test]
    fn refuses_lyrics_without_times() {
        assert!(save("Sample", "Nobody", "only words\nand more").is_err());
        assert!(save("", "", "[00:01.00] sample").is_err());
    }

    #[test]
    fn keeps_and_removes() {
        save("Sample keep", "Test", "[00:01.00] sample").unwrap();
        assert_eq!(load("Sample keep", "Test").as_deref(), Some("[00:01.00] sample"));
        remove("Sample keep", "Test");
        assert_eq!(load("Sample keep", "Test"), None);
    }
}
