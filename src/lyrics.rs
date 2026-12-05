//! Synced lyrics (`cook/design/sohrus-extras.md` item 1): the current line of the playing track from LRCLIB, in the
//! media panel's band and the closed media pill. Off costs nothing. On, each new track asks lrclib.net once on a
//! short-lived worker (the weather fetch's pattern); the lines stay in RAM only, for the current track and the last
//! three, and are dropped when the switch turns off. The host asks for one deadline per line change, only while the
//! track plays and a pill or the Media panel shows (`Lyrics::tick`).

use crate::{
    chan::{Receiver, Sender, channel},
    media::Track,
    motion::{self, Tween},
    weather::{encode, group, number, string_with, value},
};
use std::{
    collections::VecDeque,
    sync::Arc,
    time::{Duration, Instant},
};

const HOST: &str = "lrclib.net";
/// Caps: a bigger answer, more lines or a longer line means no lyrics for that track.
const MAX_BODY: usize = 256 * 1024;
const MAX_LINES: usize = 1500;
const MAX_CHARS: usize = 200;
/// The current track's lines plus the last three, so skipping back does not ask again.
const KEPT: usize = 4;
/// Thread message that only wakes the host loop; the answer waits in the channel.
const WAKE: u32 = windows::Win32::UI::WindowsAndMessaging::WM_APP + 56;
/// One second in WinRT 100 ns ticks.
const SECOND: i64 = 10_000_000;

/// One timed line: milliseconds from the track's start, and its text (empty for an instrumental gap).
#[derive(Clone, Debug, PartialEq)]
pub struct Cue {
    pub at: i64,
    pub text: String,
}

/// `mm:ss`, `mm:ss.x`, `mm:ss.xx` or `mm:ss.xxx` in milliseconds.
fn stamp(tag: &str) -> Option<i64> {
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let (minutes, rest) = tag.split_once(':')?;
    let (seconds, fraction) = rest.split_once('.').unwrap_or((rest, ""));
    if !digits(minutes) || !digits(seconds) || !(fraction.is_empty() || digits(fraction)) {
        return None;
    }
    let millis = format!("{fraction:0<3}");
    Some(
        minutes.parse::<i64>().ok()? * 60_000
            + seconds.parse::<i64>().ok()? * 1000
            + millis[..3].parse::<i64>().ok()?,
    )
}

/// LRC text to cues sorted by time: several stamps may share a line, `[offset:ms]` shifts every stamp (positive
/// is earlier), other tags are skipped and a duplicate stamp keeps its first line. None over a cap or with no
/// words at all.
pub fn parse(lrc: &str) -> Option<Vec<Cue>> {
    let (mut cues, mut offset) = (Vec::new(), 0i64);
    for line in lrc.lines() {
        let (mut rest, mut stamps) = (line.trim(), Vec::new());
        while let Some(tag) = rest.strip_prefix('[') {
            let Some(end) = tag.find(']') else { break };
            if let Some(at) = stamp(&tag[..end]) {
                stamps.push(at);
            } else if let Some(shift) = tag[..end].strip_prefix("offset:") {
                offset = shift.trim().parse().unwrap_or(0);
            }
            rest = tag[end + 1..].trim_start();
        }
        let text = rest.trim();
        if text.chars().count() > MAX_CHARS {
            return None;
        }
        for at in stamps {
            cues.push(Cue {
                at,
                text: text.to_owned(),
            });
        }
        if cues.len() > MAX_LINES {
            return None;
        }
    }
    cues.sort_by_key(|cue| cue.at); // stable: the first of equal stamps stays first
    cues.dedup_by_key(|cue| cue.at);
    for cue in &mut cues {
        cue.at = (cue.at - offset).max(0);
    }
    cues.iter().any(|cue| !cue.text.is_empty()).then_some(cues)
}

/// The cue showing at `ms`: the last one at or before it; none before the first.
pub fn cue_at(cues: &[Cue], ms: i64) -> Option<usize> {
    cues.partition_point(|cue| cue.at <= ms).checked_sub(1)
}

