//! The Media notch: the plain pill and the media track (`media_page`), its plan (cover, text, chips, progress,
//! volume bar and meter bars) and the Direct2D drawing of it. Moved whole out of `graphics.rs`.

use super::*;
use crate::theme::Stand;
use windows::Win32::Graphics::DirectWrite::DWRITE_FONT_WEIGHT_MEDIUM;

/// The closed pill's next prayer: its text now, the widest it gets before the next change of wording, and how far in
/// it is (0 to 1).
#[derive(Clone, Copy)]
pub struct NextPrayer<'a> {
    pub text: &'a str,
    pub widest: &'a str,
    pub shown: f32,
}

/// The clock, its colon in `lamp` when one is given: Nuqta has gone home into it.
fn draw_clock(
    context: &ID2D1DeviceContext,
    time: &str,
    font: &Font,
    rect: D2D_RECT_F,
    color: impl Into<TextPaint>,
    lamp: Option<D2D1_COLOR_F>,
) -> Result<()> {
    // ':' in most places, '.' in some.
    let Some((lamp, at)) = lamp.zip(time.find([':', '.'])) else {
        return draw_text(context, time, font, rect, color);
    };
    let Ok(layout) = text_layout(time, font, rect.right - rect.left, rect.bottom - rect.top) else {
        return Ok(());
    };
    let colon = DWRITE_TEXT_RANGE {
        startPosition: time[..at].encode_utf16().count() as u32,
        length: 1,
    };
    // SAFETY: context is live between surface BeginDraw/EndDraw; the layout holds the brush for this one draw.
    unsafe {
        let brush = context.CreateSolidColorBrush(&lamp, None)?;
        layout.SetDrawingEffect(&brush, colon)?;
    }
    draw_layout(context, &layout, rect, color)
}

/// The pill clock's font, `open` of the way to the Now page's.
fn plain_clock(open: f32, scale: f32) -> Font {
    let size = TITLE + (HERO_L - TITLE) * open;
    Font {
        // Text optical size for the small pill clock, Display once it is large.
        family: if size < 20.0 { TEXT_FONT } else { DISPLAY_FONT },
        size: size * scale,
        weight: DWRITE_FONT_WEIGHT_BOLD,
        designator: TIME_DESIGNATOR,
        align: DWRITE_TEXT_ALIGNMENT_CENTER,
    }
}

fn next_font(scale: f32) -> Font {
    Font {
        family: TEXT_FONT,
        size: 12.5 * scale,
        weight: DWRITE_FONT_WEIGHT_NORMAL,
        designator: 1.0,
        align: DWRITE_TEXT_ALIGNMENT_TRAILING,
    }
}

/// `time` as wide as this format gets ("00:00 pm" for "9:41 pm"), so nothing beside it moves each minute.
fn widest_time(time: &str) -> String {
    let mut widest: String = time
        .chars()
        .map(|c| if c.is_ascii_digit() { '0' } else { c })
        .collect();
    if widest.find(':') == Some(1) {
        widest.insert(0, '0');
    }
    widest
}

/// The pill's side margins in DIPs, clear of the Keep awake mark or battery bolt at the left and the privacy dots at
/// the right (`tab_art::draw_awake`, `draw_low`, `draw_privacy`).
fn pill_margins(privacy: [f32; 4], low: bool) -> (f32, f32) {
    let [mic, cam, muted, awake] = privacy;
    let left = if low || awake > 0.0 { 32.0 } else { 14.0 };
    let right = if mic.max(muted) > 0.0 {
        32.0
    } else if cam > 0.0 {
        23.0
    } else {
        14.0
    };
    (left, right)
}

/// The plain pill's width in DIPs with the next prayer beside its clock, from the widest of both.
pub fn prayer_pill_width(time: &str, widest: &str, privacy: [f32; 4], low: bool) -> Result<u16> {
    let (left, right) = pill_margins(privacy, low);
    let clock = text_width(&widest_time(time), &plain_clock(0.0, 1.0))?;
    let next = text_width(widest, &next_font(1.0))?;
    Ok((left + clock + 16.0 + next + right).ceil() as u16)
}

/// The Now page, and the pill every page starts from: the media track or the plain clock, date and status.
pub(super) fn media_page(
    context: &ID2D1DeviceContext,
    scene: &NotchScene,
    body: &D2D_RECT_F,
    scale: f32,
    art: Option<&ID2D1Bitmap1>,
    status: Option<Status>,
    p: &Palette,
) -> Result<()> {
    if let Some(track) = scene.track {
        let font = media_clock(motion::smooth(scene.progress), scale);
        let clock = text_width(scene.time, &font)?;
        let plan = media_plan(scene, track, body, clock);
        media_text(context, &plan, art, (p, scene.dpi as f32 / 96.0))?;
        return output_button(context, scene, body, p);
    }
    let open = motion::smooth(scene.progress);
    let clock = plain_clock(open, scale);
    // A box exactly the clock's width (1 DIP of slack each side), centred in the pill, or at its left end beside the
    // next prayer, and on the margin open.
    let width = text_width(scene.time, &clock)? + 2.0 * scale;
    let centred = (body.right - body.left - width) / 2.0;
    let low = scene.low_battery;
    let (margin, end) = pill_margins(scene.privacy, low);
    let next = scene.next.filter(|_| scene.sysbar.is_none());
    let beside = next.map_or(0.0, |next| next.shown);
    let closed = centred + ((margin - 1.0) * scale - centred) * beside;
    let left = body.left + closed + ((layout::PAD - 1.0) * scale - closed) * open;
    let middle = body.top + (15.0 + (layout::BODY_Y + 5.0) * open) * scale;
    draw_clock(
        context,
        scene.time,
        &clock,
        D2D_RECT_F {
            left,
            top: middle - 24.0 * scale,
            right: left + width,
            bottom: middle + 24.0 * scale,
        },
        text_ink(p, 1.0, 1.0, crate::theme::TextSurface::Body, false),
        scene
            .nuqta_home
            .then(|| with_alpha(p.accent, p.ink_alpha(1.0))),
    )?;
    let fade = (1.0 - open / 0.4).max(0.0);
    if let Some(next) = next.filter(|_| fade > 0.0) {
        draw_text(
            context,
            next.text,
            &next_font(scale),
            D2D_RECT_F {
                left: left + width,
                top: body.top,
                right: body.right - end * scale,
                bottom: body.top + 30.0 * scale,
            },
            text_ink(
                p,
                0.75,
                fade * next.shown,
                crate::theme::TextSurface::Body,
                false,
            ),
        )?;
    }
    if let Some(view) = scene.sysbar {
        let gap = (text_width(&widest_time(scene.time), &clock)? / scale / 2.0 + 8.0).max(28.0);
        sysbar_wings(
            context,
            (view, scene.next),
            body,
            // The Keep awake mark takes 18 DIP at the pill's left: the pill widens by that on each side.
            (scale, gap, if low { 0.0 } else { scene.privacy[3] * 18.0 }),
            fade,
            p,
        )?;
    }
    tab_art::now_page(context, scene, body, status, p)
}

