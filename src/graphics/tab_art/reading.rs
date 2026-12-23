//! The adhkar pages' drawing: the reader and the Dhikr page's two reading-list links. The reader is one tall page:
//! a header, the passage pane (the Arabic set like a book page in Noto Naskh Arabic, its panels under it, all scrolling inside
//! the pane with soft edges where more text waits), and a fixed footer shared by counting and options.
use super::*;
use crate::dhikr::{Audio, ReadView, SHOW_EN, SHOW_FADL, SHOW_SOURCE};
use crate::layout::dhikr::{
    AUDIO, AUDIO_REMOVE, BACK, COLUMN, COUNT, MORE, NEXT, OPTIONS, POSITION, PREV, READ_RESET,
    SWITCH, TEXT, UNDO,
};
use crate::theme::TextSurface;

type Rect = (f32, f32, f32, f32);

/// The reader: every control `layout::dhikr::read_targets` hits, drawn where it hits.
pub(super) fn reading_page(g: &Page, view: &ReadView) -> Result<()> {
    let at = |(x, y, w, h): Rect| g.at(x, y, w, h);

    glyph_in(g, Glyph::Back, at(BACK), 16.0, g.ink(SECONDARY))?;
    g.text(
        view.title,
        &g.fitted(view.title, g.display(14.0, SEMI, LEAD), 132.0)?,
        g.at(56.0, 54.0, 134.0, 20.0),
        g.text_ink(1.0, TextSurface::Body),
    )?;
    link(g, &view.other, at(SWITCH))?;
    if view.counting {
        // The first press asks; the second clears the whole list.
        button(
            g,
            at(READ_RESET),
            if view.confirm { "Confirm" } else { "Reset" },
        )?;
    }
    // One dot per reading, the one in front lit. Skipping ahead leaves unfinished readings faint.
    let total = crate::dhikr::items(view.evening, view.more).len();
    let pitch = 16.0;
    let first = layout::PAD + (352.0 - pitch * total.saturating_sub(1) as f32) / 2.0;
    let pen = lines::Pen {
        context: g.context,
        scale: g.scale,
        ink: lines::Ink::new(g.p, true, g.reveal),
    };
    for i in 0..total {
        let done = usize::from(view.completed & (1 << i) != 0);
        pen.dots(
            ((first + pitch * i as f32) * g.scale, 80.0 * g.scale),
            (1, 0.0),
            (5.0, 8.0),
            (done, (i == view.current).then_some(0)),
        )?;
    }
    // An item change slides the pane's content in from the side of the chevron.
    let settled = view.slide.clamp(0.0, 1.0);
    // SAFETY: reads and restores the frame's transform around the pane's content.
    let base = unsafe {
        let mut base = Matrix3x2::identity();
        g.context.GetTransform(&mut base);
        base
    };
    // SAFETY: a transform on the live context, put back right after the content.
    unsafe {
        g.context.SetTransform(
            &(Matrix3x2::translation(view.dir * 18.0 * g.scale * (1.0 - settled), 0.0) * base),
        );
    }
    let sliding = &g.faded(settled);
    let drawn = if view.done {
        done_card(sliding, view)
    } else {
        passage(sliding, view)
    };
    // SAFETY: restores what was read above.
    unsafe { g.context.SetTransform(&base) };
    drawn?;
    if !view.done {
        g.fill(
            g.at(layout::PAD, 278.0, 352.0, 1.0),
            Some(0.0),
            g.quiet(SELECTED),
        )?;
        if view.options {
            return options(g, view);
        }
        let label = match view.audio {
            Audio::Playing => "Playing…",
            Audio::Failed => "Audio error",
            _ => "Options…",
        };
        button(g, at(OPTIONS), label)?;
        g.text(
            &view.position,
            &g.font(12.0, NORMAL, MIDDLE),
            at(POSITION),
            g.text_ink(SECONDARY, TextSurface::Body),
        )?;
        let back = if view.first {
            Stand::Disabled
        } else {
            Stand::Rest
        };
        g.surface(at(PREV), None, RAISED, back)?;
        g.surface(at(NEXT), None, RAISED, Stand::Rest)?;
        counter(g, view)?;
    }
    glyph_in(
        g,
        Glyph::Back,
        at(PREV),
        16.0,
        if view.first {
            g.quiet(SELECTED)
        } else {
            g.ink(SECONDARY)
        },
    )?;
    let go = if view.done {
        SELECTED
    } else if view.n >= view.target {
        1.0
    } else {
        SECONDARY
    };
    glyph_in(g, Glyph::Forward, at(NEXT), 16.0, g.ink(go))?;
    if view.undo {
        button(g, at(UNDO), "Undo")?;
    }
    Ok(())
}

