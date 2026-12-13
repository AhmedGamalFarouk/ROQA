//! The tasbih counter (`cook/design/muslim-features.md` E): the phrase, the count and the words the Dhikr page shows.
//! Pure rules; a count and a phrase number are the only state, kept in the store, never any text. Also the Adhkar
//! feature's pure half: the random slots and phrases, the morning and evening reading lists and their counts.

/// The four phrases the page offers and each one's target (0 is free counting). Latin letters only.
pub const PHRASES: [(&str, u32); 4] = [
    ("SubhanAllah", 33),
    ("Alhamdulillah", 33),
    ("Allahu akbar", 34),
    ("Free", 0),
];
/// The counter stops here, so the page's big number always fits.
pub const MAX: u32 = 99_999;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Count {
    pub phrase: u8,
    pub n: u32,
}

impl Count {
    pub fn tap(self) -> Count {
        Count {
            n: (self.n + 1).min(MAX),
            ..self
        }
    }
    /// A chip: that phrase, counting from zero again.
    pub fn pick(self, phrase: usize) -> Count {
        Count {
            phrase: phrase.min(PHRASES.len() - 1) as u8,
            n: 0,
        }
    }
    pub fn reset(self) -> Count {
        Count { n: 0, ..self }
    }
    pub fn name(self) -> &'static str {
        PHRASES[usize::from(self.phrase)].0
    }
    fn target(self) -> u32 {
        PHRASES[usize::from(self.phrase)].1
    }
    pub fn done(self) -> bool {
        self.target() > 0 && self.n >= self.target()
    }
    /// The line under the phrase once a count is done: the bead says "tap" by its shape before that.
    pub fn helper(self) -> &'static str {
        match (self.n, self.done()) {
            (0, _) => "",
            (_, true) => "Done. Tap to go on.",
            _ => "",
        }
    }
    /// The caption under the big number.
    pub fn caption(self) -> String {
        match self.target() {
            0 => "no limit".into(),
            target => format!("of {target}"),
        }
    }
    /// How full the progress track is, 0 to 1 (a free count has none).
    pub fn share(self) -> f32 {
        match self.target() {
            0 => 0.0,
            target => (self.n as f32 / target as f32).min(1.0),
        }
    }
    /// The store line value, `phrase:count`; nothing at the start state.
    pub fn line(self) -> Option<String> {
        (self != Count::default()).then(|| format!("{}:{}", self.phrase, self.n))
    }
    /// Reads `line` back; junk keeps the start state.
    pub fn from_line(line: &str) -> Count {
        let Some((phrase, n)) = line.split_once(':') else {
            return Count::default();
        };
        match (phrase.parse::<usize>(), n.parse::<u32>()) {
            (Ok(phrase), Ok(n)) if phrase < PHRASES.len() => Count {
                phrase: phrase as u8,
                n: n.min(MAX),
            },
            _ => Count::default(),
        }
    }
}

/// What the page's header offers beside Reset: the reading list the prayers say is due now (Morning from Fajr to
/// Dhuhr, Evening from Asr to Isha), or, while there are no prayer times, the Prayer tab's own message and action.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Entry {
    #[default]
    None,
    Open(bool),
    Message(&'static str, crate::weather::Action),
}

impl Entry {
    /// From the Prayer page's view: no times says why (and what to do), else the window the current prayer opens.
    pub fn of(prayer: &crate::prayer_tab::View) -> Entry {
        if let Some(message) = prayer.message {
            return Entry::Message(message, prayer.action);
        }
        match prayer.rows.iter().position(|row| row.current) {
            Some(0) => Entry::Open(false),
            Some(2 | 3) => Entry::Open(true),
            _ => Entry::None,
        }
    }
}

/// What the page draws: ready text, the chosen chip, and the bead's press and the track's fill at this frame.
pub struct View {
    pub entry: Entry,
    pub count: String,
    pub caption: String,
    pub name: &'static str,
    pub helper: &'static str,
    pub chosen: usize,
    pub counting: bool,
    /// The phrase has a target, so the bead has a progress track.
    pub track: bool,
    pub press: f32,
    pub fill: f32,
    /// The count and helper this one replaces, fading out as `swap` goes 0 to 1 (1 at rest).
    pub old_count: String,
    pub old_helper: &'static str,
    pub swap: f32,
}

