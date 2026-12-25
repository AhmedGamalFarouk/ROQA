//! The tasbih counter (`cook/design/muslim-features.md` E): the phrase, the count and the words the Dhikr page shows.
//! Pure rules; a count and a phrase number are the only state, kept in the store, never any text. Also the Adhkar
//! feature's pure half: the random slots and phrases, the morning and evening reading lists and their counts.

pub mod seen;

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
    /// A chip: that phrase, counting from zero again; the phrase already chosen keeps its count.
    pub fn pick(self, phrase: usize) -> Count {
        let phrase = phrase.min(PHRASES.len() - 1) as u8;
        if phrase == self.phrase {
            return self;
        }
        Count { phrase, n: 0 }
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

/// What the page's header offers beside Reset: both reading lists at any time, place or not, each with its real
/// progress ("Morning 3/12"); the one the prayers say is due now (Morning from Fajr to Dhuhr, Evening from Asr to
/// Isha) draws stronger.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Entry {
    pub labels: [String; 2],
    pub due: Option<bool>,
}

impl Entry {
    /// From the Prayer page's view (for `due`) and the day's counts (today's, else none yet).
    pub fn of(prayer: &crate::prayer_tab::View, progress: &Progress, today: i64) -> Entry {
        let counts = progress.on(today).counts;
        Entry {
            labels: [label(false, &counts[0]), label(true, &counts[1])],
            due: due(prayer),
        }
    }
}

/// The list due now by the current prayer: Morning from Fajr to Dhuhr, Evening from Asr to Isha; none without times.
pub fn due(prayer: &crate::prayer_tab::View) -> Option<bool> {
    if prayer.message.is_some() {
        return None;
    }
    match prayer.rows.iter().position(|row| row.current) {
        Some(0) => Some(false),
        Some(2 | 3) => Some(true),
        _ => None,
    }
}

/// What the page draws: ready text, the chosen chip, and the bead's press and the track's fill at this frame.
pub struct View {
    pub entry: Entry,
    /// The count on screen: between two counts while its figures roll from one to the next.
    pub shown: f32,
    pub caption: String,
    pub name: &'static str,
    pub helper: &'static str,
    pub chosen: usize,
    pub counting: bool,
    /// The count just cleared can come back: Undo stands in Reset's place.
    pub undo: bool,
    /// How many the phrase is said, for its beads; 0 counts without a target.
    pub target: u32,
    pub press: f32,
    pub fill: f32,
    /// The helper this one replaces, fading out as `swap` goes 0 to 1 (1 at rest).
    pub old_helper: &'static str,
    pub swap: f32,
}

