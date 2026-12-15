//! The Shelf's Copied list: a small newest-first history of copied text. Pure state, no I/O; the OS side is
//! `clipboard_os`. Contents are never logged anywhere. Text only: images and files are not kept.

/// Entries kept; a new one evicts the oldest.
pub const MAX: usize = 12;
/// UTF-16 units kept per entry, in memory only (12 whole clips stay near 400 KB); longer text is cut.
pub const MAX_UNITS: usize = 16_384;
/// Public slots: two entries and a separate footer pager.
pub const VISIBLE: usize = crate::shelf::VISIBLE;
/// Entries per focal row.
const PER_PAGE: usize = VISIBLE - 1;

/// One copied text; `cut` when the copy ran past `MAX_UNITS` and only its start was kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Clip {
    pub text: String,
    pub cut: bool,
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Clips {
    items: Vec<Clip>,
    page: usize,
}

impl Clips {
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
    pub fn items(&self) -> &[Clip] {
        &self.items
    }
    pub fn has_more(&self) -> bool {
        self.items.len() > PER_PAGE
    }
    fn start(&self) -> usize {
        if self.has_more() {
            (self.page % self.items.len().div_ceil(PER_PAGE)) * PER_PAGE
        } else {
            0
        }
    }
    /// The entries in the grid: all of them, or one page beside the "More" cell.
    pub fn visible(&self) -> &[Clip] {
        let start = self.start();
        let len = PER_PAGE;
        &self.items[start..(start + len).min(self.items.len())]
    }
    /// The grid cells drawn: the entries plus "More" when there is overflow.
    pub fn slot_count(&self) -> usize {
        if self.has_more() {
            VISIBLE
        } else {
            self.visible().len()
        }
    }
    /// The list index behind grid cell `slot`; none for the "More" cell or an empty one.
    pub fn absolute(&self, slot: usize) -> Option<usize> {
        (slot < self.visible().len()).then(|| self.start() + slot)
    }
    pub fn next_page(&mut self) {
        if self.has_more() {
            self.page = self.start() / PER_PAGE + 1;
        }
    }
    /// A copy arrives: whitespace-only text is ignored, an older entry with the same text moves to the front
    /// (cut if either was: a cut clip clicked back comes in whole), the list stays within `MAX`, text past
    /// `MAX_UNITS` is cut and marked. False when nothing changed (the newest already is this text).
    pub fn add(&mut self, text: &str) -> bool {
        if text.trim().is_empty() {
            return false;
        }
        let mut units = 0;
        let kept: String = text
            .chars()
            .take_while(|c| {
                units += c.len_utf16();
                units <= MAX_UNITS
            })
            .collect();
        let cut = kept.len() < text.len();
        let at = self.items.iter().position(|c| c.text == kept);
        if at == Some(0) {
            self.items[0].cut |= cut;
            return false;
        }
        let cut = cut || at.is_some_and(|at| self.items.remove(at).cut);
        self.items.insert(0, Clip { text: kept, cut });
        self.items.truncate(MAX);
        self.page = 0;
        true
    }
    pub fn remove(&mut self, index: usize) -> bool {
        let found = index < self.items.len();
        if found {
            self.items.remove(index);
            self.page = self.page.min(self.items.len().saturating_sub(1) / PER_PAGE);
        }
        found
    }
    pub fn clear(&mut self) -> bool {
        let had = !self.items.is_empty();
        self.items.clear();
        self.page = 0;
        had
    }
}

/// One line for a capsule: whitespace runs collapse to a single space.
pub fn preview(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Bytes a version 15-M code holds in byte mode: the card's largest code.
const QR_MAX_BYTES: usize = 412;

/// Clipboard QR: the clip as module rows (`1` dark, `0` light, one line per row), byte mode, UTF-8 as stored,
/// error correction M, versions 1 to 15. Err is the notice to show. A cut clip (thousands of units) is always
/// over the byte limit, so it is refused rather than encoded wrong. Nothing here is logged.
pub fn qr(text: &str) -> Result<String, &'static str> {
    use qrcodegen::{QrCode, QrCodeEcc, QrSegment, Version};
    const _: () = assert!(
        MAX_UNITS > QR_MAX_BYTES,
        "a cut clip must be too long for a QR code"
    );
    if text.len() > QR_MAX_BYTES {
        return Err("Too long for a QR code.");
    }
    let code = QrCode::encode_segments_advanced(
        &[QrSegment::make_bytes(text.as_bytes())],
        QrCodeEcc::Medium,
        Version::new(1),
        Version::new(15),
        None,
        false,
    )
    .map_err(|_| "Couldn't make a QR code.")?;
    let side = code.size();
    Ok((0..side)
        .map(|y| {
            (0..side)
                .map(|x| if code.get_module(x, y) { '1' } else { '0' })
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n"))
}

/// The store line for an entry: `\` and line breaks escaped so it stays one line.
pub fn encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            c => out.push(c),
        }
    }
    out
}