/// A secondary action.
fn button(g: &Page, slot: D2D_RECT_F, text: &str) -> Result<()> {
    g.text(
        text,
        &g.font(12.0, SEMI, MIDDLE),
        slot,
        g.text_ink(STRONG, TextSurface::Body),
    )
}

/// The options replace the controls in place, so the passage never moves or loses height.
fn options(g: &Page, view: &ReadView) -> Result<()> {
    let at = |(x, y, w, h): Rect| g.at(x, y, w, h);
    button(g, at(OPTIONS), "Close")?;
    let label = match view.audio {
        Audio::None => "+ Add audio",
        Audio::Ready => "Play audio",
        Audio::Playing => "Stop audio",
        Audio::Failed => "Replace audio",
    };
    button(g, at(AUDIO), label)?;
    if view.audio != Audio::None {
        button(g, at(AUDIO_REMOVE), "Remove")?;
    }
    let [english, fadl, source] = crate::layout::dhikr::panel_slots(!view.fadl.is_empty());
    for (slot, text, bit) in [
        (english, "English", SHOW_EN),
        (fadl, "فضل الذكر", SHOW_FADL),
        (source, "المصدر", SHOW_SOURCE),
    ] {
        if bit == SHOW_FADL && view.fadl.is_empty() {
            continue;
        }
        let on = view.show & bit != 0;
        let ink = if on {
            g.fill(at(slot), None, g.accent(1.0))?;
            g.on_accent()
        } else {
            g.choice(at(slot), false, Stand::Rest)?;
            g.text_ink(STRONG, TextSurface::Raised)
        };
        if bit == SHOW_EN {
            g.text(text, &g.font(13.0, SEMI, MIDDLE), at(slot), ink)?;
        } else {
            let name = arabic::Size::Name;
            arabic::draw(g.context, text, at(slot), name, g.scale, ink)?;
        }
    }
    Ok(())
}

/// The primary action keeps a stable width even for the hundred-repeat reading.
fn counter(g: &Page, view: &ReadView) -> Result<()> {
    let press = view.press.clamp(0.0, 1.0);
    let slot = g.at(COUNT.0, COUNT.1, COUNT.2, COUNT.3);
    // Held down, the ink fill gives a little.
    g.fill(slot, None, g.ink(1.0 - 0.26 * press))?;
    let done = view.n >= view.target;
    let words = match (done, view.target) {
        (false, 1) => "Say it".to_owned(),
        (true, 1) => "Said".to_owned(),
        (false, target) => format!("Say it, {} of {target}", view.n + 1),
        (true, target) => format!("Said, {target} of {target}"),
    };
    // A few repeats are also a row of dots at the button's far end; a long count is its words alone.
    let dotted = (2..=7).contains(&view.target);
    let (x, y, w, h) = COUNT;
    let words_at = if dotted {
        g.at(x + 22.0, y, w - 22.0, h)
    } else {
        slot
    };
    g.text(
        &words,
        &g.font(BODY, SEMI, if dotted { LEAD } else { MIDDLE }),
        words_at,
        g.on_main(),
    )?;
    if !dotted {
        return Ok(());
    }
    let ink = g.on_main().color;
    let pen = lines::Pen {
        context: g.context,
        scale: g.scale,
        ink: lines::Ink {
            full: ink,
            rest: D2D1_COLOR_F {
                a: ink.a * 0.3,
                ..ink
            },
            head: ink,
        },
    };
    let (count, said) = (view.target as usize, view.n.min(view.target) as usize);
    let pitch = 11.0;
    let first = x + w - 22.0 - pitch * (count - 1) as f32;
    pen.dots(
        (first * g.scale, (y + h / 2.0) * g.scale),
        (count, pitch * g.scale),
        (5.0, 8.0),
        (said, (!done).then_some(said)),
    )
}