impl Count {
    pub fn view(self, press: f32, fill: f32, old: Count, swap: f32) -> View {
        View {
            entry: Entry::default(),
            old_helper: old.helper(),
            swap,
            shown: self.n as f32,
            caption: self.caption(),
            name: self.name(),
            helper: self.helper(),
            chosen: usize::from(self.phrase),
            counting: self.n > 0,
            undo: false,
            target: self.target(),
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

/// Whether `day`'s slot at second `at`, due by the monotonic clock, shows at local `(today, secs)`: only on its own
/// day, not before its time (a clock set back) and at most `STALE` after it (a sleep, or a clock set forward).
pub fn slot_shows(day: i64, at: i32, today: i64, secs: i32) -> bool {
    day == today && (0..=STALE).contains(&(secs - at))
}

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

/// Deal one phrase per time band from a daily shuffle. Skipped slots and restarts
/// leave later choices intact. Keep a spare for a repeat across midnight.
pub fn pick(day: i64, at: i32, count: u8, last: Option<usize>) -> usize {
    let mut order: [usize; POOL.len()] = std::array::from_fn(|i| i);
    let mut seed = mix(day as u64);
    for end in (1..order.len()).rev() {
        seed = mix(seed);
        order.swap(end, (seed % (end + 1) as u64) as usize);
    }
    let band = (at - DAY_START) * i32::from(count) / DAY_LEN;
    let chosen = order[band as usize];
    if Some(chosen) == last {
        order[order.len() - 1]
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

/// Parts of a single Arabic passage, its meaning, source and repetition target, and its record in the Seen Arabic
/// DB (`seen.rs`) for the translation, virtue and detailed source.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Item {
    pub parts: &'static [&'static str],
    pub meaning: &'static str,
    pub source: &'static str,
    pub count: u8,
    pub seen: u8,
}

const fn item(
    parts: &'static [&'static str],
    meaning: &'static str,
    source: &'static str,
    count: u8,
    seen: u8,
) -> Item {
    Item {
        parts,
        meaning,
        source,
        count,
        seen,
    }
}

impl Item {
    /// The Seen Arabic record: translation, virtue and detailed source.
    pub fn notes(&self) -> Option<&'static seen::Seen> {
        seen::SEEN.iter().find(|record| record.order == self.seen)
    }
    /// A Quran passage, identified by its reference.
    pub fn quran(&self) -> bool {
        self.source.starts_with("Quran")
    }
}

// Reading lists, wording and counts as in Hisn al-Muslim, chapter 27 (the publisher's own text at hisnmuslim.com, its
// item number in each comment). The Quran is the imlaei text of quran.com with the pause marks left out and each
// verse closed by its end mark and number (U+06DD, followed by Arabic digits), held to the verse's
// last word by a no-break space so a line never starts on a mark. The evening
// wording of 77 and 78 is given there without harakat; it is voweled here as its morning twin. References use the entry
// numbers in https://www.hisnmuslim.com/api/en/27.json. Left out on purpose (graded weak or
// disputed, or no clear count): "Allahumma inni asbahtu ushhiduka", "Hasbiya Allah" x7 and "Salawat" x10.
// 75: the ta'awwudh, then Quran 2:255.
const KURSI: Item = item(
    &[
        "أَعُوذُ بِاللَّهِ مِنَ الشَّيْطَانِ الرَّجِيمِ",
        "اللَّهُ لَا إِلَٰهَ إِلَّا هُوَ الْحَيُّ الْقَيُّومُ لَا تَأْخُذُهُ سِنَةٌ وَلَا نَوْمٌ",
        "لَّهُ مَا فِي السَّمَاوَاتِ وَمَا فِي الْأَرْضِ مَن ذَا الَّذِي يَشْفَعُ عِندَهُ إِلَّا بِإِذْنِهِ",
        "يَعْلَمُ مَا بَيْنَ أَيْدِيهِمْ وَمَا خَلْفَهُمْ وَلَا يُحِيطُونَ بِشَيْءٍ مِّنْ عِلْمِهِ إِلَّا بِمَا شَاءَ",
        "وَسِعَ كُرْسِيُّهُ السَّمَاوَاتِ وَالْأَرْضَ وَلَا يَئُودُهُ حِفْظُهُمَا وَهُوَ الْعَلِيُّ الْعَظِيمُ ۝٢٥٥",
    ],
    "Ayat al-Kursi",
    "Quran 2:255 · Hisn al-Muslim 75",
    1,
    2,
);
const BASMALA: &str = "بِسْمِ اللَّهِ الرَّحْمَٰنِ الرَّحِيمِ";
// 76: the three Quls, each three times.
const IKHLAS: Item = item(
    &[
        BASMALA,
        "قُلْ هُوَ اللَّهُ أَحَدٌ ۝١ اللَّهُ الصَّمَدُ ۝٢",
        "لَمْ يَلِدْ وَلَمْ يُولَدْ ۝٣ وَلَمْ يَكُن لَّهُ كُفُوًا أَحَدٌ ۝٤",
    ],
    "Surah al-Ikhlas",
    "Quran 112 · Hisn al-Muslim 76",
    3,
    4,
);
const FALAQ: Item = item(
    &[
        BASMALA,
        "قُلْ أَعُوذُ بِرَبِّ الْفَلَقِ ۝١ مِن شَرِّ مَا خَلَقَ ۝٢ وَمِن شَرِّ غَاسِقٍ إِذَا وَقَبَ ۝٣",
        "وَمِن شَرِّ النَّفَّاثَاتِ فِي الْعُقَدِ ۝٤ وَمِن شَرِّ حَاسِدٍ إِذَا حَسَدَ ۝٥",
    ],
    "Surah al-Falaq",
    "Quran 113 · Hisn al-Muslim 76",
    3,
    5,
);
const NAS: Item = item(
    &[
        BASMALA,
        "قُلْ أَعُوذُ بِرَبِّ النَّاسِ ۝١ مَلِكِ النَّاسِ ۝٢ إِلَٰهِ النَّاسِ ۝٣",
        "مِن شَرِّ الْوَسْوَاسِ الْخَنَّاسِ ۝٤ الَّذِي يُوَسْوِسُ فِي صُدُورِ النَّاسِ ۝٥ مِنَ الْجِنَّةِ وَالنَّاسِ ۝٦",
    ],
    "Surah an-Nas",
    "Quran 114 · Hisn al-Muslim 76",
    3,
    6,
);
// 77
const KINGDOM_AM: Item = item(
    &[
        "أَصْبَحْنَا وَأَصْبَحَ الْمُلْكُ لِلَّهِ، وَالْحَمْدُ لِلَّهِ، لَا إِلَهَ إِلَّا اللَّهُ وَحْدَهُ لَا شَرِيكَ لَهُ",
        "لَهُ الْمُلْكُ وَلَهُ الْحَمْدُ وَهُوَ عَلَى كُلِّ شَيْءٍ قَدِيرٌ",
        "رَبِّ أَسْأَلُكَ خَيْرَ مَا فِي هَذَا الْيَوْمِ وَخَيْرَ مَا بَعْدَهُ",
        "وَأَعُوذُ بِكَ مِنْ شَرِّ مَا فِي هَذَا الْيَوْمِ وَشَرِّ مَا بَعْدَهُ",
        "رَبِّ أَعُوذُ بِكَ مِنَ الْكَسَلِ وَسُوءِ الْكِبَرِ، رَبِّ أَعُوذُ بِكَ مِنْ عَذَابٍ فِي النَّارِ وَعَذَابٍ فِي الْقَبْرِ",
    ],
    "Morning and the kingdom are Allah's",
    "Hisn al-Muslim 77",
    1,
    7,
);
const KINGDOM_PM: Item = item(
    &[
        "أَمْسَيْنَا وَأَمْسَى الْمُلْكُ لِلَّهِ، وَالْحَمْدُ لِلَّهِ، لَا إِلَهَ إِلَّا اللَّهُ وَحْدَهُ لَا شَرِيكَ لَهُ",
        "لَهُ الْمُلْكُ وَلَهُ الْحَمْدُ وَهُوَ عَلَى كُلِّ شَيْءٍ قَدِيرٌ",
        "رَبِّ أَسْأَلُكَ خَيْرَ مَا فِي هَذِهِ اللَّيْلَةِ وَخَيْرَ مَا بَعْدَهَا",
        "وَأَعُوذُ بِكَ مِنْ شَرِّ مَا فِي هَذِهِ اللَّيْلَةِ وَشَرِّ مَا بَعْدَهَا",
        "رَبِّ أَعُوذُ بِكَ مِنَ الْكَسَلِ وَسُوءِ الْكِبَرِ، رَبِّ أَعُوذُ بِكَ مِنْ عَذَابٍ فِي النَّارِ وَعَذَابٍ فِي الْقَبْرِ",
    ],
    "Evening and the kingdom are Allah's",
    "Hisn al-Muslim 77",
    1,
    8,
);
// 78
const BY_YOU_AM: Item = item(
    &["اللَّهُمَّ بِكَ أَصْبَحْنَا، وَبِكَ أَمْسَيْنَا، وَبِكَ نَحْيَا، وَبِكَ نَمُوتُ، وَإِلَيْكَ النُّشُورُ"],
    "By You we reach morning and evening",
    "Hisn al-Muslim 78",
    1,
    9,
);
const BY_YOU_PM: Item = item(
    &["اللَّهُمَّ بِكَ أَمْسَيْنَا، وَبِكَ أَصْبَحْنَا، وَبِكَ نَحْيَا، وَبِكَ نَمُوتُ، وَإِلَيْكَ الْمَصِيرُ"],
    "By You we reach evening and morning",
    "Hisn al-Muslim 78",
    1,
    10,
);
// 79 (Sayyid al-Istighfar)
const ISTIGHFAR: Item = item(
    &[
        "اللَّهُمَّ أَنْتَ رَبِّي لَا إِلَهَ إِلَّا أَنْتَ، خَلَقْتَنِي وَأَنَا عَبْدُكَ، وَأَنَا عَلَى عَهْدِكَ وَوَعْدِكَ مَا اسْتَطَعْتُ",
        "أَعُوذُ بِكَ مِنْ شَرِّ مَا صَنَعْتُ، أَبُوءُ لَكَ بِنِعْمَتِكَ عَلَيَّ، وَأَبُوءُ بِذَنْبِي",
        "فَاغْفِرْ لِي فَإِنَّهُ لَا يَغْفِرُ الذُّنُوبَ إِلَّا أَنْتَ",
    ],
    "The master of seeking forgiveness",
    "Hisn al-Muslim 79",
    1,
    11,
);
// 87
const PLEASED: Item = item(
    &["رَضِيتُ بِاللَّهِ رَبًّا، وَبِالْإِسْلَامِ دِينًا، وَبِمُحَمَّدٍ صَلَّى اللَّهُ عَلَيْهِ وَسَلَّمَ نَبِيًّا"],
    "Pleased with Allah as my Lord",
    "Hisn al-Muslim 87",
    3,
    21,
);
// 86
const NOTHING_HARMS: Item = item(
    &["بِسْمِ اللَّهِ الَّذِي لَا يَضُرُّ مَعَ اسْمِهِ شَيْءٌ فِي الْأَرْضِ وَلَا فِي السَّمَاءِ وَهُوَ السَّمِيعُ الْعَلِيمُ"],
    "In Allah's name, nothing can harm",
    "Hisn al-Muslim 86",
    3,
    20,
);
// 91
const GLORY: Item = item(
    &["سُبْحَانَ اللَّهِ وَبِحَمْدِهِ"],
    "Glory and praise to Allah",
    "Hisn al-Muslim 91",
    100,
    34,
);
// 92
const NO_GOD: Item = item(
    &["لَا إِلَهَ إِلَّا اللَّهُ وَحْدَهُ لَا شَرِيكَ لَهُ، لَهُ الْمُلْكُ وَلَهُ الْحَمْدُ، وَهُوَ عَلَى كُلِّ شَيْءٍ قَدِيرٌ"],
    "There is no god but Allah",
    "Hisn al-Muslim 92",
    10,
    28,
);
// 84
const PARDON: Item = item(
    &[
        "اللَّهُمَّ إِنِّي أَسْأَلُكَ الْعَفْوَ وَالْعَافِيَةَ فِي الدُّنْيَا وَالْآخِرَةِ",
        "اللَّهُمَّ إِنِّي أَسْأَلُكَ الْعَفْوَ وَالْعَافِيَةَ فِي دِينِي وَدُنْيَايَ وَأَهْلِي وَمَالِي",
        "اللَّهُمَّ اسْتُرْ عَوْرَاتِي، وَآمِنْ رَوْعَاتِي",
        "اللَّهُمَّ احْفَظْنِي مِنْ بَيْنِ يَدَيَّ، وَمِنْ خَلْفِي، وَعَنْ يَمِينِي، وَعَنْ شِمَالِي، وَمِنْ فَوْقِي",
        "وَأَعُوذُ بِعَظَمَتِكَ أَنْ أُغْتَالَ مِنْ تَحْتِي",
    ],
    "I ask You for pardon and wellbeing",
    "Hisn al-Muslim 84",
    1,
    18,
);
// 97
const REFUGE: Item = item(
    &["أَعُوذُ بِكَلِمَاتِ اللَّهِ التَّامَّاتِ مِنْ شَرِّ مَا خَلَقَ"],
    "I take refuge in Allah's perfect words",
    "Hisn al-Muslim 97",
    3,
    30,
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

// The optional expanded collection, read after the daily list (its Done card offers it): reviewed Hisn al-Muslim
// chapter 27 entries the daily lists leave out, with the Seen Arabic record of each. Its counts are kept apart
// (`More`), so the daily goal, the week, the log and the reminders never change. Texts are the Seen Arabic DB's
// own, checked against hisnmuslim.com; the evening wording of 90 is its morning twin with the evening verb. Quran
// 2:285-286 is the imlaei text of quran.com with the pause marks left out, as the daily list's passages. Left out
// until reviewed (graded weak or disputed, or not a dhikr): the DB's records 1, 12-17, 23, 24 and 29.
// 85
const UNSEEN: Item = item(
    &[
        "اللَّهُمَّ عَالِمَ الغَيْبِ وَالشَّهَادَةِ فَاطِرَ السَّمَوَاتِ وَالْأَرْضِ، رَبَّ كُلِّ شَيْءٍ وَمَلِيكَهُ،",
        "أَشْهَدُ أَنْ لاَ إِلَهَ إِلاَّ أَنْتَ، أَعُوذُ بِكَ مِنْ شَرِّ نَفْسِي، وَمِنْ شَرِّ الشَّيْطانِ وَشَرَكِهِ،",
        "وَأَنْ أَقْتَرِفَ عَلَى نَفْسِي سُوءاً، أَوْ أَجُرَّهُ إِلَى مُسْلِمٍ",
    ],
    "Knower of the unseen and the seen",
    "Hisn al-Muslim 85",
    1,
    19,
);
// 88
const LIVING: Item = item(
    &[
        "يَا حَيُّ يَا قَيُّومُ بِرَحْمَتِكَ أَسْتَغيثُ",
        "أَصْلِحْ لِي شَأْنِيَ كُلَّهُ وَلاَ تَكِلْنِي إِلَى نَفْسِي طَرْفَةَ عَيْنٍ",
    ],
    "O Ever-Living, O Sustainer of all",
    "Hisn al-Muslim 88",
    1,
    22,
);
// 90
const FITRA_AM: Item = item(
    &[
        "أَصْبَحْنا عَلَى فِطْرَةِ الْإِسْلاَمِ، وَعَلَى كَلِمَةِ الْإِخْلاَصِ،",
        "وَعَلَى دِينِ نَبِيِّنَا مُحَمَّدٍ ﷺ، وَعَلَى مِلَّةِ أَبِينَا إِبْرَاهِيمَ،",
        "حَنِيفاً مُسْلِماً وَمَا كَانَ مِنَ الْمُشرِكِينَ",
    ],
    "Upon the natural way of Islam",
    "Hisn al-Muslim 90",
    1,
    25,
);
const FITRA_PM: Item = item(
    &[
        "أَمْسَيْنَا عَلَى فِطْرَةِ الْإِسْلاَمِ، وَعَلَى كَلِمَةِ الْإِخْلاَصِ،",
        "وَعَلَى دِينِ نَبِيِّنَا مُحَمَّدٍ ﷺ، وَعَلَى مِلَّةِ أَبِينَا إِبْرَاهِيمَ،",
        "حَنِيفاً مُسْلِماً وَمَا كَانَ مِنَ الْمُشرِكِينَ",
    ],
    "Evening upon the natural way of Islam",
    "Hisn al-Muslim 90",
    1,
    26,
);
// 95 (in the morning)
const KNOWLEDGE: Item = item(
    &["اللَّهُمَّ إِنِّي أَسْأَلُكَ عِلْماً نَافِعاً، وَرِزْقاً طَيِّباً، وَعَمَلاً مُتَقَبَّلاً"],
    "Beneficial knowledge and good provision",
    "Hisn al-Muslim 95",
    1,
    27,
);
// 94
const COUNTLESS: Item = item(
    &["سُبْحَانَ اللَّهِ وَبِحَمْدِهِ: عَدَدَ خَلْقِهِ، وَرِضَا نَفْسِهِ، وَزِنَةَ عَرْشِهِ، وَمِدَادَ كَلِمَاتِهِ"],
    "Glory and praise, countless as His creation",
    "Hisn al-Muslim 94",
    3,
    31,
);
// 93: the wording of 92, said a hundred times a day.
const NO_GOD_100: Item = item(
    NO_GOD.parts,
    "No god but Allah, a hundred times",
    "Hisn al-Muslim 93",
    100,
    32,
);
// 96
const REPENT: Item = item(
    &["أَسْتَغْفِرُ اللَّهَ وَأَتُوبُ إِلَيْهِ"],
    "I seek Allah's forgiveness and repent",
    "Hisn al-Muslim 96",
    100,
    33,
);
// The ta'awwudh, then Quran 2:285-286 (Bukhari 4008, Muslim 807, as the DB gives them).
const BAQARAH_END: Item = item(
    &[
        "أَعُوذُ بِاللَّهِ مِنَ الشَّيْطَانِ الرَّجِيمِ",
        "آمَنَ الرَّسُولُ بِمَا أُنزِلَ إِلَيْهِ مِن رَّبِّهِ وَالْمُؤْمِنُونَ",
        "كُلٌّ آمَنَ بِاللَّهِ وَمَلَائِكَتِهِ وَكُتُبِهِ وَرُسُلِهِ لَا نُفَرِّقُ بَيْنَ أَحَدٍ مِّن رُّسُلِهِ",
        "وَقَالُوا سَمِعْنَا وَأَطَعْنَا",
        "غُفْرَانَكَ رَبَّنَا وَإِلَيْكَ الْمَصِيرُ ۝٢٨٥",
        "لَا يُكَلِّفُ اللَّهُ نَفْسًا إِلَّا وُسْعَهَا",
        "لَهَا مَا كَسَبَتْ وَعَلَيْهَا مَا اكْتَسَبَتْ",
        "رَبَّنَا لَا تُؤَاخِذْنَا إِن نَّسِينَا أَوْ أَخْطَأْنَا",
        "رَبَّنَا وَلَا تَحْمِلْ عَلَيْنَا إِصْرًا كَمَا حَمَلْتَهُ عَلَى الَّذِينَ مِن قَبْلِنَا",
        "رَبَّنَا وَلَا تُحَمِّلْنَا مَا لَا طَاقَةَ لَنَا بِهِ",
        "وَاعْفُ عَنَّا وَاغْفِرْ لَنَا وَارْحَمْنَا",
        "أَنتَ مَوْلَانَا فَانصُرْنَا عَلَى الْقَوْمِ الْكَافِرِينَ ۝٢٨٦",
    ],
    "The last two verses of al-Baqarah",
    "Quran 2:285-286",
    1,
    3,
);

pub const MORE_AM: [Item; 7] = [
    UNSEEN, LIVING, FITRA_AM, KNOWLEDGE, COUNTLESS, NO_GOD_100, REPENT,
];
pub const MORE_PM: [Item; 4] = [BAQARAH_END, UNSEEN, LIVING, FITRA_PM];

pub fn list(evening: bool) -> &'static [Item] {
    if evening { &EVENING } else { &MORNING }
}

/// A list of the daily collection, or (`more`) of the expanded one.
pub fn items(evening: bool, more: bool) -> &'static [Item] {
    match (evening, more) {
        (false, true) => &MORE_AM,
        (true, true) => &MORE_PM,
        _ => list(evening),
    }
}

