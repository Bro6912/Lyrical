//! Writes Japanese lyrics in English letters, for those who cannot read Japanese.
//!
//! Kana always sound the same, so they are spelled out here. How a kanji is read depends on the
//! words around it, so that comes from outside: a spelled-out version of the song, or Windows.
//! Those give loose syllables, which are laid along the Japanese text to find the words.

use crate::song::Line;
use windows::{Globalization::JapanesePhoneticAnalyzer, core::HSTRING};

const PLAIN: &str = "あa いi うu えe おo かka きki くku けke こko さsa しshi すsu せse そso たta ちchi つtsu てte とto なna にni ぬnu ねne のno \
    はha ひhi ふfu へhe ほho まma みmi むmu めme もmo やya ゆyu よyo らra りri るru れre ろro わwa ゐi ゑe をo んn がga ぎgi ぐgu げge ごgo \
    ざza じji ずzu ぜze ぞzo だda ぢji づzu でde どdo ばba びbi ぶbu べbe ぼbo ぱpa ぴpi ぷpu ぺpe ぽpo ゔvu ぁa ぃi ぅu ぇe ぉo ゃya ゅyu ょyo ゎwa ゕka ゖke";

/// Common words that are written in kana, which has no spaces to show where they end.
const WORDS: &str = "は が を に の も と で へ や か ね よ な ぞ ぜ さ わ から まで より だけ ほど など しか でも けど けれど のに ので なら たら という \
    として には では とは にも ても とも へと だ です ます でした だった だろう でしょう でしょ じゃ じゃない ない なかった なく なくて ある あった あって いる いた \
    いて いない する した して しよう してる してた しない しても される なる なった なって なれ なれる なり これ それ あれ どれ この その あの どの ここ そこ あそこ \
    どこ こんな そんな あんな どんな こんなに そんなに あんなに どんなに こう そう ああ どう こと もの とき ため よう ように ような まま もう まだ また ただ ずっと \
    きっと もっと ちょっと やっと そっと ぎゅっと はっきり さよなら ありがとう ごめん ごめんね あなた きみ ぼく わたし おれ だれ なに なんて なんで なぜ いつ いつか \
    いつも いま みたい みたいな みたいに だから それでも そして しかし けれども ほら ねえ さあ いい よかった ください くれた くれる くれて くれない ほしい たい たくて \
    たかった ん んだ んです んでしょ んでしょう んだろう らしい すぎる すぎて きた きて くる いく いこう いって いった ゆく みる みて みた しまう しまった ちゃう ちゃった \
    ばかり くらい ぐらい すべて どうか どうして ひとつ ひとり ふたり おいで かな かも かもしれない たち だって って ってば とか なんか なんて もし もしも いつまでも \
    どこまでも できる できた できない わかる わかった わからない だめ やめて いや うん えっと おはよう おやすみ こんにちは うた そば そら ゆめ こころ まって とって もって やって あげる あげて いけない いけど しないで ないで てから ならば どれほど わかって わかってる わらって ないて すき きらい あくび ばいばい とても すこし たくさん ここに そばに それは ひとりで このまま そのまま ながら だから さえ すら こそ ばっかり けして りょこう";

/// What follows the kanji of a word and belongs to it.
const ENDINGS: &str = "る た て ない なかった なくて ず ます ました ません たい たくて たかった たら れば ば よう う ろう こう そう って った んだ んで いて いた い く \
    かった くて くない ければ しい しく しかった しくて れる られる れた れて せる させる てる てた ってる ってた んでる いてる いだ いで かに らかに らかな やかに やかな";
const TAILS: &str = "いうくぐすつぬぶむるたてきしちりみびえけせめべれげじぎゆ";

fn soft(c: char) -> char {
    // Katakana sit 0x60 above hiragana.
    if ('ァ'..='ヶ').contains(&c) { char::from_u32(c as u32 - 0x60).unwrap_or(c) } else { c }
}

fn hira(c: char) -> bool {
    ('ぁ'..='ゖ').contains(&c)
}

fn kata(c: char) -> bool {
    ('ァ'..='ヶ').contains(&c) || c == 'ー'
}

fn kana(c: char) -> bool {
    hira(c) || kata(c)
}

fn kanji(c: char) -> bool {
    ('\u{4e00}'..='\u{9fff}').contains(&c) || ('\u{3400}'..='\u{4dbf}').contains(&c) || c == '々'
}

