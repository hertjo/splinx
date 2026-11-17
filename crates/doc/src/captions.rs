//! Captions: cues flowed from the spoken lines and their word timing, their style, and the edits made to them by hand.
//!
//! **Flowing.** A line is cut into cues of one or two lines of at most [`MAX_LINE`] characters. Where to cut is chosen
//! by dynamic programming over the gaps between words: every cue costs a constant (fewer cues read better), plus the
//! cost of the gap it ends at (after a full stop nothing, after a comma little, before a conjunction or a preposition a
//! little more, inside a phrase a lot), plus how unevenly its two lines balance. Each cue is then split into its two
//! lines the same way, at the best phrase break near the middle.
//!
//! **Timing.** With word timing a cue shows from its first word's start to its last word's end; without it, cues share
//! the line's time by their characters. A cue shows for at least [`MIN_DURATION`] (borrowing time from the gap after
//! it, never overlapping the next), and its reading speed (characters a second) is checked against the style's limit:
//! a cue read too fast is flagged.
//!
//! **Style.** The display mode (pop-on, roll-up, paint-on), the placement (lower third, subtitle) and an optional word
//! highlight on pop-on cues ([`Style`]).
//!
//! **Edits.** Cues edited by hand (text, times, split, merge) are kept per line, their times relative to the line's
//! start, so they move with it; re-flowing drops them.

use serde::{Deserialize, Serialize};

/// The longest caption line (characters), as subtitles are usually set.
pub const MAX_LINE: usize = 42;
/// The shortest time a cue is shown (seconds).
pub const MIN_DURATION: f64 = 1.0;
/// The gap kept between a cue's end and the next one's start (seconds).
pub const GAP: f64 = 0.08;

/// A spoken word and when it is said (seconds).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Word {
    pub text: String,
    pub start: f64,
    pub end: f64,
}

/// A caption cue: one or two lines (`\n`), shown from `start` to `end`, with its words' timestamps (for word highlight and paint-on).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Cue {
    pub start: f64,
    pub end: f64,
    pub text: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub words: Vec<Word>,
}

impl Default for Cue {
    fn default() -> Self {
        Cue { start: 0.0, end: 0.0, text: String::new(), words: Vec::new() }
    }
}

impl Cue {
    /// Characters read (line breaks not counted).
    pub fn chars(&self) -> usize {
        self.text.chars().filter(|c| *c != '\n').count()
    }

    /// Reading speed in characters a second.
    pub fn cps(&self) -> f64 {
        let d = self.end - self.start;
        if d > 0.0 { self.chars() as f64 / d } else { f64::INFINITY }
    }
}

/// How cues come and go (the CEA-608/708 display modes).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Mode {
    /// Each cue appears whole and is replaced by the next.
    #[default]
    PopOn,
    /// Lines scroll up as new words arrive, two in view.
    RollUp,
    /// Words appear one by one as they are spoken.
    PaintOn,
}

impl Mode {
    pub const ALL: [Mode; 3] = [Mode::PopOn, Mode::RollUp, Mode::PaintOn];

    pub fn id(self) -> &'static str {
        match self {
            Mode::PopOn => "popOn",
            Mode::RollUp => "rollUp",
            Mode::PaintOn => "paintOn",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Mode::PopOn => "Pop-on",
            Mode::RollUp => "Roll-up",
            Mode::PaintOn => "Paint-on",
        }
    }

    pub fn parse(s: &str) -> Option<Mode> {
        let k = s.replace(['-', '_', ' '], "").to_lowercase();
        Mode::ALL.into_iter().find(|m| m.id().to_lowercase() == k)
    }
}

/// Where captions sit.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Placement {
    /// Left-aligned on a translucent plate in the lower third.
    #[default]
    LowerThird,
    /// Centred near the bottom.
    Subtitle,
}

impl Placement {
    pub const ALL: [Placement; 2] = [Placement::LowerThird, Placement::Subtitle];

    pub fn id(self) -> &'static str {
        match self {
            Placement::LowerThird => "lowerThird",
            Placement::Subtitle => "subtitle",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Placement::LowerThird => "Lower third",
            Placement::Subtitle => "Subtitle",
        }
    }

    pub fn parse(s: &str) -> Option<Placement> {
        let k = s.replace(['-', '_', ' '], "").to_lowercase();
        Placement::ALL.into_iter().find(|p| p.id().to_lowercase() == k)
    }
}