/// Every dhikr of the list is at its target.
pub fn complete(evening: bool, counts: &Counts) -> bool {
    first_open(evening, counts).is_none()
}

/// The first dhikr below its target, if any.
pub fn first_open(evening: bool, counts: &Counts) -> Option<usize> {
    first_open_in(list(evening), counts)
}

fn first_open_in(items: &[Item], counts: &Counts) -> Option<usize> {
    items
        .iter()
        .zip(counts)
        .position(|(item, &n)| n < item.count)
}

/// The first dhikr below its target after `at`, wrapping round to the start; none when the list is complete.
fn next_open(items: &[Item], counts: &Counts, at: usize) -> Option<usize> {
    (1..=items.len())
        .map(|step| (at + step) % items.len())
        .find(|&i| counts[i] < items[i].count)
}

/// How many dhikr of the list are at their target, and how many there are.
fn tally_in(items: &[Item], counts: &Counts) -> (usize, usize) {
    let done = items
        .iter()
        .zip(counts)
        .filter(|(item, n)| **n >= item.count)
        .count();
    (done, items.len())
}

/// The short label of a list with its real progress: "Morning 3/12", or "Morning done".
pub fn label(evening: bool, counts: &Counts) -> String {
    label_in(evening, false, counts)
}

fn label_in(evening: bool, more: bool, counts: &Counts) -> String {
    let name = if evening { "Evening" } else { "Morning" };
    match tally_in(items(evening, more), counts) {
        (done, total) if done == total => format!("{name} done"),
        (done, total) => format!("{name} {done}/{total}"),
    }
}

/// A day's marks in the adhkar log: each list completed, each list's reminder already given.
pub const DONE_AM: u8 = 1;
pub const DONE_PM: u8 = 2;
pub const TOLD_AM: u8 = 4;
pub const TOLD_PM: u8 = 8;
/// The log keeps the 7 latest days (today and the 6 before it), never more: the week summary needs no older one.
pub const KEEP: usize = 7;

/// The bounded adhkar log: (local day number, marks) for at most `KEEP` days, an empty slot being day 0. Only what was
/// recorded is here; a day with no entry is unknown, never a missed one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Log(pub [(i64, u8); KEEP]);