/// The passage pane's content: the document, scrolled and clipped to the pane with its edges faded where more text
/// waits, and the scroll bar on the left (the start side of the Arabic) whenever it does not all fit.
fn passage(g: &Page, view: &ReadView) -> Result<()> {
    let Ok(doc) = arabic::document(view, g.scale) else {
        return Ok(());
    };
    let pane = g.at(TEXT.0, TEXT.1, TEXT.2, TEXT.3);
    let max = crate::layout::dhikr::max_scroll(doc.height);
    let scroll = view.scroll.clamp(0.0, max);
    let edge = (18.0 / TEXT.3).min(0.25);
    let solid = |shown: bool| with_alpha((255, 255, 255), if shown { 1.0 } else { 0.0 });
    let mask = line(
        g.context,
        (0.0, pane.top),
        (0.0, pane.bottom),
        &[
            (0.0, solid(scroll < 0.5)),
            (edge, solid(true)),
            (1.0 - edge, solid(true)),
            (1.0, solid(scroll > max - 0.5)),
        ],
    )?;
    let parameters = D2D1_LAYER_PARAMETERS1 {
        contentBounds: pane,
        geometricMask: ManuallyDrop::new(None),
        maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
        maskTransform: Matrix3x2::identity(),
        opacity: 1.0,
        opacityBrush: ManuallyDrop::new(Some(mask.into())),
        layerOptions: D2D1_LAYER_OPTIONS1_NONE,
    };
    // SAFETY: the layer is popped below on the same live context, whatever the blocks' drawing returns.
    unsafe { g.context.PushLayer(&parameters, None) };
    let drawn = blocks(g, &doc, (pane, scroll));
    // SAFETY: balances the PushLayer above.
    unsafe { g.context.PopLayer() };
    // The layer took its own reference; this one is released here.
    drop(ManuallyDrop::into_inner(parameters.opacityBrush));
    drawn?;
    if max > 0.0 {
        let track = D2D_RECT_F {
            left: pane.left + 3.0 * g.scale,
            top: pane.top + 14.0 * g.scale,
            right: pane.left + 5.0 * g.scale,
            bottom: pane.bottom - 14.0 * g.scale,
        };
        g.fill(track, Some(1.0), g.quiet(SELECTED))?;
        let length = ((track.bottom - track.top) * TEXT.3 / doc.height).max(24.0 * g.scale);
        let top = track.top + (track.bottom - track.top - length) * scroll / max;
        let thumb = D2D_RECT_F {
            top,
            bottom: top + length,
            ..track
        };
        g.fill(thumb, Some(1.0), g.ink(SECONDARY))?;
    }
    Ok(())
}

fn blocks(g: &Page, doc: &arabic::Doc, (pane, scroll): (D2D_RECT_F, f32)) -> Result<()> {
    let left = pane.left + COLUMN.0 * g.scale;
    let right = left + COLUMN.1 * g.scale;
    let inset = ((TEXT.3 - doc.height) / 2.0).max(0.0);
    let origin = pane.top + (inset - scroll) * g.scale;
    let body = TextSurface::Body;
    for block in &doc.blocks {
        let top = origin + block.top * g.scale;
        if top > pane.bottom {
            break;
        }
        if block.rule {
            let rule = D2D_RECT_F {
                left,
                top: top - 6.0 * g.scale,
                right,
                bottom: top - 6.0 * g.scale + g.scale.max(1.0),
            };
            g.fill(rule, Some(0.0), g.quiet(SELECTED))?;
        }
        let paint: TextPaint = match block.ink {
            arabic::Ink::Passage => g.text_ink(1.0, body),
            arabic::Ink::Caption => g.text_ink(SECONDARY, body),
            arabic::Ink::Heading => {
                with_alpha(g.p.accent_text_ink(), g.p.ink_alpha(1.0) * g.reveal).into()
            }
            arabic::Ink::Note => g.text_ink(STRONG, body),
        };
        let rect = D2D_RECT_F {
            left,
            top,
            right,
            bottom: pane.bottom.max(top),
        };
        draw_layout(g.context, &block.layout, rect, paint)?;
    }
    Ok(())
}