/// Kana are only used in Japanese; kanji alone could be Chinese.
pub fn japanese(lines: &[Line]) -> bool {
    lines.iter().flat_map(|l| &l.words).any(|w| w.chars().any(kana))
}

fn vowel(c: char) -> bool {
    "aiueo".contains(c)
}

fn plain(c: char) -> Option<&'static str> {
    let c = soft(c);
    PLAIN.split_whitespace().find_map(|p| p.strip_prefix(c))
}

/// A piece of the text that is read as one.
#[derive(Debug, PartialEq)]
enum Unit {
    Kana(String),
    /// The small tsu: the next consonant is held.
    Hold,
    /// The long mark: the last vowel is held.
    Long,
    Kanji,
    Same(char),
    Mark(&'static str),
}

/// The text as units, each with the number of letters it takes up.
fn units(text: &[char]) -> Vec<(Unit, usize)> {
    let (mut out, mut i) = (Vec::new(), 0);
    while i < text.len() {
        let c = soft(text[i]);
        let small = text.get(i + 1).map_or(' ', |c| soft(*c));
        let unit = match c {
            'っ' => (Unit::Hold, 1),
            'ー' | '〜' | '～' => (Unit::Long, 1),
            _ if kanji(c) => (Unit::Kanji, 1),
            _ if let Some(own) = plain(c) => {
                let stem = own.trim_end_matches(vowel);
                match small {
                    'ゃ' | 'ゅ' | 'ょ' if !stem.is_empty() && stem != "n" || small != ' ' && "ゃゅょ".contains(small) && own == "ni" => {
                        let y = plain(small).unwrap_or_default();
                        // sha, cha and ja have no y.
                        (Unit::Kana(if matches!(stem, "sh" | "ch" | "j") { format!("{stem}{}", &y[1..]) } else { format!("{stem}{y}") }), 2)
                    }
                    'ぁ' | 'ぃ' | 'ぅ' | 'ぇ' | 'ぉ' if !stem.is_empty() || c == 'う' => (Unit::Kana(format!("{}{}", if c == 'う' { "w" } else { stem }, plain(small).unwrap_or_default())), 2),
                    _ => (Unit::Kana(own.to_owned()), 1),
                }
            }
            '、' | '，' => (Unit::Mark(","), 1),
            '。' | '．' => (Unit::Mark("."), 1),
            '！' => (Unit::Mark("!"), 1),
            '？' => (Unit::Mark("?"), 1),
            '「' | '」' | '『' | '』' | '“' | '”' => (Unit::Mark("\""), 1),
            '（' => (Unit::Mark("("), 1),
            '）' => (Unit::Mark(")"), 1),
            '・' => (Unit::Mark(" "), 1),
            // Wide letters and digits, as used between kanji.
            '０'..='ｚ' => (Unit::Same(char::from_u32(c as u32 - 0xfee0).unwrap_or(c)), 1),
            _ => (Unit::Same(c), 1),
        };
        i += unit.1;
        out.push(unit);
    }
    out
}

/// Where words start in a text without spaces.
fn starts(text: &[char]) -> Vec<usize> {
    let class = |c: char| if kanji(c) { 0 } else if hira(c) { 1 } else if kata(c) { 2 } else { 3 };
    let (mut out, mut i) = (Vec::new(), 0);
    while i < text.len() {
        let kind = class(text[i]);
        let run = text[i..].iter().take_while(|c| class(**c) == kind).count();
        if kind != 1 {
            // "お" and "ご" go with the word they make polite. Marks go with the word before.
            let polite = i > 0 && matches!(text[i - 1], 'お' | 'ご') && out.last() == Some(&(i - 1)) && kind == 0;
            let mark = i > 0 && (kind == 3 && !text[i].is_alphanumeric() || text[i] == 'ー');
            if !polite && !mark {
                out.push(i);
            }
        } else {
            let after = i > 0 && matches!(class(text[i - 1]), 0 | 2);
            out.extend(split_kana(&text[i..i + run], after).into_iter().map(|s| i + s));
        }
        i += run;
    }
    out
}

/// Splits a run of hiragana at the cheapest places. `after` is whether it follows a kanji, so that
/// it may begin with the end of that word.
fn split_kana(run: &[char], after: bool) -> Vec<usize> {
    let known = |list: &str, s: &str| list.split_whitespace().any(|w| w == s);
    let n = run.len();
    // The least cost up to each place, and where the last piece before it began.
    let mut best = vec![(f32::MAX, 0); n + 1];
    best[0] = (0.0, 0);
    for from in 0..n {
        for to in from + 1..=n {
            let s: String = run[from..to].iter().collect();
            let long = (to - from) as f32;
            // Long unknown pieces most likely hide a word. "って" mostly ends one.
            let mut cost = if s == "って" { 1.5 } else if known(WORDS, &s) { 1.0 } else { 1.6 + 0.55 * long + 0.6 * (long - 4.0).max(0.0) };
            if from == 0 && after {
                let rest: String = run[1..to].iter().collect();
                let ending = known(ENDINGS, &s) || known(ENDINGS, &rest) || to == 1 && TAILS.contains(run[0]);
                cost = cost.min(if ending { 0.6 } else { 0.9 + 0.5 * long + 1.5 * (long - 2.0).max(0.0) });
            }
            // No word begins with these.
            if from > 0 && matches!(run[from], 'っ' | 'ゃ' | 'ゅ' | 'ょ' | 'ぁ' | 'ぃ' | 'ぅ' | 'ぇ' | 'ぉ') && s != "って" {
                cost += 4.0;
            }
            if best[from].0 + cost < best[to].0 {
                best[to] = (best[from].0 + cost, from);
            }
        }
    }
    let (mut out, mut at) = (Vec::new(), n);
    while at > 0 {
        let from = best[at].1;
        // The first piece stays with the kanji, unless it is a word such as "は".
        let s: String = run[from..at].iter().collect();
        let rest: String = run[(from + 1).min(at)..at].iter().collect();
        let ending = known(ENDINGS, &s) || known(ENDINGS, &rest) || at - from == 1 && TAILS.contains(run[from]);
        if from > 0 || !after || !ending && known(WORDS, &s) {
            out.push(from);
        }
        at = from;
    }
    out.reverse();
    out
}

/// A reading as plain letters in one spelling: "syo" becomes "sho".
fn tidy(said: &str) -> Vec<char> {
    let mut s = said.to_lowercase();
    for (a, b) in [("ā", "aa"), ("ī", "ii"), ("ū", "uu"), ("ē", "ee"), ("ō", "ou"), ("sy", "sh"), ("ty", "ch"), ("zy", "j"), ("jy", "j"), ("si", "shi"), ("ti", "chi"), ("tu", "tsu"), ("zi", "ji"), ("dzu", "zu"), ("du", "zu")] {
        s = s.replace(a, b);
    }
    let all: Vec<char> = s.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    let mut out = Vec::with_capacity(all.len());
    for (i, &c) in all.iter().enumerate() {
        let alone = i == 0 || !matches!(all[i - 1], 's' | 'c');
        out.push(if c == 'h' && alone && all.get(i + 1) == Some(&'u') { 'f' } else { c });
    }
    out
}

/// Lays a reading along the units. Gives the letters of each, or nothing if they do not belong together.
fn align(units: &[(Unit, usize)], said: &[char]) -> Option<Vec<String>> {
    let (n, m) = (units.len(), said.len());
    // Whether an "n" stands for itself, and so ends a syllable.
    let own_n = |j: usize| said[j] == 'n' && said.get(j + 1).is_none_or(|c| !vowel(*c) && *c != 'y');
    let cut = |j: usize| j == m || j > 0 && !own_n(j) && (vowel(said[j - 1]) || own_n(j - 1));
    let wide = m + 1;
    let mut cost = vec![f32::MAX; (n + 1) * wide];
    let mut back = vec![0usize; (n + 1) * wide];
    cost[0] = 0.0;
    for i in 0..=n {
        for j in 0..=m {
            let now = cost[i * wide + j];
            if now == f32::MAX {
                continue;
            }
            let mut go = |i2: usize, j2: usize, c: f32| {
                let to = i2 * wide + j2;
                if j2 <= m && now + c < cost[to] {
                    (cost[to], back[to]) = (now + c, i * wide + j);
                }
            };
            // A letter that belongs to nothing here.
            go(i, j + 1, 1.0);
            let Some((unit, _)) = units.get(i) else { continue };
            match unit {
                Unit::Kana(own) => {
                    let other = match own.as_str() {
                        "ha" => "wa",
                        "he" => "e",
                        "o" => "wo",
                        _ => own,
                    };
                    for s in [own.as_str(), other] {
                        if said[j..].iter().take(s.len()).copied().eq(s.chars()) {
                            go(i + 1, j + s.len(), 0.0);
                        }
                    }
                    go(i + 1, j, 2.5);
                    for k in (1..=4).filter(|k| j + k <= m && cut(j + k)) {
                        go(i + 1, j + k, if own.chars().last() == Some(said[j + k - 1]) { 1.0 } else { 2.5 });
                    }
                }
                Unit::Hold => {
                    go(i + 1, j, 0.3);
                    go(i + 1, j + 1, if j + 1 < m && said[j] == said[j + 1] || said[j..].starts_with(&['t', 'c']) { 0.0 } else { 2.0 });
                }
                Unit::Long => {
                    go(i + 1, j, 0.0);
                    if j < m && vowel(said[j]) {
                        go(i + 1, j + 1, 0.0);
                    }
                }
                Unit::Kanji => {
                    go(i + 1, j, 1.6);
                    for k in 1..=10 {
                        if j + k <= m {
                            go(i + 1, j + k, (k as f32 - 3.5).abs() * 0.06 + if cut(j + k) { 0.0 } else { 2.0 });
                        }
                    }
                }
                Unit::Same(c) => {
                    let same = said.get(j).is_some_and(|s| *s == c.to_ascii_lowercase());
                    go(i + 1, j + same as usize, if same || !c.is_alphanumeric() { 0.0 } else { 0.8 });
                    // A digit is spelled as it is said.
                    if c.is_ascii_digit() {
                        (1..=8).filter(|k| j + k <= m && cut(j + k)).for_each(|k| go(i + 1, j + k, 0.3));
                    }
                }
                Unit::Mark(_) => go(i + 1, j, 0.0),
            }
        }
    }
    if cost[n * wide + m] > 1.5 + n as f32 * 0.35 {
        return None;
    }
    let (mut out, mut at) = (vec![String::new(); n], n * wide + m);
    while at > 0 {
        let from = back[at];
        if from / wide < at / wide {
            out[from / wide] = said[from % wide..at % wide].iter().collect();
        }
        at = from;
    }
    Some(out)
}

/// Spells a text out, as words. `said` is its reading, if one is known.
fn spell(text: &[char], said: Option<&[char]>) -> Option<Vec<String>> {
    let units = units(text);
    let heard = said.and_then(|s| align(&units, s));
    if heard.is_none() && units.iter().any(|u| u.0 == Unit::Kanji) {
        return None;
    }
    let starts = starts(text);
    // The words that sound different when they stand for themselves.
    let word = |at: usize| {
        let i = starts.partition_point(|s| *s <= at).saturating_sub(1);
        let from = starts.get(i).copied().unwrap_or(0);
        text[from..starts.get(i + 1).copied().unwrap_or(text.len())].iter().filter(|c| kana(**c)).collect::<String>()
    };
    let (mut out, mut hold, mut at) = (vec![String::new()], false, 0);
    for (i, (unit, long)) in units.iter().enumerate() {
        if starts.contains(&at) && !out.last().unwrap().is_empty() {
            out.push(String::new());
        }
        let got = heard.as_ref().map(|h| h[i].as_str());
        let piece = match unit {
            Unit::Kana(own) => match (own.as_str(), word(at).as_str()) {
                ("ha", "は" | "には" | "では" | "とは") => "wa",
                ("he", "へ") => "e",
                ("ha", _) if got == Some("wa") => "wa",
                (own, _) => own,
            }
            .to_owned(),
            Unit::Hold => {
                hold = true;
                String::new()
            }
            Unit::Long => out.last().unwrap().chars().last().filter(|c| vowel(*c)).map(String::from).unwrap_or_default(),
            Unit::Kanji => got.unwrap_or_default().to_owned(),
            Unit::Same(c) => c.to_string(),
            Unit::Mark(s) => s.to_string(),
        };
        let last = out.last_mut().unwrap();
        if hold && let Some(c) = piece.chars().next() {
            if c.is_ascii_alphabetic() && !vowel(c) {
                last.push(if c == 'c' { 't' } else { c });
            }
            hold = false;
        }
        last.push_str(&piece);
        at += long;
    }
    Some(out.iter().flat_map(|w| w.split_whitespace()).map(str::to_owned).collect())
}

fn key(text: &str) -> Vec<char> {
    text.chars().filter(|c| kana(*c) || kanji(*c)).collect()
}

/// How much two texts share, from 0 to 1, by their pairs of letters.
fn shared(a: &[char], b: &[char]) -> f32 {
    if a == b {
        return 1.0;
    }
    let mut left: Vec<&[char]> = b.windows(2).collect();
    let both = a.windows(2).filter(|p| left.iter().position(|q| q == p).map(|i| left.swap_remove(i)).is_some()).count();
    2.0 * both as f32 / (a.len() + b.len()).saturating_sub(2).max(1) as f32
}

/// What Windows makes of a text. It needs the Japanese language to be added to Windows.
fn ask_windows(text: &str) -> Option<Vec<char>> {
    let words = JapanesePhoneticAnalyzer::GetWords(&HSTRING::from(text)).ok()?;
    let mut said = String::new();
    for w in words {
        said.push_str(&w.YomiText().ok()?.to_string());
    }
    let said: Vec<char> = said.chars().filter(|c| !c.is_whitespace()).collect();
    (!said.is_empty() && !said.iter().any(|c| kanji(*c))).then(|| spell(&said, None).map(|w| tidy(&w.concat()))).flatten()
}

/// The whole song as one row of Japanese letters, each with what it reads as. Sources break lines in
/// different places, and here those do not matter.
fn strand(songs: &[(String, String)]) -> Vec<(char, String)> {
    let mut out: Vec<(char, String)> = Vec::new();
    for (text, said) in songs {
        let text: Vec<char> = text.chars().filter(|c| !c.is_whitespace()).collect();
        let units = units(&text);
        let Some(heard) = align(&units, &tidy(said)) else { continue };
        let mut at = 0;
        for ((_, long), said) in units.iter().zip(heard) {
            for (i, c) in text[at..at + long].iter().enumerate() {
                let said = if i == 0 { said.as_str() } else { "" };
                if kana(*c) || kanji(*c) {
                    out.push((*c, said.to_owned()));
                } else if let Some(last) = out.last_mut() {
                    last.1.push_str(said);
                }
            }
            at += long;
        }
    }
    out
}

fn on_strand(own: &[char], strand: &[(char, String)]) -> Option<Vec<char>> {
    let at = (!own.is_empty()).then(|| strand.windows(own.len()).position(|w| w.iter().map(|c| c.0).eq(own.iter().copied())))??;
    Some(strand[at..at + own.len()].iter().flat_map(|c| c.1.chars()).collect())
}

/// Writes one line in English letters. Its times stay, and new words share the time of the old.
fn turned(line: &Line, songs: &[(Vec<char>, Vec<char>)], strand: &[(char, String)]) -> Option<Line> {
    let text: Vec<char> = line.words.concat().chars().collect();
    if !text.iter().any(|c| kana(*c) || kanji(*c)) {
        return None;
    }
    let own = key(&line.words.concat());
    let near = songs.iter().map(|s| (shared(&own, &s.0), &s.1)).max_by(|a, b| a.0.total_cmp(&b.0)).filter(|s| s.0 > 0.5);
    // Each old word by itself, so that its time is kept. The reading is of the whole line.
    let whole = |said: &[char]| -> Option<Vec<Vec<String>>> {
        let all = units(&text);
        let heard = align(&all, said)?;
        let (mut out, mut at, mut u) = (Vec::new(), 0, 0);
        for w in &line.words {
            let w: Vec<char> = w.chars().collect();
            let (end, mut part) = (at + w.len(), String::new());
            while u < all.len() && at < end {
                part.push_str(&heard[u]);
                at += all[u].1;
                u += 1;
            }
            out.push(spell(&w, Some(&part.chars().collect::<Vec<_>>()))?);
        }
        Some(out)
    };
    let words = near
        .filter(|s| s.0 > 0.95)
        .and_then(|s| whole(s.1))
        .or_else(|| whole(&on_strand(&own, strand)?))
        .or_else(|| whole(near?.1))
        .or_else(|| line.words.iter().map(|w| spell(&w.chars().collect::<Vec<_>>(), None)).collect())
        .or_else(|| whole(&ask_windows(&line.words.concat())?))?;
    let long = |w: &String| w.chars().count() as f64 + 2.0;
    let guess = Line::new(line.start, line.end, &words.iter().flatten().cloned().collect::<Vec<_>>().join(" "));
    if guess.words.is_empty() {
        return None;
    }
    let mut at = Vec::with_capacity(guess.words.len());
    for (i, part) in words.iter().enumerate() {
        let total: f64 = part.iter().map(long).sum();
        let from = line.at[i];
        // The last old word has no next one to end it, and often is the whole line.
        let to = line.at.get(i + 1).copied().unwrap_or_else(|| {
            let last = guess.at.last().copied().unwrap_or(from) + 0.3;
            if i == 0 { last } else { from + total * 0.085 }.clamp(from, line.end.max(from))
        });
        let mut done = 0.0;
        for w in part {
            at.push(from + (to - from) * done / total.max(1.0));
            done += long(w);
        }
    }
    Some(Line { at, ..guess })
}

/// Writes every line it can in English letters, and says how many are left. `songs` has lines in
/// Japanese, each with its reading.
pub fn turn(lines: &mut [Line], songs: &[(String, String)]) -> usize {
    let strand = strand(songs);
    let songs: Vec<_> = songs.iter().map(|(a, b)| (key(a), tidy(b))).filter(|s| !s.0.is_empty() && !s.1.is_empty()).collect();
    let mut left = 0;
    for l in lines {
        if let Some(new) = turned(l, &songs, &strand) {
            *l = new;
        } else {
            left += l.words.iter().any(|w| w.chars().any(|c| kana(c) || kanji(c))) as usize;
        }
    }
    left
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(text: &str, reading: &str) -> String {
        let text: Vec<char> = text.chars().collect();
        spell(&text, (!reading.is_empty()).then(|| tidy(reading)).as_deref()).unwrap_or_default().join(" ")
    }

    #[test]
    fn kana_need_no_help() {
        for (text, want) in [
            ("これはペンです", "kore wa pen desu"), ("ちょっとまって", "chotto matte"), ("しゃしん", "shashin"), ("きゃく", "kyaku"), ("にゃー", "nyaa"),
            ("ファイル", "fairu"), ("パーティー", "paatii"), ("ジャム", "jamu"), ("ウィンドウ", "windou"), ("マッチ", "matchi"), ("りょこう！", "ryokou!"),
        ] {
            assert_eq!(said(text, ""), want, "{text}");
        }
        assert_eq!(said("猫", ""), "");
    }

    #[test]
    fn readings_become_words() {
        for (text, reading, want) in [
            ("猫は魚を食べる", "ne ko wa sa ka na wo ta be ru", "neko wa sakana o taberu"),
            ("学校へ行ってから帰った", "ga kko u e i tte ka ra ka e tta", "gakkou e itte kara kaetta"),
            ("お茶が美味しいから", "o tya ga o i si i ka ra", "ocha ga oishii kara"),
            ("電車の中で本を読んだ", "de n sya no na ka de ho n wo yo n da", "densha no naka de hon o yonda"),
            ("日々にあくびが出る", "hi bi ni a ku bi ga de ru", "hibi ni akubi ga deru"),
            ("母と話した", "ha ha to ha na si ta", "haha to hanashita"),
            ("PENを3本買う", "pe n wo sa n bo n ka u", "PEN o 3 bonkau"),
        ] {
            assert_eq!(said(text, reading), want, "{text}");
        }
        // A reading of something else is not believed.
        assert_eq!(said("猫は魚を食べる", "a i u e o ka ki ku ke ko sa shi su se so ta chi tsu te to"), "");
    }

    #[test]
    fn lines_keep_their_times() {
        let songs = [("猫は魚を食べる".to_owned(), "ne ko wa sa ka na wo ta be ru".to_owned())];
        let mut l = vec![Line { start: 2.0, end: 6.0, words: vec!["猫は".into(), "魚を食べる".into()], at: vec![2.0, 4.0] }, Line::new(6.0, 9.0, "plain words"), Line::new(9.0, 12.0, "犬")];
        assert!(japanese(&l));
        // Windows may or may not know the last one.
        assert!(turn(&mut l, &songs) <= 1);
        assert_eq!(l[0].words, ["neko", "wa", "sakana", "o", "taberu"]);
        assert_eq!((l[0].at[0], l[0].at[2], l[0].at.len()), (2.0, 4.0, 5));
        assert!(l[0].at.windows(2).all(|t| t[0] < t[1]) && *l[0].at.last().unwrap() < 6.0);
        assert_eq!(l[1], Line::new(6.0, 9.0, "plain words"));
        // Broken in other places than the reading is.
        let songs = [("猫は魚".to_owned(), "neko wa sakana".to_owned()), ("を食べる 犬と".to_owned(), "wo ta be ru i nu to".to_owned())];
        let mut l = vec![Line::new(0.0, 2.0, "猫は"), Line::new(2.0, 4.0, "魚を食べる"), Line::new(4.0, 6.0, "犬と")];
        assert_eq!(turn(&mut l, &songs), 0);
        assert_eq!(l.iter().map(|l| l.words.join(" ")).collect::<Vec<_>>(), ["neko wa", "sakana o taberu", "inu to"]);
        assert!(!japanese(&[Line::new(0.0, 1.0, "你好 words")]));
    }
}