impl Log {
    pub fn get(&self, day: i64) -> u8 {
        self.0
            .iter()
            .find(|&&(d, _)| d == day && d != 0)
            .map_or(0, |&(_, bits)| bits)
    }
    /// Adds `bits` to `day`'s marks; a day new to a full log takes the oldest day's slot (an older day is dropped).
    pub fn mark(&mut self, day: i64, bits: u8) {
        if day == 0 || bits == 0 {
            return;
        }
        if let Some(slot) = self.0.iter_mut().find(|(d, _)| *d == day) {
            slot.1 |= bits;
            return;
        }
        let oldest = self
            .0
            .iter_mut()
            .min_by_key(|(d, _)| if *d == 0 { i64::MIN } else { *d })
            .expect("KEEP > 0");
        if oldest.0 == 0 || oldest.0 < day {
            *oldest = (day, bits);
        }
        // Latest first, empty slots last: one order, so equal logs compare equal.
        self.0.sort_by_key(|&(d, _)| std::cmp::Reverse(d));
    }
    /// The store line value `day:marks,day:marks` (latest first); nothing while empty.
    pub fn line(&self) -> Option<String> {
        let days: Vec<_> = self.0.iter().filter(|&&(d, b)| d != 0 && b != 0).collect();
        (!days.is_empty()).then(|| {
            days.iter()
                .map(|(d, b)| format!("{d}:{b}"))
                .collect::<Vec<_>>()
                .join(",")
        })
    }
    /// Reads `line` back; a junk entry is skipped, unknown bits are dropped and only the `KEEP` latest days stay.
    pub fn from_line(line: &str) -> Log {
        let mut log = Log::default();
        for entry in line.split(',') {
            if let Some((day, bits)) = entry.split_once(':')
                && let (Ok(day), Ok(bits)) = (day.parse::<i64>(), bits.parse::<u8>())
                && day > 0
            {
                log.mark(day, bits & (DONE_AM | DONE_PM | TOLD_AM | TOLD_PM));
            }
        }
        log
    }
}

/// The one day's counts, one per item of each list (morning, evening): numbers only, and the bounded log of the days
/// before. A new local day starts at 0 and the day it replaces leaves its completed lists in the log.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Progress {
    pub day: i64,
    pub counts: [[u8; LONGEST]; 2],
    pub log: Log,
    /// One other recent date, so crossing midnight in either direction preserves partial counts.
    pub previous: Option<(i64, [Counts; 2])>,
}

impl Progress {
    /// Switch dates without carrying one day's counts into another.
    pub fn on(self, day: i64) -> Progress {
        if self.day == day {
            return self;
        }
        let mut log = self.log;
        log.mark(self.day, self.done_bits());
        let mut counts = self
            .previous
            .filter(|p| p.0 == day)
            .map_or_else(Default::default, |p| p.1);
        // Once a date is active, its editable counts replace the summary's completion flags.
        if let Some((_, bits)) = log.0.iter_mut().find(|p| p.0 == day) {
            for (i, flag) in [DONE_AM, DONE_PM].into_iter().enumerate() {
                if *bits & flag != 0 {
                    for (count, item) in counts[i].iter_mut().zip(list(i == 1)) {
                        *count = item.count;
                    }
                }
            }
            *bits &= TOLD_AM | TOLD_PM;
        }
        let previous = if self.day > 0 && self.counts.iter().flatten().any(|&n| n > 0) {
            Some((self.day, self.counts))
        } else {
            self.previous.filter(|p| p.0 != day)
        }
        .filter(|p| p.0.abs_diff(day) < KEEP as u64);
        Progress {
            day,
            counts,
            log,
            previous,
        }
    }

    pub fn previous_line(&self) -> Option<String> {
        let (day, counts) = self.previous?;
        Progress {
            day,
            counts,
            ..Default::default()
        }
        .line()
    }
    /// `DONE_AM` and `DONE_PM` for the lists the counts complete.
    fn done_bits(&self) -> u8 {
        let am = if complete(false, &self.counts[0]) {
            DONE_AM
        } else {
            0
        };
        let pm = if complete(true, &self.counts[1]) {
            DONE_PM
        } else {
            0
        };
        am | pm
    }
    /// `day`'s marks: the log's, and the live counts' when they are that day's.
    pub fn marks(&self, day: i64) -> u8 {
        self.log.get(day) | if self.day == day { self.done_bits() } else { 0 }
    }
    /// The list is complete on `day`.
    pub fn done(&self, day: i64, evening: bool) -> bool {
        self.marks(day) & if evening { DONE_PM } else { DONE_AM } != 0
    }
    /// On how many of the 7 days to `today` each list was completed (morning, evening). Unrecorded days add nothing.
    pub fn week(&self, today: i64) -> [usize; 2] {
        let days = (today - 6..=today).map(|d| self.marks(d));
        days.fold([0, 0], |[am, pm], bits| {
            [
                am + usize::from(bits & DONE_AM != 0),
                pm + usize::from(bits & DONE_PM != 0),
            ]
        })
    }
    /// The store line value `day;morning counts;evening counts` (comma separated); nothing while all are 0.
    pub fn line(self) -> Option<String> {
        counts_line(self.day, &self.counts, false)
    }
    /// Reads `line` back (the log is its own line); junk keeps the start state and a count never passes its target.
    pub fn from_line(line: &str) -> Progress {
        parse_counts(line, false).map_or_else(Progress::default, |(day, counts)| Progress {
            day,
            counts,
            ..Progress::default()
        })
    }
}

/// The expanded collection's counts on one local day: numbers only and never logged, so the daily goal, the week
/// and the reminders are untouched. Another day's counts read as none.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct More {
    pub day: i64,
    pub counts: [Counts; 2],
}

impl More {
    pub fn on(self, day: i64) -> More {
        if self.day == day {
            self
        } else {
            More {
                day,
                ..More::default()
            }
        }
    }
    /// The store line value, as `Progress::line` against the expanded lists.
    pub fn line(self) -> Option<String> {
        counts_line(self.day, &self.counts, true)
    }
    pub fn from_line(line: &str) -> More {
        parse_counts(line, true).map_or_else(More::default, |(day, counts)| More { day, counts })
    }
}

/// The reader's saved state: the expanded collection's counts, the panels shown (`SHOW_*`) and the recordings the
/// user chose, each a local file path keyed by its reading's Seen Arabic record (so a morning and evening twin, or
/// a reading in both lists, keeps its own). Kept only in the local store.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Reader {
    pub more: More,
    pub show: u8,
    pub audio: Vec<(u8, String)>,
}

impl Reader {
    /// The `adhkarshow` store value; unknown bits and junk are dropped.
    pub fn show_from(value: &str) -> u8 {
        value
            .parse::<u8>()
            .map_or(0, |bits| bits & (SHOW_EN | SHOW_FADL | SHOW_SOURCE))
    }
    pub fn audio(&self, seen: u8) -> Option<&str> {
        self.audio
            .iter()
            .find(|(record, _)| *record == seen)
            .map(|(_, path)| path.as_str())
    }
    /// Chooses (`Some`) or forgets the recording of record `seen`; a record the DB does not have keeps none.
    pub fn set_audio(&mut self, seen: u8, path: Option<String>) {
        self.audio.retain(|(record, _)| *record != seen);
        if let Some(path) = path.filter(|path| !path.is_empty())
            && seen::SEEN.iter().any(|record| record.order == seen)
        {
            self.audio.push((seen, path));
            self.audio.sort_by_key(|(record, _)| *record);
        }
    }
    /// The `adhkaraudio` store values, `record,path` (the path encoded as the store encodes text).
    pub fn audio_lines(&self) -> impl Iterator<Item = String> + '_ {
        self.audio
            .iter()
            .map(|(seen, path)| format!("{seen},{}", crate::clipboard::encode(path)))
    }
    /// Reads one `adhkaraudio` value back; junk is skipped.
    pub fn add_audio_line(&mut self, value: &str) {
        if let Some((seen, path)) = value.split_once(',')
            && let Ok(seen) = seen.parse::<u8>()
        {
            self.set_audio(seen, Some(crate::clipboard::decode(path)));
        }
    }
}

/// `day;morning counts;evening counts` of a collection; nothing while every count is 0.
fn counts_line(day: i64, counts: &[Counts; 2], more: bool) -> Option<String> {
    let csv = |evening: bool| {
        counts[usize::from(evening)][..items(evening, more).len()]
            .iter()
            .map(u8::to_string)
            .collect::<Vec<_>>()
            .join(",")
    };
    counts
        .iter()
        .flatten()
        .any(|&n| n > 0)
        .then(|| format!("{day};{};{}", csv(false), csv(true)))
}

