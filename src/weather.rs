//! Weather (features W1): the pure half. A tiny JSON scanner for the few Open-Meteo fields, the WMO code
//! to icon map, the request paths, the cached report and place with their store lines, the refresh rules
//! (`Feed`) and the page text (`View`). No window, thread or network: `weather_os` does the I/O and the
//! host feeds in the facts. Coordinates are kept in the store only, never logged.

pub use crate::cities::Place;
use crate::cities::{PcClock, country, same_clock};
use std::{
    fmt::Write,
    time::{Duration, Instant},
};

pub const FORECAST_HOST: &str = "api.open-meteo.com";
pub const GEOCODE_HOST: &str = "geocoding-api.open-meteo.com";
/// The hours kept after "now", and the longest city the settings keep.
pub(crate) const HOURS: usize = 6;
/// The days after today kept for the Weather page's days tile.
const DAYS: usize = 4;
pub const MAX_CITY: usize = 64;
/// Cached data older than this is refetched when the Weather page opens; the background rhythm is slower.
const OPEN_STALE: u64 = 3600;
const BACKGROUND: u64 = 3 * 3600;
/// A job with no answer after this is given up on (its late result is ignored).
const DEAD: Duration = Duration::from_secs(60);
/// A manual Refresh inside this of the last one does nothing (no feedback, as Limits).
const MANUAL_COOLDOWN: Duration = Duration::from_secs(30);
/// The dock tile reads `--` once the report is this old; the card keeps the last-known data with its age.
pub const TILE_STALE: u64 = 6 * 3600;
/// What a message page or card offers under its text: nothing, the city field in Settings, or a weather read
/// (inert while one runs).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Action {
    #[default]
    None,
    SetCity,
    Refresh(bool),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Units {
    #[default]
    Auto,
    Celsius,
    Fahrenheit,
}
impl Units {
    pub const ALL: [Units; 3] = [Units::Auto, Units::Celsius, Units::Fahrenheit];
    pub fn key(self) -> &'static str {
        ["auto", "c", "f"][self as usize]
    }
    pub fn from_key(key: &str) -> Option<Units> {
        Units::ALL.into_iter().find(|units| units.key() == key)
    }
    pub fn label(self) -> &'static str {
        ["Automatic", "Celsius (°C)", "Fahrenheit (°F)"][self as usize]
    }
    /// °F for the explicit choice, else by the Windows locale's `region` (the few countries that use it).
    pub fn fahrenheit(self, region: &str) -> bool {
        match self {
            Units::Auto => matches!(
                region,
                "US" | "LR" | "MM" | "BS" | "BZ" | "KY" | "PW" | "FM" | "MH"
            ),
            Units::Celsius => false,
            Units::Fahrenheit => true,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Icon {
    #[default]
    Clear,
    PartlyCloudy,
    Cloud,
    Fog,
    Drizzle,
    Rain,
    Snow,
    Storm,
}
impl Icon {
    /// Every picture, in discriminant order (a popup's hours carry the index).
    pub const ALL: [Icon; 8] = [
        Icon::Clear,
        Icon::PartlyCloudy,
        Icon::Cloud,
        Icon::Fog,
        Icon::Drizzle,
        Icon::Rain,
        Icon::Snow,
        Icon::Storm,
    ];
    /// The WMO weather interpretation code as one of eight pictures.
    pub fn from_wmo(code: u8) -> Icon {
        match code {
            0 | 1 => Icon::Clear,
            2 => Icon::PartlyCloudy,
            45 | 48 => Icon::Fog,
            51..=57 => Icon::Drizzle,
            61..=67 | 80..=82 => Icon::Rain,
            71..=77 | 85 | 86 => Icon::Snow,
            95..=99 => Icon::Storm,
            _ => Icon::Cloud,
        }
    }
    pub fn label(self) -> &'static str {
        [
            "Clear",
            "Partly cloudy",
            "Cloudy",
            "Fog",
            "Drizzle",
            "Rain",
            "Snow",
            "Thunderstorm",
        ][self as usize]
    }
}

/// The "rain soon" pill from the forecast already fetched: "Rain in 40 min" when the hour now is dry and the next
/// hour's forecast is wet; `None` otherwise. Nothing is fetched for it. The key says which wet hour it is, so it is
/// told once: the hour's Unix start for a report that kept them (the hour now is the row that holds `wall`, else the
/// report's own code), else, for a report cached before that, the next hour of the day read from the local `hour`
/// and `minute`.
pub fn rain_soon(report: &Report, wall: u64, hour: u8, minute: u8) -> Option<(u64, String)> {
    if report.hours.first().is_some_and(|row| row.at != 0) {
        let next = report
            .hours
            .iter()
            .find(|row| row.at > wall && row.at - wall <= 3600)?;
        let now = code_now(report, wall);
        return (!wet(now) && wet(next.code)).then(|| {
            (
                next.at,
                format!("Rain in {} min", (next.at - wall).div_ceil(60)),
            )
        });
    }
    let code_at = |h| {
        report
            .hours
            .iter()
            .find(|row| row.hour == h)
            .map(|row| row.code)
    };
    let now = code_at(hour).unwrap_or(report.code);
    (!wet(now) && code_at((hour + 1) % 24).is_some_and(wet)).then(|| {
        (
            u64::from((hour + 1) % 24),
            format!("Rain in {} min", 60 - u16::from(minute.min(59))),
        )
    })
}

/// `Rain from 4 pm`: the first wet hour among the four hours shown on the dock card, when the
/// hour now is dry. `label` is the tile's own, so the line never names an hour the tile does not show.
pub fn rain_from(
    report: &Report,
    wall: u64,
    offset_min: i32,
    label: &dyn Fn(u8) -> String,
) -> Option<String> {
    rain_within(report, wall, offset_min, label, 4)
}

fn rain_within(
    report: &Report,
    wall: u64,
    offset_min: i32,
    label: &dyn Fn(u8) -> String,
    count: usize,
) -> Option<String> {
    if wet(code_now(report, wall)) {
        return None;
    }
    ahead(report, wall, offset_min)
        .iter()
        .take(count)
        .find(|hour| wet(hour.code))
        .map(|hour| format!("Rain from {}", label(hour.hour)))
}

fn wet(code: u8) -> bool {
    matches!(
        Icon::from_wmo(code),
        Icon::Drizzle | Icon::Rain | Icon::Storm
    )
}

/// The sky now: the dated hour that holds `wall`, else the report's own code.
fn code_now(report: &Report, wall: u64) -> u8 {
    report
        .hours
        .iter()
        .find(|row| row.at != 0 && row.at <= wall && wall - row.at < 3600)
        .map_or(report.code, |row| row.code)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hour {
    pub hour: u8,
    pub tenths: i16,
    pub code: u8,
    /// Unix second this hour begins (the place's own zone, from the reply's offset); 0 for a report cached before
    /// it was kept, which `ahead` then reads by position.
    pub at: u64,
}
/// A day after today: its Unix day number (so a stale cache can drop days gone by) and its range and code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Day {
    pub day: i32,
    pub hi: i16,
    pub lo: i16,
    pub code: u8,
}
/// One fetch: when (Unix seconds), the temperatures in tenths of a degree Celsius, the next hours and days.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    pub at: u64,
    pub tenths: i16,
    pub code: u8,
    pub hi: i16,
    pub lo: i16,
    pub hours: Vec<Hour>,
    pub days: Vec<Day>,
    /// The sun was down at the place when it was fetched (`is_day` 0); a stored report reads as day.
    pub night: bool,
}

// ---- the scanner --------------------------------------------------------------------------------------

/// What follows `"key":` (spaces skipped), from the first such key in `json`.
pub(crate) fn value<'a>(json: &'a str, key: &str) -> Option<&'a str> {
    let mut rest = json;
    while let Some(at) = rest.find(key) {
        let after = &rest[at + key.len()..];
        if rest[..at].ends_with('"')
            && let Some(found) = after
                .strip_prefix('"')
                .map(str::trim_start)
                .and_then(|a| a.strip_prefix(':'))
        {
            return Some(found.trim_start());
        }
        rest = after;
    }
    None
}

/// The `{...}` or `[...]` that starts `text`, brackets balanced and strings skipped.
pub(crate) fn group(text: &str) -> Option<&str> {
    if !matches!(text.as_bytes().first()?, b'{' | b'[') {
        return None;
    }
    let (mut depth, mut quoted, mut escaped) = (0u32, false, false);
    for (at, byte) in text.bytes().enumerate() {
        if quoted {
            (quoted, escaped) = match (escaped, byte) {
                (true, _) => (true, false),
                (false, b'\\') => (true, true),
                (false, b'"') => (false, false),
                _ => (true, false),
            };
            continue;
        }
        match byte {
            b'"' => quoted = true,
            b'{' | b'[' => depth += 1,
            b'}' | b']' => {
                depth -= 1;
                if depth == 0 {
                    return Some(&text[..=at]);
                }
            }
            _ => {}
        }
    }
    None
}

/// The number that starts `text` (`null`, a string or junk is `None`).
pub(crate) fn number(text: &str) -> Option<f64> {
    let end = text.find([',', ']', '}']).unwrap_or(text.len());
    text[..end]
        .trim()
        .parse()
        .ok()
        .filter(|n: &f64| n.is_finite())
}
fn num(json: &str, key: &str) -> Option<f64> {
    number(value(json, key)?)
}
fn object<'a>(json: &'a str, key: &str) -> Option<&'a str> {
    group(value(json, key)?)
}
/// The items of the array under `key`, as raw tokens (none when it is absent or cut off).
fn list<'a>(json: &'a str, key: &str) -> impl Iterator<Item = &'a str> {
    let inner = object(json, key)
        .and_then(|array| array.strip_prefix('[')?.strip_suffix(']'))
        .filter(|inner| !inner.trim().is_empty());
    inner
        .into_iter()
        .flat_map(|inner| inner.split(',').map(str::trim))
}
/// The string that starts `text`, unescaped (`\uXXXX` outside the surrogate range only).
fn string(text: &str) -> Option<String> {
    string_with(text, ' ')
}
/// `string` with a newline escape kept as `newline` (synced lyrics need their line breaks).
pub(crate) fn string_with(text: &str, newline: char) -> Option<String> {
    let mut chars = text.strip_prefix('"')?.chars();
    let mut out = String::new();
    loop {
        match chars.next()? {
            '"' => return Some(out),
            '\\' => match chars.next()? {
                'u' => {
                    let hex: String = chars.by_ref().take(4).collect();
                    out.push(
                        u32::from_str_radix(&hex, 16)
                            .ok()
                            .and_then(char::from_u32)?,
                    );
                }
                'n' => out.push(newline),
                'r' | 't' => out.push(' '),
                other => out.push(other),
            },
            other => out.push(other),
        }
    }
}

fn tenths(degrees: f64) -> i16 {
    (degrees * 10.0).round().clamp(-1000.0, 1000.0) as i16
}
fn wmo(code: f64) -> u8 {
    code.round().clamp(0.0, 99.0) as u8
}
/// The Unix day number of a quoted `"2026-12-02"`.
fn date(text: &str) -> Option<i32> {
    let text = text.strip_prefix('"')?;
    let y = text.get(..4)?.parse().ok()?;
    let m = text
        .get(5..7)?
        .parse()
        .ok()
        .filter(|m| (1..=12).contains(m))?;
    let d = text
        .get(8..10)?
        .parse()
        .ok()
        .filter(|d| (1..=31).contains(d))?;
    i32::try_from(crate::prayer_tab::day_number((y, m, d))).ok()
}

