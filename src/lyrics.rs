//! Finds synced lyrics, asking one source after another. Each is sent the title, artist and
//! length of the song, nothing else.

use crate::{
    latin,
    mine,
    song::{Line, agree, parse_lrc, word_timed},
};
use serde_json::Value;
use windows::{Foundation::Uri, Storage::Streams::DataReader, Web::Http::{Filters::{HttpBaseProtocolFilter, HttpCookieUsageBehavior}, HttpClient}, core::HSTRING};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Source {
    Mine,
    Lrclib,
    LrcRed,
    NetEase,
    Lrcmux,
}

impl Source {
    /// In the order they are asked, until the user changes it.
    pub const ALL: [Source; 5] = [Source::Mine, Source::Lrclib, Source::LrcRed, Source::NetEase, Source::Lrcmux];

    /// Its name in the settings file.
    pub fn key(self) -> &'static str {
        ["mine", "lrclib", "lrcred", "netease", "lrcmux"][self as usize]
    }

    pub fn name(self) -> &'static str {
        ["My lyrics", "LRCLIB", "lrc.red", "NetEase", "lrcmux"][self as usize]
    }

    pub fn about(self) -> &'static str {
        [
            "Your own .lrc file, or copied lyrics, for the song that is playing.",
            "A community database. Times whole lines.",
            "A large free catalogue. Times single words in many songs.",
            "A Chinese music service. Times whole lines.",
            "Searches Deezer, KuGou and YouTube Music. Times single words in many songs.",
        ][self as usize]
    }
}

/// What to search, and how.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Search {
    pub sources: Vec<Source>,
    /// Look for single words with times of their own first.
    pub words: bool,
    /// Write Japanese in English letters.
    pub latin: bool,
    /// Goes up when the user's own lyrics change, so that they are read again.
    pub round: u32,
}

#[derive(Debug, PartialEq)]
pub struct Found {
    pub lines: Vec<Line>,
    pub from: Source,
    /// Single words have real times, not guessed ones.
    pub exact: bool,
    /// Japanese was written in English letters, but for this many lines.
    pub latin: Option<usize>,
}

/// Drops "(feat. X)", "- Remastered 2011" and the like, which the database rarely has.
pub fn clean(title: &str) -> String {
    const NOISE: [&str; 9] = ["feat", "ft.", "with ", "remaster", "official", "lyric", "video", "audio", "version"];
    let noisy = |s: &str| {
        let s = s.to_lowercase();
        NOISE.iter().any(|n| s.contains(n))
    };
    let mut out = title.to_owned();
    for (open, close) in [('(', ')'), ('[', ']')] {
        let mut from = 0;
        while let Some(a) = out[from..].find(open).map(|i| i + from) {
            let Some(b) = out[a..].find(close).map(|i| i + a) else { break };
            if noisy(&out[a..b]) {
                out.replace_range(a..=b, "");
                from = a;
            } else {
                from = b;
            }
        }
    }
    if let Some(i) = out.find(" - ").filter(|&i| noisy(&out[i..])) {
        out.truncate(i);
    }
    let out = out.split_whitespace().collect::<Vec<_>>().join(" ");
    if out.is_empty() { title.to_owned() } else { out }
}

