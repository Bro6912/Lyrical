//! Settings, kept in a small text file beside the exe so the app stays portable.

use std::{fs, path::PathBuf};

#[derive(Clone, Debug, PartialEq)]
pub struct Prefs {
    pub scene: usize,
    pub photo: String,
    /// Seconds to show the lyrics earlier (+) or later (-).
    pub offset: f64,
    pub pause_fullscreen: bool,
    /// Light each word by itself, at a guessed time.
    pub words: bool,
}

impl Default for Prefs {
    fn default() -> Self {
        Prefs { scene: 0, photo: String::new(), offset: 0.0, pause_fullscreen: true, words: false }
    }
}

fn file() -> Option<PathBuf> {
    Some(std::env::current_exe().ok()?.with_file_name("lyrical.txt"))
}

impl Prefs {
    fn parse(text: &str) -> Self {
        let mut p = Prefs::default();
        for (k, v) in text.lines().filter_map(|l| l.split_once('=')) {
            match k {
                "scene" => p.scene = v.parse().unwrap_or(p.scene),
                "photo" => p.photo = v.to_owned(),
                "offset" => p.offset = v.parse().ok().filter(|o: &f64| o.is_finite()).unwrap_or(0.0),
                "pause_fullscreen" => p.pause_fullscreen = v == "true",
                "words" => p.words = v == "true",
                _ => {}
            }
        }
        p
    }

    fn text(&self) -> String {
        format!("scene={}\nphoto={}\noffset={}\npause_fullscreen={}\nwords={}\n", self.scene, self.photo, self.offset, self.pause_fullscreen, self.words)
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
        let p = Prefs { scene: 3, photo: r"D:\a=b\c.jpg".into(), offset: -0.5, pause_fullscreen: false, words: true };
        assert_eq!(Prefs::parse(&p.text()), p);
        assert_eq!(Prefs::parse("nonsense\nscene=x"), Prefs::default());
    }
}