/// Reads an Open-Meteo forecast. `None` without a current temperature and code; the daily range falls
/// back to the current temperature and a missing or cut hourly list gives no hours. Daily rows after the first
/// are the days; a row with a bad date or a null drops only that day.
pub fn parse_forecast(json: &str, at: u64) -> Option<Report> {
    let current = object(json, "current")?;
    let (now, code) = (
        tenths(num(current, "temperature_2m")?),
        wmo(num(current, "weather_code")?),
    );
    let this_hour = value(current, "time")?.strip_prefix('"')?.get(..13)?;
    let daily = object(json, "daily");
    let day = |key: &str| {
        let first = daily.and_then(|daily| list(daily, key).next());
        first.and_then(number).map_or(now, tenths)
    };
    // shortcut: one offset for the whole band, so an hour after a DST change inside the six fetched can be an
    // hour out; upgrade by asking for `timeformat=unixtime`.
    let offset = num(json, "utc_offset_seconds").map(|secs| secs as i64);
    let hours = object(json, "hourly").map_or_else(Vec::new, |hourly| {
        let rows = list(hourly, "time")
            .zip(list(hourly, "temperature_2m"))
            .zip(list(hourly, "weather_code"));
        rows.filter_map(|((time, temp), code)| {
            let quoted = time;
            let time = time.strip_prefix('"')?;
            (time.get(..13)? > this_hour).then_some(())?;
            let hour: u8 = time.get(11..13)?.parse().ok().filter(|hour| *hour < 24)?;
            let begins = offset.and_then(|offset| {
                let local = i64::from(date(quoted)?) * 86_400 + i64::from(hour) * 3600;
                u64::try_from(local - offset).ok()
            });
            Some(Hour {
                hour,
                tenths: tenths(number(temp)?),
                code: wmo(number(code)?),
                at: begins.unwrap_or(0),
            })
        })
        .take(HOURS)
        .collect()
    });
    let days = daily.map_or_else(Vec::new, |daily| {
        let rows = list(daily, "time")
            .zip(list(daily, "temperature_2m_max"))
            .zip(list(daily, "temperature_2m_min"))
            .zip(list(daily, "weather_code"));
        rows.skip(1)
            .filter_map(|(((time, hi), lo), code)| {
                Some(Day {
                    day: date(time)?,
                    hi: tenths(number(hi)?),
                    lo: tenths(number(lo)?),
                    code: wmo(number(code)?),
                })
            })
            .take(DAYS)
            .collect()
    });
    Some(Report {
        at,
        tenths: now,
        code,
        hi: day("temperature_2m_max"),
        lo: day("temperature_2m_min"),
        hours,
        days,
        night: num(current, "is_day") == Some(0.0),
    })
}

/// The geocoding result to use: the first on the PC's own clock, for the service puts a village in Tajikistan before
/// Cairo's Dokki; else the first. `None` for no match (the reply then has no `results`).
pub fn parse_place(json: &str, pc: PcClock) -> Option<Place> {
    let mut rest = value(json, "results")?.strip_prefix('[')?;
    let results = std::iter::from_fn(|| {
        let result = group(rest.trim_start_matches([',', ' ', '\r', '\n', '\t']))?;
        rest = &rest[rest.find(result)? + result.len()..];
        Some(result)
    });
    let mut first = None;
    for place in results.filter_map(parse_result) {
        if same_clock(&place.zone, pc) {
            return Some(place);
        }
        first.get_or_insert(place);
    }
    first
}

fn parse_result(result: &str) -> Option<Place> {
    let text = |key| {
        let text: String = string(value(result, key)?)?
            .chars()
            .filter(|c| !c.is_control())
            .take(MAX_CITY)
            .collect();
        Some(text.trim().to_owned())
    };
    let (lat, lon) = (num(result, "latitude")?, num(result, "longitude")?);
    let area = text("country_code")
        .and_then(|code| country(&code).map(str::to_owned))
        .or_else(|| text("country"));
    Some(Place {
        area: area.unwrap_or_default(),
        zone: text("timezone").unwrap_or_default(),
        ..Place::new(&text("name")?, lat, lon, false)?
    })
}

/// `-12.35` for -123456 (tenths of thousandths): the request's number format. About a kilometre is all a forecast needs,
/// so no more of the place leaves the PC.
fn fixed(micro: i32) -> String {
    let sign = if micro <= -50 { "-" } else { "" };
    let hundredths = (micro.abs() + 50) / 100;
    format!("{sign}{}.{:02}", hundredths / 100, hundredths % 100)
}

pub fn forecast_path(place: &Place) -> String {
    format!(
        "/v1/forecast?latitude={}&longitude={}&current=temperature_2m,weather_code,is_day\
         &hourly=temperature_2m,weather_code&daily=weather_code,temperature_2m_max,temperature_2m_min\
         &forecast_days=5&forecast_hours={}&timezone=auto",
        fixed(place.lat),
        fixed(place.lon),
        HOURS + 1 // Open-Meteo includes the current hour.
    )
}

/// The geocoding request for a typed city; `None` for a blank one, so nothing is ever asked for it.
pub fn geocode_path(city: &str) -> Option<String> {
    let city = city.trim();
    if city.is_empty() {
        return None;
    }
    let mut path = String::from("/v1/search?count=10&format=json");
    // The service finds an Arabic name only when it is asked in Arabic.
    if city.contains(|c| matches!(c, '\u{600}'..='\u{6ff}')) {
        path += "&language=ar";
    }
    path += "&name=";
    encode(&mut path, city);
    Some(path)
}

/// Appends `text` percent-encoded as a query value (UTF-8, unreserved bytes kept).
pub(crate) fn encode(path: &mut String, text: &str) {
    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                path.push(byte as char)
            }
            _ => {
                let _ = write!(path, "%{byte:02X}");
            }
        }
    }
}

// ---- the store lines ----------------------------------------------------------------------------------

impl Report {
    /// `at,tenths,code,hi,lo` then `,hour:tenths:code:begins` per hour (`begins` is missing in older lines), then
    /// `;day:hi:lo:code` parts joined by `,`.
    pub fn to_line(&self) -> String {
        let mut line = format!(
            "{},{},{},{},{}",
            self.at, self.tenths, self.code, self.hi, self.lo
        );
        for h in &self.hours {
            let _ = write!(line, ",{}:{}:{}", h.hour, h.tenths, h.code);
            if h.at != 0 {
                let _ = write!(line, ":{}", h.at);
            }
        }
        for (index, d) in self.days.iter().enumerate() {
            let sep = if index == 0 { ';' } else { ',' };
            let _ = write!(line, "{sep}{}:{}:{}:{}", d.day, d.hi, d.lo, d.code);
        }
        line
    }
    /// A line from before the days (no `;`) reads with none; a junk days part drops only the days.
    pub fn from_line(line: &str) -> Option<Report> {
        let (line, days) = line.split_once(';').unwrap_or((line, ""));
        let days: Option<Vec<Day>> = days
            .split(',')
            .filter(|part| !part.is_empty())
            .take(DAYS)
            .map(|part| {
                let mut fields = part.split(':');
                Some(Day {
                    day: fields.next()?.parse().ok()?,
                    hi: fields.next()?.parse().ok()?,
                    lo: fields.next()?.parse().ok()?,
                    code: fields.next()?.parse().ok().filter(|c| *c < 100)?,
                })
            })
            .collect();
        let mut parts = line.split(',');
        let mut next = || parts.next();
        let report = Report {
            at: next()?.parse().ok()?,
            tenths: next()?.parse().ok()?,
            code: next()?.parse().ok().filter(|c| *c < 100)?,
            hi: next()?.parse().ok()?,
            lo: next()?.parse().ok()?,
            hours: Vec::new(),
            days: days.unwrap_or_default(),
            night: false,
        };
        let mut hours = Vec::new();
        for part in parts.take(HOURS) {
            let mut fields = part.split(':');
            hours.push(Hour {
                hour: fields.next()?.parse().ok().filter(|h| *h < 24)?,
                tenths: fields.next()?.parse().ok()?,
                code: fields.next()?.parse().ok().filter(|c| *c < 100)?,
                at: fields.next().and_then(|at| at.parse().ok()).unwrap_or(0),
            });
        }
        Some(Report { hours, ..report })
    }
}

// ---- when to fetch ------------------------------------------------------------------------------------

