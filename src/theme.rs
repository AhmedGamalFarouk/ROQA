//! Themes (docs/design/roqa-themes.md, PROVISIONAL): a pure palette per theme. Drawing reads a `Palette`
//! fixed when a surface is created; a theme change rebuilds the surfaces, so there is no live state here.

/// Red, green, blue and alpha (0 to 1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rgba(pub u8, pub u8, pub u8, pub f32);

pub type Rgb = (u8, u8, u8);

/// Brightest composited glass channel, including the desktop visible through it.
pub const GLASS_PEAK: u8 = 210;
/// Only the foreground casts this shadow. Open glass keeps its full transmission.
pub const GLASS_SHADOW: f32 = 0.69;

/// How much help labels need over a glass picture (BGRA), 0 to 1. The brightest quarter of it decides, because a
/// label can sit on any part; colours count by luminance, so a vivid blue stays clear.
pub fn glass_glare(pixels: &[u8]) -> f32 {
    let mut seen = [0u32; 256];
    let mut count = 0;
    for pixel in pixels.as_chunks::<4>().0.iter().step_by(13) {
        let [b, g, r, _] = pixel.map(u32::from);
        seen[((r * 54 + g * 183 + b * 19) / 256) as usize] += 1;
        count += 1;
    }
    let mut left = count / 4;
    let level = (0..256)
        .rev()
        .find(|&level| {
            let reached = seen[level] > left;
            left = left.saturating_sub(seen[level]);
            reached
        })
        .unwrap_or(0);
    ((level as f32 - 40.0) / 110.0).clamp(0.0, 1.0)
}

/// The label shadow under `glare`: up to nearly black on the brightest glass.
pub fn glare_shadow(glare: f32) -> f32 {
    GLASS_SHADOW + (0.98 - GLASS_SHADOW) * glare
}

/// Ink strength under `glare`. Faint text firms up; surfaces (0.26 and under) and full ink stay as they are.
pub fn glare_ink(alpha: f32, glare: f32) -> f32 {
    const FROM: f32 = 0.3;
    if alpha <= FROM {
        return alpha;
    }
    let firm = FROM + (1.0 - FROM) * (1.0 - ((1.0 - alpha) / (1.0 - FROM)).powi(4));
    alpha + (firm - alpha) * glare
}

/// The one ROQA accent, Lamp, on every dark surface; Light takes the deeper `LAMP_LIGHT`. It is only ever a dot that
/// says "live now", never text or a wide fill, so it needs the 3:1 of a mark (`design/two-dots`).
const LAMP: Rgb = (255, 180, 84);
const LAMP_LIGHT: Rgb = (168, 84, 0);

// The tone ladder (`design/two-dots`): ink laid over the body, so depth is fill, never outline.
/// The rail beside a page, one step off the body.
pub const SIDE: f32 = 0.05;
/// Tiles, cards and Settings groups at rest.
pub const RAISED: f32 = 0.09;
/// A raised surface with the pointer over it.
pub const HOVER: f32 = 0.14;
/// The chosen chip, tab or row.
pub const SELECTED: f32 = 0.20;
/// The accent laid over the body behind a selected rail name.
pub const ACCENT_WASH: f32 = 0.22;
/// The part of a line or a row of dots that is still to come; the part behind is full ink.
pub const LINE: f32 = 0.22;
/// Secondary and tertiary text; primary is 1.0.
pub const SECONDARY: f32 = 0.70;
pub const TERTIARY: f32 = 0.50;
/// Body text and glyphs a step under primary, so the current item can be 1.0 (off-ladder on purpose).
pub const STRONG: f32 = 0.88;
/// Opacity of a control that does not accept input now.
pub const DISABLED: f32 = 0.32;

/// The ladder's steps and what Light needs in their place: dark ink on a pale body reads weaker as text and
/// stronger as a surface.
const LIGHT_LADDER: [(f32, f32); 11] = [
    (0.0, 0.0),
    (SIDE, 0.035),
    (RAISED, 0.07),
    (HOVER, 0.12),
    (SELECTED, 0.16),
    (LINE, 0.20),
    (DISABLED, 0.38),
    (TERTIARY, 0.56),
    (SECONDARY, 0.72),
    (STRONG, 0.90),
    (1.0, 1.0),
];

/// `alpha` on the dark ladder as Light needs it, straight between the steps.
fn on_light(alpha: f32) -> f32 {
    LIGHT_LADDER
        .windows(2)
        .find(|step| alpha <= step[1].0)
        .map_or(1.0, |step| {
            let ((from, low), (to, high)) = (step[0], step[1]);
            low + (high - low) * ((alpha - from) / (to - from)).max(0.0)
        })
}

/// What a dot in its own colour says. Everything else that is live wears the accent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Signal {
    Water,
    Microphone,
    Camera,
    /// Something needs a look: a full disk, a deletion.
    Alert,
}

/// Where a control stands. The themes tell these apart by tone. High contrast has no tones: it uses the outline and,
/// for a selected or primary control, ink under body-coloured text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stand {
    Rest,
    Hover,
    Selected,
    Disabled,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    /// The notch body and the dock bar at rest, one flat fill.
    pub body: Rgba,
    text: Option<TextPalette>,
    /// High contrast only: the system (bar track, grey text) colours; `None` in every theme.
    pub high_contrast: Option<(Rgb, Rgb)>,
    /// The dock bar with the pointer inside.
    pub dock_hover: Rgba,
    /// Text, glyphs, bars and rings; each element applies its own alpha.
    pub ink: Rgb,
    /// The progress and volume fills and the focus rings: the system accent where it reads, else `ink`.
    pub accent: Rgb,
    /// A glyph on an ink-filled circle, and the badge circle.
    pub on_ink: Rgb,
    /// The dock's button glyphs.
    pub glyph: Rgb,
    /// A dock group whose icon is unavailable.
    pub tile: Rgba,
    /// Notch shadow strength (Classic 0.9).
    pub shadow: f32,
    /// Glass only: a 1 px stroke along the outline, with its alpha at the top and at the bottom.
    pub rim: Option<(f32, f32)>,
    /// Liquid glass only. Native controls use the base palette at its full opacity.
    pub sheen: Option<Sheen>,
}

/// The gradient shown until the first refracted frame arrives.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sheen {
    pub top: Rgba,
    pub bottom: Rgba,
    /// Frosted tint: a blurred, graphite-tinted lens instead of Liquid's clear one.
    pub frost: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Theme {
    /// Today's look: black body, white ink.
    #[default]
    Classic,
    Light,
    Midnight,
    /// Warm espresso: brown, not black or navy.
    Ember,
    /// Deep forest night: the one green neutral.
    Moss,
    Frosted,
    /// Real-time rust-glass refraction of the desktop behind each panel.
    Liquid,
}