pub fn decode(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some(other) => out.push(other),
            None => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copies_dedupe_cap_and_page() {
        let mut clips = Clips::default();
        assert!(!clips.add("  \n"));
        assert!(clips.add("a") && !clips.add("a"));
        assert!(
            clips.add("b") && clips.add("a"),
            "an older equal moves to the front"
        );
        let texts = |clips: &Clips| {
            clips
                .items()
                .iter()
                .map(|c| c.text.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(texts(&clips), ["a", "b"]);
        for n in 0..20 {
            clips.add(&n.to_string());
        }
        assert_eq!(clips.items().len(), MAX);
        assert!(clips.has_more() && clips.slot_count() == VISIBLE);
        assert_eq!(clips.visible().len(), PER_PAGE);
        clips.next_page();
        assert_eq!(clips.absolute(0), Some(PER_PAGE));
        let whole = "y".repeat(3_000);
        assert!(clips.add(&whole));
        assert_eq!(
            clips.items()[0],
            Clip {
                text: whole,
                cut: false
            }
        );
        let at_cap = "x".repeat(MAX_UNITS);
        assert!(
            clips.add(&at_cap) && !clips.items()[0].cut,
            "exactly the cap is whole"
        );
        let long = "x".repeat(MAX_UNITS * 2);
        assert!(
            !clips.add(&long),
            "a long copy whose start is already the newest text adds nothing"
        );
        assert!(clips.items()[0].cut && clips.items()[0].text == at_cap);
        assert!(!clips.add(&long), "the same long copy dedupes");
        // A cut clip clicked back comes in whole: still one entry, still marked cut.
        assert!(clips.add("z") && clips.add(&at_cap));
        assert!(
            clips.items()[0].cut && texts(&clips).iter().filter(|t| **t == at_cap).count() == 1
        );
        // A surrogate pair never splits at the cap.
        assert!(clips.add(&format!("{}\u{1f600}", "x".repeat(MAX_UNITS - 1))));
        assert!(clips.items()[0].cut && clips.items()[0].text.len() == MAX_UNITS - 1);
    }

    #[test]
    fn a_store_line_survives_breaks_and_backslashes() {
        let text = "a\\b\r\nc=d";
        assert_eq!(decode(&encode(text)), text);
        assert!(!encode(text).contains(['\n', '\r']));
        assert_eq!(preview(" a \n\n b\t"), "a b");
    }

    #[test]
    fn qr_codes_fit_version_15_and_refuse_the_rest() {
        let rows =
            |text: &str| qr(text).map(|code| code.lines().map(str::to_owned).collect::<Vec<_>>());
        let big = rows(&"a".repeat(399)).expect("399 ASCII fits");
        assert_eq!(big.len(), 21 + 4 * 14, "version 15");
        assert!(big.iter().all(|row| row.len() == big.len()));
        assert!(qr(&"a".repeat(400)).is_ok(), "a whole 400 fits now");
        // 137 three-byte letters are 411 bytes and fit; 138 are 414.
        assert!(qr(&"\u{4e2d}".repeat(137)).is_ok());
        assert_eq!(qr(&"\u{4e2d}".repeat(138)), Err("Too long for a QR code."));
        let mixed = |ascii| format!("{}{}", "\u{4e2d}".repeat(13), "a".repeat(ascii));
        assert!(qr(&mixed(373)).is_ok(), "412 bytes fit");
        assert_eq!(
            qr(&mixed(374)),
            Err("Too long for a QR code."),
            "413 bytes do not"
        );
        let small = rows("hi\nthere").expect("short text fits");
        assert!(small.len() <= 25, "version 1 or 2");
        // The three finder patterns: a dark 7x7 ring at the top left, top right and bottom left.
        let n = small.len();
        for (x, y) in [(0, 0), (n - 7, 0), (0, n - 7)] {
            assert_eq!(&small[y][x..x + 7], "1111111");
            assert_eq!(&small[y + 1][x..x + 7], "1000001");
            assert_eq!(&small[y + 3][x..x + 7], "1011101");
        }
        assert_ne!(rows("hi\nthere"), rows("hi there"), "line breaks are kept");
    }
}