/// The output button at the volume row's end (`layout::output_button` is the click target): an 18 headphones glyph
/// in secondary ink, primary over a raised circle on hover. It reveals with the panel's other rows.
fn output_button(
    context: &ID2D1DeviceContext,
    scene: &NotchScene,
    body: &D2D_RECT_F,
    p: &Palette,
) -> Result<()> {
    let reveal = motion::reveal(scene.progress);
    if scene.output.is_none() || reveal <= 0.0 {
        return Ok(());
    }
    let scale = scene.dpi as f32 / 96.0;
    let button = layout::output_button(scene.dpi);
    let cell = D2D_RECT_F {
        left: body.left + button.x as f32,
        top: body.top + button.y as f32,
        right: body.left + (button.x + button.width) as f32,
        bottom: body.top + (button.y + button.height) as f32,
    };
    let wash = scene.line_wash;
    if wash > 0.0 {
        let side = 28.0 * scale;
        let disc = pixel_square(
            (cell.left + cell.right - side) / 2.0,
            (cell.top + cell.bottom - side) / 2.0,
            side,
        );
        let over = (HOVER, Stand::Hover);
        face::surface(
            context,
            p,
            &rounded(disc, side / 2.0),
            over,
            (wash * reveal, scale),
        )?;
    }
    let strength = SECONDARY + (1.0 - SECONDARY) * wash;
    let size = (18.0 * scale).round();
    let glyph = pixel_square(
        ((cell.left + cell.right - size) / 2.0).round(),
        ((cell.top + cell.bottom - size) / 2.0).round(),
        size,
    );
    let ink = with_alpha(p.ink, p.ink_alpha(strength * reveal));
    glyphs::draw(context, glyph, Glyph::Headphones, ink)
}

/// The system capsule's wings either side of the pill's centre (`sysbar.rs`), the next prayer in place of the network's: the left one ends `gap` DIP (28 or
/// more, past the clock) before the centre, the right one starts `gap` after it, so the clock and the eyes never move. Labels, arrows and the unit are
/// secondary, values primary, 8 DIP between items. It also records the capsule's width from the widest readings,
/// so the pill never breathes as digits change.
fn sysbar_wings(
    context: &ID2D1DeviceContext,
    (view, next): (&crate::sysbar::View, Option<NextPrayer>),
    body: &D2D_RECT_F,
    (scale, gap, mark): (f32, f32, f32),
    alpha: f32,
    p: &Palette,
) -> Result<()> {
    let font = Font {
        family: TEXT_FONT,
        size: BODY * scale,
        weight: DWRITE_FONT_WEIGHT_NORMAL,
        designator: 1.0,
        align: DWRITE_TEXT_ALIGNMENT_LEADING,
    };
    let mut widest = 0.0f32;
    let next_widest = next.map(|next| next.widest);
    for text in crate::sysbar::WIDEST.into_iter().chain(next_widest) {
        widest = widest.max(text_width(text, &font)? / scale);
    }
    layout::set_sysbar_width((2.0 * (gap + widest + 14.0 + mark)).ceil() as u16);
    if alpha <= 0.0 {
        return Ok(());
    }
    // (text, or an arrow down/up for `None`, its ink, the gap after it in DIPs)
    type Piece<'a> = (Option<&'a str>, bool, f32, f32);
    let left: [Piece; 4] = [
        (Some("CPU"), false, SECONDARY, 4.0),
        (Some(&view.cpu), false, 1.0, 8.0),
        (Some("RAM"), false, SECONDARY, 4.0),
        (Some(&view.ram), false, 1.0, 0.0),
    ];
    let right: Vec<Piece> = if let Some(next) = &next {
        vec![(Some(next.text), false, STRONG, 0.0)]
    } else if view.offline {
        vec![(Some("Offline"), false, SECONDARY, 0.0)]
    } else {
        vec![
            (None, true, SECONDARY, 2.0),
            (Some(&view.down), false, 1.0, 8.0),
            (None, false, SECONDARY, 2.0),
            (Some(&view.up), false, 1.0, 8.0),
            (Some(view.unit), false, SECONDARY, 0.0),
        ]
    };
    let width = |pieces: &[Piece]| -> Result<f32> {
        let mut total = 0.0;
        for (text, _, _, gap) in pieces {
            total += text.map_or(Ok(10.0 * scale), |t| text_width(t, &font))? + gap * scale;
        }
        Ok(total)
    };
    let centre = (body.left + body.right) / 2.0;
    let middle = body.top + 15.0 * scale;
    for (pieces, start) in [
        (&left[..], centre - gap * scale - width(&left)?),
        (&right[..], centre + gap * scale),
    ] {
        let mut x = start;
        for &(text, down, ink, gap) in pieces {
            let color = text_ink(p, ink, alpha, crate::theme::TextSurface::Body, false);
            let advance = match text {
                Some(text) => {
                    let advance = text_width(text, &font)?;
                    let rect = D2D_RECT_F {
                        left: x,
                        top: middle - 12.0 * scale,
                        right: x + advance + scale,
                        bottom: middle + 12.0 * scale,
                    };
                    draw_text(context, text, &font, rect, color)?;
                    advance
                }
                None => {
                    arrow(context, x + 5.0 * scale, middle, scale, down, color.color)?;
                    10.0 * scale
                }
            };
            x += advance + gap * scale;
        }
    }
    Ok(())
}