/// Reads `counts_line` back: none for junk or a count past its list, each count clamped to its target.
fn parse_counts(line: &str, more: bool) -> Option<(i64, [Counts; 2])> {
    let mut parts = line.split(';');
    let (Some(day), Some(morning), Some(evening), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return None;
    };
    let day = day.parse().ok()?;
    let mut counts = [[0; LONGEST]; 2];
    for (which, text) in [morning, evening].into_iter().enumerate() {
        for (i, n) in text.split(',').enumerate() {
            let item = items(which == 1, more).get(i)?;
            counts[which][i] = n.parse::<u8>().ok()?.min(item.count);
        }
    }
    Some((day, counts))
}

/// The morning and evening reminders fire this long after Fajr and Asr unless the setting says otherwise, and a
/// missed one (after a sleep, or a start) still shows up to `CATCH_UP` late, never later.
pub const REMIND_AFTER: u8 = 20;
pub const REMIND_AFTERS: [u8; 4] = [10, 20, 30, 45];
pub const CATCH_UP: i32 = 90 * 60;

/// One list's reminder at second `secs` of the day, set for second `at`: wait (seconds left), show now, or let go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Remind {
    Wait(i32),
    Now,
    Gone,
}

pub fn remind(at: i32, secs: i32) -> Remind {
    match secs - at {
        late if late < 0 => Remind::Wait(-late),
        late if late <= CATCH_UP => Remind::Now,
        _ => Remind::Gone,
    }
}

/// The morning and evening reminders at second `secs` of the day, set for seconds `at`, with the switches `on` and
/// today's `marks`: which show now (each once a day, never for a list done or already told), and the seconds until
/// the next one that waits (just past midnight without one).
pub fn reminders(at: [Option<i32>; 2], on: [bool; 2], marks: u8, secs: i32) -> ([bool; 2], i32) {
    let mut show = [false; 2];
    let mut wait = 86_401 - secs;
    for (i, quiet) in [DONE_AM | TOLD_AM, DONE_PM | TOLD_PM]
        .into_iter()
        .enumerate()
    {
        let Some(at) = at[i].filter(|_| on[i] && marks & quiet == 0) else {
            continue;
        };
        match remind(at, secs) {
            Remind::Wait(left) => wait = wait.min(left),
            Remind::Now => show[i] = true,
            Remind::Gone => {}
        }
    }
    (show, wait.max(1))
}

/// One card per dhikr. The position after the final card is reserved for completed lists. `more` reads the
/// expanded collection instead of the daily one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reading {
    pub evening: bool,
    pub at: usize,
    pub from_notice: bool,
    pub more: bool,
}

/// One list's counts, one per item (the longest list's room).
pub type Counts = [u8; LONGEST];

impl Reading {
    /// Opens the daily list on the first dhikr not yet at its target, or the Done card when every one is.
    #[cfg(test)]
    pub fn open(evening: bool, counts: &Counts, from_notice: bool) -> Reading {
        Reading::open_in(evening, false, counts, from_notice)
    }
    /// `open` for either collection.
    pub fn open_in(evening: bool, more: bool, counts: &Counts, from_notice: bool) -> Reading {
        let items = items(evening, more);
        Reading {
            evening,
            at: first_open_in(items, counts).unwrap_or(items.len()),
            from_notice,
            more,
        }
    }
    pub fn items(self) -> &'static [Item] {
        items(self.evening, self.more)
    }
    /// The dhikr shown; none on the Done card.
    pub fn item(self) -> Option<&'static Item> {
        self.items().get(self.at)
    }
    pub fn total(self) -> usize {
        self.items().len()
    }
    pub fn done(self) -> bool {
        self.at >= self.total()
    }
    fn go(&mut self, at: usize) {
        self.at = at;
    }
    /// A tap on the counter: one more count, and the count that reaches the target goes on to the next dhikr still
    /// below its own (the Done card once every one is there). On a dhikr already at its target it only goes on, so
    /// nothing is ever over-counted. The Done card ignores it. False when nothing changed.
    pub fn tap(&mut self, counts: &mut Counts) -> bool {
        let items = self.items();
        let Some(item) = items.get(self.at) else {
            return false;
        };
        if counts[self.at] < item.count {
            counts[self.at] += 1;
            if counts[self.at] < item.count {
                return true;
            }
        }
        self.go(next_open(items, counts, self.at).unwrap_or(items.len()));
        true
    }
    /// Back (`false`) or on (`true`) one whole dhikr; never counts. On from the last dhikr is the
    /// Done card only once every dhikr is at its target, else the first one still below it. False when nothing moved.
    pub fn step(&mut self, forward: bool, counts: &Counts) -> bool {
        let was = *self;
        if self.done() {
            if !forward {
                self.go(self.total() - 1);
            }
        } else if forward {
            if self.at + 1 < self.total() {
                self.go(self.at + 1);
            } else {
                self.go(first_open_in(self.items(), counts).unwrap_or(self.total()));
            }
        } else if self.at > 0 {
            self.go(self.at - 1);
        }
        *self != was
    }
    /// Undoes one count of dhikr `at` and shows it. False when it had none.
    pub fn undo(&mut self, counts: &mut Counts, at: usize) -> bool {
        match counts.get_mut(at) {
            Some(n) if *n > 0 => {
                *n -= 1;
                self.go(at);
                true
            }
            _ => false,
        }
    }
    /// Reset: every count of the list to 0 and back to the first dhikr.
    pub fn reset(&mut self, counts: &mut Counts) {
        *counts = [0; LONGEST];
        self.go(0);
    }
}

/// The reader's optional panels under the passage (a store value): the English translation, the virtue and the
/// detailed source.
pub const SHOW_EN: u8 = 1;
pub const SHOW_FADL: u8 = 2;
pub const SHOW_SOURCE: u8 = 4;

/// A reading's own recording (chosen by the user, never shipped): none, one ready, playing, or one that would not
/// play (missing or unreadable).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Audio {
    #[default]
    None,
    Ready,
    Playing,
    Failed,
}

/// What the reading page draws: ready text and numbers.
pub struct ReadView {
    pub title: &'static str,
    pub arabic: String,
    /// The passage is Quran, identified by its reference.
    pub quran: bool,
    pub meaning: &'static str,
    pub source: &'static str,
    /// The Seen Arabic record's translation, virtue (may be empty) and detailed source; empty without one.
    pub translation: &'static str,
    pub fadl: &'static str,
    pub detail: &'static str,
    pub n: u32,
    pub target: u32,
    /// The Done card shows in the card's place, with the week's line under it.
    pub done: bool,
    pub week: String,
    pub evening: bool,
    /// The expanded collection is open (its Done card offers the way back, the daily one's offers it).
    pub more: bool,
    /// "3/12 · 5 done".
    pub position: String,
    pub current: usize,
    pub completed: u16,
    pub first: bool,
    /// The other list's link, with its progress: "Evening 0/13".
    pub other: String,
    /// Reset shows while any count is above 0; `confirm` asks for the second press; Undo shows while there is one.
    pub counting: bool,
    pub confirm: bool,
    pub options: bool,
    pub undo: bool,
    pub press: f32,
    /// The card's slide in (0 to 1, 1 at rest) and its direction (-1 from the left, 1 from the right).
    pub slide: f32,
    pub dir: f32,
    /// The panels shown (`SHOW_*`), the passage's scroll in DIPs, and its recording.
    pub show: u8,
    pub scroll: f32,
    pub audio: Audio,
}

/// What the host adds to a reading page's view: the other list's counts, the week, its Reset and Undo state, the
/// panels shown, the scroll and the recording.
pub struct Side<'a> {
    pub other: &'a Counts,
    pub week: [usize; 2],
    pub confirm: bool,
    pub options: bool,
    pub undo: bool,
    pub show: u8,
    pub scroll: f32,
    pub audio: Audio,
}

