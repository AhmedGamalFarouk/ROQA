//! The tasbih counter (`cook/design/muslim-features.md` E): the phrase, the count and the words the Dhikr page shows.
//! Pure rules; a count and a phrase number are the only state, kept in the store, never any text.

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
    /// The line under the phrase: none while a free count runs.
    pub fn helper(self) -> &'static str {
        match (self.n, self.done()) {
            (0, _) => "Tap to count",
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

/// What the page draws: ready text, the chosen chip, and the bead's press and the track's fill at this frame.
pub struct View {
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
        assert_eq!(at(0, 0).helper(), "Tap to count");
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
}
