//! The Arabic of the adhkar notice and the reader. The notice line uses the system face with the clearest harakat
//! (`cook/design/adhkar-spec.md` section 2), found once. The reader uses Noto Naskh Arabic
//! (SIL OFL 1.1, bundled in `assets/fonts` and loaded from ROQA's own bytes into a private
//! collection: nothing is installed system-wide), at one size, wrapped, never trimmed or shrunk: a long passage
//! scrolls (`layout::dhikr::page`, `wheel`). Names and headings are in Aref Ruqaa, bundled the same way. Always its own right-to-left layout, never mixed with an English line.

use super::*;
use std::sync::OnceLock;
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_LINE_SPACING_METHOD_UNIFORM, DWRITE_PARAGRAPH_ALIGNMENT_NEAR, DWRITE_WORD_WRAPPING_WRAP,
    IDWriteFactory5, IDWriteFontCollection, IDWriteFontCollection1,
};
use windows::core::BOOL;

/// A system family and the (size, line height) of the notice line, in DIPs.
#[derive(Clone, Copy)]
struct Face {
    family: PCWSTR,
    notice: (f32, f32),
}

/// The chain, in the spec's order: a missing family drops to the default font, so each is probed (`found`).
fn face(index: usize) -> Face {
    let (family, notice) = match index {
        0 => (w!("Dubai"), (17.0, 26.0)),
        1 => (w!("Simplified Arabic"), (19.0, 28.0)),
        2 => (w!("Segoe UI"), (15.0, 24.0)),
        _ => (w!("Tahoma"), (14.0, 24.0)),
    };
    Face { family, notice }
}

/// The first family of the chain the machine has; Segoe UI (always there) when the probe itself fails.
fn found() -> Face {
    static FOUND: OnceLock<usize> = OnceLock::new();
    let probe = || -> Option<usize> {
        // SAFETY: the shared factory and its system collection are read once; the outputs are local.
        unsafe {
            let factory: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED).ok()?;
            let mut collection = None;
            factory
                .GetSystemFontCollection(&mut collection, false)
                .ok()?;
            let collection = collection?;
            (0..4).find(|&i| {
                let (mut at, mut exists) = (0, BOOL(0));
                collection
                    .FindFamilyName(face(i).family, &mut at, &mut exists)
                    .is_ok()
                    && exists.as_bool()
            })
        }
    };
    face(*FOUND.get_or_init(|| probe().unwrap_or(2)))
}

/// Which one-line use: the notice's phrase in the system face, or a name in Aref Ruqaa.
#[derive(Clone, Copy)]
pub(super) enum Size {
    Notice,
    Name,
}

fn layout(
    text: &str,
    (size, line): (f32, f32),
    scale: f32,
    area: (f32, f32),
) -> Result<IDWriteTextLayout> {
    let font = Font {
        family: found().family,
        size: size * scale,
        weight: DWRITE_FONT_WEIGHT_NORMAL,
        designator: 1.0,
        align: DWRITE_TEXT_ALIGNMENT_CENTER,
    };
    let layout = layout_with(text, &font, area.0, area.1, true)?;
    // SAFETY: a setter on a layout this call owns. Uniform spacing keeps the marks above and below clear of the box.
    unsafe {
        layout.SetLineSpacing(
            DWRITE_LINE_SPACING_METHOD_UNIFORM,
            line * scale,
            0.7 * line * scale,
        )?;
    }
    Ok(layout)
}

/// Draws `text` centred in `rect`. A layout that cannot be built leaves the line out of the frame.
pub(super) fn draw(
    context: &ID2D1DeviceContext,
    text: &str,
    rect: D2D_RECT_F,
    size: Size,
    scale: f32,
    color: impl Into<TextPaint>,
) -> Result<()> {
    let area = (rect.right - rect.left, rect.bottom - rect.top);
    let (built, top) = match size {
        Size::Notice => (layout(text, found().notice, scale, area), rect.top),
        Size::Name => {
            let style = name(DWRITE_TEXT_ALIGNMENT_CENTER);
            let top = rect.top + (area.1 - style.line * scale) / 2.0;
            let built = block(text, &style, area.0 / scale, scale);
            (built.map(|(layout, _)| layout), top)
        }
    };
    match built {
        Ok(layout) => draw_layout(context, &layout, D2D_RECT_F { top, ..rect }, color),
        Err(_) => Ok(()),
    }
}