fn enc(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// `Ok(None)` means the server answered that it has no such song.
fn text(url: &str) -> Result<Option<String>, String> {
    let get = || -> windows::core::Result<(i32, String)> {
        // No cookies: they would follow the user around, and NetEase answers nonsense to those that have one.
        let plain = HttpBaseProtocolFilter::new()?;
        plain.SetCookieUsageBehavior(HttpCookieUsageBehavior::NoCookies)?;
        let http = HttpClient::Create(&plain)?;
        http.DefaultRequestHeaders()?.UserAgent()?.TryParseAdd(&HSTRING::from("Lyrical/0.1 (desktop lyrics app)"))?;
        let uri = Uri::CreateUri(&HSTRING::from(url))?;
        let r = http.GetAsync(&uri)?.join()?;
        // Read as bytes: a wrong or missing charset would spoil the letters.
        let body = r.Content()?.ReadAsBufferAsync()?.join()?;
        let mut bytes = vec![0; body.Length()? as usize];
        DataReader::FromBuffer(&body)?.ReadBytes(&mut bytes)?;
        Ok((r.StatusCode()?.0, String::from_utf8_lossy(&bytes).into_owned()))
    };
    match get().map_err(|e| e.message())? {
        (404, _) => Ok(None),
        (200, body) => Ok(Some(body)),
        (code, _) => Err(format!("{} answered {code}", url.split('/').nth(2).unwrap_or_default())),
    }
}

fn fetch(url: &str) -> Result<Option<Value>, String> {
    text(url)?.map(|body| serde_json::from_str(&body).map_err(|e| e.to_string())).transpose()
}

fn synced(v: &Value) -> Option<&str> {
    v["syncedLyrics"].as_str().filter(|s| !s.is_empty())
}

/// The result whose recording is nearest in length, if any is near enough to stay in time.
fn nearest(list: &Value, duration: f64) -> Option<&str> {
    list.as_array()?
        .iter()
        .filter_map(|v| {
            let off = if duration > 0.0 { (v["duration"].as_f64()? - duration).abs() } else { 0.0 };
            synced(v).filter(|_| off < 6.0).map(|s| (off, s))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|x| x.1)
}

/// Whole versions of the same recording, as far as their lengths tell.
fn versions(list: &Value, duration: f64) -> Vec<&str> {
    let close = |v: &&Value| duration > 0.0 && v["duration"].as_f64().is_some_and(|d| (d - duration).abs() < 2.5);
    list.as_array().into_iter().flatten().filter(close).filter_map(synced).take(20).collect()
}

/// Whether two names are the same, or one is a longer form of the other.
fn alike(a: &str, b: &str) -> bool {
    let plain = |s: &str| s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect::<String>();
    let (a, b) = (plain(a), plain(b));
    !a.is_empty() && !b.is_empty() && (a.contains(&b) || b.contains(&a))
}

struct Wanted<'a> {
    title: &'a str,
    artist: &'a str,
    duration: f64,
}

impl Wanted<'_> {
    /// How far a recording's length is from ours. `None` if it is another song, or too far off to stay in time.
    fn off(&self, title: &str, artist: &str, duration: f64) -> Option<f64> {
        let off = if self.duration > 0.0 { (duration - self.duration).abs() } else { 0.0 };
        (off < 3.0 && alike(&clean(title), &clean(self.title)) && (self.artist.is_empty() || alike(artist, self.artist))).then_some(off)
    }
}

fn lrclib(w: &Wanted) -> Result<Option<String>, String> {
    const AT: &str = "https://lrclib.net/api";
    let q = format!("track_name={}&artist_name={}", enc(&clean(w.title)), enc(w.artist));
    let mut exact = None;
    if !w.artist.is_empty() {
        let len = if (1.0..=3600.0).contains(&w.duration) { format!("&duration={}", w.duration.round()) } else { String::new() };
        exact = fetch(&format!("{AT}/get?{q}{len}"))?.as_ref().and_then(synced).map(str::to_owned);
        std::thread::sleep(std::time::Duration::from_millis(300));
    }
    let list = match fetch(&format!("{AT}/search?{q}")) {
        Err(e) if exact.is_none() => return Err(e),
        found => found.ok().flatten().unwrap_or_default(),
    };
    let best = exact.as_deref().or_else(|| nearest(&list, w.duration));
    Ok(best.map(|s| if word_timed(s) { s.to_owned() } else { agree(s, &versions(&list, w.duration)) }))
}

fn lrc_red(w: &Wanted) -> Result<Option<String>, String> {
    let q = enc(&format!("{} {}", clean(w.title), w.artist));
    let Some(found) = fetch(&format!("https://lrc.red/search.json?q={q}"))? else { return Ok(None) };
    // Those marked `byModel` were written down by a machine, so they come last.
    let mut hits: Vec<(bool, f64, &str)> = found["hits"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|h| Some((h["byModel"] == true, w.off(h["title"].as_str()?, h["artist"].as_str()?, h["duration"].as_f64()?)?, h["isrc"].as_str()?)))
        .collect();
    hits.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let mut line = None;
    for (.., isrc) in hits.into_iter().take(3) {
        // Not there when the lyrics have no times.
        if let Some(lrc) = text(&format!("https://lrc.red/s/{}.lrc", enc(isrc)))? {
            if word_timed(&lrc) {
                return Ok(Some(lrc));
            }
            line.get_or_insert(lrc);
        }
    }
    Ok(line)
}

const NETEASE: &str = "https://music.163.com/api";

/// An answer from NetEase. Asked too often, it refuses with a code inside a normal page.
fn netease_says(what: &str) -> Result<Value, String> {
    let v = fetch(&format!("{NETEASE}/{what}"))?.unwrap_or_default();
    match v["code"].as_i64() {
        Some(200) | None => Ok(v),
        Some(code) => Err(format!("NetEase answered {code}")),
    }
}