/// A 10 x 12 DIP outline arrow centred on (`x`, `middle`), pointing down or up: stroke 1.75, round caps.
fn arrow(
    context: &ID2D1DeviceContext,
    x: f32,
    middle: f32,
    scale: f32,
    down: bool,
    color: D2D1_COLOR_F,
) -> Result<()> {
    let point = |dx: f32, dy: f32| Vector2 {
        X: x + dx * scale,
        Y: middle + dy * scale * if down { 1.0 } else { -1.0 },
    };
    // SAFETY: live draw context between BeginDraw/EndDraw; the brush and style are scoped to this draw.
    unsafe {
        let style = glyphs::stroke_style(&context.GetFactory()?)?;
        let brush = context.CreateSolidColorBrush(&color, None)?;
        let width = 1.75 * scale;
        for (from, to) in [
            ((0.0, -6.0), (0.0, 6.0)),
            ((-4.0, 2.0), (0.0, 6.0)),
            ((4.0, 2.0), (0.0, 6.0)),
        ] {
            context.DrawLine(
                point(from.0, from.1),
                point(to.0, to.1),
                &brush,
                width,
                &style,
            );
        }
    }
    Ok(())
}

/// Fill of the cover slot when the track has no album art; art fills the same geometry.
const COVER_FILL: f32 = SELECTED;
/// Side of the panel cover, the largest drawn album art; the host decodes art for it.
pub const COVER_DIPS: f32 = layout::MEDIA_COVER.2;

/// One text element of the media notch, in physical pixels.
struct Line<'a> {
    strength: f32,
    text: Cow<'a, str>,
    font: Font,
    rect: D2D_RECT_F,
    alpha: f32,
}

/// What the media notch draws for one frame, in physical pixels: the cover slot with its centred
/// play-state glyph (a triangle while playing, two bars while paused), the visible text lines, then
/// the panel's controls once they fade in.
struct MediaPlan<'a> {
    cover: D2D1_ROUNDED_RECT,
    /// Album art fills the cover in place of the slot and its glyph.
    art: Option<&'a IconPixels>,
    /// The pill's play-state badge on the art.
    badge: Option<Badge>,
    glyph: D2D_RECT_F,
    playing: bool,
    /// Glyph opacity, and a factor of the title's: 1 playing, 0.6 paused.
    dim: f32,
    /// The line whose colon is lit: the clock's, while Nuqta is home in it.
    lit_clock: Option<*const u8>,
    lines: Vec<Line<'a>>,
    /// The progress bar's track and filled part, and their opacity.
    bar: Option<([D2D1_ROUNDED_RECT; 2], f32)>,
    chips: Vec<Chip>,
    players: Vec<PlayerChip<'a>>,
    volume: Option<VolumeBar>,
    /// The collapsed pill's level bars and their opacity.
    pill_meter: Option<([D2D1_ROUNDED_RECT; BARS], f32)>,
    /// The panel's lyric lines, drawn clipped to their band (`lyrics.rs`).
    band: Vec<Line<'a>>,
    band_clip: D2D_RECT_F,
}

/// A black circle carrying the play-state glyph at the art's bottom-right corner, faded by `alpha`.
struct Badge {
    circle: D2D1_ROUNDED_RECT,
    glyph: D2D_RECT_F,
    alpha: f32,
}
/// The volume level bar: a thin track, and its fill to the shown percent, dimmed while muted or
/// without an endpoint. Both fade in with the controls.
struct VolumeBar {
    track: D2D1_ROUNDED_RECT,
    track_alpha: f32,
    fill: D2D1_ROUNDED_RECT,
    fill_alpha: f32,
    /// Muted or without an endpoint: high contrast draws the fill in the system grey-text colour.
    dim: bool,
    /// The thumb at the fill's end: centre x, centre y and radius, in pixels.
    thumb: (f32, f32, f32),
    /// The percent readout above the thumb while pressed.
    readout: Option<(String, D2D_RECT_F)>,
}
/// The visualizer's bars: secondary, decorative content, white 60 % like the artist.
const METER_FILL: f32 = SECONDARY;
/// The bar's drawn thickness in DIPs, centred in its hit box.
const VOLUME_THICKNESS: f32 = 4.0;
/// The thumb's radius at rest, under the pointer and while pressed, in DIPs.
const THUMB: [f32; 3] = [4.5, 6.0, 7.5];
/// The bar's track: white 40 % is about 3.7 : 1 on black, the non-text contrast a target needs.
const VOLUME_TRACK: f32 = TERTIARY;
/// The fill while muted: white 60 % over the track is about 3.2 : 1 against it, and dimmer than the
/// audible white fill.
const MUTED_FILL: f32 = SECONDARY;

/// One media control: a line glyph, with a soft accent wash for play/pause. A control
/// the player does not accept now is drawn at `DISABLED` opacity.
struct Chip {
    rect: D2D_RECT_F,
    glyph: D2D_RECT_F,
    shape: Glyph,
    /// The primary action: a solid accent capsule.
    filled: bool,
    /// A transport capsule (previous, play/pause, next); the mute toggle is a bare glyph.
    capsule: bool,
    alpha: f32,
    /// The player does not accept it now: high contrast draws it in the system grey-text colour.
    disabled: bool,
    /// A mode (shuffle, repeat): on, its glyph wears the accent; off, it is quieter.
    lit: Option<bool>,
}