const VERSE_FONT: &[u8] = include_bytes!("../../assets/fonts/AmiriQuran-Regular.ttf");
const NASKH: &[u8] = include_bytes!("../../assets/fonts/NotoNaskhArabic.ttf");
const RUQAA: &[u8] = include_bytes!("../../assets/fonts/ArefRuqaa-Bold.ttf");

thread_local! {
    /// The reader's faces in a collection private to ROQA, built once per thread from the bundled bytes; none
    /// when DirectWrite cannot (before Windows 10 1803), and the reader falls back to the system chain.
    static FONTS: std::cell::OnceCell<Option<IDWriteFontCollection1>> = const { std::cell::OnceCell::new() };
}

fn private_fonts() -> Option<IDWriteFontCollection1> {
    let load = || -> Result<IDWriteFontCollection1> {
        // SAFETY: the shared factory, the in-memory loader and the font set are made and used on this thread; the
        // loader copies the font bytes (no owner object), so nothing borrows past this call.
        unsafe {
            let factory: IDWriteFactory5 = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let loader = factory.CreateInMemoryFontFileLoader()?;
            factory.RegisterFontFileLoader(&loader)?;
            let builder = factory.CreateFontSetBuilder()?;
            for bytes in [NASKH, VERSE_FONT, RUQAA] {
                let file = loader.CreateInMemoryFontFileReference(
                    &factory,
                    bytes.as_ptr().cast(),
                    bytes.len() as u32,
                    None,
                )?;
                builder.AddFontFile(&file)?;
            }
            factory.CreateFontCollectionFromFontSet(&builder.CreateFontSet()?)
        }
    };
    FONTS.with(|fonts| fonts.get_or_init(|| load().ok()).clone())
}

/// How a block of the reader's document is inked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Ink {
    Passage,
    Caption,
    Heading,
    Note,
}

/// One laid-out block, `top` DIPs down the document, with a hairline above it when `rule`.
pub(super) struct Block {
    pub(super) layout: IDWriteTextLayout,
    pub(super) top: f32,
    pub(super) ink: Ink,
    pub(super) rule: bool,
}

/// The reader's document: the passage, its caption, and the panels the view shows, stacked in DIPs.
pub(super) struct Doc {
    pub(super) blocks: Vec<Block>,
    pub(super) height: f32,
    /// Where the translation, virtue and source panels start (their heading's rule), when shown.
    pub(super) marks: [Option<f32>; 3],
}

/// A block's face: family (the private collection's when `private`), size and line height in DIPs, its side.
struct Style {
    family: PCWSTR,
    private: bool,
    size: f32,
    line: f32,
    rtl: bool,
    align: DWRITE_TEXT_ALIGNMENT,
    weight: DWRITE_FONT_WEIGHT,
}

const PASSAGE: f32 = 22.0;
const NOTE: f32 = 16.5;

fn arabic(size: f32, line: f32, align: DWRITE_TEXT_ALIGNMENT) -> Style {
    let private = private_fonts().is_some();
    Style {
        family: if private {
            w!("Noto Naskh Arabic")
        } else {
            found().family
        },
        private,
        size,
        line,
        rtl: true,
        align,
        weight: DWRITE_FONT_WEIGHT_NORMAL,
    }
}

/// A name or a heading in Aref Ruqaa, the hand of letters and shop signs (`design/two-dots`).
fn name(align: DWRITE_TEXT_ALIGNMENT) -> Style {
    let naskh = arabic(17.0, 26.0, align);
    Style {
        family: if naskh.private {
            w!("Aref Ruqaa")
        } else {
            naskh.family
        },
        weight: DWRITE_FONT_WEIGHT_BOLD,
        ..naskh
    }
}