/// When the next cue after `ms` starts.
fn next_at(cues: &[Cue], ms: i64) -> Option<i64> {
    cues.get(cues.partition_point(|cue| cue.at <= ms))
        .map(|cue| cue.at)
}

/// What one lookup sends: the track's title, artist, album and whole-second length (0 unknown).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Query {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub secs: i64,
}
impl Query {
    pub fn of(track: &Track) -> Self {
        let length = track.timeline.end - track.timeline.start;
        Self {
            title: track.title.clone(),
            artist: track.artist.clone(),
            album: track.album.clone(),
            secs: if length > 0 {
                (length + SECOND / 2) / SECOND
            } else {
                0
            },
        }
    }
    /// The exact lookup; none without an album or a length (then only the search runs).
    fn get_path(&self) -> Option<String> {
        if self.album.is_empty() || self.secs <= 0 {
            return None;
        }
        let mut path = String::from("/api/get?track_name=");
        encode(&mut path, &self.title);
        path.push_str("&artist_name=");
        encode(&mut path, &self.artist);
        path.push_str("&album_name=");
        encode(&mut path, &self.album);
        path.push_str(&format!("&duration={}", self.secs));
        Some(path)
    }
    fn search_path(&self) -> String {
        let mut path = String::from("/api/search?track_name=");
        encode(&mut path, &self.title);
        path.push_str("&artist_name=");
        encode(&mut path, &self.artist);
        path
    }
}

/// The synced lyrics of one LRCLIB record; none for an instrumental or a record without synced text.
fn synced(record: &str) -> Option<Vec<Cue>> {
    if value(record, "instrumental").is_some_and(|v| v.starts_with("true")) {
        return None;
    }
    parse(&string_with(value(record, "syncedLyrics")?, '\n')?)
}

/// The first search result within 2 s of the track's length (any, with no length) that has synced lyrics.
fn from_search(json: &str, secs: i64) -> Option<Vec<Cue>> {
    let mut rest = json.trim_start().strip_prefix('[')?;
    loop {
        rest = rest.trim_start().trim_start_matches(',').trim_start();
        let record = group(rest)?;
        rest = &rest[record.len()..];
        let length = value(record, "duration").and_then(number);
        if (secs <= 0 || length.is_some_and(|d| (d - secs as f64).abs() <= 2.0))
            && let Some(cues) = synced(record)
        {
            return Some(cues);
        }
    }
}

/// The worker's lookup: the exact record, else the search (a 404, no album or no length).
fn fetch(query: &Query) -> Option<Vec<Cue>> {
    let get = |path: &str| crate::weather_os::get(HOST, path, MAX_BODY).ok();
    if let Some(body) = query.get_path().as_deref().and_then(get) {
        return synced(&body);
    }
    from_search(&get(&query.search_path())?, query.secs)
}

type Key = (String, String);
type Lines = Option<Arc<[Cue]>>;

/// The host's lyrics state. Every field is empty while the switch is off.
pub struct Lyrics {
    host: u32,
    done: Sender<(u64, Lines)>,
    results: Receiver<(u64, Lines)>,
    /// The lookup in flight for `key` (0 none); a later track's answer never lands on another.
    asked: u64,
    next_id: u64,
    key: Option<Key>,
    /// Lookups done, newest last; `None` lines mean the track has none.
    kept: VecDeque<(Key, Lines)>,
    /// The cue drawn, its text and the one it replaced.
    shown: Option<usize>,
    pub line: String,
    pub prev: String,
    /// 0 to 1 over a line change; at rest 1.
    pub slide: Tween,
    /// 0 to 1 as the pill and panel make room for a track with lyrics.
    pub band: Tween,
    due: Option<Instant>,
}

impl Lyrics {
    /// Created on the host thread, whose id the workers wake.
    pub fn new() -> Self {
        let (done, results) = channel(usize::MAX);
        Self {
            // SAFETY: plain query of the calling thread's id.
            host: unsafe { windows::Win32::System::Threading::GetCurrentThreadId() },
            done,
            results,
            asked: 0,
            next_id: 1,
            key: None,
            kept: VecDeque::new(),
            shown: None,
            line: String::new(),
            prev: String::new(),
            slide: Tween::rest(1.0),
            band: Tween::rest(0.0),
            due: None,
        }
    }