/// Word highlight on pop-on cues: the word being spoken in the highlight colour.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Highlight {
    #[default]
    None,
    Word,
}

/// The captions' style.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Style {
    pub mode: Mode,
    pub placement: Placement,
    pub highlight: Highlight,
    /// A font family (none: the app's sans).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub font: Option<String>,
    /// Text height as a share of the frame's height.
    pub size: f64,
    /// A plate behind the text.
    pub plate: bool,
    /// Where the captions' baseline area sits, as a share of the frame's height from the top (0.88: near the bottom).
    pub position: f64,
    /// The text and plate colours, and the word highlight's (#rrggbb).
    pub color: String,
    pub plate_color: String,
    pub highlight_color: String,
    /// The reading speed above which a cue is flagged (characters a second).
    pub max_cps: f64,
}

impl Default for Style {
    fn default() -> Self {
        Style {
            mode: Mode::PopOn,
            placement: Placement::LowerThird,
            highlight: Highlight::None,
            font: None,
            size: 0.042,
            plate: true,
            position: 0.86,
            color: "#f4f5fb".into(),
            plate_color: "#0e1230".into(),
            highlight_color: "#7c8cff".into(),
            max_cps: 17.0,
        }
    }
}

/// A line's cues as edited by hand, times relative to the line's start.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Edited {
    /// The line: a panel line's id, or a script line by its text.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub script: Option<String>,
    pub cues: Vec<Cue>,
}

/// The document's captions: their style and the cues edited by hand.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Captions {
    pub style: Style,
    /// Their language (ISO 639-1, as "en"; empty: English), tagged on subtitle tracks.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub language: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub edited: Vec<Edited>,
}

impl Captions {
    pub fn is_default(&self) -> bool {
        *self == Captions::default()
    }

    /// The edited cues of a line (panel `line` id, or a script line's `text`).
    pub fn edits(&self, line: Option<u64>, script: Option<&str>) -> Option<&Edited> {
        self.edited.iter().find(|e| (line.is_some() && e.line == line) || (script.is_some() && e.script.as_deref() == script))
    }
}

/// Words that a cue would rather start with than end on (a conjunction or a preposition starts a phrase).
const STARTERS: &[&str] = &[
    "and", "but", "or", "so", "because", "which", "that", "who", "when", "while", "where", "if", "then", "to", "of", "in", "on", "at", "for", "with",
    "from", "by", "into", "as", "until", "than", "the", "a", "an",
];

/// The cost of a break after word `i` (before word `i + 1`): small at punctuation and before a phrase, large inside one.
fn break_cost(words: &[&str], i: usize) -> f64 {
    let w = words[i];
    let next = words.get(i + 1).map(|n| n.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase());
    match w.chars().last() {
        Some('.' | '?' | '!') => 0.0,
        Some(',' | ';' | ':' | '—' | '–') => 0.5,
        _ => {
            let starts = next.as_deref().is_some_and(|n| STARTERS.contains(&n));
            // never leave a lone article or preposition at a line's end
            let dangling = STARTERS.contains(&w.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase().as_str());
            if dangling {
                6.0
            } else if starts {
                1.5
            } else {
                4.0
            }
        }
    }
}

fn len(words: &[&str]) -> usize {
    words.iter().map(|w| w.chars().count()).sum::<usize>() + words.len().saturating_sub(1)
}

/// Words `words` as one or two balanced lines of at most `max` characters (none when they don't fit two lines).
pub fn two_lines(words: &[&str], max: usize) -> Option<(String, f64)> {
    if words.is_empty() {
        return Some((String::new(), 0.0));
    }
    if len(words) <= max {
        // short enough for one line: one line, unless it is long and splits well
        let one = (words.join(" "), 0.0);
        if len(words) <= max * 3 / 4 || words.len() < 4 {
            return Some(one);
        }
    }
    let mut best: Option<(String, f64)> = if len(words) <= max { Some((words.join(" "), 0.3)) } else { None };
    for k in 1..words.len() {
        let (a, b) = (len(&words[..k]), len(&words[k..]));
        if a > max || b > max {
            continue;
        }
        // balance (a top line a little shorter reads best) plus the break's cost
        let imbalance = ((a as f64 - b as f64) / max as f64).abs() + if a > b + 6 { 0.2 } else { 0.0 };
        let cost = imbalance * 3.0 + break_cost(words, k - 1) * 0.35;
        if best.as_ref().is_none_or(|(_, c)| cost < *c) {
            best = Some((format!("{}\n{}", words[..k].join(" "), words[k..].join(" ")), cost));
        }
    }
    best
}