/// A city is set or auto-detect is on: until then nothing is requested at all.
pub fn configured(detect: bool, city: &str) -> bool {
    detect || !city.trim().is_empty()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Detect,
    Known,
    City,
}
/// Where a job looks for the place, in order: the device when auto-detect is on, a place already held,
/// then the typed city. Empty when nothing is configured.
pub fn sources(detect: bool, known: bool, city: &str) -> Vec<Source> {
    [
        (detect, Source::Detect),
        (known, Source::Known),
        (!city.trim().is_empty(), Source::City),
    ]
    .into_iter()
    .filter_map(|(on, source)| on.then_some(source))
    .collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fail {
    /// No place: detection denied or unavailable and no usable city, or the city was not found.
    Unlocated,
    Network,
    Data,
}

/// What the worker needs; the place goes in only when it should be reused.
#[derive(Clone, Debug)]
pub struct Job {
    pub id: u64,
    pub detect: bool,
    pub known: Option<Place>,
    pub city: String,
    /// Weather shows the forecast; without it the job ends at the place (Prayer needs no more).
    pub forecast: bool,
}
pub struct Outcome {
    /// A place resolved by this job (kept even if the forecast then failed).
    pub place: Option<Place>,
    /// The device was asked where it is and could not say; `place` is then the held one or the city.
    pub missed: bool,
    /// No report when the job wanted none.
    pub result: Result<Option<Report>, Fail>,
}

/// Does the feed run? The Weather tab alone decides it; the Prayer tab only needs the place, so with Weather
/// off it takes one lookup (none once a place is held and not to be found again) and never refreshes the report.
pub fn feed_wanted(weather_on: bool, prayer_on: bool, placed: bool) -> bool {
    weather_on || (prayer_on && !placed)
}

/// Facts the host reads for one decision.
pub struct Ctx {
    pub enabled: bool,
    pub configured: bool,
    /// A notch is shown (not hidden, not suppressed by a full-screen app).
    pub visible: bool,
    /// The Weather page is open on a visible notch: it ignores idleness. A dock card never does.
    pub open: bool,
    /// A visible dock fits the Weather tile: it keeps data an hour old while the user is around.
    pub tile: bool,
    pub wall: u64,
}

/// The place and report the host holds, the job in flight and the back-off after failures. Pure: `Instant`s
/// come in, nothing is read or started here.
pub struct Feed {
    pub place: Option<Place>,
    pub report: Option<Report>,
    /// Bumped on every change a page would show.
    pub rev: u32,
    pub last_fail: Option<Fail>,
    /// Look the device up again now, whatever the report's age (a new session, a resume or another time zone).
    redetect: bool,
    /// Lookups in a row that could not say, since `redetect` was set.
    misses: u32,
    /// The time zone changed and no lookup answered yet; then: it could not, which is said once (`take_lost`).
    zone_moved: bool,
    lost: bool,
    inflight: Option<(u64, Instant)>,
    next_id: u64,
    fails: u32,
    blocked_until: Option<Instant>,
    /// When the last read failed (shown as its age while the old report stays).
    failed_at: Option<Instant>,
    manual_at: Option<Instant>,
}

/// The same weather: within 0.1 degree (about 11 km), so a detected place that only jitters keeps its report.
fn same_place(a: &Place, b: &Place) -> bool {
    (a.lat - b.lat).abs() <= 1000 && (a.lon - b.lon).abs() <= 1000
}

/// Moves this close to a lookup's start are the resume it was started for.
const SAME_RESUME: Duration = Duration::from_secs(10);

/// 15 minutes after the first failure, then an hour: no retry loop.
fn backoff(fails: u32) -> Duration {
    Duration::from_secs(if fails <= 1 { 15 * 60 } else { 3600 })
}

impl Feed {
    pub fn new(place: Option<Place>, report: Option<Report>, detect: bool) -> Self {
        Self {
            place,
            report,
            rev: 0,
            last_fail: None,
            redetect: detect,
            misses: 0,
            zone_moved: false,
            lost: false,
            inflight: None,
            next_id: 0,
            fails: 0,
            blocked_until: None,
            failed_at: None,
            manual_at: None,
        }
    }
    /// The city or auto-detect changed: forget the place and what was fetched for it, and allow a fetch now.
    pub fn reset(&mut self, detect: bool) {
        // `next_id` carries on, so a late answer from before the reset never matches a new job.
        *self = Self {
            rev: self.rev.wrapping_add(1),
            next_id: self.next_id,
            ..Self::new(None, None, detect)
        };
    }
    /// The PC may be elsewhere (a resume, or `zone`: its time zone changed): detect again. Only with detection on.
    pub fn moved(&mut self, now: Instant, zone: bool) {
        // Every window passes on the same resume: the lookup it started answers them all.
        let asked = |(_, since)| now < since + SAME_RESUME;
        if !zone && self.redetect && self.inflight.is_some_and(asked) {
            return;
        }
        self.zone_moved |= zone;
        // A lookup from before the move is dropped with its answer.
        (self.redetect, self.misses) = (true, 0);
        (self.inflight, self.blocked_until) = (None, None);
    }
    /// A place is held and nothing says it may be an old one.
    pub fn placed(&self) -> bool {
        self.place.as_ref().is_some_and(|place| !place.dated()) && !self.redetect
    }
    /// True once after the time zone changed and the place could not be found.
    pub fn take_lost(&mut self) -> bool {
        std::mem::take(&mut self.lost)
    }
    /// Seconds since the report; a report stamped in the future counts as ancient.
    fn age(&self, wall: u64) -> Option<u64> {
        let report = self.report.as_ref()?;
        Some(wall.checked_sub(report.at).unwrap_or(u64::MAX))
    }
    /// Time for a job? Open on the page or card, or with the dock tile shown and the user around: data older
    /// than an hour. Otherwise, only with a notch showing and the user around: older than three hours (or none). Never off, unconfigured, hidden (for the
    /// background), in flight or backing off. `idle` is asked last, only when it could matter.
    pub fn wants(&self, c: &Ctx, now: Instant, idle: impl FnOnce() -> bool) -> bool {
        if !c.enabled || !c.configured || !c.visible {
            return false;
        }
        if self.inflight.is_some_and(|(_, since)| now < since + DEAD)
            || self.blocked_until.is_some_and(|until| now < until)
        {
            return false;
        }
        let limit = if c.open || c.tile {
            OPEN_STALE
        } else {
            BACKGROUND
        };
        if !self.redetect && self.age(c.wall).is_some_and(|age| age < limit) {
            return false;
        }
        c.open || !idle()
    }
    pub fn expire(&mut self, now: Instant) {
        if let Some((id, since)) = self.inflight
            && now >= since + DEAD
        {
            self.request_failed(id, now);
        }
    }

    pub fn request_failed(&mut self, id: u64, now: Instant) {
        self.finish(
            id,
            Outcome {
                place: None,
                missed: self.redetect,
                result: Err(Fail::Network),
            },
            now,
        );
    }

    pub fn fetching(&self) -> bool {
        self.inflight.is_some()
    }

    /// The card's Refresh: a job now, clearing the passive back-off; `None` while one runs or inside
    /// `MANUAL_COOLDOWN` of the last click. A failed manual read sets the normal back-off again.
    pub fn refresh_now(
        &mut self,
        now: Instant,
        detect: bool,
        city: &str,
        forecast: bool,
    ) -> Option<Job> {
        if self.inflight.is_some_and(|(_, since)| now < since + DEAD)
            || self.manual_at.is_some_and(|at| now < at + MANUAL_COOLDOWN)
        {
            return None;
        }
        self.manual_at = Some(now);
        self.blocked_until = None;
        Some(self.start(now, detect, city, forecast))
    }

    /// The card's Refresh shows when there is no report, it is an hour old, or the last read failed.
    pub fn refresh_shown(&self, wall: u64) -> bool {
        self.age(wall).is_none_or(|age| age >= OPEN_STALE) || self.last_fail.is_some()
    }

    /// The dock tile shows the temperature only while the report is younger than `TILE_STALE`.
    pub fn tile_reads(&self, wall: u64) -> bool {
        self.age(wall).is_some_and(|age| age < TILE_STALE)
    }

    /// The card's status line while a report is kept: `Updating...`, `Failed, 23 min ago`, `Updated 2 h ago`;
    /// none when it is fresh (or there is no report).
    pub fn status(&self, wall: u64, now: Instant) -> Option<String> {
        let age = self.age(wall)?;
        if self.fetching() {
            Some("Updating...".to_owned())
        } else if let (Some(_), Some(at)) = (self.last_fail, self.failed_at) {
            let since = now.saturating_duration_since(at).as_secs();
            Some(format!("Failed, {}", crate::limits::ago(since)))
        } else {
            (age >= OPEN_STALE).then(|| format!("Updated {}", crate::limits::ago(age)))
        }
    }

    pub fn start(&mut self, now: Instant, detect: bool, city: &str, forecast: bool) -> Job {
        self.next_id += 1;
        self.rev = self.rev.wrapping_add(1); // the card says `Updating...`
        self.inflight = Some((self.next_id, now));
        let held = self.place.as_ref();
        let locate = detect && (self.redetect || held.is_none_or(|place| !place.detected));
        Job {
            id: self.next_id,
            detect: locate,
            // Also the fallback for a lookup that fails: last known beats the typed city.
            known: held.filter(|place| !place.dated()).cloned(),
            city: city.trim().to_owned(),
            forecast,
        }
    }
    /// Takes a worker's answer; false for a stale one (a job given up on, or before a reset).
    pub fn finish(&mut self, id: u64, outcome: Outcome, now: Instant) -> bool {
        if self.inflight.is_none_or(|(current, _)| current != id) {
            return false;
        }
        self.inflight = None;
        self.rev = self.rev.wrapping_add(1);
        if outcome.missed {
            self.misses += 1;
            // Right after a resume the network may not be up yet: one more try, then the next move asks again.
            self.redetect &= self.misses < 2;
            self.lost |= std::mem::take(&mut self.zone_moved);
        } else if outcome.place.is_some() {
            (self.redetect, self.misses, self.zone_moved) = (false, 0, false);
        }
        if let Some(place) = outcome.place {
            // A report fetched for another place must not read under the new one if this forecast failed; Prayer
            // keeps the new coordinates on their own.
            if self
                .place
                .as_ref()
                .is_none_or(|old| !same_place(old, &place))
            {
                self.report = None;
            }
            self.place = Some(place);
        }
        match outcome.result {
            Ok(report) => {
                self.report = report.or(self.report.take());
                (self.last_fail, self.fails, self.failed_at) = (None, 0, None);
                self.blocked_until = self.redetect.then(|| now + backoff(self.misses));
            }
            Err(fail) => {
                self.fails += 1;
                self.last_fail = Some(fail);
                self.failed_at = Some(now);
                self.blocked_until = Some(now + backoff(self.fails));
                if fail == Fail::Unlocated {
                    (self.place, self.report) = (None, None);
                }
            }
        }
        true
    }
}

// ---- the page -----------------------------------------------------------------------------------------

pub struct Cell {
    pub label: String,
    pub icon: Icon,
    pub temp: String,
}
pub struct DayCell {
    pub label: &'static str,
    pub icon: Icon,
    pub hi: String,
    pub lo: String,
}
/// Everything the Weather page draws and says, as ready strings.
#[derive(Default)]
pub struct View {
    pub title: String,
    pub temp: String,
    pub icon: Icon,
    pub range: String,
    /// The condition, or `From 9 h ago` once the report is `stale`.
    pub cond: String,
    /// The report is `TILE_STALE` old or more: the hero dims and the range hides.
    pub stale: bool,
    pub hours: Vec<Cell>,
    pub days: Vec<DayCell>,
    pub footer: String,
    /// The sun is down at the place (see `Report::night`).
    pub night: bool,
    /// Shown instead of the data when there is none.
    pub message: Option<&'static str>,
    /// What the message page offers (never set while data shows).
    pub action: Action,
}

impl View {
    /// The range as its low and high, and where the temperature now sits between them (0 to 1).
    pub fn span(&self) -> Option<(&str, &str, f32)> {
        let mut words = self.range.split_whitespace();
        let (high, low) = (words.nth(1)?, words.nth(1)?);
        let value = |text: &str| text.trim_end_matches('°').parse::<f32>().ok();
        let (bottom, top) = (value(low)?, value(high)?);
        let at = (value(&self.temp)? - bottom) / (top - bottom).max(1.0);
        Some((low, high, at.clamp(0.0, 1.0)))
    }
}

/// The message while the first report loads (the dock card captions it `Loading...`).
pub const LOADING: &str = "Loading the weather.";

/// Whole degrees from tenths of a degree Celsius.
fn degrees(tenths: i16, fahrenheit: bool) -> i32 {
    let t = i32::from(tenths);
    (if fahrenheit { t * 9 / 5 + 320 } else { t } + 5).div_euclid(10)
}

fn age_text(age: u64) -> Option<String> {
    match age {
        0..3600 => None,
        3600..172_800 => Some(format!("{} h ago", age / 3600)),
        _ => Some(format!("{} d ago", age / 86_400)),
    }
}

/// The page for the feed's state at `wall` on the local Unix day `today` (only later days show, and only the hours
/// still `ahead` in the user's `offset_min`). `label` formats an hour of the day the way the user's locale does.
pub fn view(
    feed: &Feed,
    configured: bool,
    fahrenheit: bool,
    (wall, today, offset_min, now): (u64, i32, i32, Instant),
    label: &dyn Fn(u8) -> String,
) -> View {
    let (Some(report), Some(place)) = (&feed.report, &feed.place) else {
        let message = match feed.last_fail {
            _ if !configured => "Set a city for local weather",
            Some(_) if feed.fetching() => "Trying again now.",
            Some(Fail::Unlocated) => "Location not found",
            Some(_) => "No weather yet. Trying again soon.",
            None => LOADING,
        };
        return View {
            title: "Weather".to_owned(),
            message: Some(message),
            action: if !configured || (!feed.fetching() && feed.last_fail == Some(Fail::Unlocated))
            {
                Action::SetCity
            } else {
                Action::Refresh(feed.fetching())
            },
            ..View::default()
        };
    };
    let temp = |tenths| format!("{}°", degrees(tenths, fahrenheit));
    let icon = Icon::from_wmo(report.code);
    let mut footer = String::from("Open-Meteo");
    let age = feed.age(wall).and_then(age_text);
    if feed.last_fail == Some(Fail::Network) {
        // Offline: the report's age is what matters, not when the read failed.
        footer.push_str(" · offline");
        if let Some(age) = &age {
            let _ = write!(footer, ", {age}");
        }
    } else if let Some(at) = feed.failed_at.filter(|_| feed.last_fail.is_some()) {
        let since = now.saturating_duration_since(at).as_secs();
        let _ = write!(footer, " · failed, {}", crate::limits::ago(since));
    } else if let Some(age) = &age {
        let _ = write!(footer, " · updated {age}");
    }
    let stale = !feed.tile_reads(wall);
    // Old hours are past: a stale report names no rain hour.
    let rain = (!stale)
        .then(|| rain_within(report, wall, offset_min, label, HOURS))
        .flatten();
    View {
        title: place.name.clone(),
        temp: temp(report.tenths),
        icon,
        // The range was that day's, not today's.
        range: if stale {
            String::new()
        } else {
            format!("H {}  L {}", temp(report.hi), temp(report.lo))
        },
        cond: match &age {
            Some(age) if stale => format!("From {age}"),
            _ => rain.unwrap_or_else(|| icon.label().to_owned()),
        },
        stale,
        hours: ahead(report, wall, offset_min)
            .iter()
            .map(|h| Cell {
                label: label(h.hour),
                icon: Icon::from_wmo(h.code),
                temp: temp(h.tenths),
            })
            .collect(),
        days: report
            .days
            .iter()
            .filter(|d| d.day > today)
            .take(DAYS)
            .map(|d| DayCell {
                // 1970-01-01 was a Thursday.
                label: crate::prayer_tab::DAYS[(i64::from(d.day) + 4).rem_euclid(7) as usize],
                icon: Icon::from_wmo(d.code),
                hi: temp(d.hi),
                lo: temp(d.lo),
            })
            .collect(),
        footer,
        night: report.night,
        message: None,
        action: Action::None,
    }
}

/// The Calendar's line for a picked `day` tomorrow to `DAYS` ahead of `today` (Unix day numbers) that the report
/// holds: `Light rain\tH 24°  L 15°`. Days are dated, so a stale report still gives it, like the page's days tile.
pub fn day_forecast(report: &Report, day: i64, today: i64, fahrenheit: bool) -> Option<String> {
    if !(1..=DAYS as i64).contains(&(day - today)) {
        return None;
    }
    let found = report.days.iter().find(|d| i64::from(d.day) == day)?;
    Some(format!(
        "{}\tH {}°  L {}°",
        Icon::from_wmo(found.code).label(),
        degrees(found.hi, fahrenheit),
        degrees(found.lo, fahrenheit)
    ))
}

/// The hours of the last report that still lie ahead at `wall`: those whose own start (`Hour::at`, so gaps and the
/// place's zone count) is later. A report cached before the start was kept reads by position instead: entry `i`
/// begins `i + 1` hours after the report's own hour in the user's `offset_min`.
pub fn ahead(report: &Report, wall: u64, offset_min: i32) -> &[Hour] {
    if report.hours.first().is_some_and(|hour| hour.at != 0) {
        let begun = report.hours.partition_point(|hour| hour.at <= wall);
        return &report.hours[begun..];
    }
    let hour = |secs: u64| (secs as i64 + i64::from(offset_min) * 60).div_euclid(3600);
    let gone = (hour(wall) - hour(report.at)).max(0) as usize;
    report.hours.get(gone..).unwrap_or_default()
}

/// The dock card's forecast band: at most four of the hours still `ahead`, as ready cells.
pub fn band(
    report: &Report,
    wall: u64,
    offset_min: i32,
    fahrenheit: bool,
    label: &dyn Fn(u8) -> String,
) -> Vec<Cell> {
    ahead(report, wall, offset_min)
        .iter()
        .take(4)
        .map(|hour| Cell {
            label: label(hour.hour),
            icon: Icon::from_wmo(hour.code),
            temp: format!("{}°", degrees(hour.tenths, fahrenheit)),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_span_puts_now_between_the_days_low_and_high() {
        let at = |temp: &str, range: &str| {
            let view = View {
                temp: temp.to_owned(),
                range: range.to_owned(),
                ..View::default()
            };
            view.span()
                .map(|(low, high, at)| (low.to_owned(), high.to_owned(), at))
        };
        let span = |low: &str, high: &str, at| Some((low.to_owned(), high.to_owned(), at));
        assert_eq!(at("24°", "H 28°  L 18°"), span("18°", "28°", 0.6));
        assert_eq!(at("-9°", "H -2°  L -6°"), span("-6°", "-2°", 0.0));
        assert_eq!(at("5°", "H 5°  L 5°"), span("5°", "5°", 0.0));
        assert_eq!(at("24°", ""), None);
    }

    #[test]
    fn the_feed_follows_the_weather_tab_and_prayer_only_needs_a_place() {
        assert!(feed_wanted(true, false, true)); // Weather alone, Prayer off
        assert!(feed_wanted(true, true, true));
        assert!(feed_wanted(false, true, false)); // Prayer alone looks the place up once
        assert!(!feed_wanted(false, true, true)); // then never refreshes the report
        assert!(!feed_wanted(false, false, false));
    }

    const FORECAST: &str = r#"{"latitude":30.0625,"longitude":31.25,"timezone":"Africa/Cairo",
      "current_units":{"time":"iso8601","temperature_2m":"°C","weather_code":"wmo code"},
      "current":{"time":"2026-11-12T14:15","interval":900,"temperature_2m":24.3,"weather_code":2},
      "hourly_units":{"time":"iso8601"},
      "hourly":{"time":["2026-11-12T14:00","2026-11-12T15:00","2026-11-12T16:00","2026-11-12T17:00","2026-11-12T18:00","2026-11-12T19:00","2026-11-12T20:00","2026-11-12T21:00"],
        "temperature_2m":[24.0,25.1,25.6,23.2,21.0,19.4,18.8,18.1],"weather_code":[2,1,3,61,61,0,0,1]},
      "daily_units":{"temperature_2m_max":"°C"},
      "daily":{"time":["2026-11-12"],"temperature_2m_max":[29.1],"temperature_2m_min":[18.0]}}"#;

    #[test]
    fn the_report_knows_night_from_is_day() {
        assert!(!parse_forecast(FORECAST, 1).unwrap().night);
        let night = FORECAST.replace("\"weather_code\":2}", "\"weather_code\":2,\"is_day\":0}");
        assert!(parse_forecast(&night, 1).unwrap().night);
        let place = Place::new("A", 1.0, 1.0, false).unwrap();
        assert!(forecast_path(&place).contains("weather_code,is_day"));
    }

    #[test]
    fn the_scanner_reads_the_forecast_fixture() {
        let report = parse_forecast(FORECAST, 1000).unwrap();
        assert_eq!((report.at, report.tenths, report.code), (1000, 243, 2));
        assert_eq!((report.hi, report.lo), (291, 180));
        // The current hour is not "next": the six after it, in order.
        let hours: Vec<_> = report
            .hours
            .iter()
            .map(|h| (h.hour, h.tenths, h.code))
            .collect();
        assert_eq!(
            hours,
            [
                (15, 251, 1),
                (16, 256, 3),
                (17, 232, 61),
                (18, 210, 61),
                (19, 194, 0),
                (20, 188, 0)
            ]
        );
        assert!(value(FORECAST, "latitude").unwrap().starts_with("30.0625,"));
        // `temperature_2m` in the units object is a string, not the reading.
        assert_eq!(
            num(object(FORECAST, "current").unwrap(), "temperature_2m"),
            Some(24.3)
        );
    }

    const DAILY: &str = r#"{"current":{"time":"2026-12-01T14:15","temperature_2m":20,"weather_code":0},
      "daily":{"time":["2026-12-01","2026-12-02","2026-12-03","2026-12-04","2026-12-05"],
        "weather_code":[0,3,61,null,95],"temperature_2m_max":[21.0,22.5,null,19.0,18.0],
        "temperature_2m_min":[12.0,13.0,11.0,10.0,9.5]}}"#;

    #[test]
    fn the_days_come_after_today_and_a_hole_drops_only_its_day() {
        let report = parse_forecast(DAILY, 0).unwrap();
        assert_eq!(
            (report.hi, report.lo),
            (210, 120),
            "today stays in the hero"
        );
        // 2026-12-02 is day 20789; the null high (12-03) and null code (12-04) drop those days only.
        let wed = 20_789;
        assert_eq!(
            report.days,
            [
                Day {
                    day: wed,
                    hi: 225,
                    lo: 130,
                    code: 3
                },
                Day {
                    day: wed + 3,
                    hi: 180,
                    lo: 95,
                    code: 95
                },
            ]
        );
        // No daily codes, or a one-day reply: no days, the range still read.
        let codeless = DAILY.replace("\"weather_code\":[0,3,61,null,95],", "");
        let report = parse_forecast(&codeless, 0).unwrap();
        assert!(report.days.is_empty() && report.hi == 210);
        assert!(parse_forecast(FORECAST, 0).unwrap().days.is_empty());
        assert_eq!(date("\"2026-13-01\""), None);
    }

    #[test]
    fn the_page_lists_only_the_hours_still_ahead() {
        // Fetched at 1 pm UTC: the stored hours start at 2, 3, 4 and 5 pm.
        let at = 20_000 * 86_400 + 13 * 3600;
        let mut data = report(at);
        data.hours = (14..18)
            .map(|hour| Hour {
                hour,
                tenths: 200,
                code: 0,
                at: at + (u64::from(hour) - 13) * 3600,
            })
            .collect();
        let feed = Feed::new(Some(place()), Some(data), false);
        let label = |h: u8| h.to_string();
        let shown = |wall: u64| -> Vec<String> {
            view(&feed, true, false, (wall, 0, 0, Instant::now()), &label)
                .hours
                .into_iter()
                .map(|cell| cell.label)
                .collect()
        };
        assert_eq!(shown(at + 30 * 60), ["14", "15", "16", "17"]);
        // At 4:30 pm the 2 and 3 pm cells (and the 4 pm one, begun) are gone.
        assert_eq!(shown(at + 3 * 3600 + 30 * 60), ["17"]);
        assert!(shown(at + 5 * 3600).is_empty());
    }

    #[test]
    fn the_days_tile_names_later_days_only_in_the_chosen_units() {
        let mut data = report(1_000);
        data.days = (20_788..20_794)
            .map(|day| Day {
                day,
                hi: 300,
                lo: -55,
                code: 61,
            })
            .collect();
        let feed = Feed::new(Some(place()), Some(data), false);
        let label = |h: u8| h.to_string();
        let page = view(
            &feed,
            true,
            false,
            (1_000, 20_788, 0, Instant::now()),
            &label,
        );
        let cells: Vec<_> = page
            .days
            .iter()
            .map(|d| (d.label, d.hi.as_str(), d.lo.as_str()))
            .collect();
        assert_eq!(
            cells,
            [
                ("Wed", "30°", "-5°"),
                ("Thu", "30°", "-5°"),
                ("Fri", "30°", "-5°"),
                ("Sat", "30°", "-5°")
            ]
        );
        assert_eq!(page.days[0].icon, Icon::Rain);
        // A report cached two days ago: the days gone by drop out.
        let later = view(
            &feed,
            true,
            true,
            (1_000, 20_791, 0, Instant::now()),
            &label,
        );
        assert_eq!(later.days.len(), 2);
        assert_eq!(
            (later.days[0].label, later.days[0].hi.as_str()),
            ("Sat", "86°")
        );
    }

    #[test]
    fn malformed_and_missing_fields_degrade_without_panicking() {
        // No current reading: nothing to show.
        for bad in [
            "",
            "{}",
            "[]",
            "garbage",
            r#"{"current":{}}"#,
            r#"{"current":{"time":"2026-11-12T14:15","temperature_2m":null,"weather_code":1}}"#,
            r#"{"current":{"time":"2026-11-12T14:15","temperature_2m":"warm","weather_code":1}}"#,
            r#"{"current":{"temperature_2m":20,"weather_code":1}}"#,
        ] {
            assert_eq!(parse_forecast(bad, 0), None, "{bad:?}");
        }
        // Cut off inside the current block: nothing to show. Cut off later: the reading without its hours.
        let inside = FORECAST.find("weather_code\":2").unwrap();
        assert_eq!(parse_forecast(&FORECAST[..inside], 0), None);
        let later = FORECAST.find("\"time\":[\"2026-11-12T14:00").unwrap() + 20;
        let cut = parse_forecast(&FORECAST[..later], 0).unwrap();
        assert_eq!((cut.tenths, cut.hi, cut.hours.len()), (243, 243, 0));
        // Only the current block: the range falls back to it and there are no hours.
        let bare =
            r#"{"current":{"time":"2026-11-12T14:15","temperature_2m":-3.46,"weather_code":71}}"#;
        let report = parse_forecast(bare, 5).unwrap();
        assert_eq!(
            (report.tenths, report.hi, report.lo, report.hours.len()),
            (-35, -35, -35, 0)
        );
        // Null entries and short lists drop those hours only; out-of-range numbers are clamped.
        let holes = r#"{"current":{"time":"2026-11-12T14:15","temperature_2m":900,"weather_code":500},
          "hourly":{"time":["2026-11-12T15:00","2026-11-12T16:00","2026-11-12T17:00"],"temperature_2m":[null,20.0],"weather_code":[1,2,3]}}"#;
        let report = parse_forecast(holes, 0).unwrap();
        assert_eq!((report.tenths, report.code), (1000, 99));
        assert_eq!(
            report.hours.iter().map(|h| h.hour).collect::<Vec<_>>(),
            [16]
        );
        // A key name inside a value is not a key; strings may hold brackets.
        assert_eq!(
            value(r#"{"a":"temperature_2m","b":1}"#, "temperature_2m"),
            None
        );
        assert_eq!(
            group(r#"{"s":"}]\"}","t":[1]}tail"#),
            Some(r#"{"s":"}]\"}","t":[1]}"#)
        );
        assert_eq!(group("[1,[2]"), None);
        assert_eq!(group("12"), None);
    }

    #[test]
    fn wmo_codes_map_to_eight_pictures() {
        let all = [
            (0, Icon::Clear),
            (1, Icon::Clear),
            (2, Icon::PartlyCloudy),
            (3, Icon::Cloud),
            (45, Icon::Fog),
            (48, Icon::Fog),
            (51, Icon::Drizzle),
            (57, Icon::Drizzle),
            (61, Icon::Rain),
            (67, Icon::Rain),
            (80, Icon::Rain),
            (82, Icon::Rain),
            (71, Icon::Snow),
            (77, Icon::Snow),
            (85, Icon::Snow),
            (86, Icon::Snow),
            (95, Icon::Storm),
            (96, Icon::Storm),
            (99, Icon::Storm),
            (4, Icon::Cloud),
            (58, Icon::Cloud),
        ];
        for (code, icon) in all {
            assert_eq!(Icon::from_wmo(code), icon, "{code}");
        }
        assert_eq!(Icon::from_wmo(2).label(), "Partly cloudy");
    }

    #[test]
    fn geocoding_takes_the_first_result_and_nothing_else() {
        let found = r#"{"results":[{"id":360630,"name":"Cairo","latitude":30.06263,"longitude":31.24967,"country":"Egypt"},
          {"id":2,"name":"Cairo","latitude":37.0,"longitude":-89.1}],"generationtime_ms":0.5}"#;
        let place = parse_place(found, EGYPT).unwrap();
        assert_eq!(
            (place.lat, place.lon, place.detected, place.name.as_str()),
            (300_626, 312_497, false, "Cairo")
        );
        assert_eq!(parse_place(r#"{"generationtime_ms":0.5}"#, EGYPT), None);
        assert_eq!(parse_place(r#"{"results":[]}"#, EGYPT), None);
        assert_eq!(
            parse_place(
                r#"{"results":[{"name":"X","latitude":95,"longitude":0}]}"#,
                EGYPT
            ),
            None
        );
        assert_eq!(
            parse_place(r#"{"results":[{"name":"X","latitude":1}]}"#, EGYPT),
            None
        );
        let escaped =
            r#"{"results":[{"name":"São \"Paulo\"\n","latitude":-23.55,"longitude":-46.63}]}"#;
        assert_eq!(parse_place(escaped, EGYPT).unwrap().name, "São \"Paulo\"");
        assert_eq!(parse_place("{\"results\":[{\"name\":\"Oslo", EGYPT), None);
    }

    /// A PC in Egypt in December.
    const EGYPT: PcClock = PcClock {
        now: 120,
        january: 120,
        july: 180,
        month: 12,
    };
    /// What the service answers for "Dokki": the district of Cairo comes third.
    const DOKKI: &str = r#"{"results":[
        {"name":"Dokki","latitude":37.3,"longitude":68.2,"country_code":"TJ","timezone":"Asia/Dushanbe","country":"Tajikistan"},
        {"name":"Dokki","latitude":61.0,"longitude":9.9,"country_code":"NO","timezone":"Europe/Oslo","country":"Norway"},
        {"name":"Dokki","latitude":30.0,"longitude":31.2,"country_code":"EG","timezone":"Africa/Cairo","country":"Egypt"}
        ],"generationtime_ms":0.9}"#;

    #[test]
    fn the_result_on_the_pcs_own_clock_is_the_one_meant() {
        let label = |now| {
            let pc = PcClock { now, ..EGYPT };
            parse_place(DOKKI, pc).unwrap().label()
        };
        assert_eq!(label(120), "Dokki, Egypt");
        assert_eq!(label(60), "Dokki, Norway");
        assert_eq!(label(-300), "Dokki, Tajikistan", "none: the first");
        assert_eq!(parse_place(DOKKI, EGYPT).unwrap().zone, "Africa/Cairo");
        // The country is named as ROQA names it, or as the service does when ROQA has no name for its letters.
        let arabic = DOKKI.replace("Egypt", "مصر");
        assert_eq!(parse_place(&arabic, EGYPT).unwrap().area, "Egypt");
        let unlisted = DOKKI.replace("\"EG\"", "\"ZZ\"");
        assert_eq!(parse_place(&unlisted, EGYPT).unwrap().area, "Egypt");
    }

    #[test]
    fn requests_are_built_for_a_configured_city_only() {
        assert_eq!(geocode_path(""), None);
        assert_eq!(geocode_path("  \t"), None);
        assert_eq!(
            geocode_path(" São Paulo ").as_deref(),
            Some("/v1/search?count=10&format=json&name=S%C3%A3o%20Paulo")
        );
        assert_eq!(
            geocode_path("دقي").as_deref(),
            Some("/v1/search?count=10&format=json&language=ar&name=%D8%AF%D9%82%D9%8A")
        );
        let place = Place {
            lat: 300_444,
            lon: -12_005,
            detected: true,
            name: "x".into(),
            ..Place::default()
        };
        let path = forecast_path(&place);
        assert!(
            path.contains("daily=weather_code,temperature_2m_max,temperature_2m_min&")
                && path.contains("&forecast_days=5&forecast_hours=7&"),
            "{path}"
        );
        assert!(path.contains("latitude=30.04&longitude=-1.20&"), "{path}");
        assert_eq!(
            [-49, -50, 9_950, 99_999].map(fixed),
            ["0.00", "-0.01", "1.00", "10.00"]
        );
        assert!(!configured(false, " ") && configured(false, "Cairo") && configured(true, ""));
    }

    #[test]
    fn the_place_comes_from_the_device_then_a_held_place_then_the_city() {
        use Source::*;
        assert_eq!(sources(true, true, "Cairo"), [Detect, Known, City]);
        assert_eq!(sources(false, true, "Cairo"), [Known, City]);
        assert_eq!(sources(true, false, ""), [Detect]);
        assert_eq!(sources(false, false, "Cairo"), [City]);
        // Nothing configured: nothing to look up, so nothing to request.
        assert!(sources(false, false, "  ").is_empty());
    }

    fn ctx(wall: u64) -> Ctx {
        Ctx {
            enabled: true,
            configured: true,
            visible: true,
            open: false,
            tile: false,
            wall,
        }
    }
    fn report(at: u64) -> Report {
        Report {
            at,
            tenths: 200,
            code: 0,
            hi: 250,
            lo: 150,
            hours: vec![],
            days: vec![],
            night: false,
        }
    }
    fn place() -> Place {
        Place {
            lat: 300_444,
            lon: 312_357,
            detected: false,
            name: "Cairo".into(),
            area: "Egypt".into(),
            zone: "Africa/Cairo".into(),
            foreign: false,
        }
    }

    #[test]
    fn rain_soon_says_when_the_next_hour_turns_wet() {
        let hour = |hour, code| Hour {
            hour,
            tenths: 200,
            code,
            at: 0,
        };
        let mut forecast = report(0);
        forecast.hours = vec![hour(15, 61), hour(16, 61)];
        // A report cached before hours kept their start reads by the local clock; its key is the next hour of day.
        assert_eq!(
            rain_soon(&forecast, 0, 14, 20),
            Some((15, "Rain in 40 min".into()))
        );
        // Raining already, or a dry next hour: nothing to say.
        forecast.code = 63;
        assert_eq!(rain_soon(&forecast, 0, 14, 20), None);
        assert_eq!(rain_soon(&forecast, 0, 15, 0), None);
        forecast.hours = vec![hour(0, 95)];
        forecast.code = 0;
        assert_eq!(
            rain_soon(&forecast, 0, 23, 59),
            Some((0, "Rain in 1 min".into()))
        );
        forecast.hours = vec![hour(15, 3)];
        assert_eq!(rain_soon(&forecast, 0, 14, 20), None);
    }

    #[test]
    fn rain_soon_counts_to_the_wet_hours_own_unix_start() {
        const WALL: u64 = 1_800_000_000; // on an hour (a multiple of 3600)
        let row = |at, code| Hour {
            hour: 0, // the clock the wall stands for is not read
            tenths: 200,
            code,
            at,
        };
        let mut forecast = report(0);
        forecast.code = 0;
        forecast.hours = vec![row(WALL + 3600, 61), row(WALL + 7200, 61)];
        // 20 minutes in: 40 minutes to the wet hour, keyed by its start whatever the local clock says.
        let at = WALL + 20 * 60;
        let said = Some((WALL + 3600, "Rain in 40 min".to_owned()));
        assert_eq!(rain_soon(&forecast, at, 3, 59), said);
        assert_eq!(rain_soon(&forecast, at, 14, 20), said);
        // Seconds round up, and an hour start still ahead by a full hour counts.
        assert_eq!(
            rain_soon(&forecast, at + 30, 0, 0).unwrap().1,
            "Rain in 40 min"
        );
        assert_eq!(
            rain_soon(&forecast, WALL, 0, 0).unwrap().1,
            "Rain in 60 min"
        );
        // The wet hour is more than an hour off, or has begun: not soon.
        assert_eq!(rain_soon(&forecast, WALL - 1, 0, 0), None);
        // Once the wet hour holds the wall, it is raining now; the next wet one is not an arrival.
        assert_eq!(rain_soon(&forecast, WALL + 3600 + 60, 0, 0), None);
        // The hour now, when the report holds it, decides over the report's own code.
        forecast.hours = vec![row(WALL, 0), row(WALL + 3600, 61)];
        forecast.code = 63;
        assert_eq!(rain_soon(&forecast, at, 0, 0), said);
        forecast.hours = vec![row(WALL, 63), row(WALL + 3600, 61)];
        forecast.code = 0;
        assert_eq!(rain_soon(&forecast, at, 0, 0), None);
    }

    #[test]
    fn nothing_is_asked_unless_configured_enabled_and_shown() {
        let t0 = Instant::now();
        let feed = Feed::new(None, None, false);
        assert!(feed.wants(&ctx(0), t0, || false));
        for off in [
            Ctx {
                enabled: false,
                ..ctx(0)
            },
            Ctx {
                configured: false,
                ..ctx(0)
            },
            Ctx {
                visible: false,
                ..ctx(0)
            },
            Ctx {
                visible: false,
                open: true,
                ..ctx(0)
            },
        ] {
            assert!(!feed.wants(&off, t0, || false));
        }
    }

    #[test]
    fn open_refetches_after_an_hour_and_the_background_after_three() {
        let t0 = Instant::now();
        let feed = Feed::new(Some(place()), Some(report(10_000)), false);
        let open = |wall| Ctx {
            open: true,
            ..ctx(wall)
        };
        assert!(!feed.wants(&open(10_000 + 3599), t0, || false));
        assert!(feed.wants(&open(10_000 + 3600), t0, || false));
        assert!(
            feed.wants(&open(10_000 + 3600), t0, || true),
            "open ignores idle"
        );
        let wall = |secs: u64| ctx(10_000 + secs);
        assert!(!feed.wants(&wall(3 * 3600 - 1), t0, || false));
        assert!(feed.wants(&wall(3 * 3600), t0, || false));
        assert!(
            !feed.wants(&wall(3 * 3600), t0, || true),
            "idle: no background fetch"
        );
        // The idle probe is not even made while the data is fresh.
        assert!(!feed.wants(&wall(60), t0, || panic!("asked")));
        // A report from the future (clock set back) is refetched.
        assert!(feed.wants(&ctx(5), t0, || false));
    }

    #[test]
    fn a_dock_tile_alone_keeps_data_an_hour_old_only_while_the_user_is_around() {
        let t0 = Instant::now();
        let feed = Feed::new(Some(place()), Some(report(10_000)), false);
        let tile = |secs: u64| Ctx {
            tile: true,
            ..ctx(10_000 + secs)
        };
        assert!(!feed.wants(&tile(3599), t0, || false));
        assert!(feed.wants(&tile(2 * 3600), t0, || false), "user around");
        assert!(
            !feed.wants(&tile(2 * 3600), t0, || true),
            "idle: asks nothing"
        );
        let page = Ctx {
            open: true,
            ..tile(2 * 3600)
        };
        assert!(
            feed.wants(&page, t0, || true),
            "an open notch page ignores idle"
        );
        assert!(
            !feed.wants(&ctx(10_000 + 2 * 3600), t0, || false),
            "no tile: still the three hour rhythm"
        );
    }

    #[test]
    fn a_manual_refresh_waits_for_the_running_read_and_the_cooldown_and_clears_the_back_off() {
        let t0 = Instant::now();
        let mut feed = Feed::new(Some(place()), Some(report(1)), false);
        let first = feed.refresh_now(t0, false, "Cairo", true).expect("a job");
        assert!(
            feed.refresh_now(t0, false, "Cairo", true).is_none(),
            "one runs"
        );
        let fail = Outcome {
            place: None,
            missed: false,
            result: Err(Fail::Network),
        };
        assert!(feed.finish(first.id, fail, t0 + Duration::from_secs(5)));
        let now = t0 + Duration::from_secs(10);
        assert!(
            !feed.wants(&ctx(1 + 4 * 3600), now, || false),
            "passive back-off"
        );
        assert!(
            feed.refresh_now(now, false, "Cairo", true).is_none(),
            "inside 30 s"
        );
        let later = t0 + Duration::from_secs(31);
        let job = feed
            .refresh_now(later, false, "Cairo", true)
            .expect("after the cooldown");
        assert!(feed.fetching() && job.id > first.id);
        // An answer of the older job is ignored; the new one lands.
        let old = Outcome {
            place: None,
            missed: false,
            result: Ok(Some(report(2))),
        };
        assert!(!feed.finish(first.id, old, later));
        assert_eq!(feed.report.as_ref().map(|r| r.at), Some(1));
        let late = t0 + Duration::from_secs(40);
        assert!(feed.finish(
            job.id,
            Outcome {
                place: None,
                missed: false,
                result: Ok(Some(report(3)))
            },
            late
        ));
        assert_eq!(feed.report.as_ref().map(|r| r.at), Some(3));
        // A read given up on (past `DEAD`) does not block a Refresh once the cooldown passed.
        let stuck = t0 + Duration::from_secs(100);
        assert!(feed.refresh_now(stuck, false, "Cairo", true).is_some());
        assert!(
            feed.refresh_now(stuck + DEAD, false, "Cairo", true)
                .is_some()
        );
    }

    #[test]
    fn the_card_status_and_refresh_follow_the_state() {
        let t0 = Instant::now();
        let wall = 10_000_000;
        let at = |age: u64| Feed::new(Some(place()), Some(report(wall - age)), false);
        // W1: fresh, no status, no Refresh.
        let fresh = at(59 * 60);
        assert_eq!(
            (fresh.status(wall, t0), fresh.refresh_shown(wall)),
            (None, false)
        );
        // W2: stale, the age wording of Limits.
        for (age, text) in [
            (61 * 60, "Updated 1 h ago"),
            (3 * 3600, "Updated 3 h ago"),
            (2 * 86_400, "Updated 48 h ago"),
        ] {
            let feed = at(age);
            assert_eq!(feed.status(wall, t0).as_deref(), Some(text));
            assert!(feed.refresh_shown(wall));
        }
        // W3: a read runs, the report is kept.
        let mut updating = at(2 * 3600);
        updating.start(t0, false, "Cairo", true);
        assert_eq!(updating.status(wall, t0).as_deref(), Some("Updating..."));
        // W4: failed with a kept report, in minutes then hours.
        let mut failed = at(10 * 60);
        let job = failed.start(t0, false, "Cairo", true);
        let fail = Outcome {
            place: None,
            missed: false,
            result: Err(Fail::Network),
        };
        failed.finish(job.id, fail, t0);
        for (secs, text) in [
            (23 * 60, "Failed, 23 min ago"),
            (2 * 3600, "Failed, 2 h ago"),
        ] {
            let now = t0 + Duration::from_secs(secs);
            assert_eq!(failed.status(wall, now).as_deref(), Some(text));
        }
        assert!(failed.refresh_shown(wall), "fresh data but a failed read");
        // W5 to W7: no report; the page offers Refresh (busy while a read runs) or Set city.
        let label = |h: u8| h.to_string();
        let page = |feed: &Feed, configured| {
            view(feed, configured, false, (wall, 0, 0, t0), &label).action
        };
        let mut none = Feed::new(None, None, false);
        assert!(none.status(wall, t0).is_none() && none.refresh_shown(wall));
        assert_eq!(page(&none, true), Action::Refresh(false));
        assert_eq!(page(&none, false), Action::SetCity);
        let job = none.start(t0, false, "Cairo", true);
        assert_eq!(page(&none, true), Action::Refresh(true));
        none.finish(
            job.id,
            Outcome {
                place: None,
                missed: false,
                result: Err(Fail::Data),
            },
            t0,
        );
        assert_eq!(page(&none, true), Action::Refresh(false));
        let job = none.start(t0, false, "Cairo", true);
        none.finish(
            job.id,
            Outcome {
                place: None,
                missed: false,
                result: Err(Fail::Unlocated),
            },
            t0,
        );
        assert_eq!(page(&none, true), Action::SetCity);
        // The notch footer reads the failure too.
        let footer = view(
            &failed,
            true,
            false,
            (wall, 0, 0, t0 + Duration::from_secs(23 * 60)),
            &label,
        )
        .footer;
        assert_eq!(footer, "Open-Meteo · offline");
    }

    #[test]
    fn a_report_six_hours_old_reads_stale() {
        let wall = 10_000_000;
        let label = |h: u8| h.to_string();
        let page = |feed: &Feed| view(feed, true, false, (wall, 0, 0, Instant::now()), &label);
        let at = |age: u64| Feed::new(Some(place()), Some(report(wall - age)), false);
        let fresh = page(&at(5 * 3600));
        assert!(!fresh.stale);
        assert_eq!(
            (fresh.cond.as_str(), fresh.range.as_str()),
            ("Clear", "H 25°  L 15°")
        );
        let stale = page(&at(7 * 3600));
        assert!(stale.stale && stale.range.is_empty() && stale.hours.is_empty());
        assert_eq!(stale.cond, "From 7 h ago");
        assert!(page(&at(6 * 3600)).stale, "the boundary is stale");
        assert!(!page(&at(6 * 3600 - 1)).stale);
        assert_eq!(page(&at(50 * 3600)).cond, "From 2 d ago");
    }

    #[test]
    fn rain_from_names_the_first_wet_hour_the_tile_shows() {
        const WALL: u64 = 1_800_000_000; // on an hour
        let row = |n: u64, code| Hour {
            hour: (13 + n) as u8,
            tenths: 200,
            code,
            at: WALL + n * 3600,
        };
        let pm = |h: u8| format!("{} pm", h - 12);
        let mut forecast = report(WALL);
        let at = WALL + 20 * 60;
        // Dry now, the 2nd hour ahead is wet.
        forecast.hours = vec![row(0, 0), row(1, 0), row(2, 61), row(3, 0)];
        assert_eq!(
            rain_from(&forecast, at, 0, &pm).as_deref(),
            Some("Rain from 3 pm")
        );
        // A 24-hour locale: the tile's own label.
        let clock = |h: u8| format!("{h}:00");
        assert_eq!(
            rain_from(&forecast, at, 0, &clock).as_deref(),
            Some("Rain from 15:00")
        );
        // Raining now: the condition word says it.
        forecast.hours[0].code = 63;
        assert_eq!(rain_from(&forecast, at, 0, &pm), None);
        // Nothing wet in the hours shown; a 5th hour ahead is past the tile.
        forecast.hours = (0..=5)
            .map(|n| row(n, if n == 5 { 61 } else { 0 }))
            .collect();
        assert_eq!(rain_from(&forecast, at, 0, &pm), None);
        let feed = Feed::new(Some(place()), Some(forecast.clone()), false);
        let page = view(&feed, true, false, (at, 0, 0, Instant::now()), &pm);
        assert_eq!(page.cond, "Rain from 6 pm");
        assert_eq!(band(&forecast, at, 0, false, &pm).len(), 4);
        // Only two hours left: the rule reads what is there.
        forecast.hours = vec![row(0, 0), row(1, 0), row(2, 95)];
        assert_eq!(
            rain_from(&forecast, at, 0, &pm).as_deref(),
            Some("Rain from 3 pm")
        );
        // The page: primary-ink rain line while fresh, the age line once stale.
        let place = || Some(place());
        let page = |age: u64, forecast: &Report| {
            let mut forecast = forecast.clone();
            forecast.at = at - age;
            let feed = Feed::new(place(), Some(forecast), false);
            view(&feed, true, false, (at, 0, 0, Instant::now()), &pm)
        };
        let fresh = page(0, &forecast);
        assert_eq!(fresh.cond, "Rain from 3 pm");
        let stale = page(TILE_STALE, &forecast);
        assert!(stale.cond.starts_with("From "));
        forecast.hours[2].code = 0;
        let dry = page(0, &forecast);
        assert_eq!(dry.cond, "Clear");
    }

    #[test]
    fn a_picked_day_reads_its_forecast_tomorrow_to_four_days_ahead() {
        let today = 20_000;
        let mut data = report(0);
        data.days = (1..=6)
            .map(|ahead| Day {
                day: today + ahead,
                hi: 240,
                lo: 150,
                code: 61,
            })
            .collect();
        let today = i64::from(today);
        let row = |day: i64| day_forecast(&data, day, today, false);
        assert_eq!(row(today + 1).as_deref(), Some("Rain\tH 24°  L 15°"));
        assert!(row(today + 4).is_some());
        assert_eq!(
            day_forecast(&data, today + 1, today, true).as_deref(),
            Some("Rain\tH 75°  L 59°")
        );
        // Today (the page hero has it), past days, +5 and later: no row; nor a day the report lacks.
        for day in [today, today - 1, today + 5, today + 6] {
            assert_eq!(row(day), None, "{}", day - today);
        }
        data.days.remove(1);
        assert_eq!(day_forecast(&data, today + 2, today, false), None);
    }

    #[test]
    fn the_footer_reads_offline_by_the_reports_age() {
        let wall = 10_000_000;
        let t0 = Instant::now();
        let label = |h: u8| h.to_string();
        let footer = |fail: Fail| {
            let mut feed = Feed::new(Some(place()), Some(report(wall - 9 * 3600)), false);
            let job = feed.start(t0, false, "Cairo", true);
            let outcome = Outcome {
                place: None,
                missed: false,
                result: Err(fail),
            };
            feed.finish(job.id, outcome, t0);
            let now = t0 + Duration::from_secs(23 * 60);
            view(&feed, true, false, (wall, 0, 0, now), &label).footer
        };
        assert_eq!(footer(Fail::Network), "Open-Meteo · offline, 9 h ago");
        assert_eq!(footer(Fail::Data), "Open-Meteo · failed, 23 min ago");
    }

    #[test]
    fn the_tile_reads_a_temperature_only_under_six_hours() {
        let wall = 10_000_000;
        let at = |age: u64| Feed::new(Some(place()), Some(report(wall - age)), false);
        assert!(at(6 * 3600 - 1).tile_reads(wall));
        assert!(!at(6 * 3600).tile_reads(wall));
        assert!(!Feed::new(None, None, false).tile_reads(wall));
    }

    #[test]
    fn the_hour_band_drops_hours_that_have_begun() {
        let hour = |hour| Hour {
            hour,
            tenths: 0,
            code: 0,
            at: 0,
        };
        // Fetched at 14:20 local (UTC+2:30 shifts a :30 offset): the band is 15, 16, 17, 18.
        let offset = 150;
        let at = 14 * 3600 + 20 * 60 - 150 * 60;
        let mut data = report(at);
        data.hours = vec![hour(15), hour(16), hour(17), hour(18)];
        let starts = |wall: u64| ahead(&data, wall, offset).first().map(|h| h.hour);
        assert_eq!(starts(at), Some(15));
        assert_eq!(starts(at + 39 * 60), Some(15), "14:20 to 14:59 same hour");
        assert_eq!(starts(at + 3600), Some(16), "15:20: 15 has begun");
        assert_eq!(ahead(&data, at + 3 * 3600, offset).len(), 1);
        assert!(
            ahead(&data, at + 4 * 3600, offset).is_empty(),
            "empty band, no block"
        );
        assert!(ahead(&data, at + 40 * 3600, offset).is_empty());
        // Across midnight: fetched 23:10, at 00:10 the 00 entry has begun.
        let late = 23 * 3600 + 10 * 60;
        let mut data = report(late);
        data.hours = vec![hour(0), hour(1)];
        assert_eq!(
            ahead(&data, late + 3600, 0).first().map(|h| h.hour),
            Some(1)
        );
        // A clock set back never shows more than there is.
        assert_eq!(ahead(&data, 0, 0).len(), 2);
    }

    #[test]
    fn hours_keep_their_real_start_so_a_gap_or_another_zone_still_counts_right() {
        // Cairo, UTC+2: 15:00 local on 2026-11-12 (day 20769) is 13:00 UTC.
        let zoned = FORECAST.replace("\"timezone\"", "\"utc_offset_seconds\":7200,\"timezone\"");
        let start = |hour: u64| 20_769 * 86_400 + (hour - 2) * 3600;
        let report = parse_forecast(&zoned, 1000).unwrap();
        let begins: Vec<_> = report.hours.iter().map(|h| h.at).collect();
        assert_eq!(
            begins,
            [
                start(15),
                start(16),
                start(17),
                start(18),
                start(19),
                start(20)
            ]
        );
        // The user's own offset (any) never matters once the starts are known.
        let starts = |report: &Report, wall| {
            ahead(report, wall, -300)
                .iter()
                .map(|h| h.hour)
                .collect::<Vec<_>>()
        };
        assert_eq!(starts(&report, start(15) + 1800), [16, 17, 18, 19, 20]);
        assert_eq!(
            starts(&report, start(16)),
            [17, 18, 19, 20],
            "16:00 has begun"
        );
        assert!(starts(&report, start(20)).is_empty());
        // A row with no reading leaves a gap, and the hour after it is not mistaken for the missing one.
        let gap = parse_forecast(&zoned.replace("25.1", "null"), 1000).unwrap();
        assert_eq!(
            gap.hours.iter().map(|h| h.hour).collect::<Vec<_>>(),
            [16, 17, 18, 19, 20, 21]
        );
        assert_eq!(starts(&gap, start(15) + 1800), [16, 17, 18, 19, 20, 21]);
        // A reply without an offset reads by position, as a report cached before the starts were kept does.
        let plain = parse_forecast(FORECAST, 1000).unwrap();
        assert!(plain.hours.iter().all(|h| h.at == 0));
        let old = Report::from_line("1800000000,200,0,250,150,15:-5:61,16:-4:61").unwrap();
        assert_eq!(old.hours.iter().map(|h| h.at).collect::<Vec<_>>(), [0, 0]);
        assert_eq!(Report::from_line(&report.to_line()), Some(report));
    }

    #[test]
    fn a_failed_read_for_a_new_place_drops_the_old_places_forecast_but_keeps_the_place() {
        let t0 = Instant::now();
        let mut feed = Feed::new(Some(place()), Some(report(1)), false);
        let moved = Place {
            lat: place().lat + 20_000,
            name: "Alexandria".into(),
            ..place()
        };
        let job = feed.start(t0, true, "", true);
        let fail = Outcome {
            place: Some(moved.clone()),
            missed: false,
            result: Err(Fail::Network),
        };
        assert!(feed.finish(job.id, fail, t0));
        assert!(feed.report.is_none(), "no old city under the new name");
        assert_eq!(feed.place, Some(moved), "Prayer keeps the coordinates");
        // The same spot (a detection that only jitters) keeps its report through a failure.
        let mut feed = Feed::new(Some(place()), Some(report(1)), false);
        let near = Place {
            lat: place().lat + 12,
            ..place()
        };
        let job = feed.start(t0, true, "", true);
        let fail = Outcome {
            place: Some(near),
            missed: false,
            result: Err(Fail::Network),
        };
        assert!(feed.finish(job.id, fail, t0));
        assert!(feed.report.is_some());
    }

    #[test]
    fn failures_back_off_fifteen_minutes_then_an_hour_and_success_resets() {
        let t0 = Instant::now();
        let mut feed = Feed::new(Some(place()), None, false);
        let fail = |feed: &mut Feed, now| {
            let job = feed.start(now, false, "Cairo", true);
            feed.finish(
                job.id,
                Outcome {
                    place: None,
                    missed: false,
                    result: Err(Fail::Network),
                },
                now,
            )
        };
        assert!(fail(&mut feed, t0));
        let wants =
            |feed: &Feed, secs| feed.wants(&ctx(0), t0 + Duration::from_secs(secs), || false);
        assert!(!wants(&feed, 15 * 60 - 1) && wants(&feed, 15 * 60));
        assert!(fail(&mut feed, t0 + Duration::from_secs(900)));
        assert!(!wants(&feed, 900 + 3599) && wants(&feed, 900 + 3600));
        assert!(fail(&mut feed, t0 + Duration::from_secs(5000)));
        assert!(!wants(&feed, 5000 + 3599), "it stays at an hour");
        assert_eq!(feed.last_fail, Some(Fail::Network));
        let job = feed.start(t0 + Duration::from_secs(9000), false, "Cairo", true);
        let ok = Outcome {
            place: Some(place()),
            missed: false,
            result: Ok(Some(report(1))),
        };
        assert!(feed.finish(job.id, ok, t0 + Duration::from_secs(9001)));
        assert!(feed.last_fail.is_none() && feed.report.is_some());
        assert!(feed.wants(&ctx(1 + 3 * 3600), t0 + Duration::from_secs(9002), || false));
    }

    #[test]
    fn expired_request_surfaces_failure_and_rejects_a_late_answer() {
        let now = Instant::now();
        let mut feed = Feed::new(None, None, false);
        let first = feed.start(now, false, "Cairo", true);
        feed.expire(now + DEAD - Duration::from_secs(1));
        assert!(feed.fetching());
        feed.expire(now + DEAD);
        assert!(!feed.fetching());
        assert_eq!(feed.last_fail, Some(Fail::Network));
        assert!(!feed.wants(&ctx(0), now + DEAD, || false));
        assert!(feed.wants(&ctx(0), now + DEAD + backoff(1), || false));
        let late = Outcome {
            place: None,
            missed: false,
            result: Ok(Some(report(1))),
        };
        assert!(!feed.finish(first.id, late, now + DEAD));
    }

    #[test]
    fn detection_runs_first_and_falls_back_to_the_held_place() {
        let t0 = Instant::now();
        let detected = Place {
            detected: true,
            ..place()
        };
        // A fresh session re-detects once; the held place is the fallback, before the typed city.
        let mut feed = Feed::new(Some(detected.clone()), None, true);
        let job = feed.start(t0, true, "", true);
        assert!(job.detect && job.known == Some(detected.clone()));
        let ok = Outcome {
            place: Some(detected.clone()),
            missed: false,
            result: Ok(Some(report(1))),
        };
        feed.finish(job.id, ok, t0);
        let again = feed.start(t0, true, "", true);
        assert!(!again.detect, "once located it is not asked again");
        assert_eq!(again.known, Some(detected));
        // A geocoded place is retried for detection and kept as the fallback.
        let mut feed = Feed::new(Some(place()), None, true);
        let job = feed.start(t0, true, "Cairo", true);
        assert!(job.detect && job.known == Some(place()));
        // Detection off: the held place is just reused.
        let job = Feed::new(Some(place()), None, false).start(t0, false, "Cairo", true);
        assert!(!job.detect && job.known.is_some());
        // Not located at all: the place and report go, and the page says so.
        let mut feed = Feed::new(Some(place()), Some(report(1)), false);
        let job = feed.start(t0, false, "Cairo", true);
        feed.finish(
            job.id,
            Outcome {
                place: None,
                missed: false,
                result: Err(Fail::Unlocated),
            },
            t0,
        );
        assert!(feed.place.is_none() && feed.report.is_none());
        let label = |h: u8| h.to_string();
        let page = view(&feed, true, false, (0, 0, 0, Instant::now()), &label);
        assert_eq!(page.action, Action::SetCity);
        assert_eq!(page.message, Some("Location not found"));
    }

    #[test]
    fn a_city_kept_without_its_zone_is_looked_up_once_more_and_stays_if_that_fails() {
        let t0 = Instant::now();
        let old = Place {
            zone: String::new(),
            area: String::new(),
            ..place()
        };
        let mut feed = Feed::new(Some(old.clone()), None, false);
        assert!(!feed.placed(), "Prayer alone asks for it too");
        let job = feed.start(t0, false, "Cairo", false);
        assert_eq!(job.known, None);
        let fail = Outcome {
            place: None,
            missed: false,
            result: Err(Fail::Network),
        };
        assert!(feed.finish(job.id, fail, t0));
        assert_eq!(feed.place, Some(old));
        let job = feed.start(t0, false, "Cairo", false);
        let ok = Outcome {
            place: Some(place()),
            missed: false,
            result: Ok(None),
        };
        assert!(feed.finish(job.id, ok, t0) && feed.placed());
        assert_eq!(feed.start(t0, false, "Cairo", false).known, Some(place()));
    }

    /// A feed that found `place` this session, with a fresh report, and what `run` answers when a lookup fails.
    fn found(t0: Instant) -> (Feed, Outcome) {
        let here = Place {
            detected: true,
            ..place()
        };
        let mut feed = Feed::new(None, None, true);
        let job = feed.start(t0, true, "", true);
        let ok = Outcome {
            place: Some(here.clone()),
            missed: false,
            result: Ok(Some(report(1000))),
        };
        assert!(feed.finish(job.id, ok, t0) && feed.placed());
        let miss = Outcome {
            place: Some(here),
            missed: true,
            result: Ok(None),
        };
        (feed, miss)
    }

    #[test]
    fn a_resume_or_another_zone_finds_the_place_again_with_weather_off_too() {
        let t0 = Instant::now();
        for zone in [false, true] {
            let (mut feed, _) = found(t0);
            assert!(!feed_wanted(false, true, feed.placed()));
            assert!(!feed.wants(&ctx(1000), t0, || false));
            feed.moved(t0, zone);
            // Due at once, however fresh the report; the held place serves until the answer.
            assert!(feed_wanted(false, true, feed.placed()) && feed.place.is_some());
            assert!(feed.wants(&ctx(1000), t0, || false));
            let job = feed.start(t0, true, "", false);
            assert!(job.detect && !job.forecast);
            // The other windows' word of the same resume leaves the lookup alone.
            feed.moved(t0 + Duration::from_secs(1), false);
            let there = Outcome {
                place: Place::located(48.86, 2.35),
                missed: false,
                result: Ok(None),
            };
            assert!(feed.finish(job.id, there, t0));
            assert!(feed.placed() && !feed.take_lost());
            assert!(feed.place.as_ref().is_some_and(|p| p.lat == 488_600));
            assert!(feed.report.is_none(), "the old place's weather goes");
        }
    }

    #[test]
    fn a_zone_change_during_a_lookup_drops_its_answer() {
        let t0 = Instant::now();
        let (mut feed, miss) = found(t0);
        feed.moved(t0, false);
        let job = feed.start(t0, true, "", false);
        feed.moved(t0, true);
        assert!(!feed.finish(job.id, miss, t0) && !feed.placed());
    }

    #[test]
    fn a_failed_lookup_keeps_the_place_says_so_once_after_a_zone_change_and_gives_up() {
        let t0 = Instant::now();
        for zone in [false, true] {
            let (mut feed, miss) = found(t0);
            let held = feed.place.clone();
            feed.moved(t0, zone);
            let job = feed.start(t0, true, "Paris", false);
            assert!(feed.finish(job.id, miss, t0));
            assert!(feed.place == held && feed.report.is_some());
            assert_eq!(
                feed.take_lost(),
                zone,
                "only another zone makes it doubtful"
            );
            // One more try after the back-off, silent; then the next resume asks.
            assert!(!feed.wants(&ctx(1000), t0, || false));
            let later = t0 + backoff(1);
            assert!(feed.wants(&ctx(1000), later, || false));
            let job = feed.start(later, true, "Paris", false);
            feed.request_failed(job.id, later);
            assert!(feed.placed() && feed.place == held && !feed.take_lost());
        }
    }

    #[test]
    fn the_page_says_what_is_missing_and_formats_what_is_there() {
        let label = |hour: u8| format!("{hour}h");
        let empty = Feed::new(None, None, false);
        assert_eq!(
            view(&empty, false, false, (0, 0, 0, Instant::now()), &label).message,
            Some("Set a city for local weather")
        );
        assert_eq!(
            view(&empty, true, false, (0, 0, 0, Instant::now()), &label).message,
            Some("Loading the weather.")
        );
        assert_eq!(
            view(&empty, false, false, (0, 0, 0, Instant::now()), &label).action,
            Action::SetCity
        );
        assert_eq!(
            view(&empty, true, false, (0, 0, 0, Instant::now()), &label).action,
            Action::Refresh(false)
        );
        let mut failed = Feed::new(None, None, false);
        let job = failed.start(Instant::now(), false, "x", true);
        failed.finish(
            job.id,
            Outcome {
                place: None,
                missed: false,
                result: Err(Fail::Data),
            },
            Instant::now(),
        );
        assert_eq!(
            view(&failed, true, false, (0, 0, 0, Instant::now()), &label).message,
            Some("No weather yet. Trying again soon.")
        );

        assert_eq!(
            view(&failed, true, false, (0, 0, 0, Instant::now()), &label).action,
            Action::Refresh(false)
        );
        let revision = failed.rev;
        failed.start(Instant::now() + Duration::from_secs(900), false, "x", true);
        assert_ne!(failed.rev, revision);
        let retrying = view(&failed, true, false, (0, 0, 0, Instant::now()), &label);
        assert_eq!(retrying.message, Some("Trying again now."));
        assert_eq!(retrying.action, Action::Refresh(true));

        let mut data = report(1_000);
        data.hours = vec![Hour {
            hour: 15,
            tenths: -55,
            code: 61,
            at: 1_000 + 3 * 3600, // still ahead of the page's wall
        }];
        let feed = Feed::new(Some(place()), Some(data), false);
        let page = view(
            &feed,
            true,
            false,
            (1_000 + 2 * 3600 + 5, 0, 0, Instant::now()),
            &label,
        );
        assert_eq!(page.action, Action::None);
        assert_eq!(
            (page.title.as_str(), page.temp.as_str(), page.range.as_str()),
            ("Cairo", "20°", "H 25°  L 15°")
        );
        assert_eq!(page.footer, "Open-Meteo · updated 2 h ago");
        assert_eq!(
            (
                page.hours[0].label.as_str(),
                page.hours[0].temp.as_str(),
                page.hours[0].icon
            ),
            ("15h", "-5°", Icon::Rain)
        );
        let fahrenheit = view(&feed, true, true, (1_000, 0, 0, Instant::now()), &label);
        assert_eq!(
            (fahrenheit.temp.as_str(), fahrenheit.range.as_str()),
            ("68°", "H 77°  L 59°")
        );
        assert_eq!(fahrenheit.footer, "Open-Meteo", "fresh data shows no age");
        assert_eq!(
            (
                degrees(-5, false),
                degrees(-6, false),
                degrees(0, true),
                degrees(-400, true)
            ),
            (0, -1, 32, -40)
        );
        assert_eq!(age_text(3599), None);
        assert_eq!(age_text(7200).as_deref(), Some("2 h ago"));
        assert_eq!(age_text(3 * 86_400).as_deref(), Some("3 d ago"));
    }

    #[test]
    fn units_default_by_region_and_round_trip_their_keys() {
        assert!(
            Units::Auto.fahrenheit("US")
                && !Units::Auto.fahrenheit("EG")
                && !Units::Auto.fahrenheit("")
        );
        assert!(!Units::Celsius.fahrenheit("US") && Units::Fahrenheit.fahrenheit("EG"));
        for units in Units::ALL {
            assert_eq!(Units::from_key(units.key()), Some(units));
        }
        assert_eq!(Units::from_key("k"), None);
    }

    #[test]
    fn the_cache_lines_round_trip_and_reject_junk() {
        let mut data = report(1_800_000_000);
        data.hours = vec![
            Hour {
                hour: 0,
                tenths: -3,
                code: 3,
                at: 0,
            },
            Hour {
                hour: 23,
                tenths: 301,
                code: 95,
                at: 0,
            },
        ];
        assert_eq!(Report::from_line(&data.to_line()), Some(data));
        // The days ride after a `;`; an old line has none, and a junk days part keeps the rest.
        let mut days = report(1_800_000_000);
        days.days = vec![
            Day {
                day: 20_789,
                hi: 300,
                lo: 190,
                code: 0,
            },
            Day {
                day: 20_790,
                hi: -28,
                lo: -180,
                code: 2,
            },
        ];
        assert_eq!(
            days.to_line(),
            "1800000000,200,0,250,150;20789:300:190:0,20790:-28:-180:2"
        );
        assert_eq!(Report::from_line(&days.to_line()), Some(days));
        let old = "1800000000,200,0,250,150,15:-5:61";
        assert_eq!(
            Report::from_line(old).map(|r| (r.hours.len(), r.days.len())),
            Some((1, 0))
        );
        let junk = Report::from_line("1800000000,200,0,250,150;1:2:3:100,x").unwrap();
        assert!(junk.days.is_empty() && junk.hi == 250);
        assert_eq!(
            Report::from_line("1,2,3,4,5"),
            Some(Report {
                at: 1,
                tenths: 2,
                code: 3,
                hi: 4,
                lo: 5,
                hours: vec![],
                days: vec![],
                night: false,
            })
        );
        for bad in [
            "",
            "1,2,3,4",
            "1,2,100,4,5",
            "1,2,3,4,5,24:1:1",
            "1,2,3,4,5,1:1",
            "a,2,3,4,5",
        ] {
            assert_eq!(Report::from_line(bad), None, "{bad:?}");
        }
    }
}