    /// The switch is off, the Media tab is off or nothing plays: drop the track, its lines and any lookup.
    /// With `forget` (the switch itself) the kept tracks go too.
    pub fn clear(&mut self, forget: bool) {
        if forget {
            self.kept.clear();
        }
        self.asked = 0;
        self.key = None;
        self.snap(None);
        self.band = Tween::rest(0.0);
        self.due = None;
    }

    fn lines(&self) -> Option<&Arc<[Cue]>> {
        let key = self.key.as_ref()?;
        self.kept.iter().find(|(kept, _)| kept == key)?.1.as_ref()
    }

    /// Makes `track` current: kept lines show at once, else one lookup starts (a worker spawn that fails counts
    /// as no lyrics). False when the track did not change.
    fn follow(&mut self, track: &Track) -> bool {
        if self
            .key
            .as_ref()
            .is_some_and(|(title, artist)| *title == track.title && *artist == track.artist)
        {
            return false;
        }
        let query = Query::of(track);
        let key = (query.title.clone(), query.artist.clone());
        self.key = Some(key.clone());
        self.snap(None);
        if let Some(at) = self.kept.iter().position(|(kept, _)| *kept == key) {
            let entry = self.kept.remove(at).expect("found above");
            self.kept.push_back(entry);
            self.asked = 0;
        } else {
            self.asked = self.next_id;
            self.next_id += 1;
            let (id, done, host) = (self.asked, self.done.clone(), self.host);
            let spawned = std::thread::Builder::new()
                .name("roqa-lyrics".into())
                .spawn(move || {
                    let lines = fetch(&query).map(Arc::from);
                    if done.send((id, lines)).is_ok() {
                        let _ = crate::native_window::post_wake(host, WAKE);
                    }
                })
                .is_ok();
            if !spawned {
                self.land(self.asked, None);
            }
        }
        self.aim_band();
        true
    }

    /// A worker's answer: kept for the current track when it is that track's, dropped otherwise.
    fn land(&mut self, id: u64, lines: Lines) -> bool {
        if id == 0 || id != self.asked {
            return false;
        }
        self.asked = 0;
        let Some(key) = self.key.clone() else {
            return false;
        };
        if self.kept.len() >= KEPT {
            self.kept.pop_front();
        }
        self.kept.push_back((key, lines));
        self.aim_band();
        true
    }

    fn aim_band(&mut self) {
        let to = if self.lines().is_some() { 1.0 } else { 0.0 };
        self.band.retarget(to, motion::SETTLE_TIME, motion::SETTLE);
    }

    /// Shows cue `index` at once, no slide.
    fn snap(&mut self, index: Option<usize>) {
        self.shown = index;
        self.line = self.text(index);
        self.prev.clear();
        self.slide = Tween::rest(1.0);
    }

    fn text(&self, index: Option<usize>) -> String {
        index
            .and_then(|at| self.lines()?.get(at))
            .map_or_else(String::new, |cue| cue.text.clone())
    }

    /// One host pass with the switch on: takes answers, follows `track` and moves the line to its position `ticks`
    /// (WinRT time). The next line change becomes the deadline only while `visible` and playing. True when what
    /// draws changed (a repaint, and frames while `running`).
    pub fn tick(&mut self, track: &Track, ticks: i64, visible: bool, now: Instant) -> bool {
        let mut changed = self.follow(track);
        while let Ok((id, lines)) = self.results.try_recv() {
            changed |= self.land(id, lines);
        }
        let Some(cues) = self.lines().cloned() else {
            self.due = None;
            return changed;
        };
        let ms = (track.position(ticks) - track.timeline.start) / 10_000;
        let index = cue_at(&cues, ms);
        if index != self.shown {
            // The next line slides in; a seek, a skip back or a return to a hidden pill snaps.
            let next = index.is_some_and(|at| self.shown.map_or(at == 0, |was| at == was + 1));
            if next && visible {
                let text = self.text(index);
                self.prev = std::mem::replace(&mut self.line, text);
                self.shown = index;
                self.slide = Tween::rest(0.0);
                self.slide.retarget(1.0, motion::SETTLE_TIME, motion::SLIDE);
            } else {
                self.snap(index);
            }
            changed = true;
        }
        let rate = track.rate;
        self.due = next_at(&cues, ms)
            .filter(|_| visible && track.playing && rate > 0.0)
            .map(|at| now + Duration::from_secs_f64((at - ms) as f64 / 1000.0 / rate));
        changed
    }

