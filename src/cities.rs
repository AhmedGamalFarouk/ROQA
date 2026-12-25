//! The city list ROQA carries (GeoNames, CC BY 4.0, see `assets/cities/PROVENANCE.md`), and the place a typed city
//! becomes. A typed city is looked for here first, so it is found without the web, by its everyday and Arabic
//! spellings, and in the right country. Pure: `cities_os` unpacks the list and splits accents from letters. The list
//! is written by the test in `cities/rebuild.rs`.

use crate::weather::MAX_CITY;
use std::cmp::Reverse;

#[cfg(test)]
mod rebuild;

/// `Africa/Cairo 120 180` a line: a time zone and its clock in minutes from UTC, in January and in July. The list
/// names a zone by its line here.
const ZONES: &str = include_str!("../assets/cities/zones.txt");
/// `EG Egypt` a line.
const COUNTRIES: &str = include_str!("../assets/cities/countries.txt");

/// A city on the PC's own clock counts as this many times its size: a PC in Lebanon means its own Tripoli, and still no
/// village stands before Riyadh.
const NEAR: u64 = 50;

/// So many times its size a city counts for the spelling that was typed, `whole` or only its start, its `main` name or
/// another. GeoNames keeps old and foreign names too: "cai" is the whole of one of Cadiz's and starts one of Haifa's,
/// and means Cairo.
const fn worth(whole: bool, main: bool) -> u64 {
    match (whole, main) {
        (true, true) => 8000,
        (true, false) => 2000,
        (false, true) => 400,
        (false, false) => 1,
    }
}

/// A place in 1e-4 degrees (about 11 m), and whether the device located it (else it was looked up by name).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Place {
    pub lat: i32,
    pub lon: i32,
    pub detected: bool,
    pub name: String,
    /// Its country, after the region where two cities there share the name; empty when not known.
    pub area: String,
    /// Its time zone ("Africa/Cairo"); empty when not known.
    pub zone: String,
    /// Its clock was not the PC's when last looked at (`turned_foreign`).
    pub foreign: bool,
}

impl Place {
    pub fn new(name: &str, lat: f64, lon: f64, detected: bool) -> Option<Self> {
        let valid = lat.abs() <= 90.0 && lon.abs() <= 180.0 && !name.is_empty();
        valid.then(|| Self {
            lat: (lat * 1e4).round() as i32,
            lon: (lon * 1e4).round() as i32,
            detected,
            name: name.to_owned(),
            ..Self::default()
        })
    }
    /// A place the device reported: no name of its own until `named` gives it one.
    pub fn located(lat: f64, lon: f64) -> Option<Self> {
        Self::new("Current location", lat, lon, true)
    }
    /// The place where it is, by the name, country and clock of the city `near` it.
    pub fn named(self, near: Option<Self>) -> Self {
        match near {
            Some(Self {
                name, area, zone, ..
            }) => Self {
                name,
                area,
                zone,
                ..self
            },
            None => self,
        }
    }
    /// The place with its country: "Al Mansurah, Egypt".
    pub fn label(&self) -> String {
        joined([&self.name, &self.area])
    }
    /// A city kept before ROQA saved its time zone: it is looked up again, for it may be the wrong one.
    pub fn dated(&self) -> bool {
        !self.detected && self.zone.is_empty()
    }

    /// Compares the place's clock with the PC's again. True when they have just parted, which is said once: it is the
    /// wrong city of that name, or the PC has travelled.
    pub fn turned_foreign(&mut self, pc: PcClock) -> bool {
        let foreign = !same_clock(&self.zone, pc);
        !std::mem::replace(&mut self.foreign, foreign) && foreign
    }