impl Count {
    pub fn view(self, press: f32, fill: f32, old: Count, swap: f32) -> View {
        View {
            entry: Entry::None,
            old_count: old.n.to_string(),
            old_helper: old.helper(),
            swap,
            count: self.n.to_string(),
            caption: self.caption(),
            name: self.name(),
            helper: self.helper(),
            chosen: usize::from(self.phrase),
            counting: self.n > 0,
            track: self.target() > 0,
            press,
            fill,
        }
    }
}

/// How many random dhikr a day the setting offers (0 is off).
pub const RANDOMS: [u8; 4] = [0, 2, 4, 6];
/// The random dhikr show between 9 and 21; each of N bands of that span holds one slot in its middle 80%.
const DAY_START: i32 = 9 * 3600;
const DAY_LEN: i32 = 12 * 3600;
/// No random dhikr within this many seconds of a prayer time.
pub const KEEP_OUT: i32 = 10 * 60;
/// A slot this much later than its time (after a sleep) is skipped, not shown stale.
pub const STALE: i32 = 5 * 60;

/// splitmix64: a small integer hash, so the day's slots and phrases never change on a restart and need no crate.
fn mix(x: u64) -> u64 {
    let mut z = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// The day's random slots, in seconds since local midnight, one per band, seeded by the date number.
pub fn slots(day: i64, n: u8) -> Vec<i32> {
    let n = i32::from(n);
    if n == 0 {
        return Vec::new();
    }
    let band = DAY_LEN / n;
    (0..n)
        .map(|i| {
            let hash = mix((day as u64).wrapping_mul(16).wrapping_add(i as u64));
            DAY_START + i * band + band / 10 + (hash % (band * 8 / 10) as u64) as i32
        })
        .collect()
}

/// The first of today's slots after `secs` that keeps `KEEP_OUT` clear of every prayer time (a slot in a keep-out
/// is dropped, not moved).
pub fn next_slot(day: i64, n: u8, secs: i32, prayers: &[i32]) -> Option<i32> {
    slots(day, n)
        .into_iter()
        .find(|&at| at > secs && prayers.iter().all(|&p| (at - p).abs() > KEEP_OUT))
}

/// A pool phrase for the slot at `at` on `day`, never the `last` one shown.
pub fn pick(day: i64, at: i32, last: Option<usize>) -> usize {
    let n = POOL.len();
    let chosen =
        (mix((day as u64).wrapping_mul(1 << 20).wrapping_add(at as u64)) % n as u64) as usize;
    if Some(chosen) == last {
        (chosen + 1) % n
    } else {
        chosen
    }
}

/// The random notice's two lines: the phrase, then its meaning.
pub fn random_text(phrase: usize) -> String {
    let (arabic, meaning) = POOL[phrase % POOL.len()];
    format!("{arabic}\n{meaning}")
}

/// The random pool: the Arabic with its harakat, and the meaning in 7 words or fewer. Sources are from the standard
/// collections (Hisn al-Muslim, Riyad as-Salihin) and need proofing against the printed books.
pub const POOL: [(&str, &str); 13] = [
    // Bukhari, Muslim
    ("سُبْحَانَ اللَّهِ", "Glory be to Allah"),
    // Muslim
    ("الْحَمْدُ لِلَّهِ", "All praise belongs to Allah"),
    // Bukhari, Muslim
    ("اللَّهُ أَكْبَرُ", "Allah is the Greatest"),
    // Tirmidhi
    ("لَا إِلَٰهَ إِلَّا اللَّهُ", "There is no god but Allah"),
    // Bukhari
    ("سُبْحَانَ اللَّهِ وَبِحَمْدِهِ", "Glory and praise to Allah"),
    // Bukhari, Muslim
    ("سُبْحَانَ اللَّهِ الْعَظِيمِ", "Glory to Allah, the Magnificent"),
    // Muslim
    ("أَسْتَغْفِرُ اللَّهَ", "I ask Allah for forgiveness"),
    // Bukhari, Muslim
    ("لَا حَوْلَ وَلَا قُوَّةَ إِلَّا بِاللَّهِ", "No power or might but Allah's"),
    // Quran 3:173
    ("حَسْبُنَا اللَّهُ وَنِعْمَ الْوَكِيلُ", "Allah is enough for us"),
    // Abu Dawud, Tirmidhi
    (
        "رَبِّ اغْفِرْ لِي وَتُبْ عَلَيَّ",
        "Lord, forgive me and accept my repentance",
    ),
    // Tirmidhi
    (
        "يَا مُقَلِّبَ الْقُلُوبِ ثَبِّتْ قَلْبِي عَلَىٰ دِينِكَ",
        "Keep my heart firm in faith",
    ),
    // Quran 20:114
    ("رَبِّ زِدْنِي عِلْمًا", "Lord, increase me in knowledge"),
    // Bukhari
    (
        "اللَّهُمَّ صَلِّ عَلَىٰ مُحَمَّدٍ وَعَلَىٰ آلِ مُحَمَّدٍ",
        "Bless Muhammad and his family",
    ),
];

/// One dhikr of a reading list: the opening words (ending in `…` when it goes on; the page counts, it does not
/// teach text), its meaning and how many times it is said.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Item {
    pub arabic: &'static str,
    pub meaning: &'static str,
    pub count: u8,
}