/// A player chip under the cover when two or more players are open: the shown one wears the accent.
struct PlayerChip<'a> {
    rect: D2D_RECT_F,
    name: &'a str,
    chosen: bool,
    alpha: f32,
    font: Font,
}
/// The shuffle and repeat icons at the title's right, for a player that accepts the change. A mode that is on wears the
/// accent.
fn mode_chips(scene: &NotchScene, track: &Track, body: &D2D_RECT_F) -> Vec<Chip> {
    let reveal = motion::reveal(scene.progress);
    if reveal <= 0.0 {
        return Vec::new();
    }
    let scale = scene.dpi as f32 / 96.0;
    let repeat = match track.repeat {
        Some(1) => Glyph::RepeatOne,
        _ => Glyph::Repeat,
    };
    [
        (track.shuffle, Glyph::Shuffle, track.shuffle == Some(true)),
        (track.repeat.map(|_| true), repeat, track.repeat > Some(0)),
    ]
    .into_iter()
    .enumerate()
    .filter_map(|(index, (offered, shape, lit))| {
        offered?;
        let cell = layout::mode_chip(scene.dpi, index);
        let rect = D2D_RECT_F {
            left: body.left + cell.x as f32,
            top: body.top + cell.y as f32,
            right: body.left + (cell.x + cell.width) as f32,
            bottom: body.top + (cell.y + cell.height) as f32,
        };
        let size = (16.0 * scale).round();
        Some(Chip {
            rect,
            glyph: pixel_square(
                rect.left + ((cell.width as f32 - size) / 2.0).round(),
                rect.top + ((cell.height as f32 - size) / 2.0).round(),
                size,
            ),
            shape,
            filled: false,
            capsule: false,
            alpha: reveal,
            disabled: false,
            lit: Some(lit),
        })
    })
    .collect()
}

/// The chips for `track`'s players, placed like the controls and faded in with them.
fn player_chips<'a>(
    scene: &NotchScene,
    track: &'a Track,
    body: &D2D_RECT_F,
) -> Vec<PlayerChip<'a>> {
    let reveal = motion::reveal(scene.progress);
    if reveal <= 0.0 {
        return Vec::new();
    }
    let scale = scene.dpi as f32 / 96.0;
    track
        .players
        .iter()
        .enumerate()
        .map(|(index, name)| {
            let cell = layout::player_chip(scene.dpi, track.players.len(), index);
            PlayerChip {
                rect: D2D_RECT_F {
                    left: body.left + cell.x as f32,
                    top: body.top + cell.y as f32,
                    right: body.left + (cell.x + cell.width) as f32,
                    bottom: body.top + (cell.y + cell.height) as f32,
                },
                name,
                chosen: index == track.chosen,
                alpha: reveal,
                font: Font {
                    family: TEXT_FONT,
                    size: LABEL * scale,
                    weight: DWRITE_FONT_WEIGHT_NORMAL,
                    designator: 1.0,
                    align: DWRITE_TEXT_ALIGNMENT_CENTER,
                },
            }
        })
        .collect()
}

/// The media clock at `open` (`smooth(progress)`): the pill's 15 DIP bold clock settles into the tab row's 13 DIP
/// name, trailing-aligned so it is never trimmed.
fn media_clock(open: f32, scale: f32) -> Font {
    Font {
        family: TEXT_FONT,
        size: (TITLE - (TITLE - LABEL) * open) * scale,
        weight: if open < 0.5 {
            DWRITE_FONT_WEIGHT_BOLD
        } else {
            DWRITE_FONT_WEIGHT_SEMI_BOLD
        },
        designator: TIME_DESIGNATOR,
        align: DWRITE_TEXT_ALIGNMENT_TRAILING,
    }
}