    /// `lat,lon,detected,name`: the name last, so it may hold commas.
    pub fn to_line(&self) -> String {
        let detected = u8::from(self.detected);
        format!("{},{},{detected},{}", self.lat, self.lon, self.name)
    }
    pub fn from_line(line: &str) -> Option<Self> {
        let mut parts = line.splitn(4, ',');
        let (lat, lon) = (parts.next()?.parse().ok()?, parts.next()?.parse().ok()?);
        let detected = match parts.next()? {
            "0" => false,
            "1" => true,
            _ => return None,
        };
        let name = parts.next()?.trim();
        let ok = (-900_000..=900_000).contains(&lat) && (-1_800_000..=1_800_000).contains(&lon);
        (ok && !name.is_empty() && fits(name)).then(|| Self {
            lat,
            lon,
            detected,
            name: name.to_owned(),
            ..Self::default()
        })
    }
    /// `zone,foreign,area`, a line of its own beside `to_line`'s: an older ROQA skips it. None without a zone.
    pub fn area_line(&self) -> Option<String> {
        let foreign = u8::from(self.foreign);
        (!self.zone.is_empty()).then(|| format!("{},{foreign},{}", self.zone, self.area))
    }
    /// The place with what `area_line` kept; a junk line leaves it as it was.
    pub fn with_area_line(mut self, line: &str) -> Self {
        let mut parts = line.splitn(3, ',');
        if let (Some(zone), Some(foreign), Some(area)) = (parts.next(), parts.next(), parts.next())
            && clocks(zone).is_some()
            && fits(area)
        {
            (self.zone, self.area) = (zone.to_owned(), area.trim().to_owned());
            self.foreign = foreign == "1";
        }
        self
    }
}

fn fits(text: &str) -> bool {
    text.chars().count() <= MAX_CITY && !text.contains(char::is_control)
}

fn joined<const N: usize>(parts: [&str; N]) -> String {
    parts
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(", ")
}

/// The clock of `zone` in minutes from UTC, in winter and in summer; `None` for a zone ROQA does not know.
fn clocks(zone: &str) -> Option<[i32; 2]> {
    ZONES.lines().find_map(|line| {
        let (winter, summer) = line
            .strip_prefix(zone)?
            .strip_prefix(' ')?
            .split_once(' ')?;
        Some([winter.parse().ok()?, summer.parse().ok()?])
    })
}

/// This PC's clock in minutes from UTC: now, and in the middle of this year's January and July.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PcClock {
    pub now: i32,
    pub january: i32,
    pub july: i32,
    pub month: u32,
}

/// Whether `zone` shows the PC's time now. Summer time starts and ends on another day in each country, so in the months
/// around it one season's clock in common is enough. A zone ROQA does not know is not doubted.
pub fn same_clock(zone: &str, pc: PcClock) -> bool {
    clocks(zone).is_none_or(|[january, july]| match pc.month {
        12 | 1 | 2 => january == pc.now,
        5..=8 => july == pc.now,
        _ => january == pc.january || july == pc.july,
    })
}

/// The name of the country with these two letters.
pub fn country(code: &str) -> Option<&'static str> {
    COUNTRIES
        .lines()
        .find_map(|line| line.strip_prefix(code)?.strip_prefix(' '))
}

/// "The" in Arabic names, as people write it: a typed "Mansoura", "El Mansoura" and "Al-Mansurah" are one city.
const ARTICLES: [&str; 18] = [
    "al", "el", "ad", "ed", "ar", "er", "as", "es", "at", "et", "az", "ez", "an", "en", "ash",
    "esh", "ath", "adh",
];