/// The calm Done card in the pane: the ring, the line for the time of day, the week, and the other collection.
fn done_card(g: &Page, view: &ReadView) -> Result<()> {
    let body = TextSurface::Body;
    glyph_in(
        g,
        Glyph::Dhikr,
        g.at(164.0, 98.0, 72.0, 40.0),
        36.0,
        g.ink(SECONDARY),
    )?;
    let (said, back) = match (view.evening, view.more) {
        (false, false) => ("All done for this morning.", "Come back this evening."),
        (true, false) => ("All done for this evening.", "Come back tomorrow."),
        (_, true) => ("All the extra adhkar are read.", "May Allah accept them."),
    };
    g.text(
        said,
        &g.display(15.0, SEMI, MIDDLE),
        g.at(layout::PAD, 144.0, 352.0, 22.0),
        g.text_ink(1.0, body),
    )?;
    g.text(
        back,
        &g.font(BODY, NORMAL, MIDDLE),
        g.at(layout::PAD, 168.0, 352.0, 16.0),
        g.text_ink(SECONDARY, body),
    )?;
    g.text(
        &view.week,
        &g.font(CAPTION, NORMAL, MIDDLE),
        g.at(layout::PAD, 194.0, 352.0, 16.0),
        g.text_ink(SECONDARY, body),
    )?;
    let more = g.at(MORE.0, MORE.1, MORE.2, MORE.3);
    g.fill(more, None, g.ink(1.0))?;
    g.text(
        if view.more {
            "Back to the daily list"
        } else {
            "More adhkar"
        },
        &g.font(BODY, SEMI, MIDDLE),
        more,
        g.on_main(),
    )
}

/// A reading list's link: its label and progress at the right, before a small chevron.
fn link(g: &Page, text: &str, slot: D2D_RECT_F) -> Result<()> {
    g.text(
        text,
        &g.font(
            CAPTION + 1.0,
            SEMI,
            windows::Win32::Graphics::DirectWrite::DWRITE_TEXT_ALIGNMENT_TRAILING,
        ),
        D2D_RECT_F {
            right: slot.right - 12.0 * g.scale,
            ..slot
        },
        g.text_ink(SECONDARY, TextSurface::Body),
    )?;
    glyph_in(
        g,
        Glyph::Forward,
        D2D_RECT_F {
            left: slot.right - 8.0 * g.scale,
            ..slot
        },
        9.0,
        g.ink(SECONDARY),
    )
}