/// Direction B ("Cover accent"; docs/design/roqa-visual-spec.md, "Media notch"). Every element
/// moves by `smooth(p)` from its pill position to its panel position, in DIPs from the body's left
/// and top edges (the clock from its right edge). The title column ends before the clock's measured
/// width (`clock`, physical pixels) and never inverts. The artist fades in below the title as the
/// date does, and so do the controls (`media_chips`), the progress row (`progress_row`) and the
/// volume bar (`volume_bar`). Empty text is skipped.
fn media_plan<'a>(
    scene: &NotchScene<'a>,
    track: &'a Track,
    body: &D2D_RECT_F,
    clock: f32,
) -> MediaPlan<'a> {
    let scale = scene.dpi as f32 / 96.0;
    let open = motion::smooth(scene.progress);
    let at = |pill: f32, panel: f32| pill + (panel - pill) * open;
    // The close spring's undershoot briefly makes the pill shorter than 30: keep its row centred.
    let middle = (layout::notch_shape(scene.progress, true).height / 2.0).min(15.0);
    // Cover: 20 at (10, middle - 10), radius 5 -> `layout::MEDIA_COVER`, a tile's radius. Glyph: 10 -> 24.
    let size = (at(20.0, COVER_DIPS) * scale).round();
    let cover = pixel_square(
        body.left + at(10.0, layout::MEDIA_COVER.0) * scale,
        body.top + at(middle - 10.0, layout::MEDIA_COVER.1) * scale,
        size,
    );
    let glyph = (at(10.0, 24.0) * scale).round();
    let inset = ((size - glyph) / 2.0).round();
    // Badge: 11 with a 6 glyph, 4 past the cover's right and bottom edges. Only the pill has one;
    // it fades out as the panel opens, whose play/pause control shows the state.
    let badge = (scene.art.is_some() && open < 1.0).then(|| {
        let side = (11.0 * scale).round();
        let circle = pixel_square(
            cover.right + 4.0 * scale - side,
            cover.bottom + 4.0 * scale - side,
            side,
        );
        let glyph = (6.0 * scale).round();
        let inset = ((side - glyph) / 2.0).round();
        Badge {
            circle: rounded(circle, side / 2.0),
            glyph: pixel_square(circle.left + inset, circle.top + inset, glyph),
            alpha: 1.0 - open,
        }
    });
    // Clock: trailing edge 14 -> the margin, up into the tab row's name. Title: from 38 -> the column, ending before
    // the pill's clock -> before the mode icons, or at the margin without them.
    let end = body.right - at(14.0, layout::PAD) * scale;
    let leading = body.left + at(38.0, layout::MEDIA_COLUMN) * scale;
    let modes = track.shuffle.is_some() || track.repeat.is_some();
    let column_end = body.right - (layout::PAD + if modes { 56.0 } else { 0.0 }) * scale;
    let before_clock = end - clock - 8.0 * scale;
    let title = (
        leading,
        (before_clock + (column_end - before_clock) * open).max(leading),
    );
    let row = |(left, right): (f32, f32), middle: f32, half: f32| D2D_RECT_F {
        left,
        top: body.top + (middle - half) * scale,
        right,
        bottom: body.top + (middle + half) * scale,
    };
    let font = |size: f32, weight| Font {
        family: TEXT_FONT,
        size: size * scale,
        weight,
        designator: 1.0,
        align: DWRITE_TEXT_ALIGNMENT_LEADING,
    };
    let dim = if track.playing { 1.0 } else { SECONDARY };
    // The travelling elapsed label crosses the artist's row until open ~ 0.93: the artist waits for it.
    let artist = motion::smooth((open - 0.93) / 0.07);
    // The pill's lane: five level bars, then the elapsed time. They fade with the title's lane.
    let pill_text = leading + 24.0 * scale;
    // The pill's lane is gone by 40 % open and the title only starts there, so the two never overlap.
    let fade = (1.0 - open / 0.4).max(0.0);
    // With lyrics the pill's lane carries the line (or the title in a gap) in place of the bars and elapsed time.
    let lyric = scene.lyric;
    let band = lyric.map_or(0.0, |l| l.band);
    let elapsed = scene
        .played
        .map_or_else(String::new, |p| p.times()[0].clone());
    // The next prayer sits before the pill's clock. The elapsed time gives up its place when both do not fit.
    let next = scene.next.filter(|_| fade > 0.0);
    let measured = |text: &str, font: &Font| text_width(text, font).unwrap_or(0.0);
    let keeps_elapsed = next.is_none_or(|next| {
        let pill = Font {
            size: BODY * scale,
            ..next_font(scale)
        };
        let gap = 8.0 * scale;
        pill_text + measured(&elapsed, &pill) + gap + measured(next.widest, &next_font(scale))
            <= before_clock
    });
    let pill_meter = (fade > 0.0).then(|| {
        // The live level, read back from the panel meter's heights (flat when paused or silent).
        let (dot, full) = layout::meter(scene.dpi);
        let bars = std::array::from_fn(|index| {
            let level = (scene.bars[index] - dot) as f32 / (full - dot).max(1) as f32;
            let height = ((3.0 + 9.0 * level) * scale).round();
            let left = (leading + index as f32 * 4.0 * scale).round();
            let top = body.top + middle * scale - height / 2.0;
            let rect = D2D_RECT_F {
                left,
                top,
                right: left + 2.0 * scale,
                bottom: top + height,
            };
            rounded(rect, scale)
        });
        (bars, METER_FILL * fade * dim * (1.0 - band))
    });
    let mut lines = vec![
        Line {
            strength: at(1.0, STRONG),
            text: scene.time.into(),
            font: media_clock(open, scale),
            rect: row((cover.right, end), at(middle, 23.0), 12.0),
            // A pointed tab's name takes its place.
            alpha: if scene
                .rail
                .as_ref()
                .is_some_and(|rail| rail.pointed.is_some())
            {
                1.0 - motion::reveal(scene.progress)
            } else {
                1.0
            },
        },
        Line {
            strength: at(0.85, 1.0) * dim,
            text: track.title.as_str().into(),
            font: font(
                at(12.0, 15.0),
                if open < 0.5 {
                    DWRITE_FONT_WEIGHT_NORMAL
                } else {
                    DWRITE_FONT_WEIGHT_SEMI_BOLD
                },
            ),
            rect: row(title, at(middle, 60.0), 12.0),
            // The pill shows the elapsed time and level bars instead; the title arrives with the panel.
            alpha: ((open - 0.4) / 0.6).max(0.0),
        },
        Line {
            strength: SECONDARY,
            text: track.artist.as_str().into(),
            font: font(BODY, DWRITE_FONT_WEIGHT_NORMAL),
            rect: row(
                (title.0, column_end.max(title.0)),
                77.0 - 2.0 * (1.0 - artist),
                10.0,
            ),
            alpha: artist,
        },
        Line {
            strength: at(dim, SECONDARY),
            text: elapsed.into(),
            // One line travels: the pill's elapsed time becomes the left label of the seek track.
            font: font(at(BODY, CAPTION), DWRITE_FONT_WEIGHT_NORMAL),
            rect: {
                let (from, y, width, height) = layout::MEDIA_TIMES[0];
                let pill_right = title.1.max(pill_text);
                let left = pill_text + (body.left + from * scale - pill_text) * open;
                let right = pill_right + (body.left + (from + width) * scale - pill_right) * open;
                row(
                    (left, right),
                    at(middle, y + height / 2.0),
                    at(12.0, height / 2.0 + 1.0),
                )
            },
            alpha: at(if keeps_elapsed { 1.0 - band } else { 0.0 }, 1.0),
        },
    ];
    let lane = (leading, title.1.max(pill_text));
    if let Some(next) = next {
        lines.push(Line {
            strength: 0.75,
            text: next.text.into(),
            font: next_font(scale),
            rect: row((pill_text, before_clock.max(pill_text)), middle, 12.0),
            alpha: next.shown * fade * (1.0 - band),
        });
    }
    let mut band_lines = Vec::new();
    let band_top = layout::lyric_top();
    if let Some(lyric) = lyric {
        lines.push(Line {
            strength: SECONDARY,
            text: track.title.as_str().into(),
            font: font(12.0, DWRITE_FONT_WEIGHT_NORMAL),
            rect: row(lane, middle, 12.0),
            alpha: lyric.gap() * band * fade,
        });
        let panel = motion::reveal(scene.progress);
        for (text, rise, alpha) in lyric.lines() {
            lines.push(Line {
                strength: 1.0,
                text: text.into(),
                font: font(12.0, DWRITE_FONT_WEIGHT_NORMAL),
                rect: row(lane, middle + rise, 12.0),
                alpha: alpha * band * fade,
            });
            band_lines.push(Line {
                strength: 1.0,
                text: text.into(),
                font: Font {
                    align: DWRITE_TEXT_ALIGNMENT_CENTER,
                    ..font(LABEL, DWRITE_FONT_WEIGHT_MEDIUM)
                },
                rect: row(
                    (
                        body.left + layout::PAD * scale,
                        body.right - layout::PAD * scale,
                    ),
                    band_top + 12.0 + rise,
                    10.0,
                ),
                alpha: alpha * band * panel,
            });
        }
    }
    let bar = progress_row(&mut lines, scene, body);
    let mut chips = media_chips(scene, track, body);
    chips.extend(mode_chips(scene, track, body));
    let players = player_chips(scene, track, body);
    MediaPlan {
        cover: rounded(cover, at(5.0, layout::TILE_RADIUS) * scale),
        art: scene.art.map(|(_, pixels)| pixels),
        badge,
        glyph: pixel_square(cover.left + inset, cover.top + inset, glyph),
        playing: track.playing,
        dim,
        // The clock is the one line borrowed from the scene's own time.
        lit_clock: scene.nuqta_home.then_some(scene.time.as_ptr()),
        lines: lines
            .into_iter()
            .filter(|line| line.alpha > 0.0 && !line.text.is_empty())
            .collect(),
        bar,
        chips,
        players,
        volume: volume_bar(scene, body),
        pill_meter,
        band: band_lines
            .into_iter()
            .filter(|line| line.alpha > 0.0 && !line.text.is_empty())
            .collect(),
        band_clip: D2D_RECT_F {
            top: body.top + band_top * scale,
            bottom: body.top + (band_top + 24.0) * scale,
            ..*body
        },
    }
}