/// How names are compared: small letters and digits alone, no accents, spaces or leading article, and one form for the
/// Arabic letters people write in several ways. `plain` is the name with its accents split off
/// (`cities_os::split_accents`). Empty for a script the list does not hold.
fn key(plain: &str) -> String {
    let mut key = String::with_capacity(plain.len());
    let mut first = 0; // where the first word ends
    for c in plain.chars().flat_map(char::to_lowercase) {
        let folded = match c {
            // Accents, vowel marks, the stretching line, apostrophes and joiners say nothing.
            '\u{300}'..='\u{36f}'
            | '\u{2b0}'..='\u{2ff}'
            | '\u{610}'..='\u{61a}'
            | '\u{640}'
            | '\u{64b}'..='\u{65f}'
            | '\u{670}'
            | '\u{6d6}'..='\u{6ed}'
            | '\u{200b}'..='\u{200f}'
            | '\''
            | '`'
            | '‘'
            | '’' => continue,
            'ß' => "ss",
            'æ' => "ae",
            'œ' => "oe",
            'þ' => "th",
            'ø' => "o",
            'ł' => "l",
            'đ' | 'ð' => "d",
            'ı' => "i",
            'ə' => "e",
            'ħ' => "h",
            'ŋ' => "n",
            'ٱ' => "ا",
            'ى' | 'ی' | 'ې' => "ي",
            'ک' | 'گ' | 'ڭ' => "ك",
            'ة' | 'ہ' | 'ھ' | 'ە' | 'ۃ' => "ه",
            'a'..='z' | '0'..='9' | '\u{621}'..='\u{64a}' | '\u{66e}'..='\u{6d3}' => {
                key.push(c);
                continue;
            }
            c if c.is_alphabetic() => return String::new(),
            _ => {
                if first == 0 {
                    first = key.len();
                }
                continue;
            }
        };
        key.push_str(folded);
    }
    let article = if ARTICLES.contains(&&key[..first]) {
        first
    } else if key.starts_with("ال") {
        "ال".len()
    } else {
        0
    };
    if key[article..].chars().count() > 2 {
        key.drain(..article);
    }
    key
}

/// The cities `typed` may mean, whole or half typed, the likeliest first and at most `most`: by size (`NEAR`,
/// `worth`). What follows a comma ("Paris, Texas") names the region or country it is in, and puts those first. `typed`
/// has its accents split off, as for `key`.
pub fn find(list: &str, typed: &str, pc: PcClock, most: usize) -> Vec<Place> {
    let mut parts = typed.split([',', '،']).map(key);
    let wanted = parts.next().unwrap_or_default();
    let within: Vec<String> = parts.filter(|part| !part.is_empty()).collect();
    let mut found = search(list, &wanted, &within, pc);
    // "Elmansoura" and "القا": the article joined to the name, or to too little of it for `key` to drop.
    if found.is_empty()
        && let Some(rest) = ["el", "al", "ال"]
            .iter()
            .find_map(|the| wanted.strip_prefix(the))
        && rest.len() > 3
    {
        found = search(list, rest, &within, pc);
    }
    found.sort_by_key(|(rank, _)| Reverse(*rank));
    let mut places: Vec<Place> = Vec::new();
    for (_, place) in found {
        // GeoNames holds a few cities twice.
        let twice = |kept: &Place| (&kept.name, &kept.area) == (&place.name, &place.area);
        if places.len() < most && !places.iter().any(twice) {
            places.push(place);
        }
    }
    places
}

/// One city of the list, with what the head of its section says.
#[derive(Clone, Copy)]
struct Listed<'a> {
    land: &'a str,
    region: &'a str,
    zone: &'a str,
    /// Its name, then `;` where its country has the name twice, so the region shows.
    name: &'a str,
    /// Degrees north and east.
    at: (f64, f64),
    people: u64,
    /// Its spellings as `key` folds them, the main one first, parted by tabs.
    spellings: &'a str,
}

impl Listed<'_> {
    fn place(&self) -> Option<Place> {
        let (name, region) = self
            .name
            .strip_suffix(';')
            .map_or((self.name, ""), |name| (name, self.region));
        Some(Place {
            area: joined([region, self.land]),
            zone: self.zone.to_owned(),
            ..Place::new(name, self.at.0, self.at.1, false)?
        })
    }
}