impl Theme {
    pub const ALL: [Self; 7] = [
        Self::Classic,
        Self::Light,
        Self::Midnight,
        Self::Ember,
        Self::Moss,
        Self::Frosted,
        Self::Liquid,
    ];

    /// The stored name.
    pub fn key(self) -> &'static str {
        match self {
            Self::Classic => "classic",
            Self::Light => "light",
            Self::Midnight => "midnight",
            Self::Ember => "ember",
            Self::Moss => "moss",
            Self::Frosted => "frosted-tint",
            Self::Liquid => "liquid-glass",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        // The old name of Frosted tint, still in saved settings.
        let key = if key == "glass" { "frosted-tint" } else { key };
        Self::ALL.into_iter().find(|theme| theme.key() == key)
    }

    /// The name the settings window shows.
    pub fn label(self) -> &'static str {
        match self {
            Self::Classic => "Lampblack",
            Self::Light => "Paper",
            Self::Midnight => "Indigo",
            Self::Ember => "Walnut",
            Self::Moss => "Verdigris",
            Self::Frosted => "Vellum",
            Self::Liquid => "Water",
        }
    }

    /// The palette with the system `accent` on its fills and rings. Any accent under `ACCENT_CONTRAST` against
    /// the body over a white or a black backdrop (a Glass body is translucent) keeps Lamp instead, like the text
    /// rule in the tests. Light deepens the accent (`deepen`) so the selected tab and chip read as an accent
    /// wash with dark accent text, not as a disabled grey.
    fn palette_with(self, accent: Rgb) -> Palette {
        let palette = self.palette();
        let accent = if self == Self::Light {
            deepen(accent)
        } else {
            accent
        };
        let reads = palette.fills().into_iter().all(|Rgba(r, g, b, alpha)| {
            [(255, 255, 255), (0, 0, 0)].into_iter().all(|backdrop| {
                contrast(accent, over((r, g, b), alpha, backdrop)) >= ACCENT_CONTRAST
            })
        });
        Palette {
            accent: if reads { accent } else { palette.accent },
            ..palette
        }
    }

    pub fn palette(self) -> Palette {
        match self {
            Self::Classic => Palette {
                high_contrast: None,
                text: None,
                body: Rgba(0, 0, 0, 1.0),
                dock_hover: Rgba(20, 20, 22, 1.0),
                ink: (255, 255, 255),
                accent: LAMP,
                on_ink: (0, 0, 0),
                glyph: (220, 225, 232),
                tile: Rgba(58, 58, 64, 1.0),
                shadow: 0.9,
                rim: None,
                sheen: None,
            },
            Self::Light => Palette {
                high_contrast: None,
                text: None,
                body: Rgba(236, 238, 242, 1.0),
                dock_hover: Rgba(226, 229, 234, 1.0),
                ink: (20, 22, 26),
                accent: LAMP_LIGHT,
                on_ink: (255, 255, 255),
                glyph: (52, 56, 64),
                tile: Rgba(198, 202, 209, 1.0),
                shadow: 0.55,
                rim: None,
                sheen: None,
            },
            Self::Midnight => Palette {
                high_contrast: None,
                text: None,
                body: Rgba(17, 25, 54, 1.0),
                dock_hover: Rgba(29, 40, 76, 1.0),
                ink: (234, 238, 255),
                accent: LAMP,
                on_ink: (17, 25, 54),
                glyph: (190, 205, 255),
                tile: Rgba(48, 60, 100, 1.0),
                shadow: 0.9,
                rim: None,
                sheen: None,
            },
            Self::Ember => Palette {
                high_contrast: None,
                text: None,
                body: Rgba(36, 23, 15, 1.0),
                dock_hover: Rgba(52, 35, 24, 1.0),
                ink: (248, 236, 221),
                accent: LAMP,
                on_ink: (36, 23, 15),
                glyph: (230, 214, 194),
                tile: Rgba(74, 52, 38, 1.0),
                shadow: 0.9,
                rim: None,
                sheen: None,
            },
            Self::Moss => Palette {
                high_contrast: None,
                text: None,
                body: Rgba(11, 39, 35, 1.0),
                dock_hover: Rgba(18, 56, 50, 1.0),
                ink: (227, 244, 238),
                accent: LAMP,
                on_ink: (11, 39, 35),
                glyph: (194, 220, 203),
                tile: Rgba(34, 74, 66, 1.0),
                shadow: 0.9,
                rim: None,
                sheen: None,
            },
            Self::Frosted => Palette {
                high_contrast: None,
                text: None,
                // Graphite, not navy: the one neutral glass.
                body: Rgba(19, 21, 25, 0.90),
                dock_hover: Rgba(19, 21, 25, 0.94),
                ink: (255, 255, 255),
                accent: LAMP,
                on_ink: (10, 14, 22),
                glyph: (235, 240, 250),
                tile: Rgba(255, 255, 255, 0.16),
                shadow: 0.0,
                rim: Some((0.70, 0.14)),
                sheen: Some(Sheen {
                    top: Rgba(30, 33, 38, 0.92),
                    bottom: Rgba(14, 16, 19, 0.90),
                    frost: true,
                }),
            },
            Self::Liquid => Palette {
                high_contrast: None,
                text: None,
                // Blue-grey base for native controls and the translucent startup tint.
                body: Rgba(12, 22, 33, 0.86),
                dock_hover: Rgba(20, 33, 48, 0.90),
                ink: (255, 255, 255),
                accent: LAMP,
                on_ink: (10, 14, 22),
                glyph: (235, 240, 250),
                tile: Rgba(255, 255, 255, 0.16),
                shadow: 0.0,
                rim: Some((0.88, 0.18)),
                sheen: Some(Sheen {
                    top: Rgba(25, 38, 45, 0.91),
                    bottom: Rgba(9, 16, 28, 0.84),
                    frost: false,
                }),
            },
        }
    }
}

/// Queries the Windows system accent colour from `HKCU\Software\Microsoft\Windows\DWM\AccentColor`.
/// Returns `None` if the registry value cannot be read or is absent.
pub fn windows_accent_color() -> Option<Rgb> {
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
    use windows::core::w;

    let key = w!(r"Software\Microsoft\Windows\DWM");
    let name = w!("AccentColor");
    let (mut value, mut size) = (0u32, 4u32);
    // SAFETY: reads one DWORD into a local.
    let read = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key,
            name,
            RRF_RT_REG_DWORD,
            None,
            Some((&mut value as *mut u32).cast()),
            Some(&mut size),
        )
    };
    if read.is_ok() {
        // AccentColor is stored as 0xAABBGGRR.
        let r = (value & 0xff) as u8;
        let g = ((value >> 8) & 0xff) as u8;
        let b = ((value >> 16) & 0xff) as u8;
        Some((r, g, b))
    } else {
        None
    }
}