/// The Dhikr page's two reading lists on the third row, there at any time (no place or prayer alerts needed), each a capsule
/// with its real progress; the one the prayers say is due now is the stronger.
pub(super) fn dhikr_entry(g: &Page, entry: &crate::dhikr::Entry) -> Result<()> {
    use crate::layout::dhikr::{EVENING, MORNING};
    for (evening, (x, y, w, h)) in [(false, MORNING), (true, EVENING)] {
        let slot = g.at(x, y, w, h);
        let due = entry.due == Some(evening);
        g.choice(slot, false, Stand::Rest)?;
        // "Morning 3/12": the list's name, then how far it is, at the other end.
        let label = &entry.labels[usize::from(evening)];
        let (list, count) = label.split_once(' ').unwrap_or((label, ""));
        g.text(
            &format!("{list} adhkar"),
            &g.font(BODY, SEMI, LEAD),
            g.at(x + 16.0, y + 8.0, 106.0, 20.0),
            g.text_ink(if due { 1.0 } else { STRONG }, TextSurface::Raised),
        )?;
        g.text(
            count,
            &g.font(BODY, NORMAL, TRAIL),
            g.at(x + w - 56.0, y + 8.0, 40.0, 20.0),
            g.text_ink(SECONDARY, TextSurface::Raised),
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dhikr::{Reading, Side};
    use crate::graphics::stills::{Shot, offscreen};

    /// The reader `view` drawn offscreen at `scale` in `theme`.
    fn render(view: &ReadView, scale: f32, theme: crate::theme::Theme) -> Shot {
        let size = (
            (layout::NOTCH_EXPANDED.width * scale) as u32,
            (f32::from(crate::layout::dhikr::READ_HEIGHT) * scale) as u32,
        );
        let palette = theme.palette();
        offscreen(size, &palette, |context, body| {
            let page = Page {
                context,
                body: &body,
                scale,
                reveal: 1.0,
                dpi: (96.0 * scale) as u32,
                p: &palette,
            };
            reading_page(&page, view)
        })
    }

    fn view(
        evening: bool,
        more: bool,
        at: usize,
        counts: &[u8; 13],
        extra: (u8, f32, Audio),
    ) -> ReadView {
        let mut page = Reading::open_in(evening, more, counts, false);
        page.at = at;
        page.view(
            counts,
            0.0,
            (1.0, 1.0),
            Side {
                other: &[0; 13],
                week: [3, 2],
                confirm: false,
                options: false,
                undo: true,
                show: extra.0,
                scroll: extra.1,
                audio: extra.2,
            },
        )
    }

    /// Rows of the pane (in pixels) that carry ink unlike the pane's own fill.
    fn inked_rows(shot: &Shot, scale: f32) -> usize {
        let (top, bottom) = (
            (TEXT.1 * scale) as u32 + 4,
            ((TEXT.1 + TEXT.3) * scale) as u32 - 4,
        );
        let (left, right) = (
            ((TEXT.0 + COLUMN.0) * scale) as u32,
            ((TEXT.0 + COLUMN.0 + COLUMN.1) * scale) as u32,
        );
        let at = |x: u32, y: u32| {
            let (r, g, b) = shot.at(x, y);
            [r, g, b]
        };
        let fill = at(left - 2, top);
        (top..bottom)
            .filter(|&y| {
                (left..right).any(|x| at(x, y).iter().zip(fill).any(|(a, b)| a.abs_diff(b) > 40))
            })
            .count()
    }

    #[test]
    fn the_reader_draws_every_reading_and_state_offscreen_in_light_and_dark() {
        use crate::theme::Theme;
        let mut half = [0u8; 13];
        half[0] = 1;
        half[1] = 2;
        let lists = [(false, false), (true, false), (false, true), (true, true)];
        for theme in [Theme::Classic, Theme::Light] {
            for (evening, more) in lists {
                for at in 0..=crate::dhikr::items(evening, more).len() {
                    for scale in [1.0, 2.0] {
                        let all = (SHOW_EN | SHOW_FADL | SHOW_SOURCE, 80.0, Audio::Ready);
                        let shot = render(&view(evening, more, at, &half, all), scale, theme);
                        if at < crate::dhikr::items(evening, more).len() {
                            assert!(inked_rows(&shot, scale) > 20, "the passage shows: {at}");
                        }
                    }
                }
            }
        }
        // Evidence stills: the longest passage at the top, scrolled to its end, and with every panel open.
        let kursi = view(false, false, 0, &half, (0, 0.0, Audio::None));
        let (height, marks) = crate::graphics::reading_extent(&kursi);
        let end = crate::layout::dhikr::max_scroll(height);
        for (name, theme, show, scroll, audio) in [
            ("reader-kursi-dark", Theme::Classic, 0, 0.0, Audio::None),
            (
                "reader-kursi-end-dark",
                Theme::Classic,
                0,
                end,
                Audio::Ready,
            ),
            ("reader-kursi-light", Theme::Light, 0, 0.0, Audio::Playing),
        ] {
            let shot = render(
                &view(false, false, 0, &half, (show, scroll, audio)),
                2.0,
                theme,
            );
            shot.still(name);
        }
        let mut options = view(false, false, 0, &half, (SHOW_EN, 0.0, Audio::Ready));
        options.options = true;
        render(&options, 1.5, Theme::Light).still("reader-options-light");
        options.audio = Audio::None;
        options.fadl = "";
        render(&options, 1.5, Theme::Classic).still("reader-options-dark");
        let panels = SHOW_EN | SHOW_FADL | SHOW_SOURCE;
        let open = view(false, false, 0, &half, (panels, 0.0, Audio::None));
        let (_, marks_open) = crate::graphics::reading_extent(&open);
        assert_eq!(marks, [None; 3]);
        let fadl = marks_open[1].expect("Ayat al-Kursi has a virtue");
        let shot = render(
            &view(false, false, 0, &half, (panels, fadl - 4.0, Audio::None)),
            2.0,
            Theme::Light,
        );
        shot.still("reader-kursi-virtue-light");
        let nas = render(
            &view(true, false, 3, &half, (SHOW_EN, 0.0, Audio::None)),
            1.5,
            Theme::Classic,
        );
        nas.still("reader-nas-english-dark");
        let dua = render(
            &view(false, false, 5, &half, (0, 0.0, Audio::None)),
            1.5,
            Theme::Classic,
        );
        dua.still("reader-dua-dark");
        let mut full = [0; 13];
        for (n, item) in full.iter_mut().zip(crate::dhikr::items(false, false)) {
            *n = item.count;
        }
        let done = render(
            &view(false, false, 12, &full, (0, 0.0, Audio::None)),
            2.0,
            Theme::Classic,
        );
        done.still("reader-done-dark");
        // Scrolled to its end, the passage's last line is in the pane (the top rows now carry other text).
        let top = render(
            &view(false, false, 0, &half, (0, 0.0, Audio::None)),
            1.0,
            Theme::Classic,
        );
        let bottom = render(
            &view(false, false, 0, &half, (0, end, Audio::None)),
            1.0,
            Theme::Classic,
        );
        assert_ne!(top.pixels, bottom.pixels, "scrolling moves the passage");
    }
}