const fn item(arabic: &'static str, meaning: &'static str, count: u8) -> Item {
    Item {
        arabic,
        meaning,
        count,
    }
}

// Reading lists, counts as in Hisn al-Muslim. Left out on purpose (graded weak or disputed, or no clear count):
// "Allahumma inni asbahtu ushhiduka", "Hasbiya Allah" x7 and "Salawat" x10.
// Quran 2:255; al-Hakim
const KURSI: Item = item("اللَّهُ لَا إِلَٰهَ إِلَّا هُوَ الْحَيُّ الْقَيُّومُ …", "Ayat al-Kursi", 1);
// Abu Dawud, Tirmidhi
const IKHLAS: Item = item("قُلْ هُوَ اللَّهُ أَحَدٌ", "Surah al-Ikhlas", 3);
const FALAQ: Item = item("قُلْ أَعُوذُ بِرَبِّ الْفَلَقِ", "Surah al-Falaq", 3);
const NAS: Item = item("قُلْ أَعُوذُ بِرَبِّ النَّاسِ", "Surah an-Nas", 3);
// Muslim
const KINGDOM_AM: Item = item(
    "أَصْبَحْنَا وَأَصْبَحَ الْمُلْكُ لِلَّهِ",
    "Morning and the kingdom are Allah's",
    1,
);
const KINGDOM_PM: Item = item(
    "أَمْسَيْنَا وَأَمْسَى الْمُلْكُ لِلَّهِ",
    "Evening and the kingdom are Allah's",
    1,
);
// Tirmidhi
const BY_YOU_AM: Item = item(
    "اللَّهُمَّ بِكَ أَصْبَحْنَا وَبِكَ أَمْسَيْنَا",
    "By You we reach morning and evening",
    1,
);
const BY_YOU_PM: Item = item(
    "اللَّهُمَّ بِكَ أَمْسَيْنَا وَبِكَ أَصْبَحْنَا",
    "By You we reach evening and morning",
    1,
);
// Bukhari (Sayyid al-Istighfar)
const ISTIGHFAR: Item = item(
    "اللَّهُمَّ أَنْتَ رَبِّي لَا إِلَٰهَ إِلَّا أَنْتَ …",
    "The master of seeking forgiveness",
    1,
);
// Abu Dawud, Tirmidhi
const PLEASED: Item = item(
    "رَضِيتُ بِاللَّهِ رَبًّا وَبِالْإِسْلَامِ دِينًا …",
    "Pleased with Allah as my Lord",
    3,
);
// Abu Dawud, Tirmidhi
const NOTHING_HARMS: Item = item(
    "بِسْمِ اللَّهِ الَّذِي لَا يَضُرُّ مَعَ اسْمِهِ شَيْءٌ …",
    "In Allah's name, nothing can harm",
    3,
);
// Muslim
const GLORY: Item = item("سُبْحَانَ اللَّهِ وَبِحَمْدِهِ", "Glory and praise to Allah", 100);
// Abu Dawud, Ibn Majah
const NO_GOD: Item = item(
    "لَا إِلَٰهَ إِلَّا اللَّهُ وَحْدَهُ لَا شَرِيكَ لَهُ …",
    "There is no god but Allah",
    10,
);
// Abu Dawud, Ibn Majah
const PARDON: Item = item(
    "اللَّهُمَّ إِنِّي أَسْأَلُكَ الْعَفْوَ وَالْعَافِيَةَ …",
    "I ask You for pardon and wellbeing",
    1,
);
// Muslim, Tirmidhi
const REFUGE: Item = item(
    "أَعُوذُ بِكَلِمَاتِ اللَّهِ التَّامَّاتِ مِنْ شَرِّ مَا خَلَقَ",
    "I take refuge in Allah's perfect words",
    3,
);