/// Read only at construction or a system notification; never polls or changes Windows settings.
pub fn system_palette(theme: Theme, accent: Option<Rgb>, text_contrast: bool) -> Palette {
    use windows::Win32::{
        Graphics::Gdi::{
            COLOR_BTNFACE, COLOR_GRAYTEXT, COLOR_WINDOW, COLOR_WINDOWTEXT, GetSysColor,
        },
        UI::{
            Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW},
            WindowsAndMessaging::{
                SPI_GETHIGHCONTRAST, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
            },
        },
    };
    let mut contrast = HIGHCONTRASTW {
        cbSize: std::mem::size_of::<HIGHCONTRASTW>() as u32,
        ..Default::default()
    };
    // SAFETY: correctly sized, writable HIGHCONTRASTW. This SPI action only queries system state.
    unsafe {
        let queried = SystemParametersInfoW(
            SPI_GETHIGHCONTRAST,
            contrast.cbSize,
            Some((&mut contrast as *mut HIGHCONTRASTW).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        );
        if let Err(error) = &queried {
            eprintln!("ROQA: high-contrast query failed: {error}");
        }
        // A failed query falls back to the selected theme rather than ending the host.
        if queried.is_ok() && contrast.dwFlags & HCF_HIGHCONTRASTON == HCF_HIGHCONTRASTON {
            let rgb = |color: windows::Win32::Graphics::Gdi::SYS_COLOR_INDEX| {
                let value = GetSysColor(color);
                (value as u8, (value >> 8) as u8, (value >> 16) as u8)
            };
            return Palette::contrast(
                rgb(COLOR_WINDOW),
                rgb(COLOR_WINDOWTEXT),
                rgb(COLOR_BTNFACE),
                rgb(COLOR_GRAYTEXT),
            );
        }
    }
    match accent {
        Some(accent) => theme.palette_with(accent),
        None => theme.palette(),
    }
    .with_text_contrast(text_contrast)
}

impl Palette {
    pub(crate) fn contrast(body: Rgb, ink: Rgb, tile: Rgb, gray: Rgb) -> Self {
        // The button face usually equals the window colour in a high-contrast theme: then use grey text.
        let track = if tile == body { gray } else { tile };
        let opaque = |(r, g, b)| Rgba(r, g, b, 1.0);
        Self {
            body: opaque(body),
            dock_hover: opaque(body),
            ink,
            accent: ink, // high contrast keeps the system colours
            on_ink: body,
            glyph: ink,
            tile: opaque(tile),
            shadow: 0.0,
            rim: None,
            sheen: None,
            high_contrast: Some((track, gray)),
            text: None,
        }
    }
    pub fn ink_on_accent(&self) -> Rgb {
        self.text.as_ref().map_or_else(
            || self.contrasting_ink(self.accent, self.on_ink),
            |text| text.accent,
        )
    }

    /// The one main button: its fill, and the words or glyph on it. Ink, so that the accent only ever means
    /// something is on.
    pub fn main_button(&self) -> (Rgb, Rgb) {
        (self.ink, self.contrasting_ink(self.ink, self.on_ink))
    }

    pub fn accent_text_ink(&self) -> Rgb {
        self.text
            .as_ref()
            .map_or(self.accent, |text| text.accent_text)
    }

    fn contrasting_ink(&self, fill: Rgb, preferred: Rgb) -> Rgb {
        if contrast(preferred, fill) >= 4.5 {
            return preferred;
        }
        [self.ink, self.on_ink, (0, 0, 0), (255, 255, 255)]
            .into_iter()
            .max_by(|&a, &b| contrast(a, fill).total_cmp(&contrast(b, fill)))
            .unwrap_or(preferred)
    }

    /// Every body fill a text or accent colour must read on: the gradient stops, or the one flat fill.
    pub fn fills(&self) -> [Rgba; 3] {
        match self.sheen {
            Some(s) => [s.top, self.body, s.bottom],
            None => [self.body; 3],
        }
    }
    /// Settled secondary text and glyphs use the selected system foreground at full contrast.
    pub fn ink_alpha(&self, alpha: f32) -> f32 {
        if self.high_contrast.is_some() && alpha > 0.0 {
            1.0
        } else if self.is_light() {
            on_light(alpha)
        } else {
            alpha
        }
    }
    /// Dark ink on a pale body.
    fn is_light(&self) -> bool {
        self.ink.0 < 128
    }
    /// A surface's fill at `strength` on the tone ladder. In high contrast it is the body colour, and `outline` shows
    /// where the surface is.
    pub fn fill(&self, strength: f32) -> (Rgb, f32) {
        if self.high_contrast.is_some() {
            (self.on_ink, if strength > 0.0 { 1.0 } else { 0.0 })
        } else {
            (self.ink, self.ink_alpha(strength))
        }
    }
    /// The colour of a dot that says `signal`; high contrast has only its ink.
    pub fn signal(&self, signal: Signal) -> Rgb {
        if self.high_contrast.is_some() {
            return self.ink;
        }
        let (dark, light) = match signal {
            Signal::Water => ((109, 185, 255), (31, 104, 188)),
            Signal::Microphone => ((255, 145, 66), (174, 70, 0)),
            Signal::Camera => ((91, 217, 138), (23, 117, 63)),
            Signal::Alert => ((255, 138, 124), (194, 54, 43)),
        };
        if self.is_light() { light } else { dark }
    }
    /// High contrast only: the outline of a surface, its colour and its width in DIPs.
    pub fn outline(&self, stand: Stand) -> Option<(Rgb, f32)> {
        let (_, gray) = self.high_contrast?;
        match stand {
            Stand::Rest => Some((self.ink, 1.0)),
            Stand::Hover => Some((self.ink, 2.0)),
            Stand::Selected => None,
            Stand::Disabled => Some((gray, 1.0)),
        }
    }
    /// What a surface and its content draw with: this palette, but in high contrast a selected surface swaps body and
    /// ink, and a disabled one has grey content.
    pub fn on(self, stand: Stand) -> Self {
        match (self.high_contrast, stand) {
            (Some((_, gray)), Stand::Selected) => {
                Self::contrast(self.ink, self.on_ink, self.ink, gray)
            }
            (Some((_, gray)), Stand::Disabled) => Self {
                ink: gray,
                accent: gray,
                glyph: gray,
                ..self
            },
            _ => self,
        }
    }
    /// The 1 px edge alpha of a flat body: `base` on dark bodies, firmer on a light one that would merge
    /// with a white page.
    pub fn edge_alpha(&self, base: f32) -> f32 {
        if self.is_light() { base * 2.6 } else { base }
    }
    /// A fill: the accent, or when `dim` (muted) the system grey-text colour in high contrast, where the
    /// accent is ink anyway.
    pub fn accent_dim(&self, dim: bool, alpha: f32) -> (Rgb, f32) {
        let (color, alpha) = self.ink_dim(dim, alpha);
        (
            if color == self.ink {
                self.accent
            } else {
                color
            },
            alpha,
        )
    }
    /// A bar track: the system track colour in high contrast (never the fill's ink), else faint ink.
    pub fn track(&self, alpha: f32) -> (Rgb, f32) {
        match self.high_contrast {
            Some((track, _)) => (track, self.ink_alpha(alpha)),
            None => (self.ink, alpha),
        }
    }
    /// High contrast with no distinct track colour: bars draw a 1 px ink outline, not a grey fill.
    pub fn track_outline(&self) -> bool {
        matches!(self.high_contrast, Some((track, gray)) if track == gray)
    }
    /// Ink, or when `dim` (disabled, muted, missing) the system grey-text colour in high contrast.
    pub fn ink_dim(&self, dim: bool, alpha: f32) -> (Rgb, f32) {
        match self.high_contrast {
            Some((_, gray)) if dim => (gray, self.ink_alpha(alpha)),
            _ => (self.ink, self.ink_alpha(alpha)),
        }
    }

