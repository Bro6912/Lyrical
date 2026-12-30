//! Follows whatever player Windows' own media controls show, on a thread of its own.

use crate::{lyrics, song::Song};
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
    Storage::Streams::{DataReader, IRandomAccessStreamReference},
    Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx},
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

pub fn start() -> Shared {
    let shared = Arc::new(Mutex::new(State {
        commands: Vec::new(),
        song: Arc::default(),
        cover: None,
        serial: 0,
        playing: false,
        status: "Nothing is playing".into(),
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
}

fn playing(s: &Session) -> bool {
    s.GetPlaybackInfo().and_then(|i| i.PlaybackStatus()).is_ok_and(|s| s == Status::Playing)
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

fn read(r: &IRandomAccessStreamReference) -> Result<Vec<u8>> {
    let stream = r.OpenReadAsync()?.join()?;
    let size = stream.Size()?.min(20_000_000) as u32;
    let reader = DataReader::CreateDataReader(&stream)?;
    let got = reader.LoadAsync(size)?.join()?;
    let mut bytes = vec![0; got as usize];
    reader.ReadBytes(&mut bytes)?;
    Ok(bytes)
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
                (s.song, s.cover, s.playing) = (Arc::default(), None, false);
                s.status = "Nothing is playing".into();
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
        // Some players change the title first and the length a moment later.
        let duration = secs(t.EndTime()?) - secs(t.StartTime()?);
        let steady = (duration - std::mem::replace(&mut self.length, duration)).abs() < 0.5;
        let fresh = self.key.as_ref() != Some(&key);
        let wrong = !fresh && steady && self.relooks < 2 && (duration - lock(shared).song.duration).abs() > 1.5;
        if fresh || wrong {
            self.relooks = if fresh { 0 } else { self.relooks + 1 };
            let song = Song { title: key.0.clone(), artist: key.1.clone(), duration, lines: Vec::new() };
            self.key = Some(key);
            if fresh {
                self.cover_tries = 0;
            }
            let mut s = lock(shared);
            s.song = Arc::new(song);
            if fresh {
                s.cover = None;
            }
            s.status = "Looking for lyrics".into();
            s.serial += 1;
            let (song, shared) = (s.song.clone(), shared.clone());
            thread::spawn(move || look_up(song, shared));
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

fn look_up(song: Arc<Song>, shared: Shared) {
    unsafe { _ = CoInitializeEx(None, COINIT_MULTITHREADED) };
    let mut found = Err(String::new());
    for wait in [0, 3, 10] {
        thread::sleep(Duration::from_secs(wait));
        if !Arc::ptr_eq(&lock(&shared).song, &song) {
            return; // skipped to another song
        }
        found = lyrics::find(&song.title, &song.artist, song.duration);
        if found.is_ok() {
            break;
        }
    }
    let mut s = lock(&shared);
    if !Arc::ptr_eq(&s.song, &song) {
        return;
    }
    s.status = match &found {
        Ok(l) if l.is_empty() => "No synced lyrics for this song".into(),
        Ok(_) => "Lyrics synced".into(),
        Err(e) => format!("Lyrics lookup failed: {e}"),
    };
    if let Ok(lines) = found {
        s.song = Arc::new(Song { lines, ..(*song).clone() });
    }
}

#[cfg(test)]
mod tests {
    use super::settle;
    const S: i64 = 10_000_000;

    #[test]
    fn resuming_does_not_count_the_pause() {
        // Paused at 32 s for a minute, and the player has not yet reported afresh.
        assert_eq!(settle(Some((30 * S, 100 * S, false)), (30 * S, 100 * S, true), 32.0, 160 * S), 32.0);
        assert_eq!(settle(Some((30 * S, 100 * S, true)), (30 * S, 100 * S, false), 32.0, 102 * S), 32.0);
    }

    #[test]
    fn a_new_report_is_believed() {
        assert_eq!(settle(Some((30 * S, 100 * S, true)), (70 * S, 110 * S, true), 40.0, 111 * S), 71.0);
        assert_eq!(settle(None, (30 * S, 100 * S, false), 0.0, 160 * S), 30.0);
        assert_eq!(settle(None, (30 * S, 0, true), 0.0, 20_000 * S), 30.0);
    }
}
