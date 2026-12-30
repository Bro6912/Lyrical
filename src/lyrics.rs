//! Finds synced lyrics on lrclib.net. Sends the title, artist and length, nothing else.

use crate::song::{Line, agree, parse_lrc};
use serde_json::Value;
use windows::{Foundation::Uri, Web::Http::HttpClient, core::HSTRING};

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
fn fetch(path: &str) -> Result<Option<Value>, String> {
    let get = || -> windows::core::Result<(i32, String)> {
        let http = HttpClient::new()?;
        http.DefaultRequestHeaders()?.UserAgent()?.TryParseAdd(&HSTRING::from("Lyrical/0.1"))?;
        let uri = Uri::CreateUri(&HSTRING::from(format!("https://lrclib.net{path}")))?;
        let r = http.GetAsync(&uri)?.join()?;
        Ok((r.StatusCode()?.0, r.Content()?.ReadAsStringAsync()?.join()?.to_string()))
    };
    match get().map_err(|e| e.message())? {
        (404, _) => Ok(None),
        (200, body) => serde_json::from_str(&body).map(Some).map_err(|e| e.to_string()),
        (code, _) => Err(format!("lrclib.net answered {code}")),
    }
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

/// Blocks on the network: call it from its own thread. An empty list means none exist.
pub fn find(title: &str, artist: &str, duration: f64) -> Result<Vec<Line>, String> {
    let q = format!("track_name={}&artist_name={}", enc(&clean(title)), enc(artist));
    let mut exact = None;
    if !artist.is_empty() {
        let len = if (1.0..=3600.0).contains(&duration) { format!("&duration={}", duration.round()) } else { String::new() };
        exact = fetch(&format!("/api/get?{q}{len}"))?.as_ref().and_then(synced).map(str::to_owned);
        std::thread::sleep(std::time::Duration::from_millis(300));
    }
    let list = match fetch(&format!("/api/search?{q}")) {
        Err(e) if exact.is_none() => return Err(e),
        found => found.ok().flatten().unwrap_or_default(),
    };
    let best = exact.as_deref().or_else(|| nearest(&list, duration));
    Ok(best.map(|s| parse_lrc(&agree(s, &versions(&list, duration)), duration)).unwrap_or_default())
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
    fn picks_the_nearest_recording() {
        let v = serde_json::json!([
            {"duration": 200.0, "syncedLyrics": "far"},
            {"duration": 181.0, "syncedLyrics": "near"},
            {"duration": 180.0, "syncedLyrics": null}]);
        assert_eq!(nearest(&v, 180.0), Some("near"));
        assert_eq!(nearest(&v, 90.0), None);
    }
}