    /// A slider's level: the accent's opacity over a track of ink, and the track's own. Until `label` passes the text
    /// limit over the level the track gets fainter first, which sets the level off more, and only then the accent.
    pub fn level(&self, wash: f32, track: f32, label: (Rgb, f32)) -> (f32, f32) {
        // Classic with its own accent is a fixed look: white on its level stays at 4.2.
        let fixed = self.body == Rgba(0, 0, 0, 1.0) && self.accent == LAMP;
        if self.text.is_none() || fixed {
            return (self.ink_alpha(wash), track);
        }
        let bodies = self.text_fills(TextSurface::Body);
        let reads = |&(wash, track): &(f32, f32)| {
            bodies.iter().all(|&body| {
                let level = over(self.accent, wash, over(self.ink, track, body));
                contrast(over(label.0, label.1, level), level) >= 4.65 // room for how text is drawn
            })
        };
        let down = |from: f32, to: u8| {
            (to..=(from * 100.0).round() as u8)
                .rev()
                .map(|step| f32::from(step) / 100.0)
        };
        let wash = self.ink_alpha(wash);
        // The glass sliders' track, the faintest there is.
        let tracks = down(track, 8).map(|track| (wash, track));
        let washes = down(wash, 0).map(|wash| (wash, 0.08));
        tracks.chain(washes).find(reads).unwrap_or((0.0, 0.08))
    }

    /// The dock bar fill for a hover progress of `inside` (0 at rest, 1 with the pointer in).
    pub fn dock_fill(&self, inside: f32) -> Rgba {
        let (a, b) = (self.body, self.dock_hover);
        let mix = |from: u8, to: u8| {
            (f32::from(from) + (f32::from(to) - f32::from(from)) * inside).round() as u8
        };
        Rgba(
            mix(a.0, b.0),
            mix(a.1, b.1),
            mix(a.2, b.2),
            a.3 + (b.3 - a.3) * inside,
        )
    }
}

/// Text-bearing material roles. Translucent roles include both extreme backdrops and the brightest refracted pixels.
#[derive(Clone, Copy)]
pub enum TextSurface {
    Body,
    Raised,
    Hover,
    Selected,
    Tile,
    Dock,
    AccentWash,
    Quick,
    Stacked,
    Primary,
}
#[derive(Clone, Copy, Debug, PartialEq)]
struct TextRole {
    ink: Rgb,
    text: f32,
    icon: f32,
    icon_color: Rgb,
    backing: Option<Rgb>,
}
#[derive(Clone, Copy, Debug, PartialEq)]
struct TextPalette {
    roles: [TextRole; 10],
    accent: Rgb,
    accent_text: Rgb,
}

impl Palette {
    pub fn with_text_contrast(mut self, enabled: bool) -> Self {
        self.text = None;
        if !enabled || self.high_contrast.is_some() {
            return self;
        }
        let roles = [
            TextSurface::Body,
            TextSurface::Raised,
            TextSurface::Hover,
            TextSurface::Selected,
            TextSurface::Tile,
            TextSurface::Dock,
            TextSurface::AccentWash,
            TextSurface::Quick,
            TextSurface::Stacked,
            TextSurface::Primary,
        ]
        .map(|surface| {
            let fills = self.text_fills(surface);
            let icon_color = [
                self.ink,
                self.on_ink,
                (20, 22, 26),
                (255, 255, 255),
                (0, 0, 0),
            ]
            .into_iter()
            .find(|&ink| fills.iter().all(|&fill| contrast(ink, fill) >= 3.0))
            .unwrap_or(self.ink);
            let icon = opacity_for(icon_color, &fills, 3.0);
            let backing = (!readable_on(self.ink, &fills)
                && ![(20, 22, 26), (255, 255, 255), (0, 0, 0)]
                    .into_iter()
                    .any(|ink| readable_on(ink, &fills)))
            .then_some((20, 22, 26));
            let fills = backing.map_or(fills, |fill| [fill; 6]);
            let ink = readable_ink(
                if matches!(surface, TextSurface::Primary) {
                    self.on_ink
                } else {
                    self.ink
                },
                &fills,
            );
            TextRole {
                ink,
                text: opacity_for(ink, &fills, 4.5),
                icon,
                icon_color,
                backing,
            }
        });
        let accent = readable_ink(self.on_ink, &[self.accent]);
        let accent_text = readable_ink(self.accent, &self.text_fills(TextSurface::Body));
        self.text = Some(TextPalette {
            roles,
            accent,
            accent_text,
        });
        self
    }
    pub fn improves_text(&self) -> bool {
        self.text.is_some()
    }
    fn text_fills(&self, surface: TextSurface) -> [Rgb; 6] {
        let mut fills = [(0, 0, 0); 6];
        let tone = |strength, under| {
            let (color, alpha) = self.fill(strength);
            over(color, alpha, under)
        };
        for (index, Rgba(r, g, b, alpha)) in self.fills().into_iter().enumerate() {
            for (side, backdrop) in [(0, 0, 0), (255, 255, 255)].into_iter().enumerate() {
                let mut body = over((r, g, b), alpha, backdrop);
                if self.sheen.is_some() {
                    // The shadow follows the foreground's alpha, beneath the control fills.
                    body = if side == 0 {
                        (0, 0, 0)
                    } else {
                        over(
                            (0, 0, 0),
                            GLASS_SHADOW,
                            (GLASS_PEAK, GLASS_PEAK, GLASS_PEAK),
                        )
                    };
                }
                fills[index * 2 + side] = match surface {
                    TextSurface::Body => body,
                    TextSurface::Raised => tone(RAISED, body),
                    TextSurface::Hover => tone(HOVER, body),
                    TextSurface::Selected => tone(SELECTED, body),
                    TextSurface::AccentWash => over(self.accent, ACCENT_WASH, body),
                    TextSurface::Quick if self.sheen.is_some() => over(self.ink, 0.26, body),
                    TextSurface::Quick => over(self.ink, self.ink_alpha(0.35), body),
                    TextSurface::Stacked => tone(SELECTED, tone(RAISED, body)),
                    TextSurface::Primary => match index {
                        0 => self.ink,
                        1 => over(self.on_ink, HOVER, self.ink),
                        _ => over(self.ink, 0.92, backdrop),
                    },
                    TextSurface::Tile => {
                        over((self.tile.0, self.tile.1, self.tile.2), self.tile.3, body)
                    }
                    // Liquid's hover brightens its reflection instead of changing the flat fill.
                    TextSurface::Dock if self.sheen.is_some() => over(self.accent, 0.18, body),
                    TextSurface::Dock => over(
                        self.accent,
                        0.18,
                        over(
                            (self.dock_hover.0, self.dock_hover.1, self.dock_hover.2),
                            self.dock_hover.3,
                            backdrop,
                        ),
                    ),
                };
            }
        }
        fills
    }
    pub fn text_backing(&self, surface: TextSurface, disabled: bool) -> Option<Rgb> {
        self.text
            .as_ref()
            .filter(|_| !disabled)
            .and_then(|text| text.roles[surface as usize].backing)
    }
    /// Correct only settled text opacity; preserve disabled roles and multiply animation fades afterwards.
    pub fn text_ink(
        &self,
        alpha: f32,
        fade: f32,
        surface: TextSurface,
        disabled: bool,
    ) -> (Rgb, f32) {
        if matches!(surface, TextSurface::Primary) && self.text.is_none() {
            return (self.main_button().1, self.ink_alpha(alpha) * fade);
        }
        if disabled || self.text.is_none() {
            let (ink, alpha) = self.ink_dim(disabled, alpha);
            return (ink, alpha * fade);
        }
        let Some(text) = self.text.as_ref() else {
            return (self.ink, alpha * fade);
        };
        let role = text.roles[surface as usize];
        (role.ink, self.ink_alpha(alpha).max(role.text) * fade)
    }
    pub fn icon_ink(
        &self,
        alpha: f32,
        fade: f32,
        surface: TextSurface,
        disabled: bool,
    ) -> (Rgb, f32) {
        if let Some(text) = self.text.as_ref().filter(|_| !disabled) {
            let role = text.roles[surface as usize];
            (role.icon_color, self.ink_alpha(alpha).max(role.icon) * fade)
        } else {
            let (ink, alpha) = self.ink_dim(disabled, alpha);
            (ink, alpha * fade)
        }
    }
}

