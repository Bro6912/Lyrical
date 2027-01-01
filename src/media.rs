//! Follows whatever player Windows' own media controls show, on a thread of its own.

use crate::{
    lyrics::{self, Search, Source},
    song::Song,
};
use std::{
    sync::{Arc, Mutex, MutexGuard},
    thread,
    time::{Duration, Instant},
};
use windows::{
    Foundation::TimeSpan,
    Media::Control::{
        GlobalSystemMediaTransportControlsSession as Session, GlobalSystemMediaTransportControlsSessionManager as Manager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
    },
    Storage::Streams::IRandomAccessStreamReference,
    Win32::System::{
        Com::{COINIT_MULTITHREADED, CoInitializeEx, IStream},
        WinRT::CreateStreamOverRandomAccessStream,
    },
    core::Result,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Command {
    Previous,
    Toggle,
    Next,
}

pub struct State {
    /// Buttons pressed in our window, for the player.
    pub commands: Vec<Command>,
    pub song: Arc<Song>,
    /// The cover as the player gave it (a JPEG or PNG file).
    pub cover: Option<Arc<Vec<u8>>>,
    /// Goes up with every new song or cover, so the painter knows to reload.
    pub serial: u64,
    pub playing: bool,
    pub status: String,
    /// The player's name, or nothing if Windows only gives a code for it.
    pub source: String,
    /// Where to look for lyrics. Changing it makes the watcher look again.
    pub search: Search,
    /// Where the lyrics on show came from.
    pub from: Option<Source>,
    pos: f64,
    since: Instant,
}

impl State {
    pub fn position(&self) -> f64 {
        self.pos + if self.playing { self.since.elapsed().as_secs_f64() } else { 0.0 }
    }
}

pub type Shared = Arc<Mutex<State>>;

pub fn lock(s: &Shared) -> MutexGuard<'_, State> {
    s.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn start(search: Search) -> Shared {
    let shared = Arc::new(Mutex::new(State {
        commands: Vec::new(),
        song: Arc::default(),
        cover: None,
        serial: 0,
        playing: false,
        status: "Nothing is playing".into(),
        source: String::new(),
        search,
        from: None,
        pos: 0.0,
        since: Instant::now(),
    }));
    let s = shared.clone();
    thread::spawn(move || {
        unsafe { _ = CoInitializeEx(None, COINIT_MULTITHREADED) };
        let mut w = Watcher::default();
        loop {
            // A player that is closing fails some calls; the next round finds it gone.
            if w.poll(&s).is_err() {
                w.manager = None;
            }
            thread::sleep(Duration::from_millis(100));
        }
    });
    shared
}

#[derive(Default)]
struct Watcher {
    manager: Option<Manager>,
    key: Option<(String, String)>,
    timeline: Option<(i64, i64, bool)>,
    round: u32,
    cover_tries: u32,
    /// The length at the last look, and how often it has changed during this song.
    length: f64,
    relooks: u32,
    searched: Search,
}

fn playing(s: &Session) -> bool {
    s.GetPlaybackInfo().and_then(|i| i.PlaybackStatus()).is_ok_and(|s| s == Status::Playing)
}

/// A name to show for an app's id, such as `SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify` or `chrome.exe`.
fn player_name(id: &str) -> String {
    let (package, app) = id.rsplit_once('!').unwrap_or(("", id));
    // Many store apps call themselves just "App"; their package says more.
    let name = if app.eq_ignore_ascii_case("app") { package.split('_').next().unwrap_or_default().rsplit('.').next().unwrap_or_default() } else { app };
    let name = name.rsplit(['\\', '/']).next().unwrap_or_default();
    let name = name.strip_suffix(".exe").or(name.strip_suffix(".EXE")).unwrap_or(name);
    match name.to_lowercase().as_str() {
        "msedge" => "Microsoft Edge".into(),
        "vlc" => "VLC".into(),
        "microsoft.zunemusic" | "zunemusic" => "Media Player".into(),
        // Firefox, for one, gives a number.
        n if n.len() > 24 || n.len() >= 12 && n.chars().all(|c| c.is_ascii_hexdigit()) => String::new(),
        _ => name.chars().take(1).flat_map(char::to_uppercase).chain(name.chars().skip(1)).collect(),
    }
}

fn secs(t: TimeSpan) -> f64 {
    t.Duration as f64 / 1e7
}

/// Where the song is, given what the player said before and says now, and where we thought it was.
fn settle(before: Option<(i64, i64, bool)>, (pos, stamp, play): (i64, i64, bool), ours: f64, now: i64) -> f64 {
    // Paused or resumed with no new report: its stamp is from before, so the time since would count the pause.
    if before.is_some_and(|b| (b.0, b.1) == (pos, stamp) && b.2 != play) {
        return ours;
    }
    // The position was true at `stamp`; some players leave that empty.
    let age = (now - stamp) as f64 / 1e7;
    pos as f64 / 1e7 + if play && (0.0..7200.0).contains(&age) { age } else { 0.0 }
}

/// Now, in the 100 ns steps since 1601 that Windows stamps timelines with.
fn now_ticks() -> i64 {
    let unix = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    (unix.as_nanos() / 100) as i64 + 116_444_736_000_000_000
}

/// Copies the cover out of the player piece by piece, up to 20 MB.
fn read(r: &IRandomAccessStreamReference) -> Result<Vec<u8>> {
    const MOST: usize = 20_000_000;
    let (mut all, mut piece) = (Vec::new(), vec![0u8; 64 * 1024]);
    unsafe {
        let source: IStream = CreateStreamOverRandomAccessStream(&r.OpenReadAsync()?.join()?)?;
        while all.len() < MOST {
            let mut got = 0;
            source.Read(piece.as_mut_ptr().cast(), piece.len() as u32, Some(&mut got)).ok()?;
            if got == 0 {
                break;
            }
            all.extend_from_slice(&piece[..got as usize]);
        }
    }
    Ok(all)
}

impl Watcher {
    fn pick(&mut self) -> Result<Option<Session>> {
        if self.manager.is_none() {
            self.manager = Some(Manager::RequestAsync()?.join()?);
        }
        let m = self.manager.as_ref().unwrap();
        let current = m.GetCurrentSession().ok();
        if let Some(c) = current.as_ref().filter(|c| playing(c)) {
            return Ok(Some(c.clone()));
        }
        Ok(m.GetSessions()?.into_iter().find(playing).or(current))
    }

    fn poll(&mut self, shared: &Shared) -> Result<()> {
        let Some(session) = self.pick()? else {
            lock(shared).commands.clear();
            if self.key.take().is_some() {
                self.timeline = None;
                let mut s = lock(shared);
                (s.song, s.cover, s.playing, s.from) = (Arc::default(), None, false, None);
                s.status = "Nothing is playing".into();
                s.source.clear();
                s.serial += 1;
            }
            return Ok(());
        };

        for c in std::mem::take(&mut lock(shared).commands) {
            _ = match c {
                Command::Previous => session.TrySkipPreviousAsync()?.join(),
                Command::Toggle => session.TryTogglePlayPauseAsync()?.join(),
                Command::Next => session.TrySkipNextAsync()?.join(),
            };
        }

        let t = session.GetTimelineProperties()?;
        let (pos, stamp, play) = (t.Position()?, t.LastUpdatedTime()?.UniversalTime, playing(&session));
        let seen = (pos.Duration, stamp, play);
        if self.timeline != Some(seen) {
            let before = self.timeline.replace(seen);
            self.round = 0;
            let mut s = lock(shared);
            s.pos = settle(before, seen, s.position(), now_ticks());
            s.since = Instant::now();
            s.playing = play;
        }

        self.round += 1;
        if self.round % 6 != 1 {
            return Ok(());
        }
        let m = session.TryGetMediaPropertiesAsync()?.join()?;
        let key = (m.Title()?.to_string(), m.Artist()?.to_string());
        if key.0.is_empty() {
            return Ok(());
        }
        lock(shared).source = session.SourceAppUserModelId().map(|id| player_name(&id.to_string())).unwrap_or_default();
        // Some players change the title first and the length a moment later.
        let duration = secs(t.EndTime()?) - secs(t.StartTime()?);
        let steady = (duration - std::mem::replace(&mut self.length, duration)).abs() < 0.5;
        let fresh = self.key.as_ref() != Some(&key);
        let wrong = !fresh && steady && self.relooks < 2 && (duration - lock(shared).song.duration).abs() > 1.5;
        let search = lock(shared).search.clone();
        let other = search != self.searched;
        if fresh || wrong || other {
            self.searched = search.clone();
            self.relooks = if fresh { 0 } else { self.relooks + wrong as u32 };
            let song = Song { title: key.0.clone(), artist: key.1.clone(), duration, lines: Vec::new() };
            self.key = Some(key);
            if fresh {
                self.cover_tries = 0;
            }
            let mut s = lock(shared);
            (s.song, s.from) = (Arc::new(song), None);
            if fresh {
                s.cover = None;
            }
            s.status = "Looking for lyrics".into();
            s.serial += 1;
            let (song, shared) = (s.song.clone(), shared.clone());
            thread::spawn(move || look_up(song, shared, search));
        }
        // Players often publish the cover a moment after the title.
        if self.cover_tries < 8 {
            self.cover_tries += 1;
            if let Ok(bytes) = m.Thumbnail().and_then(|r| read(&r))
                && !bytes.is_empty()
            {
                self.cover_tries = 8;
                let mut s = lock(shared);
                s.cover = Some(Arc::new(bytes));
                s.serial += 1;
            }
        }
        Ok(())
    }
}

fn look_up(song: Arc<Song>, shared: Shared, search: Search) {
    unsafe { _ = CoInitializeEx(None, COINIT_MULTITHREADED) };
    let mut found = Err(String::new());
    for wait in [0, 3, 10] {
        thread::sleep(Duration::from_secs(wait));
        if !Arc::ptr_eq(&lock(&shared).song, &song) {
            return; // skipped to another song
        }
        found = lyrics::find(&song.title, &song.artist, song.duration, &search);
        if found.is_ok() {
            break;
        }
    }
    let mut s = lock(&shared);
    if !Arc::ptr_eq(&s.song, &song) {
        return;
    }
    s.status = match &found {
        Ok(None) => "No synced lyrics for this song".into(),
        Ok(Some(f)) => format!("{} from {}{}", if f.exact { "Synced words" } else { "Synced lines" }, f.from.name(), match f.latin {
            Some(0) => ", in English letters",
            Some(_) => ", partly in English letters",
            None => "",
        }),
        Err(e) => format!("Lyrics lookup failed: {e}"),
    };
    if let Ok(Some(f)) = found {
        s.from = Some(f.from);
        s.song = Arc::new(Song { lines: f.lines, ..(*song).clone() });
    }
}

#[cfg(test)]
mod tests {
    use super::{player_name, settle};
    const S: i64 = 10_000_000;

    #[test]
    fn resuming_does_not_count_the_pause() {
        // Paused at 32 s for a minute, and the player has not yet reported afresh.
        assert_eq!(settle(Some((30 * S, 100 * S, false)), (30 * S, 100 * S, true), 32.0, 160 * S), 32.0);
        assert_eq!(settle(Some((30 * S, 100 * S, true)), (30 * S, 100 * S, false), 32.0, 102 * S), 32.0);
    }

    #[test]
    fn players_have_names() {
        for (id, name) in [
            ("SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify", "Spotify"), ("Spotify.exe", "Spotify"), ("chrome.exe", "Chrome"), ("MSEdge", "Microsoft Edge"),
            ("AppleInc.AppleMusicWin_nzyj5cx40ttqa!App", "AppleMusicWin"), ("308046B0AF4A39CB", ""), ("", ""),
        ] {
            assert_eq!(player_name(id), name);
        }
    }

    #[test]
    fn a_new_report_is_believed() {
        assert_eq!(settle(Some((30 * S, 100 * S, true)), (70 * S, 110 * S, true), 40.0, 111 * S), 71.0);
        assert_eq!(settle(None, (30 * S, 100 * S, false), 0.0, 160 * S), 30.0);
        assert_eq!(settle(None, (30 * S, 0, true), 0.0, 20_000 * S), 30.0);
    }
}