/// The panel's progress row (`layout::media_progress`), fading in with the controls: the elapsed time, the 4 DIP bar
/// centred in its target, and the time left at the right margin. Adds the times to `lines` and returns the bar's
/// track, fill and opacity; none while the row is hidden or the scene has none.
fn progress_row(
    lines: &mut Vec<Line>,
    scene: &NotchScene,
    body: &D2D_RECT_F,
) -> Option<([D2D1_ROUNDED_RECT; 2], f32)> {
    let reveal = motion::reveal(scene.progress);
    let played = scene.played.filter(|_| reveal > 0.0)?;
    let scale = scene.dpi as f32 / 96.0;
    let target = layout::media_progress(scene.dpi);
    let thickness = (4.0 * scale).round();
    let left = body.left + target.x as f32;
    let top = (body.top + target.y as f32 + (target.height as f32 - thickness) / 2.0).round();
    let track = D2D_RECT_F {
        left,
        top,
        right: left + target.width as f32,
        bottom: top + thickness,
    };
    let fill = D2D_RECT_F {
        right: left + played.filled as f32,
        ..track
    };
    // The elapsed label travels from the pill (`media_plan`); the total stays at the right.
    let (from, y, w, h) = layout::MEDIA_TIMES[1];
    lines.push(Line {
        strength: SECONDARY,
        text: played.times()[1].clone().into(),
        font: Font {
            family: TEXT_FONT,
            size: CAPTION * scale,
            weight: DWRITE_FONT_WEIGHT_NORMAL,
            designator: 1.0,
            align: DWRITE_TEXT_ALIGNMENT_TRAILING,
        },
        rect: D2D_RECT_F {
            left: body.left + from * scale,
            top: body.top + (y - 1.0) * scale,
            right: body.left + (from + w) * scale,
            bottom: body.top + (y + h + 1.0) * scale,
        },
        alpha: reveal,
    });
    let radius = thickness / 2.0;
    Some(([rounded(track, radius), rounded(fill, radius)], reveal))
}

/// The level bar right of the mute toggle, placed and revealed like the controls; the fill ends at
/// the shown whole percent.
fn volume_bar(scene: &NotchScene, body: &D2D_RECT_F) -> Option<VolumeBar> {
    let reveal = motion::reveal(scene.progress);
    if reveal <= 0.0 {
        return None;
    }
    let bar = layout::volume_bar(scene.dpi);
    let thickness = (VOLUME_THICKNESS * scene.dpi as f32 / 96.0).round();
    let left = body.left + bar.x as f32;
    let top = body.top + bar.y as f32 + ((bar.height as f32 - thickness) / 2.0).round();
    let percent = scene.volume.map_or(0, |level| level.percent);
    let radius = THUMB[usize::from(scene.grip.hover) + usize::from(scene.grip.drag)]
        * scene.dpi as f32
        / 96.0;
    let filled = (bar.width as f32 * scene.volume_fill.clamp(0.0, 100.0) / 100.0).round();
    let rect = |width: f32| {
        rounded(
            D2D_RECT_F {
                left,
                top,
                right: left + width,
                bottom: top + thickness,
            },
            thickness / 2.0,
        )
    };
    Some(VolumeBar {
        track: rect(bar.width as f32),
        track_alpha: reveal * VOLUME_TRACK,
        fill: rect(filled),
        fill_alpha: reveal
            * match scene.volume {
                Some(level) if !level.muted => 1.0,
                Some(_) => MUTED_FILL,
                None => DISABLED,
            },
        dim: scene.volume.is_none_or(|level| level.muted),
        thumb: (left + filled, top + thickness / 2.0, radius),
        readout: (scene.grip.drag && scene.volume.is_some()).then(|| {
            let scale = scene.dpi as f32 / 96.0;
            let middle = left + filled;
            let bottom = top + thickness / 2.0 - radius - 2.0 * scale;
            (
                format!("{percent}%"),
                D2D_RECT_F {
                    left: middle - 22.0 * scale,
                    top: bottom - 14.0 * scale,
                    right: middle + 22.0 * scale,
                    bottom,
                },
            )
        }),
    })
}