/// Shared with the opaque native Settings surfaces. Authored foregrounds that pass stay byte-for-byte.
pub fn readable_text(ink: Rgb, alpha: f32, fills: &[Rgb]) -> Rgb {
    if fills
        .iter()
        .all(|&fill| contrast(over(ink, alpha, fill), fill) >= 4.5)
    {
        return over(ink, alpha, fills[0]);
    }
    let ink = readable_ink(ink, fills);
    over(ink, alpha.max(opacity_for(ink, fills, 4.5)), fills[0])
}
fn readable_on(ink: Rgb, fills: &[Rgb]) -> bool {
    fills.iter().all(|&fill| contrast(ink, fill) >= 4.5)
}
fn readable_ink(preferred: Rgb, fills: &[Rgb]) -> Rgb {
    [preferred, (20, 22, 26), (255, 255, 255), (0, 0, 0)]
        .into_iter()
        .find(|&ink| fills.iter().all(|&fill| contrast(ink, fill) >= 4.5))
        .unwrap_or(preferred)
}
fn opacity_for(ink: Rgb, fills: &[Rgb], target: f32) -> f32 {
    let passes = |alpha| {
        fills
            .iter()
            .all(|&fill| contrast(over(ink, alpha, fill), fill) >= target)
    };
    let (mut low, mut high) = (0u16, 255u16);
    while low < high {
        let mid = (low + high) / 2;
        if passes(f32::from(mid) / 255.0) {
            high = mid;
        } else {
            low = mid + 1;
        }
    }
    f32::from(high) / 255.0
}

/// `accent` a fifth darker, for text and washes on the Light theme's pale body.
fn deepen((r, g, b): Rgb) -> Rgb {
    let dark = |c: u8| (f32::from(c) * 0.8).round() as u8;
    (dark(r), dark(g), dark(b))
}

/// WCAG 1.4.11 non-text contrast, for the accent against the body.
const ACCENT_CONTRAST: f32 = 3.0;