fn netease_songs(w: &Wanted) -> Result<Vec<Value>, String> {
    let q = enc(&format!("{} {}", clean(w.title), w.artist));
    Ok(netease_says(&format!("search/get?type=1&limit=10&s={q}"))?["result"]["songs"].as_array().cloned().unwrap_or_default())
}

fn netease(w: &Wanted) -> Result<Option<String>, String> {
    let songs = netease_songs(w)?;
    let best = songs
        .iter()
        .filter_map(|s| {
            let by = s["artists"].as_array()?.iter().filter_map(|a| a["name"].as_str()).collect::<Vec<_>>().join(" ");
            Some((w.off(s["name"].as_str()?, &by, s["duration"].as_f64()? / 1000.0)?, s["id"].as_i64()?))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0));
    let Some((_, id)) = best else { return Ok(None) };
    Ok(netease_says(&format!("song/lyric?id={id}&lv=1"))?["lrc"]["lyric"].as_str().map(no_credits))
}

/// Writes the Japanese lines in English letters, and says how many are left.
fn to_latin(lines: &mut Vec<Line>, w: &Wanted) -> usize {
    // Names are often spelled another way there, and lengths differ, so the words decide which song it is.
    let patient = |ask: &dyn Fn() -> Result<Vec<Value>, String>| {
        ask().or_else(|_| {
            std::thread::sleep(std::time::Duration::from_millis(1500));
            ask()
        })
    };
    let (mut best, mut left) = (None, usize::MAX);
    for song in patient(&|| netease_songs(w)).unwrap_or_default().iter().take(4) {
        let Some(id) = song["id"].as_i64() else { continue };
        let got = patient(&|| Ok(vec![netease_says(&format!("song/lyric?id={id}&lv=1&rv=1"))?])).unwrap_or_default();
        let Some(v) = got.first() else { continue };
        let pairs = pair(v["lrc"]["lyric"].as_str().unwrap_or_default(), v["romalrc"]["lyric"].as_str().unwrap_or_default());
        if pairs.is_empty() {
            continue;
        }
        let mut new = lines.clone();
        let n = latin::turn(&mut new, &pairs);
        if n < left {
            (best, left) = (Some(new), n);
        }
        // Most lines were found, so this is the song.
        if n * 4 < lines.len() {
            break;
        }
    }
    match best {
        Some(new) => *lines = new,
        None => left = latin::turn(lines, &[]),
    }
    left
}

/// Puts the rows of two files together that have the same stamp.
fn pair(lrc: &str, said: &str) -> Vec<(String, String)> {
    let rows = |s: &str| s.lines().filter_map(|l| l.rsplit_once(']')).map(|(t, w)| (t.to_owned(), w.trim().to_owned())).filter(|r| !r.1.is_empty()).collect::<Vec<_>>();
    let said: std::collections::HashMap<String, String> = rows(said).into_iter().collect();
    rows(lrc).into_iter().filter_map(|(t, w)| Some((w, said.get(&t)?.clone()))).collect()
}

/// NetEase puts who wrote the song above the words, as if it were sung.
fn no_credits(lrc: &str) -> String {
    const CREDITS: [&str; 7] = ["作词", "作詞", "作曲", "编曲", "編曲", "制作", "製作"];
    lrc.lines().filter(|l| !l.rsplit(']').next().is_some_and(|t| CREDITS.iter().any(|c| t.trim_start().starts_with(c)))).map(|l| format!("{l}\n")).collect()
}

fn lrcmux(w: &Wanted) -> Result<Option<String>, String> {
    let len = if w.duration > 0.0 { format!("&duration={}", w.duration.round()) } else { String::new() };
    let v = fetch(&format!("https://api.lrcmux.dev/get?title={}&artist={}{len}", enc(&clean(w.title)), enc(w.artist)))?.unwrap_or_default();
    let t = &v["track"];
    let ours = w.off(t["title"].as_str().unwrap_or_default(), t["artist"].as_str().unwrap_or_default(), t["duration"].as_f64().unwrap_or(w.duration));
    Ok(ours.and_then(|_| from_mux(&v)))
}

/// Writes lrcmux's answer as LRC, with a time before every word if it has them.
fn from_mux(v: &Value) -> Option<String> {
    let time = |ms: &Value| ms.as_i64().filter(|t| *t >= 0).map(|t| format!("{:02}:{:02}.{:03}", t / 60_000, t / 1000 % 60, t % 1000));
    let rows: String = v["lines"]
        .as_array()?
        .iter()
        .filter_map(|l| {
            let words: String = l["words"].as_array().into_iter().flatten().filter_map(|w| Some(format!("<{}>{}", time(&w["start"])?, w["text"].as_str()?))).collect();
            let text = if words.is_empty() { l["text"].as_str()? } else { &words };
            Some(format!("[{}]{text}\n", time(&l["start"])?))
        })
        .collect();
    (!rows.is_empty()).then_some(rows)
}