/// Previous, play/pause and next keep their panel place in the body, so the body clip reveals
/// them as it opens; they fade in with the artist. None are planned while they are invisible.
fn media_chips(scene: &NotchScene, track: &Track, body: &D2D_RECT_F) -> Vec<Chip> {
    let scale = scene.dpi as f32 / 96.0;
    let reveal = motion::reveal(scene.progress);
    if reveal <= 0.0 {
        return Vec::new();
    }
    let toggle = if track.playing {
        Glyph::TransportPause
    } else {
        Glyph::TransportPlay
    };
    let speaker = scene.volume.map_or(Glyph::Speaker, |level| {
        Glyph::speaker(level.percent, level.muted)
    });
    let [previous, play_pause, next] = track.controls;
    let enabled = [previous, play_pause, next, scene.volume.is_some()];
    layout::media_controls(scene.dpi)
        .into_iter()
        .zip([Glyph::Previous, toggle, Glyph::Next, speaker])
        .enumerate()
        .map(|(index, (control, shape))| {
            let rect = D2D_RECT_F {
                left: body.left + control.x as f32,
                top: body.top + control.y as f32,
                right: body.left + (control.x + control.width) as f32,
                bottom: body.top + (control.y + control.height) as f32,
            };
            let glyph = if shape.is_transport() {
                let half = if index == PLAY_PAUSE { 10.0 } else { 8.0 } * scale;
                let center_x = (rect.left + rect.right) / 2.0;
                let center_y = (rect.top + rect.bottom) / 2.0;
                D2D_RECT_F {
                    left: center_x - half,
                    right: center_x + half,
                    top: center_y - half,
                    bottom: center_y + half,
                }
            } else {
                let size = (18.0 * scale)
                    .round()
                    .min(rect.right - rect.left)
                    .min(rect.bottom - rect.top);
                let centre = |extent: i32| ((extent as f32 - size) / 2.0).round();
                pixel_square(
                    rect.left + centre(control.width),
                    rect.top + centre(control.height),
                    size,
                )
            };
            Chip {
                rect,
                glyph,
                shape,
                filled: index == PLAY_PAUSE && enabled[index],
                capsule: shape.is_transport(),
                alpha: reveal * if enabled[index] { 1.0 } else { DISABLED },
                disabled: !enabled[index],
                lit: None,
            }
        })
        .collect()
}