impl Reading {
    pub fn view(
        self,
        counts: &Counts,
        press: f32,
        (slide, dir): (f32, f32),
        side: Side<'_>,
    ) -> ReadView {
        let items = self.items();
        let item = self.item();
        let notes = item.and_then(Item::notes);
        let (done, total) = tally_in(items, counts);
        ReadView {
            title: match (self.evening, self.more) {
                (false, false) => "Morning adhkar",
                (true, false) => "Evening adhkar",
                (false, true) => "More, morning",
                (true, true) => "More, evening",
            },
            arabic: item.map_or_else(String::new, |i| i.parts.join(" ")),
            quran: item.is_some_and(Item::quran),
            meaning: item.map_or("", |i| i.meaning),
            source: item.map_or("", |i| i.source),
            translation: notes.map_or("", |n| n.translation),
            fadl: notes.map_or("", |n| n.fadl),
            detail: notes.map_or("", |n| n.source),
            n: u32::from(counts.get(self.at).copied().unwrap_or(0)),
            target: item.map_or(0, |i| u32::from(i.count)),
            done: self.done(),
            week: format!(
                "Last 7 days: {} mornings, {} evenings",
                side.week[0], side.week[1]
            ),
            evening: self.evening,
            more: self.more,
            position: format!("{}/{total} · {done} done", (self.at + 1).min(items.len())),
            current: self.at,
            completed: items
                .iter()
                .zip(counts)
                .enumerate()
                .fold(0, |bits, (i, (item, n))| {
                    bits | (u16::from(*n >= item.count) << i)
                }),
            first: self.at == 0,
            other: label_in(!self.evening, self.more, side.other),
            counting: counts.iter().any(|&n| n > 0),
            confirm: side.confirm,
            options: side.options && !self.done(),
            undo: side.undo,
            press,
            slide,
            dir,
            show: side.show,
            scroll: side.scroll,
            audio: side.audio,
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
        assert_eq!(beads.pick(2), beads, "the chosen chip keeps its count");
        assert_eq!(beads.pick(1), Count { phrase: 1, n: 0 });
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
            for count in RANDOMS {
                for previous in 0..POOL.len() {
                    let mut last = Some(previous);
                    let mut seen = [false; POOL.len()];
                    for at in slots(day, count) {
                        let phrase = pick(day, at, count, last);
                        assert_ne!(Some(phrase), last);
                        assert!(!seen[phrase]);
                        seen[phrase] = true;
                        last = Some(phrase);
                    }
                }
            }
        }
        assert!(pick(20_000, 40_000, 4, None) < POOL.len());
        let lines = POOL.iter().map(|&(ar, en)| (ar, en)).chain(
            MORNING
                .iter()
                .chain(&EVENING)
                .chain(&MORE_AM)
                .chain(&MORE_PM)
                .flat_map(|i| i.parts.iter().map(|page| (*page, i.meaning))),
        );
        for (arabic, meaning) in lines {
            assert!(
                !arabic.is_empty() && meaning.split_whitespace().count() <= 7,
                "{meaning}"
            );
            assert!(!meaning.contains(['!', '—']) && !arabic.contains(['!', '—', '…']));
        }
        assert!(random_text(0).contains('\n'));
    }

    #[test]
    fn a_random_slot_shows_only_on_its_day_from_its_time_to_five_minutes_after() {
        assert!(slot_shows(20_000, 40_000, 20_000, 40_000));
        assert!(slot_shows(20_000, 40_000, 20_000, 40_000 + STALE));
        assert!(
            !slot_shows(20_000, 40_000, 20_000, 40_001 + STALE),
            "a sleep"
        );
        assert!(
            !slot_shows(20_000, 40_000, 20_000, 39_000),
            "a clock set back"
        );
        assert!(
            !slot_shows(20_000, 40_000, 20_001, 40_000),
            "yesterday's slot"
        );
    }

    /// Letters of a page, harakat and spaces left out: a page stays short enough to read on the card.
    fn letters(page: &str) -> usize {
        page.chars()
            .filter(|c| {
                c.is_alphabetic() && !('\u{64B}'..='\u{652}').contains(c) && *c != '\u{670}'
            })
            .count()
    }

    #[test]
    fn the_lists_keep_their_order_and_counts_with_full_voweled_text_and_a_source() {
        assert_eq!((MORNING.len(), EVENING.len()), (12, 13));
        let counts = |items: &[Item]| items.iter().map(|i| i.count).collect::<Vec<_>>();
        // The order and targets the stored counts were written against (a migration keeps them).
        assert_eq!(counts(&MORNING), [1, 3, 3, 3, 1, 1, 1, 3, 3, 100, 10, 1]);
        assert_eq!(counts(&EVENING), [1, 3, 3, 3, 1, 1, 1, 3, 3, 100, 10, 1, 3]);
        assert_eq!(MORNING[..4], EVENING[..4]);
        assert_eq!(MORNING[6..12], EVENING[6..12]);
        for (am, pm) in MORNING[4..6].iter().zip(&EVENING[4..6]) {
            assert_ne!(
                am.parts, pm.parts,
                "the morning and evening wordings differ"
            );
        }
        assert!(
            KINGDOM_AM.parts[0].starts_with("أَصْبَحْنَا") && KINGDOM_PM.parts[0].starts_with("أَمْسَيْنَا")
        );
        assert!(KINGDOM_AM.parts[2].contains("الْيَوْمِ") && KINGDOM_PM.parts[2].contains("اللَّيْلَةِ"));
        assert!(BY_YOU_AM.parts[0].ends_with("النُّشُورُ") && BY_YOU_PM.parts[0].ends_with("الْمَصِيرُ"));
        for item in MORNING.iter().chain(&EVENING) {
            assert!(
                !item.source.is_empty() && !item.parts.is_empty(),
                "{}",
                item.meaning
            );
            for page in item.parts {
                assert!((1..=64).contains(&letters(page)), "{page}");
                // Voweled: a harakah for most letters.
                let marks = page
                    .chars()
                    .filter(|c| ('\u{64B}'..='\u{652}').contains(c))
                    .count();
                assert!(marks * 2 >= letters(page), "{page}");
            }
        }
    }

    #[test]
    fn every_quran_verse_ends_on_its_own_numbered_mark() {
        let numbers = |item: &Item| -> Vec<u32> {
            item.parts
                .join(" ")
                .split('\u{6DD}')
                .skip(1)
                .map(|tail| {
                    tail.chars()
                        .take_while(|c| ('\u{660}'..='\u{669}').contains(c))
                        .fold(0, |n, c| n * 10 + (u32::from(c) - 0x660))
                })
                .collect()
        };
        for (item, verses) in [
            (&KURSI, vec![255]),
            (&IKHLAS, (1..=4).collect()),
            (&FALAQ, (1..=5).collect()),
            (&NAS, (1..=6).collect()),
            (&BAQARAH_END, vec![285, 286]),
        ] {
            assert!(item.quran());
            assert_eq!(numbers(item), verses, "{}", item.meaning);
            assert!(
                item.parts
                    .last()
                    .unwrap()
                    .trim_end_matches(|c| ('\u{660}'..='\u{669}').contains(&c))
                    .ends_with('\u{6DD}')
            );
        }
        let quran: Vec<&Item> = MORNING
            .iter()
            .chain(&EVENING)
            .chain(&MORE_AM)
            .chain(&MORE_PM)
            .filter(|i| i.quran())
            .collect();
        assert!(quran.iter().all(|i| !numbers(i).is_empty()));
        // A mark never opens a line: it is held to the word before it.
        assert!(
            quran
                .iter()
                .all(|i| !i.parts.join(" ").contains(" \u{6DD}"))
        );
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
        // An older build's line (no log) still reads the same.
        let old = "20800;1,3,0,0,0,0,0,0,0,40,0,0;0,0,0,0,0,0,0,0,0,0,0,0,2";
        let read = Progress::from_line(old);
        assert_eq!(
            (read.day, read.counts[0][9], read.counts[1][12]),
            (20_800, 40, 2)
        );
        assert_eq!(read.log, Log::default());
    }

    fn full(evening: bool) -> Counts {
        let mut counts = [0; LONGEST];
        for (n, item) in counts.iter_mut().zip(list(evening)) {
            *n = item.count;
        }
        counts
    }

    #[test]
    fn a_returned_days_counts_and_reminders_follow_a_reset() {
        let mut p = Progress::default().on(20_000);
        p.counts[0] = full(false);
        p.log.mark(p.day, TOLD_AM);
        let mut back = p.on(20_001).on(20_000);
        assert_eq!(back.counts[0], full(false));
        back.counts[0] = [0; LONGEST];
        assert_eq!(back.marks(20_000), TOLD_AM);
    }