/// Blocks on the network: call it from its own thread. `Ok(None)` means no source has the song.
///
/// The first source that has the song wins. For single words, the first that has times for them
/// does, and the others are only used if there is none.
pub fn find(title: &str, artist: &str, duration: f64, how: &Search) -> Result<Option<Found>, String> {
    let w = Wanted { title, artist, duration };
    let mut found = search(&w, how)?;
    if let Some(f) = found.as_mut().filter(|f| how.latin && latin::japanese(&f.lines)) {
        f.latin = Some(to_latin(&mut f.lines, &w));
    }
    Ok(found)
}

fn search(w: &Wanted, how: &Search) -> Result<Option<Found>, String> {
    let &Wanted { title, artist, duration } = w;
    let (mut spare, mut wrong) = (None, None);
    for &from in &how.sources {
        let got = match from {
            Source::Mine => Ok(mine::load(title, artist)),
            Source::Lrclib => lrclib(w),
            Source::LrcRed => lrc_red(w),
            Source::NetEase => netease(w),
            Source::Lrcmux => lrcmux(w),
        };
        match got {
            Ok(Some(lrc)) => {
                let (lines, exact) = (parse_lrc(&lrc, duration), word_timed(&lrc));
                if lines.iter().all(|l| l.words.is_empty()) {
                    continue;
                }
                let found = Found { lines, from, exact, latin: None };
                // The user's own always win.
                if exact || !how.words || from == Source::Mine {
                    return Ok(Some(found));
                }
                spare.get_or_insert(found);
            }
            Ok(None) => {}
            Err(e) => wrong = Some(e),
        }
    }
    match (spare, wrong) {
        (None, Some(e)) => Err(e),
        (spare, _) => Ok(spare),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleans_titles() {
        assert_eq!(clean("Sample (feat. Someone) [Official Video]"), "Sample");
        assert_eq!(clean("Sample - Remastered 2011"), "Sample");
        assert_eq!(clean("Sample (Part Two)"), "Sample (Part Two)");
        assert_eq!(clean("(Official Audio)"), "(Official Audio)");
    }

    #[test]
    fn encodes_queries() {
        assert_eq!(enc("a b&é"), "a%20b%26%C3%A9");
    }

    #[test]
    fn other_songs_are_turned_away() {
        let w = Wanted { title: "Sample (feat. Someone)", artist: "The Nobodies", duration: 180.0 };
        assert_eq!(w.off("Sample", "Nobodies", 181.0), Some(1.0));
        assert_eq!(w.off("Sample", "The Nobodies", 190.0), None);
        assert_eq!(w.off("Example", "The Nobodies", 180.0), None);
        assert_eq!(w.off("Sample", "Others", 180.0), None);
        assert_eq!(w.off("Sample", "", 180.0), None);
    }

    #[test]
    fn reads_lrcmux() {
        let v = serde_json::json!({"lines": [
            {"text": "two words", "start": 61500, "words": [{"text": "two ", "start": 61500}, {"text": "words", "start": 62250}]},
            {"text": "", "start": null, "words": null},
            {"text": "a line", "start": 65000, "words": null}]});
        assert_eq!(from_mux(&v).unwrap(), "[01:01.500]<01:01.500>two <01:02.250>words\n[01:05.000]a line\n");
        assert_eq!(from_mux(&Value::Null), None);
    }

    #[test]
    fn rows_pair_by_stamp() {
        assert_eq!(pair("[00:01.00]a\n[00:02.00]b\n[00:03.00]", "[00:02.00]x y\n[00:03.00]z"), [("b".to_owned(), "x y".to_owned())]);
    }

    #[test]
    fn credits_are_not_sung() {
        assert_eq!(no_credits("[00:00.00] 作词 : Nobody\n[00:01.00]sample"), "[00:01.00]sample\n");
    }

    #[test]
    fn sources_have_a_place_each() {
        assert!(Source::ALL.iter().enumerate().all(|(i, s)| *s as usize == i));
    }

    #[test]
    fn picks_the_nearest_recording() {
        let v = serde_json::json!([
            {"duration": 200.0, "syncedLyrics": "far"},
            {"duration": 181.0, "syncedLyrics": "near"},
            {"duration": 180.0, "syncedLyrics": null}]);
        assert_eq!(nearest(&v, 180.0), Some("near"));
        assert_eq!(nearest(&v, 90.0), None);
    }
}