fn luminance((r, g, b): Rgb) -> f32 {
    let channel = |c: f32| {
        let c = c / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(r as f32) + 0.7152 * channel(g as f32) + 0.0722 * channel(b as f32)
}

/// `top` at `alpha` over `bottom`.
fn over(top: Rgb, alpha: f32, bottom: Rgb) -> Rgb {
    let mix = |t: u8, b: u8| (f32::from(t) * alpha + f32::from(b) * (1.0 - alpha)).round() as u8;
    (
        mix(top.0, bottom.0),
        mix(top.1, bottom.1),
        mix(top.2, bottom.2),
    )
}

pub fn contrast(a: Rgb, b: Rgb) -> f32 {
    let (x, y) = (luminance(a), luminance(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn liquid_glass_labels_read_directly_on_their_controls() {
        let p = Theme::Liquid.palette().with_text_contrast(true);
        for surface in [
            TextSurface::Quick,
            TextSurface::Hover,
            TextSurface::Body,
            TextSurface::Stacked,
            TextSurface::Dock,
        ] {
            assert_eq!(p.text_backing(surface, false), None);
            let (ink, alpha) = p.text_ink(SECONDARY, 1.0, surface, false);
            for fill in p.text_fills(surface) {
                assert!(contrast(over(ink, alpha, fill), fill) >= 4.5);
            }
        }
        assert_eq!(p.text_backing(TextSurface::Stacked, true), None);
        assert_eq!(
            p.with_text_contrast(false)
                .text_backing(TextSurface::Stacked, false),
            None
        );
        let authored = Theme::Classic.palette();
        assert_eq!(
            authored.text_ink(1.0, 1.0, TextSurface::Primary, false).0,
            authored.main_button().1
        );
    }
    #[test]
    fn cached_text_and_icons_read_on_every_actual_composite() {
        for theme in Theme::ALL {
            for accent in [
                None,
                Some((0, 0, 0)),
                Some((255, 255, 255)),
                Some((255, 0, 0)),
                Some((0, 255, 0)),
            ] {
                let authored = accent.map_or_else(|| theme.palette(), |a| theme.palette_with(a));
                let p = authored.with_text_contrast(true);
                for surface in [
                    TextSurface::Body,
                    TextSurface::Raised,
                    TextSurface::Hover,
                    TextSurface::Selected,
                    TextSurface::Tile,
                    TextSurface::Dock,
                    TextSurface::AccentWash,
                    TextSurface::Quick,
                    TextSurface::Stacked,
                    TextSurface::Primary,
                ] {
                    for alpha in [TERTIARY, SECONDARY, STRONG, 1.0] {
                        let (ink, corrected) = p.text_ink(alpha, 1.0, surface, false);
                        for fill in p
                            .text_backing(surface, false)
                            .map_or_else(|| p.text_fills(surface), |fill| [fill; 6])
                        {
                            assert!(
                                contrast(over(ink, corrected, fill), fill) >= 4.5,
                                "{theme:?} {alpha} {fill:?}"
                            );
                        }
                        let (ink, corrected) = p.icon_ink(alpha, 1.0, surface, false);
                        for fill in p.text_fills(surface) {
                            assert!(contrast(over(ink, corrected, fill), fill) >= 3.0);
                        }
                        assert_eq!(
                            p.text_ink(alpha, 0.4, surface, false).1,
                            p.text_ink(alpha, 1.0, surface, false).1 * 0.4
                        );
                    }
                }
                assert!(contrast(p.ink_on_accent(), p.accent) >= 4.5);
                for fill in p.text_fills(TextSurface::Body) {
                    assert!(contrast(p.accent_text_ink(), fill) >= 4.5);
                }
                assert_eq!(p.accent, authored.accent);
            }
        }
    }
    #[test]
    fn correction_preserves_passing_authored_ink_disabled_roles_and_high_contrast() {
        for theme in Theme::ALL {
            let authored = theme.palette();
            let p = authored.with_text_contrast(true);
            assert_eq!(p.text_ink(DISABLED, 0.5, TextSurface::Body, true), {
                let (ink, alpha) = authored.ink_dim(true, DISABLED);
                (ink, alpha * 0.5)
            });
            assert_eq!(p.with_text_contrast(false), authored);
            assert_eq!(
                p.text_ink(1.0, 1.0, TextSurface::Body, false),
                (authored.ink, 1.0)
            );
        }
        let hc = Palette::contrast((1, 2, 3), (250, 251, 252), (12, 13, 14), (100, 101, 102));
        assert_eq!(hc.with_text_contrast(true), hc);
        assert_eq!(hc.with_text_contrast(false), hc);
    }
    #[test]
    fn correction_rechecks_rounded_channels_and_uses_neutral_for_unreadable_full_ink() {
        let fill = (128, 128, 128);
        let p = readable_text(fill, TERTIARY, &[fill]);
        assert!(contrast(p, fill) >= 4.5);
        for level in 0..=255u8 {
            let fill = (level, level, level);
            let ink = readable_ink((128, 128, 128), &[fill]);
            let alpha = opacity_for(ink, &[fill], 4.5);
            assert!(contrast(over(ink, alpha, fill), fill) >= 4.5);
            if alpha > 0.0 {
                assert!(contrast(over(ink, (alpha - 1.0 / 255.0).max(0.0), fill), fill) < 4.5);
            }
        }
    }

    #[test]
    fn selected_tab_and_current_date_read_on_their_actual_fills() {
        let themes = Theme::ALL;
        let palettes = themes
            .into_iter()
            .flat_map(|theme| {
                [
                    theme.palette(),
                    theme.palette_with((0, 120, 212)),
                    theme.palette_with((240, 160, 50)),
                ]
            })
            .chain([
                Palette::contrast((0, 0, 0), (255, 255, 0), (0, 0, 0), (128, 128, 128)),
                Palette::contrast((255, 255, 255), (0, 0, 0), (255, 255, 255), (128, 128, 128)),
            ]);
        for palette in palettes {
            assert!(contrast(palette.ink_on_accent(), palette.accent) >= 4.5);
        }
    }

    #[test]
    fn every_theme_reads_its_secondary_ink_and_its_accent_on_the_body() {
        for theme in Theme::ALL {
            let palette = theme.palette();
            let Rgba(r, g, b, alpha) = palette.body;
            // Glass bodies are translucent: judge them over the worse of a white and a black backdrop.
            for backdrop in [(255, 255, 255), (0, 0, 0)] {
                let body = over((r, g, b), alpha, backdrop);
                // Secondary text needs 4.5:1, tertiary 3:1. The accent is only ever a mark (3:1), never text.
                let tiers = [(STRONG, 7.0), (SECONDARY, 4.5), (TERTIARY, 3.0)];
                for (tier, need) in tiers {
                    let faint = over(palette.ink, palette.ink_alpha(tier), body);
                    assert!(
                        contrast(faint, body) >= need,
                        "{theme:?} ink {tier} on {backdrop:?}"
                    );
                }
                let glass = matches!(theme, Theme::Frosted | Theme::Liquid);
                if !glass {
                    assert!(contrast(palette.accent, body) >= 4.5, "{theme:?} accent");
                }
                // A mark on the body and on the three surfaces it can sit on. Glass is judged over black: over
                // white no mark can hold on it.
                if glass && backdrop != (0, 0, 0) {
                    continue;
                }
                let signals = [
                    Signal::Water,
                    Signal::Microphone,
                    Signal::Camera,
                    Signal::Alert,
                ];
                for mark in [palette.accent]
                    .into_iter()
                    .chain(signals.map(|s| palette.signal(s)))
                {
                    for tone in [0.0, RAISED, HOVER, SELECTED] {
                        let (color, alpha) = palette.fill(tone);
                        let under = over(color, alpha, body);
                        assert!(contrast(mark, under) >= 3.0, "{theme:?} {mark:?} on {tone}");
                    }
                }
            }
        }
    }
    #[test]
    fn a_dot_has_its_own_colour_everywhere_but_in_high_contrast() {
        let high = Palette::contrast((0, 0, 0), (255, 255, 0), (0, 0, 0), (128, 128, 128));
        let (classic, light) = (Theme::Classic.palette(), Theme::Light.palette());
        for signal in [
            Signal::Water,
            Signal::Microphone,
            Signal::Camera,
            Signal::Alert,
        ] {
            assert_ne!(classic.signal(signal), light.signal(signal), "{signal:?}");
            assert_eq!(high.signal(signal), high.ink, "{signal:?}");
        }
    }

    #[test]
    fn high_contrast_is_opaque_and_uses_only_supplied_system_colours() {
        let palette = Palette::contrast((1, 2, 3), (250, 251, 252), (4, 5, 6), (7, 8, 9));
        assert_eq!(palette.body, Rgba(1, 2, 3, 1.0));
        assert_eq!(palette.ink, (250, 251, 252));
        assert_eq!(palette.on_ink, (1, 2, 3));
        assert_eq!(palette.ink_alpha(0.6), 1.0);
        assert_eq!(palette.ink_alpha(0.0), 0.0);
        assert_eq!((palette.shadow, palette.rim), (0.0, None));
    }
    /// Two pairs from the high-contrast themes Windows ships, a dark and a light one.
    #[test]
    fn high_contrast_tells_the_four_control_states_apart() {
        for p in [
            Palette::contrast((0, 0, 0), (255, 255, 255), (0, 0, 0), (166, 166, 166)),
            Palette::contrast(
                (255, 250, 239),
                (61, 61, 61),
                (255, 250, 239),
                (103, 103, 103),
            ),
        ] {
            let states =
                [Stand::Rest, Stand::Hover, Stand::Selected, Stand::Disabled].map(|stand| {
                    let on = p.on(stand);
                    let (fill, alpha) = on.fill(RAISED);
                    assert_eq!(alpha, 1.0);
                    let text = on.text_ink(SECONDARY, 1.0, TextSurface::Raised, false);
                    assert!(contrast(text.0, fill) >= 4.5, "{stand:?}");
                    assert_eq!(text.1, 1.0);
                    (fill, p.outline(stand), text.0)
                });
            for (index, state) in states.iter().enumerate() {
                assert!(!states[..index].contains(state), "{index} repeats a state");
            }
            // A selected surface shows by its fill, the others by their outline.
            assert_ne!(states[2].0, states[0].0);
            assert_eq!(p.fill(0.0).1, 0.0, "nothing drawn stays nothing");
        }
        assert_eq!(Theme::Light.palette().outline(Stand::Rest), None);
        let light = Theme::Light.palette();
        assert_eq!(light.on(Stand::Selected), light);
    }
    #[test]
    fn light_has_its_own_ladder_and_dark_fills_stay_faint_ink() {
        let light = Theme::Light.palette();
        let on_body = |strength| {
            let (color, alpha) = light.fill(strength);
            over(color, alpha, (light.body.0, light.body.1, light.body.2))
        };
        // The Paper tones of `design/two-dots`: ink at 7, 12 and 16 in a hundred.
        assert_eq!(on_body(RAISED), (221, 223, 227));
        assert_eq!(on_body(HOVER), (210, 212, 216));
        assert_eq!(on_body(SELECTED), (201, 203, 207));
        for step in LIGHT_LADDER.windows(2) {
            assert!(step[0].0 < step[1].0 && step[0].1 < step[1].1, "{step:?}");
        }
        for theme in Theme::ALL
            .into_iter()
            .filter(|&theme| theme != Theme::Light)
        {
            let p = theme.palette();
            for tone in [RAISED, HOVER, SELECTED] {
                assert_eq!(p.fill(tone), (p.ink, tone), "{theme:?}");
            }
        }
    }
    #[test]
    fn light_lifts_faint_ink_and_edge_while_dark_themes_keep_them() {
        let (light, classic) = (Theme::Light.palette(), Theme::Classic.palette());
        for (dark, pale) in LIGHT_LADDER {
            assert!((light.ink_alpha(dark) - pale).abs() < 1e-6, "{dark}");
        }
        assert!(light.ink_alpha(0.55) > 0.56 && light.ink_alpha(0.55) < 0.72);
        assert_eq!((light.ink_alpha(0.0), light.ink_alpha(1.0)), (0.0, 1.0));
        assert_eq!(classic.ink_alpha(0.55), 0.55);
        assert!(light.edge_alpha(0.10) > 0.2 && classic.edge_alpha(0.10) == 0.10);
    }
    #[test]
    fn high_contrast_keeps_track_and_disabled_distinct_from_ink() {
        let p = Palette::contrast((1, 2, 3), (250, 251, 252), (4, 5, 6), (7, 8, 9));
        assert_eq!(p.track(LINE), ((4, 5, 6), 1.0));
        assert_ne!(p.track(0.4).0, p.ink);
        assert_eq!(p.ink_dim(true, 0.3), ((7, 8, 9), 1.0));
        assert_eq!(p.ink_dim(false, 0.3), (p.ink, 1.0));
        // A face colour equal to the window would hide the track: grey text is used instead.
        let same = Palette::contrast((1, 2, 3), (250, 251, 252), (1, 2, 3), (7, 8, 9));
        assert_eq!(same.track(0.4).0, (7, 8, 9));
        // ...and the track is then an outline, so it is not the dim (grey) fill; tiles never use ink.
        assert!(same.track_outline() && !p.track_outline());
        assert_ne!(same.track(0.4).0, same.ink);
        assert_ne!(p.track(0.12).0, p.glyph);
        // Other themes keep the alpha look.
        let classic = Theme::Classic.palette();
        assert_eq!(
            (classic.track(0.4), classic.ink_dim(true, 0.3)),
            ((classic.ink, 0.4), (classic.ink, 0.3))
        );
    }
    #[test]
    fn classic_is_the_legacy_look() {
        let p = Theme::Classic.palette();
        assert_eq!(Theme::default(), Theme::Classic);
        assert_eq!(
            (p.body, p.ink, p.on_ink),
            (Rgba(0, 0, 0, 1.0), (255, 255, 255), (0, 0, 0))
        );
        assert_eq!(p.dock_fill(0.0), Rgba(0, 0, 0, 1.0));
        assert_eq!(p.dock_fill(1.0), Rgba(20, 20, 22, 1.0));
        assert_eq!(
            (p.glyph, p.tile, p.shadow, p.rim),
            ((220, 225, 232), Rgba(58, 58, 64, 1.0), 0.9, None)
        );
    }

    #[test]
    fn keys_round_trip_and_unknown_names_are_refused() {
        assert_eq!(Theme::from_key("glass"), Some(Theme::Frosted));
        assert_eq!(Theme::Frosted.key(), "frosted-tint");
        assert_eq!(Theme::Frosted.label(), "Vellum");
        for theme in Theme::ALL {
            assert_eq!(Theme::from_key(theme.key()), Some(theme));
            assert!(!theme.label().is_empty());
        }
        let mut keys: Vec<_> = Theme::ALL.iter().map(|t| t.key()).collect();
        keys.sort();
        keys.dedup();
        assert_eq!(keys.len(), Theme::ALL.len());
        for bad in ["", "Classic", "dark", "glass "] {
            assert_eq!(Theme::from_key(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn text_stays_readable_over_the_worst_backdrop_in_every_theme() {
        for theme in Theme::ALL {
            let p = theme.palette();
            // A translucent body is judged over white and over black; an opaque one is the same either way.
            for (Rgba(r, g, b, alpha), backdrop) in p
                .fills()
                .into_iter()
                .flat_map(|fill| [(fill, (255, 255, 255)), (fill, (0, 0, 0))])
            {
                let body = over((r, g, b), alpha, backdrop);
                let primary = contrast(p.ink, body);
                let dim = contrast(over(p.ink, 0.60, body), body);
                assert!(
                    primary >= 7.0,
                    "{theme:?} primary {primary} over {backdrop:?}"
                );
                assert!(dim >= 4.0, "{theme:?} 60% text {dim} over {backdrop:?}");
                // The glyph on an ink circle must read too.
                assert!(contrast(p.on_ink, p.ink) >= 7.0, "{theme:?} on_ink");
            }
        }
    }

    #[test]
    fn lamp_is_the_one_accent_and_a_system_accent_replaces_it_only_where_it_reads() {
        let blue = (0, 120, 215);
        for theme in Theme::ALL {
            let want = if theme == Theme::Light {
                LAMP_LIGHT
            } else {
                LAMP
            };
            assert_eq!(theme.palette().accent, want, "{theme:?}");
        }
        // Light deepens a chosen accent; a bright one that cannot read on it falls back to Lamp's deep form.
        assert_eq!(Theme::Light.palette_with(blue).accent, (0, 96, 172));
        assert_eq!(Theme::Light.palette_with((255, 196, 0)).accent, LAMP_LIGHT);
        // High contrast keeps the system colours.
        let high = Palette::contrast((1, 2, 3), (250, 251, 252), (4, 5, 6), (7, 8, 9));
        assert_eq!(high.accent, high.ink);
        assert_eq!(high.accent_dim(true, 0.3), ((7, 8, 9), 1.0));
        assert_eq!(high.accent_dim(false, 0.3), (high.ink, 1.0));
        // A bright system accent shows on the dark bodies; a dark one falls back to Lamp.
        let bright = (255, 196, 0);
        assert_eq!(Theme::Classic.palette_with(bright).accent, bright);
        assert_eq!(Theme::Midnight.palette_with(bright).accent, bright);
        for dark in [(0, 0, 0), (10, 10, 30)] {
            assert_eq!(Theme::Classic.palette_with(dark).accent, LAMP);
            assert_eq!(Theme::Midnight.palette_with(dark).accent, LAMP);
        }
        // Lamp and any chosen accent read over the worst backdrop.
        for theme in Theme::ALL {
            let p = theme.palette();
            for accent in [
                blue,
                bright,
                (0, 0, 0),
                (255, 255, 255),
                (128, 128, 128),
                (200, 30, 30),
            ] {
                let chosen = theme.palette_with(accent).accent;
                for (Rgba(r, g, b, alpha), backdrop) in p
                    .fills()
                    .into_iter()
                    .flat_map(|fill| [(fill, (255, 255, 255)), (fill, (0, 0, 0))])
                {
                    let body = over((r, g, b), alpha, backdrop);
                    assert!(
                        contrast(chosen, body) >= ACCENT_CONTRAST,
                        "{theme:?} {chosen:?}"
                    );
                }
            }
        }
        let classic = Theme::Classic.palette_with(bright);
        assert_eq!(classic.accent_dim(false, 0.5), (bright, 0.5));
    }

    #[test]
    fn only_glass_is_translucent_and_has_a_rim() {
        for theme in Theme::ALL {
            let p = theme.palette();
            let glass = matches!(theme, Theme::Frosted | Theme::Liquid);
            assert_eq!(p.body.3 < 1.0, glass, "{theme:?}");
            assert_eq!(p.rim.is_some(), glass, "{theme:?}");
            assert!(
                (0.0..=1.0).contains(&p.shadow) && (glass == (p.shadow == 0.0)),
                "{theme:?}"
            );
            if let Some((top, bottom)) = p.rim {
                assert!(top > bottom && bottom > 0.0 && top <= 1.0);
            }
        }
    }

    #[test]
    fn glare_helps_only_over_bright_glass_and_never_touches_surfaces() {
        let glass = |bright: usize, [r, g, b]: [u8; 3]| -> Vec<u8> {
            (0..5200)
                .flat_map(|i| {
                    if i < bright {
                        [b, g, r, 255]
                    } else {
                        [14, 14, 14, 255]
                    }
                })
                .collect()
        };
        assert_eq!(glass_glare(&[]), 0.0);
        assert_eq!(glass_glare(&glass(0, [0; 3])), 0.0, "dark");
        assert_eq!(glass_glare(&glass(5200, [14, 14, 210])), 0.0, "vivid blue");
        assert_eq!(glass_glare(&glass(260, [210; 3])), 0.0, "a bright speck");
        assert_eq!(glass_glare(&glass(2000, [210; 3])), 1.0, "a bright part");
        assert_eq!(glare_shadow(0.0), GLASS_SHADOW);
        for alpha in [0.0, RAISED, HOVER, SELECTED, 0.26, TERTIARY, SECONDARY, 1.0] {
            assert_eq!(glare_ink(alpha, 0.0), alpha);
            let firm = glare_ink(alpha, 1.0);
            let same = alpha <= 0.26 || alpha == 1.0;
            assert!(if same {
                firm == alpha
            } else {
                firm > alpha && firm < 1.0
            });
        }
    }

    #[test]
    fn liquid_glass_keeps_text_readable_at_peak_reflection() {
        assert_eq!(Theme::from_key("liquid-glass"), Some(Theme::Liquid));
        assert_eq!(Theme::Liquid.label(), "Water");
        assert_ne!(Theme::Liquid.palette(), Theme::Frosted.palette());
        assert!(Theme::Frosted.palette().sheen.is_some_and(|s| s.frost));
        let p = Theme::Liquid.palette();
        let sheen = p.sheen.expect("liquid glass has a sheen");
        let (top, bottom) = (sheen.top, sheen.bottom);
        assert!(top.3 < 1.0 && bottom.3 < 1.0);
        for Rgba(r, g, b, a) in p.fills() {
            let (r, g, b) = over((r, g, b), a, (255, 255, 255));
            assert!(r.max(g).max(b) <= GLASS_PEAK);
        }
        // Flat themes list one fill, glass lists the three stops.
        assert_eq!(Theme::Classic.palette().fills(), [Rgba(0, 0, 0, 1.0); 3]);
        assert_eq!(p.fills(), [top, p.body, bottom]);
    }

    #[test]
    fn the_dock_fill_blends_between_rest_and_hover() {
        for theme in Theme::ALL {
            let p = theme.palette();
            assert_eq!(p.dock_fill(0.0), p.body);
            assert_eq!(p.dock_fill(1.0), p.dock_hover);
            let mid = p.dock_fill(0.5);
            assert!(mid.3 >= p.body.3.min(p.dock_hover.3) && mid.3 <= p.body.3.max(p.dock_hover.3));
        }
        let light = Theme::Light.palette().dock_fill(0.5);
        assert_eq!((light.0, light.1, light.2), (231, 234, 238));
    }

    #[test]
    fn system_palette_with_none_accent_keeps_theme_default() {
        let default_classic = system_palette(Theme::Classic, None, false);
        assert_eq!(default_classic.accent, Theme::Classic.palette().accent);

        let default_light = system_palette(Theme::Light, None, false);
        assert_eq!(default_light.accent, Theme::Light.palette().accent);

        let custom_accent = (0, 120, 215);
        let tinted_classic = system_palette(Theme::Classic, Some(custom_accent), false);
        assert_eq!(tinted_classic.accent, custom_accent);
        assert_eq!(Theme::Classic.palette().accent, LAMP);
    }
}
