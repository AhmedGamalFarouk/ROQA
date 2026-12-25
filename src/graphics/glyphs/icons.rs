//! The drawings of the icon set (`design/two-dots`): a 24-unit grid, round ends. A thing that can be on carries one
//! dot, which lights up when it is; an action carries none.

use super::Glyph;

/// A dot on the grid: its centre, width and height.
pub(super) type Dot = (f32, f32, f32, f32);

const fn round(x: f32, y: f32, size: f32) -> Option<Dot> {
    Some((x, y, size, size))
}

impl Glyph {
    /// The line of the drawing (SVG syntax: M L H V A C S Z, absolute or relative; arcs are circular).
    pub(super) fn path(self) -> &'static str {
        match self {
            // The notch pages.
            Glyph::Clock => "M12 3A9 9 0 1 0 12 21A9 9 0 1 0 12 3ZM12 12V7.2",
            Glyph::Music => "M12.4 16.6V3.6C12.8 7.4 18.4 7.6 18.4 12.2",
            Glyph::PartlyCloudy => {
                "M9 20H17A4 4 0 0 0 17.4 12A5.8 5.8 0 0 0 6.4 13.2A3.5 3.5 0 0 0 7.4 20Z"
            }
            Glyph::Prayer => "M5 21V11.4C5 7.4 8.6 6 12 2.8C15.4 6 19 7.4 19 11.4V21M2.8 21H21.2",
            Glyph::Timer => "M12 6.4A7.4 7.4 0 1 0 12 21.2A7.4 7.4 0 1 0 12 6.4ZM12 13.8L14.8 11",
            Glyph::Shelf => {
                "M3 13.6V16.4A4 4 0 0 0 7 20.4H17A4 4 0 0 0 21 16.4V13.6H16.6C15.8 15.6 14.2 16.4 12 16.4C9.8 16.4 8.2 15.6 7.4 13.6Z"
            }
            Glyph::Widgets | Glyph::Calendar => {
                "M7.4 4.6H16.6A4 4 0 0 1 20.6 8.6V16.6A4 4 0 0 1 16.6 20.6H7.4A4 4 0 0 1 3.4 16.6V8.6A4 4 0 0 1 7.4 4.6ZM8 2.8V5.6M16 2.8V5.6"
            }
            Glyph::Dhikr => "M12 20.4V22",
            // Things ROQA shows or switches.
            Glyph::Focus => "M12 3A9 9 0 1 0 12 21A9 9 0 1 0 12 3Z",
            Glyph::Bell => {
                "M4.6 17C6 15.6 6.4 13.6 6.4 10A5.6 5.6 0 0 1 17.6 10C17.6 13.6 18 15.6 19.4 17Z"
            }
            Glyph::Glass => {
                "M5.4 3.6H18.6L17.2 18A2.8 2.8 0 0 1 14.4 20.6H9.6A2.8 2.8 0 0 1 6.8 18Z"
            }
            Glyph::MoonTheme => "M20 14.8A8.6 8.6 0 1 1 9.8 3.8A7 7 0 0 0 20 14.8Z",
            Glyph::WiFi => "M3 9.6A13 13 0 0 1 21 9.6M6.4 13.4A8 8 0 0 1 17.6 13.4",
            Glyph::Bluetooth => "M6.4 7.6L15.6 16L11.2 20V4L15.6 8L6.4 16.4",
            Glyph::Airplane => "M12 6.4V19M3.6 14.4L12 9.6L20.4 14.4M8.4 21L12 18.6L15.6 21",
            Glyph::Hotspot => {
                "M7.6 16.4A6.2 6.2 0 0 1 7.6 7.6M16.4 7.6A6.2 6.2 0 0 1 16.4 16.4M4.6 19.4A10.4 10.4 0 0 1 4.6 4.6M19.4 4.6A10.4 10.4 0 0 1 19.4 19.4"
            }
            Glyph::Awake => {
                "M2.6 12C5 7.6 8.2 5.6 12 5.6C15.8 5.6 19 7.6 21.4 12C19 16.4 15.8 18.4 12 18.4C8.2 18.4 5 16.4 2.6 12Z"
            }
            Glyph::Theme => {
                "M12 2.8C12.6 5.4 19 9.6 19 14.8A7 7 0 0 1 5 14.8C5 9.6 11.4 5.4 12 2.8Z"
            }
            Glyph::Battery => {
                "M6 7.4H16A3.4 3.4 0 0 1 19.4 10.8V13.2A3.4 3.4 0 0 1 16 16.6H6A3.4 3.4 0 0 1 2.6 13.2V10.8A3.4 3.4 0 0 1 6 7.4ZM22 10.8V13.2"
            }
            Glyph::Sliders => {
                "M7 4.2H17A3.4 3.4 0 0 1 17 11H7A3.4 3.4 0 0 1 7 4.2ZM7 13.6H17A3.4 3.4 0 0 1 17 20.4H7A3.4 3.4 0 0 1 7 13.6Z"
            }
            Glyph::Limits | Glyph::Gauge => "M5.2 17.4A9 9 0 1 1 18.8 17.4M12 13.4L15.6 8.8",
            Glyph::Prompt => {
                "M7 4.4H17A4 4 0 0 1 21 8.4V15.6A4 4 0 0 1 17 19.6H7A4 4 0 0 1 3 15.6V8.4A4 4 0 0 1 7 4.4ZM7.6 9L10.6 12L7.6 15"
            }
            Glyph::Lock => {
                "M8 10.6H16A3 3 0 0 1 19 13.6V17.8A3 3 0 0 1 16 20.8H8A3 3 0 0 1 5 17.8V13.6A3 3 0 0 1 8 10.6ZM8 10.6V7.4A4 4 0 0 1 16 7.4V10.6"
            }
            Glyph::Drive => {
                "M6.4 8H17.6A3.4 3.4 0 0 1 21 11.4V12.6A3.4 3.4 0 0 1 17.6 16H6.4A3.4 3.4 0 0 1 3 12.6V11.4A3.4 3.4 0 0 1 6.4 8ZM6.8 12H11"
            }
            Glyph::Shuffle => {
                "M3 17.4H5C7 17.4 8.2 16.6 9.2 15L13.4 8.8C14.4 7.2 15.6 6.6 17.4 6.6H20.6M17.6 3.6L20.6 6.6L17.6 9.6M3 6.6H5C6.8 6.6 7.8 7.2 8.8 8.4M20.6 17.4H17.4C15.8 17.4 14.8 16.8 13.8 15.6M17.6 14.4L20.6 17.4L17.6 20.4"
            }
            Glyph::Repeat | Glyph::RepeatOne => {
                "M4 11.4V10.4A4 4 0 0 1 8 6.4H19.6M16.4 3.2L19.6 6.4L16.4 9.6M20 12.6V13.6A4 4 0 0 1 16 17.6H4.4M7.6 20.8L4.4 17.6L7.6 14.4"
            }
            // Places in Settings.
            Glyph::Gear | Glyph::Cog => {
                "M4 8H20M4 16H7M12 16H20M9.5 13.6A2.4 2.4 0 1 0 9.5 18.4A2.4 2.4 0 1 0 9.5 13.6Z"
            }
            Glyph::Notch => {
                "M2.4 6H4.4C6.2 6 6.8 7 6.8 8.8V11.6A5.2 5.2 0 0 0 17.2 11.6V8.8C17.2 7 17.8 6 19.6 6H21.6"
            }
            Glyph::Dock => "M7 7.6H17A4.4 4.4 0 0 1 17 16.4H7A4.4 4.4 0 0 1 7 7.6ZM11.4 12H16",
            Glyph::Keys => {
                "M6 6.4H18A3.4 3.4 0 0 1 21.4 9.8V14.8A3.4 3.4 0 0 1 18 18.2H6A3.4 3.4 0 0 1 2.6 14.8V9.8A3.4 3.4 0 0 1 6 6.4ZM7 14.6H13.4"
            }
            Glyph::Info => "M12 3A9 9 0 1 0 12 21A9 9 0 1 0 12 3ZM12 11.4V16.6",
            // The sky.
            Glyph::Sun | Glyph::Clear => {
                "M12 2.8V4M12 20V21.2M2.8 12H4M20 12H21.2M5.5 5.5L6.3 6.3M17.7 17.7L18.5 18.5M5.5 18.5L6.3 17.7M17.7 6.3L18.5 5.5"
            }
            Glyph::Cloud => {
                "M8 18.6H17A4.2 4.2 0 0 0 17.4 10.2A6.2 6.2 0 0 0 5.6 11.6A3.6 3.6 0 0 0 7 18.6Z"
            }
            Glyph::Drizzle => {
                "M8 13.6H17A4 4 0 0 0 17.4 5.6A5.8 5.8 0 0 0 6.4 6.8A3.5 3.5 0 0 0 7.4 13.6ZM9.6 17.4L9 19M15 17.4L14.4 19"
            }
            Glyph::Rain => {
                "M8 13.6H17A4 4 0 0 0 17.4 5.6A5.8 5.8 0 0 0 6.4 6.8A3.5 3.5 0 0 0 7.4 13.6ZM8 17.4L7.4 19M16.4 17.4L15.8 19"
            }
            Glyph::Snow => {
                "M8 13.6H17A4 4 0 0 0 17.4 5.6A5.8 5.8 0 0 0 6.4 6.8A3.5 3.5 0 0 0 7.4 13.6Z"
            }
            Glyph::Storm => {
                "M8 13.6H17A4 4 0 0 0 17.4 5.6A5.8 5.8 0 0 0 6.4 6.8A3.5 3.5 0 0 0 7.4 13.6ZM12.6 15.8L10.6 18.6H13.4L11.4 21.4"
            }
            Glyph::Fog => "M4 8H15M8 12H20M4 16H16",
            // Actions.
            Glyph::Search => "M11 4.6A6.4 6.4 0 1 0 11 17.4A6.4 6.4 0 1 0 11 4.6ZM15.8 15.8L20 20",
            Glyph::Close => "M6 6L18 18M18 6L6 18",
            Glyph::Add => "M12 5V19M5 12H19",
            Glyph::Folder => {
                "M3 8A3 3 0 0 1 6 5H9.4L11.8 7.4H18A3 3 0 0 1 21 10.4V16A3 3 0 0 1 18 19H6A3 3 0 0 1 3 16Z"
            }
            Glyph::Shield => "M12 3L19 6V11.4C19 16 16 19.2 12 21C8 19.2 5 16 5 11.4V6Z",
            Glyph::Pin => "M12 3.4A3.6 3.6 0 1 0 12 10.6A3.6 3.6 0 1 0 12 3.4ZM12 10.6V20.6",
            Glyph::Mouse => {
                "M12 3.4A5.6 5.6 0 0 1 17.6 9V15A5.6 5.6 0 0 1 6.4 15V9A5.6 5.6 0 0 1 12 3.4ZM12 7.4V10.4"
            }
            Glyph::Trash => {
                "M5 6.6H19M9.4 6.6V4.4H14.6V6.6M7 6.6L8 18.8A2 2 0 0 0 10 20.6H14A2 2 0 0 0 16 18.8L17 6.6"
            }
            Glyph::Eject => "M12 5L18.4 13.4H5.6ZM5.6 18.6H18.4",
            Glyph::Minimize => "M5.6 17H18.4",
            Glyph::Maximize => {
                "M8 5H16A3 3 0 0 1 19 8V16A3 3 0 0 1 16 19H8A3 3 0 0 1 5 16V8A3 3 0 0 1 8 5Z"
            }
            Glyph::Minus => "M5 12H19",
            Glyph::Display => {
                "M6 5H12.6A3 3 0 0 1 15.6 8V12.6A3 3 0 0 1 12.6 15.6H6A3 3 0 0 1 3 12.6V8A3 3 0 0 1 6 5ZM6.4 19.4H12.2M18.2 7.4L21.2 10.4L18.2 13.4"
            }
            Glyph::Pencil => "M5 19L6 15L16.4 4.6A2.1 2.1 0 0 1 19.4 7.6L9 18Z",
            Glyph::Check => "M5 12.6L10 17.4L19 7",
            Glyph::Undo => "M8 5L4 9L8 13M4 9H14.6A5.2 5.2 0 0 1 14.6 19.4H8",
            Glyph::Share => {
                "M12 15V3.4M7.6 7.6L12 3.2L16.4 7.6M5 12.6V17A3.4 3.4 0 0 0 8.4 20.4H15.6A3.4 3.4 0 0 0 19 17V12.6"
            }
            Glyph::Download => "M12 3.6V15M7.4 10.6L12 15.2L16.6 10.6M5 20H19",
            Glyph::Refresh => "M19.4 9.4A8 8 0 1 0 20 13.4M20 4.6V9.4H15.2",
            Glyph::Power => "M12 3.4V11.4M7 6.6A8 8 0 1 0 17 6.6",
            Glyph::Back => "M14.6 5.6L8.2 12L14.6 18.4",
            Glyph::Forward => "M9.4 5.6L15.8 12L9.4 18.4",
            Glyph::Chevron => "M5.6 14.6L12 8.2L18.4 14.6",
            Glyph::Expand => "M5.6 9.4L12 15.8L18.4 9.4",
            Glyph::Hide => "M5.6 7.4L12 13.8L18.4 7.4M5.6 18.6H18.4",
            Glyph::Play | Glyph::TransportPlay => "M8 5.4V18.6L18.6 12Z",
            Glyph::Pause | Glyph::TransportPause => "M8.6 5.6V18.4M15.4 5.6V18.4",
            Glyph::Previous => "M18.4 6V18L8.8 12ZM5.6 6V18",
            Glyph::Next => "M5.6 6V18L15.2 12ZM18.4 6V18",
            Glyph::Speaker => {
                "M3.6 9.6V14.4H7L11.6 18.6V5.4L7 9.6ZM15.4 9A4.4 4.4 0 0 1 15.4 15M18.2 6.2A8.4 8.4 0 0 1 18.2 17.8"
            }
            Glyph::SpeakerLow => {
                "M3.6 9.6V14.4H7L11.6 18.6V5.4L7 9.6ZM15.4 9A4.4 4.4 0 0 1 15.4 15"
            }
            Glyph::Muted => {
                "M3.6 9.6V14.4H7L11.6 18.6V5.4L7 9.6ZM15.6 9.6L20.4 14.4M20.4 9.6L15.6 14.4"
            }
            Glyph::Headphones => {
                "M4 14.6V12.4A8 8 0 0 1 20 12.4V14.6M4 14.4H5.6A2 2 0 0 1 7.6 16.4V18.4A2 2 0 0 1 4 18.4ZM20 14.4H18.4A2 2 0 0 0 16.4 16.4V18.4A2 2 0 0 0 20 18.4Z"
            }
            Glyph::File => {
                "M13.6 3.2H8.4A3 3 0 0 0 5.4 6.2V17.8A3 3 0 0 0 8.4 20.8H15.6A3 3 0 0 0 18.6 17.8V8.2ZM13.6 3.2V8.2H18.6"
            }
            Glyph::Text => "M4.6 6.6H19.4M4.6 12H19.4M4.6 17.4H13",
            Glyph::TaskView => {
                "M9.4 8.8H17.2A2.8 2.8 0 0 1 20 11.6V16.6A2.8 2.8 0 0 1 17.2 19.4H9.4A2.8 2.8 0 0 1 6.6 16.6V11.6A2.8 2.8 0 0 1 9.4 8.8ZM16.6 5.6A2.8 2.8 0 0 0 14.4 4.6H6.8A2.8 2.8 0 0 0 4 7.4V12.4A2.8 2.8 0 0 0 4.6 14.2"
            }
            Glyph::Charging => "M13.2 3L6 13.4H11.4L10.8 21L18 10.6H12.6Z",
            Glyph::Apps | Glyph::More => "",
        }
    }

    /// The dot that lights up when the thing is on.
    pub(super) fn dot(self) -> Option<Dot> {
        match self {
            Glyph::Clock => round(12.0, 12.4, 4.2),
            Glyph::Music => round(9.3, 17.0, 6.6),
            Glyph::PartlyCloudy => round(6.6, 7.0, 5.4),
            Glyph::Prayer => round(12.0, 13.6, 4.8),
            Glyph::Timer => round(12.0, 3.2, 3.6),
            Glyph::Shelf => round(12.0, 8.2, 5.0),
            Glyph::Widgets | Glyph::Calendar => round(15.4, 15.4, 4.4),
            Glyph::Dhikr => round(12.0, 18.4, 4.4),
            Glyph::Focus => round(12.0, 12.0, 6.0),
            Glyph::Bell => round(12.0, 20.4, 3.4),
            Glyph::Glass => round(12.0, 13.4, 5.0),
            Glyph::MoonTheme => round(17.6, 6.4, 3.8),
            Glyph::WiFi => round(12.0, 18.0, 4.4),
            Glyph::Bluetooth => round(19.8, 12.0, 3.6),
            Glyph::Airplane => round(12.0, 4.2, 4.0),
            Glyph::Hotspot => round(12.0, 12.0, 4.6),
            Glyph::Awake => round(12.0, 12.0, 5.4),
            Glyph::Theme => round(12.0, 15.0, 4.6),
            Glyph::Battery => round(7.2, 12.0, 4.0),
            Glyph::Sliders => round(16.8, 7.6, 3.2),
            Glyph::Limits | Glyph::Gauge => round(12.0, 13.4, 4.0),
            Glyph::Prompt => round(15.0, 14.6, 3.6),
            Glyph::Lock => round(12.0, 15.7, 3.4),
            Glyph::Drive => round(17.0, 12.0, 3.4),
            Glyph::Shuffle => round(4.2, 12.0, 3.4),
            Glyph::Repeat => round(12.0, 12.0, 3.6),
            // The dot pulled into a 1.
            Glyph::RepeatOne => Some((12.0, 12.0, 3.0, 6.8)),
            Glyph::Gear | Glyph::Cog => round(15.4, 8.0, 5.4),
            Glyph::Notch => round(12.0, 11.0, 4.4),
            Glyph::Dock => round(7.6, 12.0, 3.4),
            Glyph::Keys => round(16.4, 10.4, 3.4),
            Glyph::Info => round(12.0, 7.8, 3.0),
            Glyph::Sun | Glyph::Clear => round(12.0, 12.0, 9.0),
            Glyph::Rain => round(12.0, 19.0, 3.2),
            Glyph::Snow => round(12.0, 20.0, 2.6),
            Glyph::Fog => round(18.6, 8.0, 3.0),
            _ => None,
        }
    }

    /// The solid marks that belong to the drawing itself: beads, keys, flakes.
    pub(super) fn marks(self) -> &'static [(f32, f32, f32)] {
        match self {
            // Nine beads of a ring of ten; the tenth is the dot.
            Glyph::Dhikr => &[
                (7.53, 16.75, 2.8),
                (4.77, 12.95, 2.8),
                (4.77, 8.25, 2.8),
                (7.53, 4.45, 2.8),
                (12.0, 3.0, 2.8),
                (16.47, 4.45, 2.8),
                (19.23, 8.25, 2.8),
                (19.23, 12.95, 2.8),
                (16.47, 16.75, 2.8),
            ],
            Glyph::Sliders => &[(7.2, 17.0, 1.7)],
            Glyph::Keys => &[(7.2, 10.4, 1.9), (11.4, 10.4, 1.9)],
            Glyph::Snow => &[(7.6, 17.8, 2.4), (16.4, 17.8, 2.4)],
            Glyph::More => &[(5.4, 12.0, 2.9), (12.0, 12.0, 2.9), (18.6, 12.0, 2.9)],
            Glyph::Apps => &[
                (7.6, 7.6, 6.6),
                (16.4, 7.6, 6.6),
                (7.6, 16.4, 6.6),
                (16.4, 16.4, 6.6),
            ],
            _ => &[],
        }
    }
}