/// The cities of the list: one section per country, time zone and region, `#EG 34 Cairo Governorate` (the zone by its
/// line in `ZONES`), then a line per city: its name, hundredths of a degree north and east, thousands of people and its
/// spellings, all parted by tabs.
fn listed(list: &str) -> impl Iterator<Item = Listed<'_>> {
    let (mut land, mut region, mut zone) = ("", "", "");
    list.lines().filter_map(move |line| {
        if let Some(head) = line.strip_prefix('#') {
            let mut head = head.splitn(3, ' ');
            land = head.next().and_then(country).unwrap_or_default();
            zone = head
                .next()
                .and_then(|at| ZONES.lines().nth(at.parse().ok()?)?.split(' ').next())
                .unwrap_or_default();
            region = head.next().unwrap_or_default();
            return None;
        }
        let mut fields = line.splitn(5, '\t');
        let name = fields.next()?;
        let mut degrees = || Some(fields.next()?.parse::<f64>().ok()? / 100.0);
        Some(Listed {
            land,
            region,
            zone,
            name,
            at: (degrees()?, degrees()?),
            people: fields.next()?.parse().unwrap_or(0),
            spellings: fields.next().unwrap_or_default(),
        })
    })
}

/// The city a point is in or near, none within about 100 km aside: in the country of the nearest one, the one that is
/// both big and close, so a district does not stand for its city.
pub fn nearest(list: &str, (north, east): (f64, f64)) -> Option<Place> {
    // A degree east is shorter the further north it is.
    let along = north.to_radians().cos();
    let near: Vec<(f64, Listed)> = listed(list)
        .map(|city| {
            let away = (city.at.0 - north).hypot((city.at.1 - east) * along);
            (away, city)
        })
        .filter(|(away, _)| *away < 1.0)
        .collect();
    let (_, first) = near.iter().min_by(|a, b| a.0.total_cmp(&b.0))?;
    // Within about 3 km all count as here: a city is that wide.
    let pull = |(away, city): &(f64, Listed)| city.people.max(1) as f64 / away.max(0.03).powi(2);
    near.iter()
        .filter(|(_, city)| city.land == first.land)
        .max_by(|a, b| pull(a).total_cmp(&pull(b)))?
        .1
        .place()
}