    pub fn due(&self) -> Option<Instant> {
        self.due
    }

    pub fn running(&self, now: Instant) -> bool {
        self.slide.running(now) || self.band.running(now)
    }

    /// What draws at `now`, or none while no track has lyrics.
    pub fn scene(&self, now: Instant) -> Option<Scene<'_>> {
        let band = self.band.value(now);
        (band > 0.0).then(|| Scene {
            band,
            line: &self.line,
            prev: &self.prev,
            slide: self.slide.value(now),
        })
    }
}

/// One frame of the lyric line (`graphics::media`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scene<'a> {
    /// How far the pill and panel have made room, 0 to 1.
    pub band: f32,
    pub line: &'a str,
    pub prev: &'a str,
    /// The line change, 0 to 1; 1 at rest.
    pub slide: f32,
}
impl<'a> Scene<'a> {
    /// The two lines as (text, rise in DIP, alpha): the outgoing one moves 0 to -14 and is gone by 60 %, the
    /// incoming one moves +14 to 0.
    pub fn lines(&self) -> [(&'a str, f32, f32); 2] {
        let p = self.slide.clamp(0.0, 1.0);
        [
            (self.prev, -14.0 * p, 1.0 - (p / 0.6).min(1.0)),
            (self.line, 14.0 * (1.0 - p), p),
        ]
    }
    /// How far the pill shows the title instead (an instrumental gap or before the first line), 0 to 1.
    pub fn gap(&self) -> f32 {
        let p = self.slide.clamp(0.0, 1.0);
        match (self.prev.is_empty(), self.line.is_empty()) {
            (_, true) if p >= 1.0 => 1.0,
            (true, true) => 1.0,
            (false, true) => p,
            (true, false) => 1.0 - p,
            (false, false) => 0.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cue(at: i64, text: &str) -> Cue {
        Cue {
            at,
            text: text.into(),
        }
    }

    #[test]
    fn lrc_parses_stamps_offsets_blanks_and_duplicates() {
        let lrc = "[ar:Someone]\n[offset:500]\n[00:12.30][01:02.5]Chorus line\n\n[00:05.00]First\n[00:05.00]Dup\n\
                   [00:20.123]  \n[00:30]طلع البدر علينا\nno stamp here\n[bad:xx]text";
        let cues = parse(lrc).unwrap();
        assert_eq!(
            cues,
            vec![
                cue(4_500, "First"),
                cue(11_800, "Chorus line"),
                cue(19_623, ""),
                cue(29_500, "طلع البدر علينا"),
                cue(62_000, "Chorus line"),
            ]
        );
        assert_eq!(parse("[00:01.00]\n[00:02.00]"), None, "no words");
        assert_eq!(parse("plain text"), None);
    }

    #[test]
    fn caps_mean_no_lyrics() {
        let long = format!("[00:01.00]{}", "a".repeat(MAX_CHARS + 1));
        assert_eq!(parse(&long), None);
        let many: String = (0..=MAX_LINES)
            .map(|i| format!("[{:02}:{:02}.00]x\n", i / 60, i % 60))
            .collect();
        assert_eq!(parse(&many), None);
        let fits: String = (0..MAX_LINES)
            .map(|i| format!("[{:02}:{:02}.00]x\n", i / 60, i % 60))
            .collect();
        assert_eq!(parse(&fits).map(|c| c.len()), Some(MAX_LINES));
    }

    #[test]
    fn the_cue_follows_the_position_around_boundaries_and_back() {
        let cues = [cue(1000, "a"), cue(2000, "b"), cue(5000, "")];
        assert_eq!(cue_at(&cues, 0), None);
        assert_eq!(cue_at(&cues, 999), None);
        assert_eq!(cue_at(&cues, 1000), Some(0));
        assert_eq!(cue_at(&cues, 1999), Some(0));
        assert_eq!(cue_at(&cues, 2000), Some(1));
        assert_eq!(cue_at(&cues, 9000), Some(2));
        assert_eq!(cue_at(&cues, 1500), Some(0), "a backwards seek");
        assert_eq!(next_at(&cues, 1500), Some(2000));
        assert_eq!(next_at(&cues, 5000), None);
    }

    #[test]
    fn queries_are_encoded_and_the_exact_lookup_needs_album_and_length() {
        let mut query = Query {
            title: "Ya Habibi & Co".into(),
            artist: "عمرو".into(),
            album: String::new(),
            secs: 201,
        };
        assert_eq!(query.get_path(), None);
        assert_eq!(
            query.search_path(),
            "/api/search?track_name=Ya%20Habibi%20%26%20Co&artist_name=%D8%B9%D9%85%D8%B1%D9%88"
        );
        query.album = "Best?".into();
        assert_eq!(
            query.get_path().unwrap(),
            "/api/get?track_name=Ya%20Habibi%20%26%20Co&artist_name=%D8%B9%D9%85%D8%B1%D9%88&album_name=Best%3F&duration=201"
        );
    }

    #[test]
    fn records_give_synced_lines_only() {
        let get = r#"{"id":1,"instrumental":false,"plainLyrics":"x","syncedLyrics":"[00:01.00]Hi \"you\"\n[00:02.00]م"}"#;
        assert_eq!(
            synced(get).unwrap(),
            vec![cue(1000, "Hi \"you\""), cue(2000, "م")]
        );
        assert_eq!(
            synced(r#"{"instrumental":true,"syncedLyrics":"[00:01.00]x"}"#),
            None
        );
        assert_eq!(
            synced(r#"{"instrumental":false,"syncedLyrics":null}"#),
            None
        );
        let search = r#"[{"duration":150.0,"syncedLyrics":"[00:01.00]far"},
            {"duration":200.9,"syncedLyrics":null},{"duration":199.0,"syncedLyrics":"[00:01.00]near"}]"#;
        assert_eq!(
            from_search(search, 202),
            None,
            "199 is 3 s off, 200.9 has none"
        );
        assert_eq!(from_search(search, 200).unwrap()[0].text, "near");
        assert_eq!(from_search(search, 0).unwrap()[0].text, "far");
        assert_eq!(from_search("[]", 200), None);
    }

    fn lyrics_with(cues: Vec<Cue>) -> Lyrics {
        let mut lyrics = Lyrics::new();
        lyrics.key = Some(("Song".into(), "Artist".into()));
        lyrics.asked = 7;
        assert!(lyrics.land(7, Some(Arc::from(cues))));
        lyrics
    }

    /// A track at `ms`, playing at `rate` (0 paused); position ticks are read at time 0.
    fn at(ms: i64, rate: f64) -> Track {
        Track {
            title: "Song".into(),
            artist: "Artist".into(),
            playing: rate > 0.0,
            rate: rate.max(1.0),
            timeline: crate::media::Timeline {
                start: 0,
                end: 600 * SECOND,
                position: ms * 10_000,
                updated: 0,
            },
            ..Track::default()
        }
    }

    #[test]
    fn a_stale_answer_after_a_track_change_is_dropped() {
        let mut lyrics = Lyrics::new();
        lyrics.key = Some(("Old".into(), "A".into()));
        lyrics.asked = 3;
        // The track changed: a new lookup id replaces 3.
        lyrics.key = Some(("New".into(), "A".into()));
        lyrics.asked = 4;
        assert!(!lyrics.land(3, Some(Arc::from(vec![cue(0, "old words")]))));
        assert!(lyrics.lines().is_none());
        assert!(
            lyrics.land(4, None),
            "no lyrics is kept too, so it is not asked again"
        );
        assert!(lyrics.lines().is_none());
        assert_eq!(lyrics.kept.len(), 1);
    }

    #[test]
    fn lines_slide_forward_snap_on_seek_and_only_wake_while_shown_and_playing() {
        let mut lyrics = lyrics_with(vec![cue(1000, "one"), cue(2000, "two"), cue(9000, "three")]);
        let now = Instant::now();
        assert!(
            !lyrics.tick(&at(500, 1.0), 0, true, now),
            "before the first line"
        );
        assert_eq!(lyrics.due(), Some(now + Duration::from_millis(500)));
        assert!(lyrics.tick(&at(1000, 1.0), 0, true, now));
        assert_eq!(lyrics.line, "one");
        assert!(lyrics.tick(&at(2000, 1.0), 0, true, now));
        assert_eq!((lyrics.prev.as_str(), lyrics.line.as_str()), ("one", "two"));
        assert!(lyrics.slide.running(Instant::now()));
        // A seek back snaps with no slide.
        assert!(lyrics.tick(&at(1500, 1.0), 0, true, now));
        assert_eq!((lyrics.prev.as_str(), lyrics.line.as_str()), ("", "one"));
        assert!(!lyrics.slide.running(now));
        // At double speed the wait halves; paused or hidden there is no deadline.
        lyrics.tick(&at(1500, 2.0), 0, true, now);
        assert_eq!(lyrics.due(), Some(now + Duration::from_millis(250)));
        lyrics.tick(&at(1500, 0.0), 0, true, now);
        assert_eq!(lyrics.due(), None);
        lyrics.tick(&at(1500, 1.0), 0, false, now);
        assert_eq!(lyrics.due(), None);
        lyrics.clear(true);
        assert_eq!(
            (lyrics.due(), lyrics.kept.len(), lyrics.line.as_str()),
            (None, 0, "")
        );
    }

    #[test]
    #[ignore = "network: asks lrclib.net"]
    fn a_real_track_with_arabic_lines_has_synced_lyrics() {
        let query = Query {
            title: "Callin' U".into(),
            artist: "Elyanna".into(),
            album: String::new(),
            secs: 117,
        };
        let cues = fetch(&query).expect("synced lyrics");
        let arabic = |c: char| ('\u{0600}'..='\u{06FF}').contains(&c);
        assert!(cues.iter().any(|cue| cue.text.chars().any(arabic)));
    }

    #[test]
    fn the_tallest_media_panel_fits_the_notch_window() {
        use crate::layout::{LYRIC_BAND, NOTCH_EXPANDED, NOTCH_WINDOW};
        // The band, a notice footer (its plate 4 below the controls, 44 high, 10 under it), the open overshoot
        // and the 32 DIP rail below the body.
        let panel = NOTCH_EXPANDED.height + LYRIC_BAND + 4.0 + 44.0 + 10.0;
        assert!(30.0 + (panel - 30.0) * 1.07 + 32.0 <= NOTCH_WINDOW.1 as f32);
    }

    #[test]
    fn the_gap_shows_the_title_and_lines_cross_fade() {
        let scene = |prev, line, slide| Scene {
            band: 1.0,
            line,
            prev,
            slide,
        };
        assert_eq!(scene("", "", 1.0).gap(), 1.0);
        assert_eq!(scene("a", "", 0.5).gap(), 0.5);
        assert_eq!(scene("", "a", 0.25).gap(), 0.75);
        assert_eq!(scene("a", "b", 0.5).gap(), 0.0);
        let [out, inc] = scene("a", "b", 0.6).lines();
        assert_eq!(out.2, 0.0, "gone by 60 %");
        assert!((out.1 + 8.4).abs() < 1e-4 && (inc.1 - 5.6).abs() < 1e-4);
        assert_eq!(scene("a", "b", 1.0).lines()[1], ("b", 0.0, 1.0));
    }
}