pub const MORNING: [Item; 12] = [
    KURSI,
    IKHLAS,
    FALAQ,
    NAS,
    KINGDOM_AM,
    BY_YOU_AM,
    ISTIGHFAR,
    PLEASED,
    NOTHING_HARMS,
    GLORY,
    NO_GOD,
    PARDON,
];
pub const EVENING: [Item; 13] = [
    KURSI,
    IKHLAS,
    FALAQ,
    NAS,
    KINGDOM_PM,
    BY_YOU_PM,
    ISTIGHFAR,
    PLEASED,
    NOTHING_HARMS,
    GLORY,
    NO_GOD,
    PARDON,
    REFUGE,
];
const LONGEST: usize = EVENING.len();

pub fn list(evening: bool) -> &'static [Item] {
    if evening { &EVENING } else { &MORNING }
}

/// The one day's counts, one per item of each list (morning, evening): numbers only. A new local day starts at 0.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Progress {
    pub day: i64,
    pub counts: [[u8; LONGEST]; 2],
}

impl Progress {
    /// These counts if they are `day`'s, else a fresh day.
    pub fn on(self, day: i64) -> Progress {
        if self.day == day {
            self
        } else {
            Progress {
                day,
                ..Progress::default()
            }
        }
    }
    /// The store line value `day;morning counts;evening counts` (comma separated); nothing while all are 0.
    pub fn line(self) -> Option<String> {
        let csv = |counts: &[u8]| {
            counts
                .iter()
                .map(u8::to_string)
                .collect::<Vec<_>>()
                .join(",")
        };
        self.counts.iter().flatten().any(|&n| n > 0).then(|| {
            format!(
                "{};{};{}",
                self.day,
                csv(&self.counts[0][..MORNING.len()]),
                csv(&self.counts[1])
            )
        })
    }
    /// Reads `line` back; junk keeps the start state and a count never passes its item's target.
    pub fn from_line(line: &str) -> Progress {
        let mut parts = line.split(';');
        let (Some(day), Some(morning), Some(evening), None) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            return Progress::default();
        };
        let Ok(day) = day.parse() else {
            return Progress::default();
        };
        let mut progress = Progress {
            day,
            ..Progress::default()
        };
        for (which, text) in [morning, evening].into_iter().enumerate() {
            for (i, n) in text.split(',').enumerate() {
                let Some(item) = list(which == 1).get(i) else {
                    return Progress::default();
                };
                let Ok(n) = n.parse::<u8>() else {
                    return Progress::default();
                };
                progress.counts[which][i] = n.min(item.count);
            }
        }
        progress
    }
}

/// An open reading page: the list, the dhikr on the card (the list's length is the Done card) and where it was
/// opened from (a notice closes the panel on Back; the Dhikr tab returns to it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reading {
    pub evening: bool,
    pub at: usize,
    pub from_notice: bool,
}

/// One list's counts, one per item (the longest list's room).
pub type Counts = [u8; LONGEST];