fn latin(size: f32, line: f32, align: DWRITE_TEXT_ALIGNMENT, weight: DWRITE_FONT_WEIGHT) -> Style {
    Style {
        family: TEXT_FONT,
        private: false,
        size,
        line,
        rtl: false,
        align,
        weight,
    }
}

/// DirectWrite indexes UTF-16. Keep the end sign and all its digits together in Amiri Quran:
/// Noto Naskh draws the frame but loses the digits on Windows.
fn verse_ranges(wide: &[u16]) -> impl Iterator<Item = DWRITE_TEXT_RANGE> + '_ {
    wide.iter().enumerate().filter_map(|(start, &unit)| {
        if unit != 0x06dd {
            return None;
        }
        let digits = wide[start + 1..]
            .iter()
            .take_while(|&&c| (0x0660..=0x0669).contains(&c))
            .count();
        Some(DWRITE_TEXT_RANGE {
            startPosition: start as u32,
            length: 1 + digits as u32,
        })
    })
}

/// `text` wrapped to `width` DIPs in `style` at `scale`, with its height in DIPs. Nothing is trimmed.
fn block(text: &str, style: &Style, width: f32, scale: f32) -> Result<(IDWriteTextLayout, f32)> {
    let wide: Vec<u16> = text.encode_utf16().collect();
    let collection: Option<IDWriteFontCollection> = if style.private {
        private_fonts().map(Into::into)
    } else {
        None
    };
    let locale = if style.rtl { w!("ar") } else { w!("en-us") };
    // SAFETY: the shared factory; the format and layout are this call's own.
    unsafe {
        let factory: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
        let format = factory.CreateTextFormat(
            style.family,
            collection.as_ref(),
            style.weight,
            DWRITE_FONT_STYLE_NORMAL,
            DWRITE_FONT_STRETCH_NORMAL,
            style.size * scale,
            locale,
        )?;
        if style.rtl {
            format.SetReadingDirection(DWRITE_READING_DIRECTION_RIGHT_TO_LEFT)?;
        }
        format.SetTextAlignment(style.align)?;
        format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_NEAR)?;
        format.SetWordWrapping(DWRITE_WORD_WRAPPING_WRAP)?;
        // Uniform lines, the baseline low in each: the harakat above and below never touch the next line.
        format.SetLineSpacing(
            DWRITE_LINE_SPACING_METHOD_UNIFORM,
            style.line * scale,
            0.72 * style.line * scale,
        )?;
        let layout = factory.CreateTextLayout(&wide, &format, width * scale, f32::MAX)?;
        if style.private {
            for range in verse_ranges(&wide) {
                layout.SetFontFamilyName(w!("Amiri Quran"), range)?;
            }
        }
        let mut metrics = DWRITE_TEXT_METRICS::default();
        layout.GetMetrics(&mut metrics)?;
        Ok((layout, metrics.height / scale))
    }
}