/// Every city with a spelling that starts with `wanted`, and its rank for `find`.
fn search(list: &str, wanted: &str, within: &[String], pc: PcClock) -> Vec<((bool, u64), Place)> {
    if wanted.chars().count() < 2 {
        return Vec::new();
    }
    listed(list)
        .filter_map(|city| {
            let spelled = city
                .spellings
                .split('\t')
                .enumerate()
                .filter_map(|(at, spelling)| {
                    let rest = spelling.strip_prefix(wanted)?;
                    Some(worth(rest.is_empty(), at == 0))
                })
                .max()?;
            let areas = [city.region, city.land];
            let inside = |part: &String| areas.iter().any(|area| key(area).contains(part));
            let near = if same_clock(city.zone, pc) { NEAR } else { 1 };
            let rank = (
                within.iter().all(inside),
                city.people.max(1) * spelled * near,
            );
            Some((rank, city.place()?))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cities_os::{find, split_accents};

    /// A PC in December whose clock is this far from UTC in winter and in summer.
    fn pc(january: i32, july: i32) -> PcClock {
        PcClock {
            now: january,
            january,
            july,
            month: 12,
        }
    }
    const EGYPT: PcClock = PcClock {
        now: 120,
        january: 120,
        july: 180,
        month: 12,
    };

    /// The first place the list gives for `typed`.
    fn first(typed: &str, pc: PcClock) -> String {
        find(typed, pc, 1)
            .first()
            .map_or_else(String::new, Place::label)
    }

    #[test]
    fn a_city_is_found_in_the_pcs_own_country_by_the_names_people_type() {
        for (typed, expected) in [
            // Before the list, the first two were in Algeria and the rest were not found.
            ("Mansoura", "Al Mansurah, Egypt"),
            ("El Mansoura", "Al Mansurah, Egypt"),
            ("Elmansoura", "Al Mansurah, Egypt"),
            ("المنصورة", "Al Mansurah, Egypt"),
            ("المنصوره", "Al Mansurah, Egypt"),
            ("Fayoum", "Al Fayyum, Egypt"),
            ("Damanhour", "Damanhur, Egypt"),
            ("القاهرة", "Cairo, Egypt"),
            ("طنطا", "Tanta, Egypt"),
            ("الإسكندرية", "Alexandria, Egypt"),
            ("اسكندرية", "Alexandria, Egypt"),
            ("sharm el-sheikh", "Sharm el-Sheikh, Egypt"),
            ("Marrakech", "Marrakesh, Morocco"),
            ("Fez", "Fes, Morocco"),
            ("Makkah", "Makkah, Saudi Arabia"),
            ("مكة", "Makkah, Saudi Arabia"),
            ("Gaza", "Gaza, Palestine"),
            ("لاہور", "Lahore, Pakistan"),
            ("تهران", "Tehran, Iran"),
            ("München", "Munich, Germany"),
            ("İstanbul", "Istanbul, Turkey"),
        ] {
            assert_eq!(first(typed, EGYPT), expected, "{typed}");
        }
    }

    #[test]
    fn a_located_place_takes_the_name_and_country_of_the_nearest_city() {
        let list = crate::cities_os::list().unwrap();
        for (lat, lon, expected) in [
            (31.04, 31.38, "Al Mansurah, Egypt"),
            (30.02, 31.21, "Giza, Egypt"),
            (24.47, 39.61, "Madinah, Saudi Arabia"),
            (41.02, 28.97, "Istanbul, Turkey"), // nearer to its district Eminönü
            (51.51, -0.13, "London, United Kingdom"),
            (1.47, 103.76, "Johor Bahru, Malaysia"), // across the water from Singapore
            (63.93, -21.0, "Reykjavík, Iceland"),    // a degree east, but only 50 km this far north
            (0.0, -30.0, "Current location"),        // the open sea
        ] {
            let here = Place::located(lat, lon).unwrap();
            let named = here.clone().named(nearest(&list, (lat, lon)));
            assert_eq!(named.label(), expected);
            assert_eq!(
                (named.lat, named.lon, named.detected),
                (here.lat, here.lon, true),
                "it stays where it is"
            );
            assert_eq!(named.zone.is_empty(), named == here, "{expected}'s clock");
        }
    }

    #[test]
    fn a_small_town_on_the_pcs_clock_never_stands_before_a_great_city() {
        assert_eq!(first("الرياض", EGYPT), "Riyadh, Saudi Arabia");
        assert_eq!(first("Los Angeles", EGYPT), "Los Angeles, United States");
        assert_eq!(first("Paris", pc(-360, -300)), "Paris, France");
    }

    #[test]
    fn of_two_cities_with_one_name_the_pcs_clock_chooses() {
        for (typed, pc, expected) in [
            ("Hyderabad", pc(330, 330), "Hyderabad, India"),
            ("Hyderabad", pc(300, 300), "Hyderabad, Pakistan"),
            ("Tripoli", pc(0, 0), "Tripoli, Libya"),
            ("Birmingham", pc(0, 60), "Birmingham, United Kingdom"),
            (
                "Birmingham",
                pc(-360, -300),
                "Birmingham, Alabama, United States",
            ),
            ("Mansoura", pc(60, 60), "Mansoûra, Algeria"),
        ] {
            assert_eq!(first(typed, pc), expected, "{typed} at {pc:?}");
        }
        let summer = PcClock {
            now: 180,
            month: 7,
            ..EGYPT
        };
        assert_eq!(first("Tripoli", summer), "Tripoli, Lebanon");
        // A PC that does not follow summer time still finds its own country.
        let still = PcClock {
            now: 120,
            july: 120,
            month: 7,
            ..EGYPT
        };
        assert_eq!(first("Mansoura", still), "Al Mansurah, Egypt");
    }

    #[test]
    fn the_country_or_region_after_a_comma_chooses_and_a_label_finds_its_own_city() {
        for (typed, expected) in [
            ("Mansoura, Algeria", "Mansoûra, Algeria"),
            ("Tripoli, lebanon", "Tripoli, Lebanon"),
            ("Paris, Texas", "Paris, United States"),
            ("Portland, Maine", "Portland, Maine, United States"),
            (
                "Springfield, Illinois, United States",
                "Springfield, Illinois, United States",
            ),
            ("Al Mansurah, Egypt", "Al Mansurah, Egypt"),
            ("London, UK", "London, United Kingdom"), // letters nobody lists choose nothing
        ] {
            assert_eq!(first(typed, EGYPT), expected, "{typed}");
        }
    }

    #[test]
    fn a_part_of_a_name_finds_the_near_city_and_nonsense_finds_nothing() {
        for (typed, expected) in [
            ("mansou", "Al Mansurah, Egypt"),
            ("Alexan", "Alexandria, Egypt"),
            // Each is another city's whole name too, in one spelling or another.
            ("cai", "Cairo, Egypt"),
            ("mans", "Al Mansurah, Egypt"),
            ("al man", "Al Mansurah, Egypt"),
            ("lon", "London, United Kingdom"),
            ("القا", "Cairo, Egypt"),
            ("المن", "Al Mansurah, Egypt"),
        ] {
            assert_eq!(first(typed, EGYPT), expected, "{typed}");
        }
        for typed in ["cai", "sha", "lon", "new"] {
            for city in find(typed, EGYPT, 2) {
                let name = key(&split_accents(&city.name));
                assert!(name.starts_with(typed), "{typed}: {}", city.name);
            }
        }
        for typed in ["", " ", "a", ",", "Qqqzzz", "Dokki", "开罗", "Каир"] {
            assert_eq!(first(typed, EGYPT), "", "{typed}");
        }
    }

    #[test]
    fn jerusalem_is_shown_without_a_country() {
        assert_eq!(first("Jerusalem", EGYPT), "Jerusalem");
        assert_eq!(first("القدس", EGYPT), "Jerusalem");
    }

    #[test]
    fn matches_are_different_places_and_no_more_than_asked_for() {
        let found = find("Alexandria", EGYPT, 5);
        assert_eq!(found.len(), 5);
        assert_eq!(found[0].label(), "Alexandria, Egypt");
        let mut labels: Vec<String> = found.iter().map(Place::label).collect();
        labels.sort();
        labels.dedup();
        assert_eq!(labels.len(), 5);
        assert!(found.iter().all(|place| !place.zone.is_empty()));
    }

    #[test]
    fn a_found_city_has_its_coordinates_and_zone() {
        let place = &find("Cairo", EGYPT, 1)[0];
        assert_eq!((place.lat, place.lon), (300_600, 312_500));
        assert_eq!(place.zone, "Africa/Cairo");
        assert!(!place.detected && !place.dated());
    }

    #[test]
    fn a_zone_is_compared_with_the_pc_in_the_same_season() {
        let (gulf, central) = (pc(180, 180), pc(60, 120));
        for (zone, pc, same) in [
            ("Africa/Cairo", EGYPT, true),
            ("Africa/Algiers", EGYPT, false),
            ("Europe/Oslo", EGYPT, false), // its summer clock is Egypt's winter one
            ("Africa/Cairo", gulf, false),
            ("Africa/Algiers", central, true),
            ("Asia/Kolkata", pc(330, 330), true),
            // Three that changed since GeoNames wrote its table or Windows its own.
            ("Africa/Casablanca", pc(0, 0), true),
            ("Africa/Casablanca", central, false),
            ("Asia/Almaty", pc(300, 300), true),
            ("Nowhere/Land", EGYPT, true),
            ("", EGYPT, true),
        ] {
            assert_eq!(same_clock(zone, pc), same, "{zone} on {pc:?}");
        }
        let in_july = |pc: PcClock| PcClock {
            now: pc.july,
            month: 7,
            ..pc
        };
        assert!(same_clock("Africa/Cairo", in_july(EGYPT)));
        assert!(same_clock("Africa/Cairo", in_july(gulf)), "one time now");
        assert!(!same_clock("Africa/Tripoli", in_july(EGYPT)));
        // Egypt starts summer time a month after Europe: no country is doubted for the day it chose.
        for (now, month) in [(120, 4), (180, 4), (180, 10), (120, 11)] {
            let pc = PcClock {
                now,
                month,
                ..EGYPT
            };
            assert!(same_clock("Africa/Cairo", pc), "{month}");
            assert!(same_clock("Asia/Beirut", pc), "{month}");
            assert!(same_clock("Africa/Tripoli", pc), "one season in common");
            assert!(!same_clock("Europe/Oslo", pc), "{month}");
        }
    }

    #[test]
    fn a_foreign_clock_is_said_once_until_the_clocks_agree_again() {
        let mut cairo = find("Cairo", EGYPT, 1).remove(0);
        assert!(!cairo.turned_foreign(EGYPT));
        assert!(cairo.turned_foreign(pc(0, 60)), "the PC is in London now");
        assert!(!cairo.turned_foreign(pc(0, 60)) && cairo.foreign);
        assert!(!cairo.turned_foreign(EGYPT) && !cairo.foreign);
        assert!(cairo.turned_foreign(pc(0, 60)), "a second trip");
        let mut here = Place::located(30.0, 31.2).unwrap();
        assert!(!here.turned_foreign(pc(-300, -240)), "nothing to compare");
    }

    #[test]
    fn names_fold_to_what_people_type() {
        for (name, expected) in [
            ("Al Manşūrah", "mansurah"),
            ("Ra’s al Khaymah", "rasalkhaymah"),
            ("El Paso", "paso"),
            ("Albany", "albany"),
            ("As", "as"),
            ("Al-Ay", "alay"), // too little left without the article
            ("Łódź", "lodz"),
            ("Straße", "strasse"),
            ("Þæœøđðıəħŋ", "thaeoeoddiehn"),
            ("مکىٱ", "مكيا"),
            ("المدينة المنوّرة", "مدينهالمنوره"),
            ("إربد", "اربد"),
            ("Каир", ""),
            ("Cairo Каир", ""),
        ] {
            assert_eq!(key(&split_accents(name)), expected, "{name}");
        }
    }

    #[test]
    fn country_names_are_the_ones_people_use() {
        assert_eq!(country("EG"), Some("Egypt"));
        assert_eq!(country("PS"), Some("Palestine"));
        assert_eq!(country(""), None);
        assert_eq!(country("ZZ"), None);
    }

    fn place(name: &str) -> Place {
        Place {
            detected: true,
            ..Place::new(name, 30.0444, 31.2357, false).unwrap()
        }
    }

    #[test]
    fn a_place_round_trips_through_its_two_lines_and_junk_is_refused() {
        let mut kept = place("Washington, D.C.");
        assert_eq!(Place::from_line(&kept.to_line()).as_ref(), Some(&kept));
        assert_eq!(kept.area_line(), None);
        (kept.zone, kept.area) = ("America/New_York".into(), "United States".into());
        kept.foreign = true;
        let line = kept.area_line().unwrap();
        let read = Place::from_line(&kept.to_line()).unwrap();
        assert_eq!(read.clone().with_area_line(&line), kept);
        let typed = Place::new("Cairo", 30.06, 31.25, false).unwrap();
        assert_eq!(Place::from_line(&typed.to_line()), Some(typed));
        for junk in [
            "",
            "Egypt",
            "Nowhere/Land,0,Egypt",
            "Africa/Cairo,0,a\u{7}b",
        ] {
            assert_eq!(read.clone().with_area_line(junk), read, "{junk:?}");
        }
        for bad in [
            "",
            "1,2",
            "1,2,0,",
            "x,2,0,A",
            "999999,2,0,A",
            "1,2,2,A",
            "1,2,0,a\nb",
        ] {
            assert_eq!(Place::from_line(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn a_city_from_before_zones_were_kept_is_dated_and_a_located_place_is_not() {
        let mut old = place("Mansoûra");
        assert!(!old.dated());
        old.detected = false;
        assert!(old.dated());
        old.zone = "Africa/Algiers".into();
        assert!(!old.dated());
    }
}