impl Reading {
    /// Opens on the first dhikr not yet at its target, or the Done card when every one is.
    pub fn open(evening: bool, counts: &Counts, from_notice: bool) -> Reading {
        let at = list(evening)
            .iter()
            .zip(counts)
            .position(|(item, &n)| n < item.count)
            .unwrap_or(list(evening).len());
        Reading {
            evening,
            at,
            from_notice,
        }
    }
    pub fn total(self) -> usize {
        list(self.evening).len()
    }
    pub fn done(self) -> bool {
        self.at >= self.total()
    }
    /// A tap on the card: one more count, or on an item at its target the next item (no over-count); the Done card
    /// ignores it. False when nothing changed.
    pub fn tap(&mut self, counts: &mut Counts) -> bool {
        let Some(item) = list(self.evening).get(self.at) else {
            return false;
        };
        if counts[self.at] >= item.count {
            self.at += 1;
        } else {
            counts[self.at] += 1;
        }
        true
    }
    /// The previous (`false`) or next dhikr; the next of the last is the Done card. False at an end.
    pub fn step(&mut self, forward: bool) -> bool {
        let to = if forward {
            (self.at + 1).min(self.total())
        } else {
            self.at.saturating_sub(1)
        };
        std::mem::replace(&mut self.at, to) != to
    }
    /// Reset: every count of the list to 0 and back to the first dhikr.
    pub fn reset(&mut self, counts: &mut Counts) {
        *counts = [0; LONGEST];
        self.at = 0;
    }
}

/// What the reading page draws: ready text and numbers.
pub struct ReadView {
    pub title: &'static str,
    pub arabic: &'static str,
    pub meaning: &'static str,
    pub n: u32,
    pub target: u32,
    /// The Done card shows in the card's place.
    pub done: bool,
    pub evening: bool,
    pub position: String,
    pub first: bool,
    /// Reset shows while any count is above 0.
    pub counting: bool,
    pub press: f32,
    /// The card's slide in (0 to 1, 1 at rest) and its direction (-1 from the left, 1 from the right).
    pub slide: f32,
    pub dir: f32,
}

