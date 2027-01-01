//! The song being shown, its timed lines, and the LRC parser.

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Line {
    pub start: f64,
    pub end: f64,
    pub words: Vec<String>,
    /// The moment each word is sung, estimated unless the source gave it.
    pub at: Vec<f64>,
}

impl Line {
    pub fn new(start: f64, end: f64, text: &str) -> Self {
        Self::paced(start, end, text, 0.085)
    }

    /// `pace` is how long one letter takes to sing, in seconds.
    fn paced(start: f64, end: f64, text: &str, pace: f64) -> Self {
        let words: Vec<String> = text.split_whitespace().map(str::to_owned).collect();
        // The database times whole lines only, so spread the words by their length.
        let weight = |w: &String| w.chars().count() as f64 + 2.0;
        let total: f64 = words.iter().map(weight).sum();
        let (gap, need) = (end - start, total * pace);
        // With time to spare the words are held longer, but there is also a rest.
        let span = (need + (gap - need).clamp(0.0, need) * 0.35).min(gap * 0.92).max(0.0);
        let mut done = 0.0;
        let at = words
            .iter()
            .map(|w| {
                let t = start + span * done / total.max(1.0);
                done += weight(w);
                t
            })
            .collect();
        Line { start, end, words, at }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Song {
    pub title: String,
    pub artist: String,
    pub duration: f64,
    pub lines: Vec<Line>,
}

impl Song {
    /// The line at `pos` and the one after it. `None` for the first means nothing
    /// is being sung, and the title should be shown instead.
    pub fn at(&self, pos: f64) -> (Option<&Line>, Option<&Line>) {
        let next = self.lines.partition_point(|l| l.start <= pos);
        let now = next.checked_sub(1).map(|i| &self.lines[i]).filter(|l| !l.words.is_empty());
        (now, self.lines.get(next))
    }

    /// The same song with each line coming in at once, on the time that is known, in a quick
    /// sweep. The times of single words are only guesses. `pace` is seconds for a letter.
    pub fn by_line(&self, pace: f64) -> Song {
        let mut song = self.clone();
        for l in &mut song.lines {
            let long = ((l.end - l.start) * 0.6).max(0.0);
            let total: usize = l.words.iter().map(|w| w.chars().count() + 1).sum();
            let pace = pace.min(long / total.max(1) as f64);
            let mut done = 0;
            for (at, word) in l.at.iter_mut().zip(&l.words) {
                *at = l.start + done as f64 * pace;
                done += word.chars().count() + 1;
            }
        }
        song
    }

    /// Made-up lines, for checking the scenes without a player.
    pub fn demo() -> Self {
        let text = [
            "This is a sample line for testing the wallpaper",
            "Every word lights up when its moment arrives",
            "Short lines work too",
            "Colours come from the album cover you are playing",
        ];
        Song {
            title: "Sample Track".into(),
            artist: "Lyrical".into(),
            duration: 24.0,
            lines: text.iter().enumerate().map(|(i, t)| Line::new(i as f64 * 6.0, i as f64 * 6.0 + 6.0, t)).collect(),
        }
    }
}

fn same(a: &str, b: &str) -> bool {
    let plain = |s: &str| s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect::<String>();
    plain(a) == plain(b)
}

/// People time these files by hand, so each is early here and late there. Moves every
/// line of `lrc` to the middle of what all the versions say, and writes it out again.
pub fn agree(lrc: &str, others: &[&str]) -> String {
    let rows = |lrc: &str| parse_lrc(lrc, 0.0).into_iter().map(|l| (l.start, l.words.join(" "))).collect::<Vec<_>>();
    let ours = rows(lrc);
    let mut votes: Vec<Vec<(f64, String)>> = vec![ours.clone()];
    for o in others {
        let o = rows(o);
        // Copies of one file have one vote.
        if !votes.iter().any(|v| v.len() == o.len() && v.iter().zip(&o).all(|(a, b)| (a.0 - b.0).abs() < 0.02)) {
            votes.push(o);
        }
    }
    let mut last = 0.0;
    ours.iter()
        .map(|(start, text)| {
            let mut at: Vec<f64> = votes
                .iter()
                .filter_map(|v| {
                    let near = v.iter().filter(|r| (r.0 - start).abs() < 1.5 && same(&r.1, text));
                    near.map(|r| r.0).min_by(|a, b| (a - start).abs().total_cmp(&(b - start).abs()))
                })
                .collect();
            at.sort_by(f64::total_cmp);
            let n = at.len();
            last = ((at[(n - 1) / 2] + at[n / 2]) / 2.0f64).max(last);
            format!("[{:02}:{:06.3}] {text}\n", (last / 60.0) as u32, last % 60.0)
        })
        .collect()
}

fn stamp(tag: &str) -> Option<f64> {
    let (m, s) = tag.split_once(':')?;
    let (m, s): (u32, f64) = (m.trim().parse().ok()?, s.trim().parse().ok()?);
    (s.is_finite() && s >= 0.0).then_some(m as f64 * 60.0 + s)
}

/// Splits a row into the times at its front and the words after them, one letter at a time.
fn split_row(row: &str) -> (Vec<f64>, &str) {
    let (mut times, mut opened, mut words) = (Vec::new(), None, 0);
    for (i, c) in row.char_indices() {
        match (c, opened) {
            ('[', None) => opened = Some(i + 1),
            (']', Some(from)) => {
                times.extend(stamp(&row[from..i]));
                (opened, words) = (None, i + 1);
            }
            (c, None) if !c.is_whitespace() => break,
            _ => {}
        }
    }
    (times, row[words..].trim())
}

/// Takes the `<mm:ss.xx>` stamps out of a row's text. Gives the plain text, and the time of
/// each word if the row has any. A stamp inside a word does not split it.
fn split_words(text: &str) -> (String, Option<Vec<f64>>) {
    let (mut plain, mut times, mut now, mut inside) = (String::new(), Vec::new(), None, false);
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        if c == '<'
            && let Some(end) = rest.find('>')
            && let Some(t) = stamp(&rest[1..end])
        {
            now = Some(t);
            rest = &rest[end + 1..];
            continue;
        }
        if !c.is_whitespace() && !inside {
            times.push(now);
        }
        inside = !c.is_whitespace();
        plain.push(c);
        rest = &rest[c.len_utf8()..];
    }
    let times = times.into_iter().collect::<Option<Vec<f64>>>().filter(|t| !t.is_empty());
    (plain, times)
}

/// Whether most rows say when each word is sung.
pub fn word_timed(lrc: &str) -> bool {
    let rows: Vec<bool> = lrc.lines().map(|r| split_words(split_row(r).1)).filter(|r| !r.0.trim().is_empty()).map(|r| r.1.is_some()).collect();
    let timed = rows.iter().filter(|t| **t).count();
    timed > 0 && timed * 2 > rows.len()
}

/// Reads `[mm:ss.xx] text` rows. A row may carry several stamps, and
/// each word a `<mm:ss.xx>` of its own.
pub fn parse_lrc(lrc: &str, duration: f64) -> Vec<Line> {
    let mut rows: Vec<(f64, String, Option<Vec<f64>>)> = lrc
        .lines()
        .map(split_row)
        .flat_map(|(times, words)| {
            let (plain, at) = split_words(words);
            times.into_iter().map(move |t| (t, plain.clone(), at.clone()))
        })
        .collect();
    rows.sort_by(|a, b| a.0.total_cmp(&b.0));
    // Lines that follow each other closely show how fast this singer sings.
    let mut paces: Vec<f64> = rows
        .windows(2)
        .filter(|r| r[0].1.split_whitespace().count() > 2)
        .map(|r| (r[1].0 - r[0].0) / r[0].1.split_whitespace().map(|w| w.chars().count() as f64 + 2.0).sum::<f64>())
        .collect();
    paces.sort_by(f64::total_cmp);
    let pace = paces.get(paces.len() * 35 / 100).map_or(0.085, |p| p.clamp(0.045, 0.16));
    (0..rows.len())
        .map(|i| {
            let end = rows.get(i + 1).map_or(duration.max(rows[i].0 + 5.0), |r| r.0);
            let (start, text, at) = &rows[i];
            let mut line = Line::paced(*start, end, text, pace);
            // Times that belong to another place in the song are no use here.
            if let Some(at) = at.as_ref().filter(|at| at.len() == line.at.len() && at[0] > start - 1.0 && at[0] < end) {
                let mut last = *start;
                line.at = at
                    .iter()
                    .map(|t| {
                        last = t.max(last);
                        last
                    })
                    .collect();
            }
            line
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_repeated_stamps_in_order() {
        let l = parse_lrc("[ar:Nobody]\n[00:10.50][00:02.00] sample words\n[00:05.00]\n", 20.0);
        assert_eq!(l.iter().map(|l| l.start).collect::<Vec<_>>(), [2.0, 5.0, 10.5]);
        assert_eq!(l[0].words, ["sample", "words"]);
        assert_eq!((l[0].end, l[2].end), (5.0, 20.0));
    }

    #[test]
    fn rows_split_into_times_and_words() {
        assert_eq!(split_row(" [00:01.00] [01:02.50] sample [live] words "), (vec![1.0, 62.5], "sample [live] words"));
        assert_eq!(split_row("[ti:Sample]"), (vec![], ""));
        assert_eq!(split_row("no times"), (vec![], "no times"));
        assert_eq!(split_row("[00:03.00"), (vec![], "[00:03.00"));
    }

    #[test]
    fn words_keep_their_own_times() {
        let lrc = "[00:01.00]<00:01.00>one <00:01.50>t<00:01.70>wo <00:03.00>three <00:03.50>\n[00:05.00]plain row here";
        let l = parse_lrc(lrc, 9.0);
        assert_eq!((l[0].words.clone(), l[0].at.clone()), (vec!["one".into(), "two".into(), "three".into()], vec![1.0, 1.5, 3.0]));
        assert_eq!((l[1].words.len(), l[1].at[0]), (3, 5.0));
        // Never backwards, never from elsewhere in the song, and a plain < stays.
        assert_eq!(parse_lrc("[00:02.00]<00:02.00>a <00:01.00>b", 9.0)[0].at, [2.0, 2.0]);
        assert!(parse_lrc("[00:02.00]<00:40.00>a <00:41.00>b", 9.0)[0].at[1] < 9.0);
        assert_eq!(parse_lrc("[00:02.00]a < b <3", 9.0)[0].words, ["a", "<", "b", "<3"]);
    }

    #[test]
    fn knows_word_times_from_line_times() {
        assert!(word_timed("[00:01.00]<00:01.00>one <00:02.00>two\n[00:03.00]"));
        assert!(!word_timed("[00:01.00]one two\n[00:03.00]three") && !word_timed(""));
    }

    #[test]
    fn whole_lines_come_in_on_time() {
        let s = Song::demo().by_line(0.008);
        assert!(s.lines.iter().all(|l| l.at[0] == l.start && l.at.iter().all(|a| a - l.start < 0.5)));
        let quick = Song { lines: vec![Line::new(1.0, 1.5, "a rather long line in very little time")], ..Default::default() }.by_line(0.025);
        assert!(*quick.lines[0].at.last().unwrap() < 1.3);
    }

    #[test]
    fn versions_agree_on_the_middle() {
        let a = "[00:10.00] sample one\n[00:15.00]\n[00:21.00] sample two";
        let b = "[00:10.40] Sample, one\n[00:20.40] sample two";
        let c = "[00:10.60] sample one\n[00:20.60] sample two";
        let l = parse_lrc(&agree(a, &[b, b, c]), 30.0);
        assert_eq!(l.iter().map(|l| l.start).collect::<Vec<_>>(), [10.4, 15.0, 20.6]);
        assert_eq!(l[0].words, ["sample", "one"]);
    }

    #[test]
    fn slow_songs_light_words_slowly() {
        let song = |step: usize| (0..8).map(|i| format!("[00:{:02}.00] some sample words here\n", i * step)).collect::<String>();
        let long = |step| { let l = parse_lrc(&song(step), 60.0); l[2].at[3] - l[2].at[0] };
        assert!(long(4) > long(2) * 1.5);
    }

    #[test]
    fn gaps_show_no_line() {
        let s = Song { lines: parse_lrc("[00:02.00]one\n[00:05.00]\n[00:09.00]two", 12.0), ..Default::default() };
        assert!(s.at(0.0).0.is_none());
        assert_eq!(s.at(3.0).0.unwrap().words, ["one"]);
        assert!(s.at(6.0).0.is_none());
        assert_eq!(s.at(6.0).1.unwrap().words, ["two"]);
        assert!(s.at(11.0).1.is_none());
    }

    #[test]
    fn words_stay_inside_their_line() {
        let l = Line::new(4.0, 6.0, "a few sample words here");
        assert_eq!(l.at[0], 4.0);
        assert!(l.at.windows(2).all(|w| w[0] < w[1]) && *l.at.last().unwrap() < 6.0);
    }
}
