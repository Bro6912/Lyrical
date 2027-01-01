//! Settings, kept in a small text file beside the exe so the app stays portable.

use crate::lyrics::{Search, Source};
use std::{fs, path::PathBuf};

#[derive(Clone, Debug, PartialEq)]
pub struct Prefs {
    pub scene: usize,
    pub photo: String,
    /// Seconds to show the lyrics earlier (+) or later (-).
    pub offset: f64,
    pub pause_fullscreen: bool,
    /// Light each word by itself, at a guessed time if no source knows it.
    pub words: bool,
    /// Write Japanese lyrics in English letters.
    pub latin: bool,
    /// Where to look for lyrics, first to last, and whether to.
    pub sources: Vec<(Source, bool)>,
}

impl Default for Prefs {
    fn default() -> Self {
        Prefs { scene: 0, photo: String::new(), offset: 0.0, pause_fullscreen: true, words: false, latin: false, sources: Source::ALL.map(|s| (s, true)).to_vec() }
    }
}

fn file() -> Option<PathBuf> {
    Some(std::env::current_exe().ok()?.with_file_name("lyrical.txt"))
}

/// Reads `mine,-lrclib`: a minus turns one off. Any that are not named come last.
fn sources(text: &str) -> Vec<(Source, bool)> {
    let mut out: Vec<(Source, bool)> = Vec::new();
    let named = text.split(',').filter_map(|t| {
        let t = t.trim();
        let name = t.trim_start_matches('-');
        Some((*Source::ALL.iter().find(|s| s.key() == name)?, name == t))
    });
    for s in named.chain(Source::ALL.map(|s| (s, true))) {
        if out.iter().all(|o| o.0 != s.0) {
            out.push(s);
        }
    }
    out
}

impl Prefs {
    pub fn search(&self, round: u32) -> Search {
        Search { sources: self.sources.iter().filter(|s| s.1).map(|s| s.0).collect(), words: self.words, latin: self.latin, round }
    }

    fn parse(text: &str) -> Self {
        let mut p = Prefs::default();
        for (k, v) in text.lines().filter_map(|l| l.split_once('=')) {
            match k {
                "scene" => p.scene = v.parse().unwrap_or(p.scene),
                "photo" => p.photo = v.to_owned(),
                "offset" => p.offset = v.parse().ok().filter(|o: &f64| o.is_finite()).unwrap_or(0.0),
                "pause_fullscreen" => p.pause_fullscreen = v == "true",
                "words" => p.words = v == "true",
                "latin" => p.latin = v == "true",
                "sources" => p.sources = sources(v),
                _ => {}
            }
        }
        p
    }

    fn text(&self) -> String {
        let sources: Vec<String> = self.sources.iter().map(|(s, on)| format!("{}{}", if *on { "" } else { "-" }, s.key())).collect();
        format!(
            "scene={}\nphoto={}\noffset={}\npause_fullscreen={}\nwords={}\nlatin={}\nsources={}\n",
            self.scene, self.photo, self.offset, self.pause_fullscreen, self.words, self.latin, sources.join(",")
        )
    }

    pub fn load() -> Self {
        file().and_then(|f| fs::read_to_string(f).ok()).map(|t| Self::parse(&t)).unwrap_or_default()
    }

    pub fn save(&self) {
        if let Some(f) = file() {
            let _ = fs::write(f, self.text());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn survives_a_round_trip() {
        let p = Prefs { scene: 3, photo: r"D:\a=b\c.jpg".into(), offset: -0.5, pause_fullscreen: false, words: true, latin: true, sources: sources("lrcred,-mine") };
        assert_eq!(Prefs::parse(&p.text()), p);
        assert_eq!((p.sources[0], p.sources[1], p.sources.len()), ((Source::LrcRed, true), (Source::Mine, false), Source::ALL.len()));
        assert_eq!(p.search(0).sources[..2], [Source::LrcRed, Source::Lrclib]);
        assert_eq!(Prefs::parse("nonsense\nscene=x"), Prefs::default());
    }
}