impl Reading {
    pub fn view(self, counts: &Counts, press: f32, (slide, dir): (f32, f32)) -> ReadView {
        let items = list(self.evening);
        let item = items.get(self.at);
        ReadView {
            title: if self.evening {
                "Evening adhkar"
            } else {
                "Morning adhkar"
            },
            arabic: item.map_or("", |i| i.arabic),
            meaning: item.map_or("", |i| i.meaning),
            n: u32::from(counts.get(self.at).copied().unwrap_or(0)),
            target: item.map_or(0, |i| u32::from(i.count)),
            done: self.done(),
            evening: self.evening,
            position: format!("{} of {}", (self.at + 1).min(items.len()), items.len()),
            first: self.at == 0,
            counting: counts.iter().any(|&n| n > 0),
            press,
            slide,
            dir,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tapping_counts_up_picking_and_resetting_start_over() {
        let mut count = Count::default();
        for _ in 0..3 {
            count = count.tap();
        }
        assert_eq!((count.phrase, count.n), (0, 3));
        assert_eq!(count.reset(), Count { phrase: 0, n: 0 });
        let beads = count.pick(2).tap();
        assert_eq!((beads.name(), beads.n), ("Allahu akbar", 1));
        assert_eq!(
            beads.pick(9).name(),
            "Free",
            "a chip past the list is the last one"
        );
        assert_eq!(beads.reset().phrase, 2, "reset keeps the phrase");
    }

    #[test]
    fn the_target_text_changes_at_the_boundary() {
        let at = |phrase, n| Count { phrase, n };
        assert_eq!(at(0, 0).helper(), "");
        assert_eq!(at(0, 32).helper(), "");
        assert!(!at(0, 32).done() && at(0, 33).done());
        assert_eq!(at(0, 33).helper(), "Done. Tap to go on.");
        assert_eq!(at(0, 40).helper(), "Done. Tap to go on.");
        assert!(!at(2, 33).done() && at(2, 34).done(), "Allahu akbar is 34");
        assert_eq!(
            (at(0, 5).caption(), at(3, 5).caption()),
            ("of 33".into(), "no limit".into())
        );
        assert_eq!(
            (at(0, 33).share(), at(0, 50).share(), at(3, 50).share()),
            (1.0, 1.0, 0.0)
        );
        assert!(!at(3, 500).done() && at(3, 500).helper().is_empty());
    }

    #[test]
    fn the_count_stops_at_the_page_limit_and_the_store_line_round_trips() {
        let top = Count { phrase: 3, n: MAX };
        assert_eq!(top.tap().n, MAX);
        for count in [Count { phrase: 1, n: 17 }, Count { phrase: 3, n: MAX }] {
            assert_eq!(Count::from_line(&count.line().unwrap()), count);
        }
        assert_eq!(Count::default().line(), None);
        for junk in ["", "x", "4:1", "1:-2", "1:", ":3"] {
            assert_eq!(Count::from_line(junk), Count::default(), "{junk}");
        }
        assert_eq!(Count::from_line("1:999999999").n, MAX);
    }

    #[test]
    fn the_random_slots_stay_in_the_day_one_per_band_spaced_and_stable() {
        for n in [2u8, 4, 6] {
            let band = DAY_LEN / i32::from(n);
            for day in 20_000..20_040 {
                let slots = slots(day, n);
                assert_eq!(slots, super::slots(day, n), "stable across a restart");
                assert_eq!(slots.len(), usize::from(n));
                for (i, &at) in slots.iter().enumerate() {
                    let from = DAY_START + i as i32 * band;
                    assert!(
                        (from + band / 10..from + band - band / 10).contains(&at),
                        "slot {i} of {n} is in its band's middle: {at}"
                    );
                }
                assert!(slots.windows(2).all(|w| w[1] - w[0] >= band / 5));
            }
        }
        assert!(slots(20_000, 0).is_empty());
        assert_ne!(slots(20_000, 4), slots(20_001, 4), "the day reshuffles");
    }

    #[test]
    fn a_slot_inside_a_prayer_keep_out_is_dropped_and_the_next_one_is_after_now() {
        let all = slots(20_100, 4);
        assert_eq!(next_slot(20_100, 4, 0, &[]), Some(all[0]));
        assert_eq!(next_slot(20_100, 4, all[0], &[]), Some(all[1]));
        assert_eq!(next_slot(20_100, 4, all[3], &[]), None, "none left today");
        // A prayer 9 minutes before the first slot drops it; 11 minutes keeps it.
        assert_eq!(next_slot(20_100, 4, 0, &[all[0] - 9 * 60]), Some(all[1]));
        assert_eq!(next_slot(20_100, 4, 0, &[all[0] + 11 * 60]), Some(all[0]));
    }

    #[test]
    fn a_phrase_never_repeats_the_last_one_and_every_line_is_short_and_calm() {
        for day in 20_000..20_050 {
            for at in [32_400, 40_000, 70_000] {
                for last in 0..POOL.len() {
                    assert_ne!(pick(day, at, Some(last)), last);
                }
            }
        }
        assert!(pick(20_000, 40_000, None) < POOL.len());
        let lines = POOL.iter().map(|&(ar, en)| (ar, en)).chain(
            MORNING
                .iter()
                .chain(&EVENING)
                .map(|i| (i.arabic, i.meaning)),
        );
        for (arabic, meaning) in lines {
            assert!(
                !arabic.is_empty() && meaning.split_whitespace().count() <= 7,
                "{meaning}"
            );
            assert!(!meaning.contains(['!', '—']) && !arabic.contains(['!', '—']));
        }
        assert!(random_text(0).contains('\n'));
    }

    #[test]
    fn the_lists_have_their_counts_and_the_evening_adds_one() {
        assert_eq!((MORNING.len(), EVENING.len()), (12, 13));
        assert!(MORNING.iter().chain(&EVENING).all(|i| i.count > 0));
        assert_eq!(MORNING[9].count, 100, "the long count shows a capsule fill");
        assert_ne!(MORNING[4].arabic, EVENING[4].arabic);
        assert_eq!(EVENING[12].count, 3);
    }

    #[test]
    fn the_days_counts_round_trip_clamp_and_start_over_each_day() {
        let mut progress = Progress {
            day: 20_500,
            ..Progress::default()
        };
        assert_eq!(progress.line(), None);
        progress.counts[0][1] = 2;
        progress.counts[1][12] = 3;
        let line = progress.line().unwrap();
        assert_eq!(Progress::from_line(&line), progress);
        assert_eq!(progress.on(20_500), progress);
        assert_eq!(
            progress.on(20_501).counts,
            [[0; LONGEST]; 2],
            "a new day starts at 0"
        );
        let over = line.replace(";0,2,", ";0,200,");
        assert_eq!(
            Progress::from_line(&over).counts[0][1],
            3,
            "a count never passes its target"
        );
        for junk in [
            "",
            "x",
            "1;2",
            "5;a;b",
            "5;0,0,0,0,0,0,0,0,0,0,0,0,0;0",
            "1;2;3;4",
        ] {
            assert_eq!(Progress::from_line(junk), Progress::default(), "{junk}");
        }
    }

    #[test]
    fn the_header_entry_follows_the_prayers_and_says_why_without_a_place() {
        let row = |current| crate::prayer_tab::Row {
            name: "x",
            time: String::new(),
            current,
            mark: None,
        };
        let at = |current: usize| crate::prayer_tab::View {
            rows: (0..5).map(|i| row(i == current)).collect(),
            ..Default::default()
        };
        // Morning from Fajr to Dhuhr, Evening from Asr to Isha, and nothing between or after.
        let entries: Vec<_> = (0..5).map(|i| Entry::of(&at(i))).collect();
        assert_eq!(
            entries,
            [
                Entry::Open(false),
                Entry::None,
                Entry::Open(true),
                Entry::Open(true),
                Entry::None
            ]
        );
        // No place: the Prayer page's own message and action, no clock.
        let none = crate::prayer_tab::View {
            message: Some("Set a city for prayer times"),
            action: crate::weather::Action::SetCity,
            ..Default::default()
        };
        assert_eq!(
            Entry::of(&none),
            Entry::Message(
                "Set a city for prayer times",
                crate::weather::Action::SetCity
            )
        );
        assert_eq!(Entry::of(&crate::prayer_tab::View::default()), Entry::None);
    }

    #[test]
    fn the_reading_page_counts_to_the_target_then_goes_on_and_ends_on_done() {
        let mut counts = [0u8; LONGEST];
        let mut page = Reading::open(false, &counts, true);
        assert_eq!((page.at, page.done()), (0, false));
        // Ayat al-Kursi is said once: one tap counts, the next goes on to the Ikhlas (three).
        assert!(page.tap(&mut counts) && (page.at, counts[0]) == (0, 1));
        assert!(
            page.tap(&mut counts) && (page.at, counts[0]) == (1, 1),
            "no over-count"
        );
        for n in 1..=3 {
            assert!(page.tap(&mut counts) && counts[1] == n);
        }
        assert!(page.tap(&mut counts) && page.at == 2);
        // Previous and next move without counting and stop at the ends.
        assert!(page.step(false) && page.at == 1 && page.step(true) && page.at == 2);
        page.at = 0;
        assert!(!page.step(false));
        page.at = page.total() - 1;
        assert!(
            page.step(true) && page.done() && !page.step(true),
            "the last item then Done"
        );
        assert!(!page.tap(&mut counts), "the Done card ignores a tap");
        assert_eq!(page.view(&counts, 0.0, (1.0, 1.0)).position, "12 of 12");
        // Reset: counts to 0 and back to the first.
        page.reset(&mut counts);
        assert_eq!((page.at, counts), (0, [0; LONGEST]));
        assert!(!page.view(&counts, 0.0, (1.0, 1.0)).counting);
        // Opening on a half-done day starts at the first dhikr below its target; all done opens on Done.
        counts[0] = 1;
        counts[1] = 3;
        assert_eq!(Reading::open(false, &counts, false).at, 2);
        for (n, item) in counts.iter_mut().zip(EVENING.iter()) {
            *n = item.count;
        }
        assert!(Reading::open(true, &counts, false).done());
        let view = Reading::open(true, &counts, false).view(&counts, 0.0, (1.0, 1.0));
        assert!(view.done && view.evening && view.counting);
    }
}