/// Flow `text` spoken from `start` to `end` into cues; `words` (the same words, timed) place them exactly.
pub fn flow(text: &str, start: f64, end: f64, words: Option<&[Word]>, max: usize) -> Vec<Cue> {
    let ws: Vec<&str> = text.split_whitespace().collect();
    let n = ws.len();
    if n == 0 {
        return Vec::new();
    }
    let timed = words.filter(|w| w.len() == n);
    // dynamic programming over where cues end: best[j] = the cheapest way to cue words[..j]
    let mut best = vec![f64::INFINITY; n + 1];
    let mut from = vec![0usize; n + 1];
    let mut lines: Vec<Option<String>> = vec![None; n + 1];
    best[0] = 0.0;
    for j in 1..=n {
        for i in (0..j).rev() {
            if len(&ws[i..j]) > 2 * max + 1 {
                break;
            }
            let Some((cue, shape)) = two_lines(&ws[i..j], max) else { continue };
            let brk = if j == n { 0.0 } else { break_cost(&ws, j - 1) };
            // a cue that would show too briefly (with timing) costs more
            let brief = timed.map_or(0.0, |t| if t[j - 1].end - t[i].start < 0.7 { 1.5 } else { 0.0 });
            let c = best[i] + 2.0 + brk + shape + brief;
            if c < best[j] {
                best[j] = c;
                from[j] = i;
                lines[j] = Some(cue);
            }
        }
        if !best[j].is_finite() {
            // a single word longer than two lines: alone
            best[j] = best[j - 1] + 10.0;
            from[j] = j - 1;
            lines[j] = Some(ws[j - 1].to_string());
        }
    }
    let mut cuts = Vec::new();
    let mut j = n;
    while j > 0 {
        cuts.push((from[j], j, lines[j].clone().unwrap_or_default()));
        j = from[j];
    }
    cuts.reverse();
    let total: usize = cuts.iter().map(|(_, _, t)| t.chars().filter(|c| *c != '\n').count()).sum::<usize>().max(1);
    let mut out = Vec::with_capacity(cuts.len());
    let mut t = start;
    for (i, j, text) in cuts {
        let (a, b, words) = match timed {
            Some(tw) => (tw[i].start, tw[j - 1].end, tw[i..j].to_vec()),
            None => {
                let d = (end - start) * text.chars().filter(|c| *c != '\n').count() as f64 / total as f64;
                let (a, b) = (t, t + d);
                t = b;
                (a, b, Vec::new())
            }
        };
        out.push(Cue { start: a, end: b, text, words });
    }
    settle(&mut out, end);
    out
}

/// Give each cue at least [`MIN_DURATION`] where the gap after it allows, never overlapping the next (nor past `end`
/// plus a second, for the last), and end each at least [`GAP`] before the next starts, so a player shows a change.
pub fn settle(cues: &mut [Cue], end: f64) {
    for k in 0..cues.len() {
        let limit = cues.get(k + 1).map_or(end + 1.0, |n| n.start - GAP);
        let c = &mut cues[k];
        if c.end - c.start < MIN_DURATION {
            c.end = (c.start + MIN_DURATION).min(limit.max(c.end));
        }
        if c.end > limit {
            c.end = limit.max(c.start + 0.05);
        }
    }
}

/// Split a cue's words at word `at` (1..len): the first part keeps words before it.
pub fn split(cue: &Cue, at: usize, max: usize) -> Option<(Cue, Cue)> {
    let ws: Vec<&str> = cue.text.split_whitespace().collect();
    if at == 0 || at >= ws.len() {
        return None;
    }
    let mid = if cue.words.len() == ws.len() {
        cue.words[at].start
    } else {
        let share = len(&ws[..at]) as f64 / len(&ws).max(1) as f64;
        cue.start + (cue.end - cue.start) * share
    };
    let part = |r: std::ops::Range<usize>, a: f64, b: f64| Cue {
        start: a,
        end: b,
        text: two_lines(&ws[r.clone()], max).map_or_else(|| ws[r.clone()].join(" "), |x| x.0),
        words: if cue.words.len() == ws.len() { cue.words[r].to_vec() } else { Vec::new() },
    };
    Some((part(0..at, cue.start, (mid - GAP).max(cue.start + 0.05)), part(at..ws.len(), mid, cue.end)))
}