    #[test]
    fn a_finished_day_is_logged_and_the_week_counts_only_recorded_days() {
        let mut progress = Progress {
            day: 20_000,
            ..Progress::default()
        };
        progress.counts[0] = full(false);
        progress.counts[1][0] = 1; // evening started only
        assert!(progress.done(20_000, false) && !progress.done(20_000, true));
        let next = progress.on(20_001);
        assert_eq!(
            next.log.get(20_000),
            DONE_AM,
            "a part-done evening is not logged as done"
        );
        assert_eq!(next.week(20_001), [1, 0]);
        assert_eq!(next.week(20_007), [0, 0], "7 days back from today only");
        // A clock set back logs today's lists instead of losing them.
        let mut ahead = Progress {
            day: 20_010,
            ..next
        };
        ahead.counts[1] = full(true);
        let back = ahead.on(20_009);
        assert_eq!(back.log.get(20_010), DONE_PM);
        assert_eq!(
            back.on(20_010).marks(20_010),
            DONE_PM,
            "and they count again on return"
        );
        // The log keeps the 7 latest days, a full log never takes an older one, and its line round-trips.
        let mut log = Log::default();
        for day in 1..=10 {
            log.mark(day, DONE_AM);
        }
        assert_eq!((log.get(3), log.get(4), log.get(10)), (0, DONE_AM, DONE_AM));
        log.mark(2, DONE_PM);
        assert_eq!(log.get(2), 0);
        log.mark(10, TOLD_PM);
        assert_eq!(log.get(10), DONE_AM | TOLD_PM);
        assert_eq!(Log::from_line(&log.line().unwrap()), log);
        assert_eq!(Log::default().line(), None);
        assert_eq!(
            Log::from_line("x,5:1,-3:1,7:a,9:255").get(9),
            15,
            "junk skipped, bits kept known"
        );
        assert_eq!(Log::from_line("x,5:1").get(5), DONE_AM);
    }

    #[test]
    fn a_reminder_waits_for_its_time_then_shows_within_the_catch_up_only() {
        assert_eq!(remind(30_000, 29_000), Remind::Wait(1_000));
        assert_eq!(remind(30_000, 30_000), Remind::Now);
        assert_eq!(remind(30_000, 30_000 + CATCH_UP), Remind::Now);
        assert_eq!(remind(30_000, 30_001 + CATCH_UP), Remind::Gone);
        assert!(REMIND_AFTERS.contains(&REMIND_AFTER));
        // Both lists: morning due now, evening waits; the wait is to the evening one.
        let at = [Some(20_000), Some(55_000)];
        assert_eq!(
            reminders(at, [true, true], 0, 20_100),
            ([true, false], 34_900)
        );
        // Told, done or switched off: no second notice, and no wait for it.
        assert_eq!(
            reminders(at, [true, true], TOLD_AM, 20_100).0,
            [false, false]
        );
        assert_eq!(
            reminders(at, [true, true], DONE_AM, 20_100).0,
            [false, false]
        );
        assert_eq!(reminders(at, [false, true], 0, 20_100).0, [false, false]);
        let (show, wait) = reminders(at, [true, true], DONE_PM | TOLD_AM, 20_100);
        assert_eq!(
            (show, wait),
            ([false, false], 86_401 - 20_100),
            "next pass just past midnight"
        );
        // A wake two hours late lets the morning go; no place (no times) waits for midnight only.
        assert_eq!(
            reminders(at, [true, true], 0, 20_000 + CATCH_UP + 1).0,
            [false, false]
        );
        assert_eq!(
            reminders([None, None], [true, true], 0, 86_400),
            ([false, false], 1)
        );
    }

    #[test]
    fn the_header_offers_both_lists_with_progress_and_marks_the_one_due() {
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
        let dues: Vec<_> = (0..5).map(|i| due(&at(i))).collect();
        assert_eq!(dues, [Some(false), None, Some(true), Some(true), None]);
        // No place: no list is due, but both are still there.
        let none = crate::prayer_tab::View {
            message: Some("Set a city for prayer times."),
            action: crate::weather::Action::SetCity,
            ..Default::default()
        };
        let mut progress = Progress {
            day: 20_000,
            ..Progress::default()
        };
        progress.counts[0][0] = 1;
        progress.counts[1] = full(true);
        let entry = Entry::of(&none, &progress, 20_000);
        assert_eq!(entry.due, None);
        assert_eq!(
            entry.labels,
            ["Morning 1/12".to_owned(), "Evening done".to_owned()]
        );
        let tomorrow = Entry::of(&at(0), &progress, 20_001);
        assert_eq!(
            tomorrow.labels[1], "Evening 0/13",
            "yesterday's counts are not today's"
        );
    }