fn media_text(
    context: &ID2D1DeviceContext,
    plan: &MediaPlan,
    bitmap: Option<&ID2D1Bitmap1>,
    (p, scale): (&Palette, f32),
) -> Result<()> {
    let state = if plan.playing {
        Glyph::Play
    } else {
        Glyph::Pause
    };
    if let (Some(art), Some(bitmap)) = (plan.art, bitmap) {
        fill_art(context, &plan.cover, art.width, bitmap, plan.dim)?;
    } else {
        // SAFETY: context is live between surface BeginDraw/EndDraw; brushes are scoped to this draw.
        unsafe {
            let slot = context.CreateSolidColorBrush(&tint(p.track(COVER_FILL)), None)?;
            context.FillRoundedRectangle(&plan.cover, &slot);
        }
        glyphs::draw(
            context,
            plan.glyph,
            state,
            with_alpha(p.ink, p.ink_alpha(plan.dim)),
        )?;
    }
    if let Some(badge) = &plan.badge {
        // SAFETY: as above.
        unsafe {
            let circle = context.CreateSolidColorBrush(&with_alpha(p.on_ink, badge.alpha), None)?;
            context.FillRoundedRectangle(&badge.circle, &circle);
        }
        let color = with_alpha(p.ink, p.ink_alpha(plan.dim * badge.alpha));
        glyphs::draw(context, badge.glyph, state, color)?;
    }
    if let Some(([track, fill], alpha)) = &plan.bar {
        // The song is one dot pulled along its length, lit while it moves.
        let whole = track.rect.right - track.rect.left;
        let pen = lines::Pen {
            context,
            scale,
            ink: lines::Ink::new(p, plan.playing, *alpha),
        };
        let middle = (track.rect.top + track.rect.bottom) / 2.0;
        let part = (fill.rect.right - fill.rect.left) / whole.max(1.0);
        pen.track((track.rect.left, middle, whole), part, lines::PAGE)?;
    }
    for line in &plan.lines {
        let clock = plan.lit_clock == Some(line.text.as_ptr());
        draw_clock(
            context,
            &line.text,
            &line.font,
            line.rect,
            text_ink(
                p,
                line.strength,
                line.alpha,
                crate::theme::TextSurface::Body,
                false,
            ),
            clock.then(|| with_alpha(p.accent, p.ink_alpha(1.0) * line.alpha)),
        )?;
    }
    if !plan.band.is_empty() {
        // SAFETY: live draw context between BeginDraw/EndDraw; popped below on every path.
        unsafe { context.PushAxisAlignedClip(&plan.band_clip, D2D1_ANTIALIAS_MODE_ALIASED) };
        let drawn = plan.band.iter().try_for_each(|line| {
            let color = text_ink(
                p,
                line.strength,
                line.alpha,
                crate::theme::TextSurface::Body,
                false,
            );
            draw_text(context, &line.text, &line.font, line.rect, color)
        });
        // SAFETY: balances the push above.
        unsafe { context.PopAxisAlignedClip() };
        drawn?;
    }
    for chip in &plan.chips {
        let stand = if chip.disabled {
            Stand::Disabled
        } else if chip.lit == Some(true) {
            Stand::Selected
        } else {
            Stand::Rest
        };
        let dim = if chip.disabled { DISABLED } else { 1.0 };
        let strength = match chip.lit {
            Some(false) => SECONDARY,
            _ => dim,
        };
        let color = tint(p.icon_ink(
            strength,
            chip.alpha / dim,
            crate::theme::TextSurface::Hover,
            chip.disabled,
        ));
        if chip.capsule {
            let shape = rounded(chip.rect, (chip.rect.bottom - chip.rect.top) / 2.0);
            // The primary play/pause is a solid ink capsule, the others a faint ink one.
            if chip.filled {
                let fill = with_alpha(p.main_button().0, p.ink_alpha(chip.alpha));
                // SAFETY: as above.
                unsafe {
                    let circle = context.CreateSolidColorBrush(&fill, None)?;
                    context.FillRoundedRectangle(&shape, &circle);
                }
            } else {
                // A disabled one's dimming belongs to its tone: high contrast has grey for it instead.
                let tone = (HOVER * dim, stand);
                face::surface(context, p, &shape, tone, (chip.alpha / dim, scale))?;
            }
        }
        if chip.filled {
            glyphs::draw(
                context,
                chip.glyph,
                chip.shape,
                with_alpha(p.main_button().1, p.ink_alpha(chip.alpha)),
            )?;
        } else if chip.lit == Some(true) {
            // High contrast has no accent to tell on from off, so the icon sits on a chosen disc there.
            let mut ink = p.accent_text_ink();
            if p.high_contrast.is_some() {
                let disc = rounded(chip.rect, (chip.rect.bottom - chip.rect.top) / 2.0);
                face::surface(context, p, &disc, (SELECTED, stand), (chip.alpha, scale))?;
                ink = p.on(stand).ink;
            }
            glyphs::draw(
                context,
                chip.glyph,
                chip.shape,
                with_alpha(ink, p.ink_alpha(chip.alpha)),
            )?;
        } else {
            glyphs::draw(context, chip.glyph, chip.shape, color)?;
        }
    }
    for chip in &plan.players {
        let shape = rounded(chip.rect, (chip.rect.bottom - chip.rect.top) / 2.0);
        let mut content = *p;
        if chip.chosen {
            content = p.on(Stand::Selected);
            let fill = tint(p.accent_dim(false, 0.35 * chip.alpha));
            // SAFETY: as above.
            unsafe {
                let brush = context.CreateSolidColorBrush(&fill, None)?;
                context.FillRoundedRectangle(&shape, &brush);
            }
        } else {
            let rest = (HOVER, Stand::Rest);
            face::surface(context, p, &shape, rest, (chip.alpha, scale))?;
        }
        let text = D2D_RECT_F {
            left: chip.rect.left + 12.0 * scale,
            right: (chip.rect.right - 12.0 * scale).max(chip.rect.left + 12.0 * scale),
            ..chip.rect
        };
        let strength = if chip.chosen { 1.0 } else { SECONDARY };
        draw_text(
            context,
            chip.name,
            &chip.font,
            text,
            text_ink(
                &content,
                strength,
                chip.alpha,
                crate::theme::TextSurface::Quick,
                false,
            ),
        )?;
    }
    if let Some(bar) = &plan.volume {
        // SAFETY: as above.
        unsafe {
            draw_track(context, p, &bar.track, bar.track_alpha)?;
            let fill =
                context.CreateSolidColorBrush(&tint(p.ink_dim(bar.dim, bar.fill_alpha)), None)?;
            context.FillRoundedRectangle(&bar.fill, &fill);
            let (x, y, r) = bar.thumb;
            // The head lights while it is held.
            let head = match bar.readout {
                Some(_) => with_alpha(p.accent, p.ink_alpha(bar.fill_alpha)),
                None => with_alpha(p.ink, p.ink_alpha(bar.fill_alpha)),
            };
            let thumb = context.CreateSolidColorBrush(&head, None)?;
            let dot = D2D_RECT_F {
                left: x - r,
                top: y - r,
                right: x + r,
                bottom: y + r,
            };
            context.FillRoundedRectangle(&rounded(dot, r), &thumb);
        }
        if let Some((text, rect)) = &bar.readout {
            let font = Font {
                family: TEXT_FONT,
                size: (rect.bottom - rect.top) * 0.85,
                weight: DWRITE_FONT_WEIGHT_SEMI_BOLD,
                designator: 1.0,
                align: DWRITE_TEXT_ALIGNMENT_CENTER,
            };
            draw_text(
                context,
                text,
                &font,
                *rect,
                text_ink(p, STRONG, 1.0, crate::theme::TextSurface::Body, false),
            )?;
        }
    }
    if let Some((bars, alpha)) = &plan.pill_meter {
        // SAFETY: as above.
        unsafe {
            let brush =
                context.CreateSolidColorBrush(&with_alpha(p.ink, p.ink_alpha(*alpha)), None)?;
            for bar in bars {
                context.FillRoundedRectangle(bar, &brush);
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;

/// The keyboard focus ring (`cook/design/notch-keys.md`): the icon stroke in Lamp, 2 outside the control and
/// following its capsule; `scene.ring` is the control in window pixels.
pub(super) fn focus_ring(
    context: &ID2D1DeviceContext,
    scene: &NotchScene,
    surface: D2D_RECT_F,
    p: &Palette,
) -> Result<()> {
    let Some(ring) = scene.ring else {
        return Ok(());
    };
    let scale = scene.dpi as f32 / 96.0;
    let gap = 2.0 * scale;
    let cell = D2D_RECT_F {
        left: surface.left + ring.x as f32 - gap,
        top: surface.top + ring.y as f32 - gap,
        right: surface.left + (ring.x + ring.width) as f32 + gap,
        bottom: surface.top + (ring.y + ring.height) as f32 + gap,
    };
    // Capsules keep radius = height / 2; a tall target (the cover, a card) keeps a tile's corner.
    let radius = (ring.height as f32 / 2.0).min(layout::TILE_RADIUS * scale) + gap;
    // SAFETY: the brush and stroke belong to the live frame context.
    unsafe {
        let brush = context.CreateSolidColorBrush(&with_alpha(p.accent, 1.0), None)?;
        context.DrawRoundedRectangle(&rounded(cell, radius), &brush, 1.75 * scale, None);
    }
    Ok(())
}