/// The document of `view`'s passage at `scale`: the Arabic, the reading's name and reference, and, as the view's
/// chips ask, the English translation, the Arabic virtue and the Arabic source with its credit.
pub(super) fn document(view: &crate::dhikr::ReadView, scale: f32) -> Result<Doc> {
    use crate::dhikr::{SHOW_EN, SHOW_FADL, SHOW_SOURCE};
    let width = crate::layout::dhikr::COLUMN.1;
    let mut doc = Doc {
        blocks: Vec::new(),
        height: 6.0,
        marks: [None; 3],
    };
    let add =
        |doc: &mut Doc, text: &str, style: Style, ink: Ink, gap: f32, rule: bool| -> Result<()> {
            let (layout, height) = block(text, &style, width, scale)?;
            doc.height += gap;
            doc.blocks.push(Block {
                layout,
                top: doc.height,
                ink,
                rule,
            });
            doc.height += height;
            Ok(())
        };
    let book = arabic(
        PASSAGE,
        crate::layout::dhikr::LINE,
        DWRITE_TEXT_ALIGNMENT_CENTER,
    );
    add(&mut doc, &view.arabic, book, Ink::Passage, 0.0, false)?;
    let caption = format!("{} · {}", view.meaning, view.source);
    let small = latin(
        11.0,
        16.0,
        DWRITE_TEXT_ALIGNMENT_CENTER,
        DWRITE_FONT_WEIGHT_NORMAL,
    );
    let credit = if view.quran {
        Ink::Heading
    } else {
        Ink::Caption
    };
    add(&mut doc, &caption, small, credit, 6.0, false)?;
    let panels = [
        (SHOW_EN, "Translation", view.translation),
        (SHOW_FADL, "فضل الذكر", view.fadl),
        (SHOW_SOURCE, "المصدر", view.detail),
    ];
    for (i, (bit, heading, text)) in panels.into_iter().enumerate() {
        if view.show & bit == 0 || text.is_empty() {
            continue;
        }
        doc.height += 14.0;
        doc.marks[i] = Some(doc.height);
        if bit == SHOW_EN {
            let title = latin(
                11.0,
                18.0,
                DWRITE_TEXT_ALIGNMENT_LEADING,
                DWRITE_FONT_WEIGHT_SEMI_BOLD,
            );
            add(&mut doc, heading, title, Ink::Heading, 10.0, true)?;
            let english = latin(
                13.0,
                20.0,
                DWRITE_TEXT_ALIGNMENT_LEADING,
                DWRITE_FONT_WEIGHT_NORMAL,
            );
            add(&mut doc, text, english, Ink::Note, 4.0, false)?;
        } else {
            let title = name(DWRITE_TEXT_ALIGNMENT_LEADING);
            add(&mut doc, heading, title, Ink::Heading, 10.0, true)?;
            let note = arabic(NOTE, NOTE * 1.9, DWRITE_TEXT_ALIGNMENT_LEADING);
            add(&mut doc, text, note, Ink::Note, 2.0, false)?;
        }
        if bit == SHOW_SOURCE {
            let credit = "Notes: Seen Arabic adhkar DB (MIT), checked against Hisn al-Muslim.";
            let small = latin(
                10.5,
                15.0,
                DWRITE_TEXT_ALIGNMENT_LEADING,
                DWRITE_FONT_WEIGHT_NORMAL,
            );
            add(&mut doc, credit, small, Ink::Caption, 6.0, false)?;
        }
    }
    doc.height += 16.0;
    Ok(doc)
}