/// Merge a cue with the next.
pub fn merge(a: &Cue, b: &Cue, max: usize) -> Cue {
    let text = format!("{} {}", a.text.replace('\n', " "), b.text.replace('\n', " "));
    let ws: Vec<&str> = text.split_whitespace().collect();
    Cue {
        start: a.start.min(b.start),
        end: a.end.max(b.end),
        text: two_lines(&ws, max).map_or_else(|| ws.join(" "), |x| x.0),
        words: a.words.iter().chain(&b.words).cloned().collect(),
    }
}

/// Cues as SubRip (`srt`) or WebVTT (`vtt`); with `words`, WebVTT carries each word's timestamp inline as a cue
/// timestamp (`<00:00:01.250>`), which players use to highlight or reveal each word as it is spoken.
pub fn subtitles(cues: &[Cue], format: &str, words: bool) -> String {
    let stamp = |s: f64, comma: bool| {
        let ms = (s.max(0.0) * 1000.0).round() as u64;
        let (h, m, sec, milli) = (ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60, ms % 1000);
        format!("{h:02}:{m:02}:{sec:02}{}{milli:03}", if comma { ',' } else { '.' })
    };
    let srt = format == "srt";
    let mut out = String::new();
    if !srt {
        out.push_str("WEBVTT\n\n");
    }
    for (i, c) in cues.iter().enumerate() {
        if srt {
            out.push_str(&format!("{}\n", i + 1));
        }
        out.push_str(&format!("{} --> {}\n", stamp(c.start, srt), stamp(c.end, srt)));
        let text = if words && !srt && !c.words.is_empty() && c.words.len() == c.text.split_whitespace().count() {
            // each word after the first preceded by its start time; line breaks kept
            let mut s = String::new();
            let mut k = 0;
            for (li, line) in c.text.split('\n').enumerate() {
                if li > 0 {
                    s.push('\n');
                }
                for (wi, w) in line.split_whitespace().enumerate() {
                    if wi > 0 {
                        s.push(' ');
                    }
                    if k > 0 {
                        s.push_str(&format!("<{}>", stamp(c.words[k].start, false)));
                    }
                    s.push_str(w);
                    k += 1;
                }
            }
            s
        } else {
            c.text.clone()
        };
        out.push_str(&text);
        out.push_str("\n\n");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn timed(text: &str, per: f64) -> Vec<Word> {
        text.split_whitespace().enumerate().map(|(i, w)| Word { text: w.into(), start: i as f64 * per, end: i as f64 * per + per * 0.8 }).collect()
    }

    #[test]
    fn cues_break_at_phrases_and_fit_two_lines() {
        let text = "Each point drifts towards the origin and gets a random kick, until only a Gaussian is left.";
        let c = flow(text, 0.0, 6.0, None, MAX_LINE);
        for q in &c {
            assert!(q.text.split('\n').count() <= 2 && q.text.split('\n').all(|l| l.chars().count() <= MAX_LINE), "{q:?}");
        }
        let joined: Vec<String> = c.iter().map(|q| q.text.replace('\n', " ")).collect();
        assert_eq!(joined.join(" "), text, "every word, in order");
        // the cut falls at the comma, not inside a phrase
        assert!(joined[0].ends_with("kick,"), "{joined:?}");
        // no line ends on a lone article or preposition
        for q in &c {
            for l in q.text.split('\n') {
                let last = l.split_whitespace().last().unwrap_or("");
                assert!(!["a", "the", "to", "of", "and"].contains(&last), "{l:?}");
            }
        }
    }

    #[test]
    fn word_timing_places_cues_and_short_ones_last_a_second() {
        let text = "So to go back, all we need is the score?";
        let w = timed(text, 0.25);
        let c = flow(text, 0.0, 2.5, Some(&w), MAX_LINE);
        assert_eq!(c[0].start, 0.0);
        assert!(
            (c.last().unwrap().end - w.last().unwrap().end).abs() < 1e-9 || c.last().unwrap().end - c.last().unwrap().start >= MIN_DURATION - 1e-9
        );
        assert!(c.iter().all(|q| !q.words.is_empty()));
        // a brief cue grows to a second without reaching the next
        let mut cues = vec![
            Cue { start: 0.0, end: 0.4, text: "Yes.".into(), words: vec![] },
            Cue { start: 0.7, end: 2.0, text: "And then?".into(), words: vec![] },
        ];
        settle(&mut cues, 2.0);
        assert!((cues[0].end - (0.7 - GAP)).abs() < 1e-9, "{:?}", cues[0]);
    }

    #[test]
    fn reading_speed_is_measured() {
        let c = Cue { start: 0.0, end: 1.0, text: "Twenty characters, ok\nand more".into(), words: vec![] };
        assert_eq!(c.chars(), 29);
        assert!((c.cps() - 29.0).abs() < 1e-9);
        assert!(c.cps() > Style::default().max_cps);
    }

    #[test]
    fn split_and_merge_round_trip() {
        let text = "The solution is Gaussian: the mean shrinks";
        let w = timed(text, 0.3);
        let c = flow(text, 0.0, 2.1, Some(&w), MAX_LINE);
        let all = c.iter().skip(1).fold(c[0].clone(), |a, b| merge(&a, b, MAX_LINE));
        let (a, b) = split(&all, 4, MAX_LINE).unwrap();
        assert_eq!(a.text.replace('\n', " "), "The solution is Gaussian:");
        assert_eq!(b.start, w[4].start, "the second part starts with its first word");
        assert!(a.end < b.start);
        let m = merge(&a, &b, MAX_LINE);
        assert_eq!(m.text.replace('\n', " "), text);
        assert!(split(&m, 0, MAX_LINE).is_none() && split(&m, 99, MAX_LINE).is_none());
    }

    #[test]
    fn subtitles_carry_exact_times_and_word_timing() {
        let w = timed("Hello there world", 0.5);
        let c = vec![Cue { start: 1.25, end: 3.5, text: "Hello there\nworld".into(), words: w }];
        assert_eq!(subtitles(&c, "srt", false), "1\n00:00:01,250 --> 00:00:03,500\nHello there\nworld\n\n");
        let v = subtitles(&c, "vtt", true);
        assert!(v.starts_with("WEBVTT\n\n00:00:01.250 --> 00:00:03.500\n"));
        assert!(v.contains("Hello <00:00:00.500>there\n<00:00:01.000>world"), "{v}");
        assert_eq!(
            subtitles(&[Cue { start: 3723.5, end: 3724.0, text: "x".into(), words: vec![] }], "srt", false).lines().nth(1),
            Some("01:02:03,500 --> 01:02:04,000")
        );
    }

    #[test]
    fn modes_placements_and_style_round_trip() {
        assert_eq!(Mode::parse("Roll-up"), Some(Mode::RollUp));
        assert_eq!(Mode::parse("paint_on"), Some(Mode::PaintOn));
        assert_eq!(Placement::parse("lower third"), Some(Placement::LowerThird));
        let mut c = Captions::default();
        assert!(c.is_default());
        c.style.placement = Placement::Subtitle;
        c.style.highlight = Highlight::Word;
        c.edited.push(Edited { line: Some(3), script: None, cues: vec![Cue { start: 0.0, end: 1.0, text: "x".into(), words: vec![] }] });
        let back: Captions = serde_json::from_value(serde_json::to_value(&c).unwrap()).unwrap();
        assert_eq!(back, c);
        assert!(c.edits(Some(3), None).is_some() && c.edits(Some(4), None).is_none());
    }

    #[test]
    fn consecutive_cues_keep_a_gap() {
        let words = timed("one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen.", 0.3);
        let text: Vec<&str> = words.iter().map(|w| w.text.as_str()).collect();
        let mut tight = words.clone();
        // words back to back, no pause between them
        for w in &mut tight {
            w.end = w.start + 0.3;
        }
        let c = flow(&text.join(" "), 0.0, 5.0, Some(&tight), 20);
        assert!(c.len() > 1);
        for p in c.windows(2) {
            assert!(p[1].start - p[0].end >= GAP - 1e-9, "{p:?}");
        }
    }
}