    fn side(other: &Counts) -> Side<'_> {
        Side {
            other,
            week: [2, 1],
            confirm: false,
            options: false,
            undo: false,
            show: 0,
            scroll: 0.0,
            audio: Audio::None,
        }
    }

    #[test]
    fn every_reading_shows_its_entire_passage_on_the_first_card() {
        let counts = Counts::default();
        for evening in [false, true] {
            let mut reader = Reading::open(evening, &counts, false);
            for (at, item) in list(evening).iter().enumerate() {
                reader.go(at);
                let view = reader.view(&counts, 0.0, (1.0, 1.0), side(&counts));
                assert_eq!(view.arabic, item.parts.join(" "), "{}", item.meaning);
            }
        }
    }

    #[test]
    fn the_last_repetition_goes_on_by_itself_and_the_list_ends_on_done_only_when_complete() {
        let mut counts = [0u8; LONGEST];
        let mut page = Reading::open(false, &counts, true);
        assert_eq!((page.at, page.done()), (0, false));
        // Ayat al-Kursi is said once: that one count goes on to the Ikhlas (three) by itself.
        assert!(page.tap(&mut counts) && (page.at, counts[0]) == (1, 1));
        for n in 1..=2 {
            assert!(page.tap(&mut counts) && (page.at, counts[1]) == (1, n));
        }
        assert!(
            page.tap(&mut counts) && (page.at, counts[1]) == (2, 3),
            "the third goes on"
        );
        // The chevrons move between readings without changing counts; a finished one is never over-counted.
        let before = counts;
        assert!(page.step(false, &counts) && page.at == 1);
        assert!(page.tap(&mut counts) && page.at == 2 && counts == before);
        assert!(page.step(true, &counts) && page.at == 3);
        assert!(page.step(false, &counts) && page.at == 2);
        assert_eq!(counts, before);
        page.go(0);
        assert!(!page.step(false, &counts));
        // Leaving the final dhikr returns to the first unfinished one.
        let last = |page: &mut Reading| page.go(page.total() - 1);
        last(&mut page);
        assert!(page.step(true, &counts) && (page.at, page.done()) == (2, false));
        // Finishing the last dhikr while others are open wraps round to the first one still open.
        last(&mut page);
        assert!(page.tap(&mut counts) && page.at == 2);
        // Done only once every dhikr is at its target, from the last count or from the chevron.
        let mut almost = full(false);
        almost[9] = 99;
        let mut page = Reading::open(false, &almost, false);
        assert_eq!(page.at, 9);
        assert!(page.tap(&mut almost) && page.done() && almost == full(false));
        assert!(!page.tap(&mut almost), "the Done card ignores a tap");
        assert_eq!(almost, full(false));
        counts = full(false);
        last(&mut page);
        assert!(page.step(true, &counts) && page.done() && !page.step(true, &counts));
        assert!(page.step(false, &counts) && page.at == page.total() - 1);
        let view = page.view(&counts, 0.0, (1.0, 1.0), side(&[0; LONGEST]));
        assert_eq!(view.position, "12/12 · 12 done");
        assert_eq!(view.current, 11);
        assert_eq!(view.completed, (1 << 12) - 1);
        assert_eq!(view.other, "Evening 0/13");
        // Reset: counts to 0 and back to the first.
        page.reset(&mut counts);
        assert_eq!((page.at, counts), (0, [0; LONGEST]));
        assert!(!page.view(&counts, 0.0, (1.0, 1.0), side(&counts)).counting);
        // Opening on a half-done day starts at the first dhikr below its target; all done opens on Done.
        counts[0] = 1;
        counts[1] = 3;
        assert_eq!(Reading::open(false, &counts, false).at, 2);
        let counts = full(true);
        assert!(Reading::open(true, &counts, false).done());
        let view =
            Reading::open(true, &counts, false).view(&counts, 0.0, (1.0, 1.0), side(&counts));
        assert!(view.done && view.evening && view.counting && !view.more);
        assert_eq!(view.week, "Last 7 days: 2 mornings, 1 evenings");
    }

    #[test]
    fn undo_after_the_last_repetition_returns_to_the_complete_text_of_that_dhikr() {
        let mut counts = [0u8; LONGEST];
        let mut page = Reading::open(false, &counts, false);
        for _ in 0..3 {
            page.tap(&mut counts);
        }
        assert_eq!((page.at, counts[0], counts[1]), (1, 1, 2));
        // Undo of the Kursi's count, made before the page went on: back to the Kursi, its count taken back.
        assert!(page.undo(&mut counts, 0) && (page.at, counts[0]) == (0, 0));
        assert!(!page.undo(&mut counts, 0), "nothing left to undo there");
        assert!(!page.undo(&mut counts, 99));
        let view = page.view(&counts, 0.0, (1.0, 1.0), side(&counts));
        assert!(view.first && view.quran && view.n == 0);
        assert_eq!(view.arabic, KURSI.parts.join(" "));
        assert_eq!(view.source, "Quran 2:255 · Hisn al-Muslim 75");
        assert!(view.translation.starts_with("Allah! There is none worthy"));
        assert!(view.fadl.contains("أُجير من الجن") && view.detail.starts_with("أخرجه الحاكم"));
        // The count that goes on again after the undo is one count, not two.
        assert!(page.tap(&mut counts) && (page.at, counts[0], counts[1]) == (1, 1, 2));
    }

    /// Letters only, the way two spellings of one text compare: harakat, Quran marks, tatweel, punctuation and
    /// spaces dropped, every alif form one alif.
    fn skeleton(text: &str) -> String {
        text.chars()
            .filter(|c| {
                c.is_alphabetic()
                    && !matches!(u32::from(*c), 0x610..=0x61A | 0x64B..=0x65F | 0x670 | 0x6D6..=0x6ED | 0x640)
            })
            .map(|c| match c {
                'أ' | 'إ' | 'آ' | 'ٱ' => 'ا',
                c => c,
            })
            .collect()
    }

    /// `text` with each run of harakat in canonical (code point) order: the DB writes shadda before its vowel,
    /// Unicode puts it after; both draw the same.
    fn canonical(text: &str) -> String {
        let mut out: Vec<char> = Vec::new();
        let mut run: Vec<char> = Vec::new();
        for c in text.chars().chain(['\0']) {
            if ('\u{64B}'..='\u{652}').contains(&c) {
                run.push(c);
                continue;
            }
            run.sort_unstable();
            out.append(&mut run);
            out.push(c);
        }
        out.pop();
        out.into_iter().collect()
    }

    /// The `field` string of DB record `order` in a vendored file, unescaped.
    fn record(json: &str, order: u8, field: &str) -> String {
        let at = json
            .find(&format!("\"order\": {order},"))
            .expect("the record is there");
        let key = format!("\"{field}\": \"");
        let start = at + json[at..].find(&key).expect("the field is there") + key.len();
        let mut out = String::new();
        let mut chars = json[start..].chars();
        while let Some(c) = chars.next() {
            match c {
                '"' => break,
                '\\' => match chars.next() {
                    Some('n') => out.push('\n'),
                    Some(other) => out.push(other),
                    None => break,
                },
                c => out.push(c),
            }
        }
        out
    }

    const AR: &str = include_str!("../assets/adhkar/seen-arabic/ar.json");
    const EN: &str = include_str!("../assets/adhkar/seen-arabic/en.json");

    #[test]
    fn the_generated_notes_are_the_vendored_db_text_but_for_the_listed_corrections() {
        // As scripts/adhkar-import.ps1 trims a field: spaces and a stray leading comma only.
        let trim = |text: String| text.trim().trim_start_matches(['،', ' ']).trim().to_owned();
        // And as it corrects one (assets/adhkar/PROVENANCE.md): each wrong text is there once.
        let fix = |text: String, wrong: &str, right: &str| {
            assert_eq!(text.matches(wrong).count(), 1, "{text}");
            text.replace(wrong, right)
        };
        for notes in &seen::SEEN {
            let mut translation = trim(record(EN, notes.order, "translation"));
            let mut source = trim(record(AR, notes.order, "source"));
            if notes.order == 20 {
                // Its Arabic says السميع.
                translation = fix(translation, "The All-Seeing", "The All-Hearing");
            }
            if [20, 21, 28, 32].contains(&notes.order) {
                source = fix(source, " \u{2018}", "");
            }
            assert_eq!(notes.translation, translation);
            assert_eq!(notes.fadl, trim(record(AR, notes.order, "fadl")));
            assert_eq!(notes.source, source);
        }
    }

    #[test]
    fn every_reading_maps_to_its_own_db_record_with_the_same_count_and_words() {
        for item in MORNING
            .iter()
            .chain(&EVENING)
            .chain(&MORE_AM)
            .chain(&MORE_PM)
        {
            let notes = item.notes().expect("every reading has its record");
            assert_eq!(notes.count, item.count, "{}", item.meaning);
            assert!(!notes.translation.is_empty() && !notes.source.is_empty());
            // The first words (after a basmala) are the record's own: no reading shows another's notes.
            let ours = skeleton(
                item.parts
                    .iter()
                    .find(|part| **part != BASMALA)
                    .expect("a part past the basmala"),
            );
            let theirs = skeleton(&record(AR, item.seen, "content"));
            let head: String = ours.chars().take(14).collect();
            assert!(theirs.starts_with(&head), "{}: {head}", item.meaning);
        }
        // Morning and evening twins keep their own records.
        assert_eq!((KINGDOM_AM.seen, KINGDOM_PM.seen), (7, 8));
        assert_eq!((FITRA_AM.seen, FITRA_PM.seen), (25, 26));
    }

    #[test]
    fn the_expanded_lists_are_the_dbs_reviewed_text_apart_from_the_daily_goal() {
        assert_eq!((MORE_AM.len(), MORE_PM.len()), (7, 4));
        let daily: Vec<u8> = MORNING.iter().chain(&EVENING).map(|i| i.seen).collect();
        for item in MORE_AM.iter().chain(&MORE_PM) {
            assert!(
                !daily.contains(&item.seen),
                "{} is already daily",
                item.meaning
            );
            // Word for word the DB's text (harakat in canonical order), but where noted: Quran from quran.com, 93
            // as 92, 90 evening's verb.
            if !item.quran() && ![NO_GOD_100.seen, FITRA_PM.seen].contains(&item.seen) {
                assert_eq!(
                    canonical(&item.parts.join(" ")),
                    canonical(&record(AR, item.seen, "content"))
                );
            }
        }
        assert!(
            FITRA_PM.parts[0].starts_with("أَمْسَيْنَا") && FITRA_PM.parts[1..] == FITRA_AM.parts[1..]
        );
        assert!(BAQARAH_END.quran() && !BAQARAH_END.parts.iter().any(|p| p.contains(['ۚ', 'ۖ', 'ۗ'])));
        // Their counts round-trip on their own line, against their own lists, and start over each day.
        let mut more = More::default().on(20_000);
        more.counts[0][6] = 40;
        more.counts[1][3] = 1;
        let line = more.line().unwrap();
        assert_eq!(line, "20000;0,0,0,0,0,0,40;0,0,0,1");
        assert_eq!(More::from_line(&line), more);
        assert_eq!(
            More::from_line("20000;0,0,0,0,0,0,0,0;0"),
            More::default(),
            "8 morning"
        );
        assert_eq!(
            More::from_line("20000;0;0,0,0,0,0"),
            More::default(),
            "5 evening"
        );
        assert_eq!(More::from_line("20000;0,0,0,0,0,0,200;0").counts[0][6], 100);
        assert_eq!(more.on(20_000), more);
        assert_eq!(more.on(20_001).counts, [[0; LONGEST]; 2]);
        assert_eq!(More::default().line(), None);
        // A reader on the expanded list counts and finishes on its own items.
        let mut counts = [0; LONGEST];
        let mut page = Reading::open_in(true, true, &counts, false);
        assert_eq!((page.total(), page.item().unwrap().seen), (4, 3));
        for _ in 0..4 {
            assert!(page.tap(&mut counts));
        }
        assert!(page.done() && counts[..4] == [1, 1, 1, 1]);
        let view = page.view(&counts, 0.0, (1.0, 1.0), side(&[0; LONGEST]));
        assert!(view.done && view.more && view.title == "More, evening");
        assert_eq!(view.other, "Morning 0/7");
    }

    #[test]
    fn a_chosen_recording_is_kept_per_db_record_and_round_trips() {
        let mut reader = Reader::default();
        reader.set_audio(30, Some(r"C:\a, b\refuge.mp3".into()));
        reader.set_audio(2, Some("kursi.wav".into()));
        reader.set_audio(99, Some("not a record.mp3".into()));
        reader.set_audio(3, Some(String::new()));
        assert_eq!(reader.audio(2), Some("kursi.wav"));
        assert_eq!(
            (reader.audio.len(), reader.audio(99), reader.audio(3)),
            (2, None, None)
        );
        let mut back = Reader::default();
        for line in reader.audio_lines() {
            back.add_audio_line(&line);
        }
        for junk in ["", "x", "abc,d.mp3", "300,e.mp3"] {
            back.add_audio_line(junk);
        }
        assert_eq!(back.audio, reader.audio);
        reader.set_audio(2, None);
        assert_eq!(reader.audio(2), None);
        assert_eq!((Reader::show_from("255"), Reader::show_from("x")), (7, 0));
    }
}