/// The reader document's height and where its translation, virtue and source panels start, in DIPs: what the host
/// scrolls against (`layout::dhikr::wheel`, `page`). A document that cannot be laid out is one pane tall.
pub fn reading_extent(view: &crate::dhikr::ReadView) -> (f32, [Option<f32>; 3]) {
    document(view, 1.0).map_or((crate::layout::dhikr::TEXT.3, [None; 3]), |doc| {
        (doc.height, doc.marks)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dhikr::{
        Audio, EVENING, MORE_AM, MORE_PM, MORNING, Reading, SHOW_EN, SHOW_FADL, SHOW_SOURCE, Side,
    };
    use windows::Win32::Graphics::DirectWrite::{DWRITE_LINE_METRICS, IDWriteTextFormat};

    fn view(evening: bool, more: bool, at: usize, show: u8) -> crate::dhikr::ReadView {
        let counts = [0; 13];
        let mut page = Reading::open_in(evening, more, &counts, false);
        page.at = at;
        page.view(
            &counts,
            0.0,
            (1.0, 1.0),
            Side {
                other: &counts,
                week: [0, 0],
                confirm: false,
                options: false,
                undo: false,
                show,
                scroll: 0.0,
                audio: Audio::None,
            },
        )
    }

    #[test]
    fn the_bundled_face_loads_privately_and_sets_the_passage() {
        let fonts = private_fonts().expect("Noto Naskh Arabic loads from ROQA's own bytes");
        for family in [w!("Noto Naskh Arabic"), w!("Amiri Quran"), w!("Aref Ruqaa")] {
            let (mut at, mut exists) = (0, BOOL(0));
            // SAFETY: a lookup on the private collection with local outputs.
            unsafe { fonts.FindFamilyName(family, &mut at, &mut exists).unwrap() };
            assert!(exists.as_bool());
        }
        // Not installed: the system collection does not gain them.
        assert!(
            arabic(
                PASSAGE,
                crate::layout::dhikr::LINE,
                DWRITE_TEXT_ALIGNMENT_LEADING
            )
            .private
        );
    }

    #[test]
    fn verse_font_covers_one_and_three_digits_only() {
        let text: Vec<u16> = "\u{06dd}\u{0661} \u{06dd}\u{0662}\u{0665}\u{0665} "
            .encode_utf16()
            .collect();
        let spans: Vec<_> = verse_ranges(&text)
            .map(|r| (r.startPosition, r.length))
            .collect();
        assert_eq!(spans, [(0, 2), (3, 4)]);
    }

    #[test]
    fn every_passage_wraps_whole_at_full_size_and_its_panels_follow_in_order() {
        let lists = [(false, false), (true, false), (false, true), (true, true)];
        for (evening, more) in lists {
            for at in 0..crate::dhikr::items(evening, more).len() {
                for scale in [1.0, 1.5, 2.5] {
                    let all = view(evening, more, at, SHOW_EN | SHOW_FADL | SHOW_SOURCE);
                    let doc = document(&all, scale).unwrap();
                    let passage = &doc.blocks[0];
                    assert_eq!(passage.ink, Ink::Passage);
                    let mut lines = [DWRITE_LINE_METRICS::default(); 64];
                    let mut n = 0;
                    // SAFETY: the slice and output count live for the entire call.
                    unsafe {
                        passage
                            .layout
                            .GetLineMetrics(Some(&mut lines), &mut n)
                            .unwrap()
                    };
                    let lines = &lines[..n as usize];
                    // Every letter is laid out, no line is trimmed, and the size never shrinks to fit.
                    assert!(
                        lines.iter().all(|line| !line.isTrimmed.as_bool()),
                        "{}",
                        all.meaning
                    );
                    assert_eq!(
                        lines.iter().map(|line| line.length as usize).sum::<usize>(),
                        all.arabic.encode_utf16().count()
                    );
                    // SAFETY: a getter on the layout made above.
                    let size = unsafe { IDWriteTextFormat::GetFontSize(&passage.layout) };
                    assert_eq!(size, PASSAGE * scale);
                    // Blocks stack downwards, and the panels start in chip order.
                    assert!(doc.blocks.windows(2).all(|w| w[1].top > w[0].top));
                    let marks: Vec<f32> = doc.marks.iter().flatten().copied().collect();
                    assert!(marks.windows(2).all(|w| w[1] > w[0]));
                    assert_eq!(doc.marks[1].is_some(), !all.fadl.is_empty());
                    assert!(doc.marks[0].is_some() && doc.marks[2].is_some());
                    // The same document at another scale is the same height in DIPs, give or take rounding.
                    let one = document(&all, 1.0).unwrap().height;
                    assert!(
                        (doc.height - one).abs() <= one * 0.04,
                        "{} vs {one}",
                        doc.height
                    );
                }
                // No panel: only the passage and its caption.
                let plain = document(&view(evening, more, at, 0), 1.0).unwrap();
                assert_eq!((plain.blocks.len(), plain.marks), (2, [None; 3]));
            }
        }
        // The longest passages are taller than the pane, so they scroll; their end is reachable.
        let kursi = view(false, false, 0, 0);
        let (height, _) = reading_extent(&kursi);
        assert!(
            height > crate::layout::dhikr::TEXT.3,
            "Ayat al-Kursi scrolls: {height}"
        );
        let end = crate::layout::dhikr::max_scroll(height);
        assert!((end + crate::layout::dhikr::TEXT.3 - height).abs() < 0.01);
        assert!(MORNING.len() + EVENING.len() + MORE_AM.len() + MORE_PM.len() == 36);
    }
}
