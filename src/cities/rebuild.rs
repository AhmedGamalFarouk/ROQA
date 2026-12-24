//! Writes `assets/cities` from GeoNames' files (`assets/cities/PROVENANCE.md` says how). Only a test: ROQA carries the
//! result, not this.

use super::*;
use crate::cities_os::split_accents;
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    path::PathBuf,
};
use windows::{
    Wdk::Storage::FileSystem::{RtlCompressBuffer, RtlGetCompressionWorkSpaceSize},
    Win32::Storage::FileSystem::COMPRESSION_FORMAT_XPRESS_HUFF,
};

/// The smallest result, at the most work (`COMPRESSION_ENGINE_MAXIMUM`, which the windows crate leaves out).
const SMALLEST: u16 = 0x100;

/// Zones that changed their clocks after GeoNames wrote its table (tzdata 2026c).
const CHANGED: [(&str, [i32; 2]); 4] = [
    ("Africa/Casablanca", [0, 0]),
    ("Africa/El_Aaiun", [0, 0]),
    ("America/Edmonton", [-360, -360]),
    ("America/Vancouver", [-420, -420]),
];

#[test]
fn rebuild_the_city_list() {
    let Some(from) = std::env::var_os("ROQA_GEONAMES").map(PathBuf::from) else {
        return; // the everyday run: the list is already in assets/cities
    };
    let read = |name: &str| std::fs::read_to_string(from.join(name)).expect(name);
    let to = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets/cities");
    let write = |name: &str, bytes: &[u8]| {
        crate::store::write_capped(&to.join(name), bytes, u64::MAX).expect("write the asset");
    };

    let mut zones = BTreeMap::new();
    for line in read("timeZones.txt").lines().skip(1) {
        let row: Vec<&str> = line.split('\t').collect();
        let minutes = |hours: &str| (hours.parse::<f64>().expect("hours") * 60.0).round() as i32;
        zones.insert(row[1].to_owned(), [minutes(row[2]), minutes(row[3])]);
    }
    for (zone, clocks) in CHANGED {
        assert!(
            zones
                .insert(zone.into(), clocks)
                .is_some_and(|old| old != clocks)
        );
    }
    let zone_lines: String = zones
        .iter()
        .map(|(zone, [winter, summer])| format!("{zone} {winter} {summer}\n"))
        .collect();
    let zone_at: HashMap<&str, usize> = zones.keys().map(String::as_str).zip(0..).collect();

    let countries: String = read("countryInfo.txt")
        .lines()
        .filter(|line| !line.starts_with('#'))
        .map(|line| {
            let row: Vec<&str> = line.split('\t').collect();
            let name = if row[0] == "PS" {
                "Palestine"
            } else {
                row[4].trim()
            };
            format!("{} {name}\n", row[0])
        })
        .collect();

    let regions = read("admin1CodesASCII.txt");
    let regions: HashMap<&str, &str> = regions
        .lines()
        .filter_map(|line| {
            let mut row = line.split('\t');
            Some((row.next()?, row.nth(1)?))
        })
        .collect();

    let cities = read("cities15000.txt");
    let cities: Vec<Vec<&str>> = cities
        .lines()
        .map(|line| line.split('\t').collect())
        .collect();
    let mut names: HashMap<(String, &str), usize> = HashMap::new();
    let name = |row: &[&str]| {
        // A name with only common accents is shown as written; the rest are scholars' spellings ("Al Manşūrah").
        let plain = row[1].chars().all(|c| c < '\u{100}');
        if plain { row[1] } else { row[2] }.to_owned()
    };
    for row in &cities {
        *names.entry((name(row), row[8])).or_default() += 1;
    }
    let mut sections: BTreeMap<(String, usize, String), BTreeMap<String, String>> = BTreeMap::new();
    for row in &cities {
        let shown = name(row);
        if shown.contains("://") {
            continue; // a note to GeoNames' editors, not a city
        }
        let main = key(&split_accents(row[2]));
        let mut seen = HashSet::from([main.clone()]);
        let mut spellings = main.clone();
        for other in row[3].split(',') {
            let code = other.len() < 5 && other.chars().all(|c| c.is_ascii_uppercase());
            let other = key(&split_accents(other));
            if !code && other.chars().count() > 2 && seen.insert(other.clone()) {
                spellings = format!("{spellings}\t{other}");
            }
        }
        // Whose Jerusalem is, a city list does not say.
        let land = if shown.contains("Jerusalem") {
            "--"
        } else {
            row[8]
        };
        let region = regions.get(format!("{}.{}", row[8], row[10]).as_str());
        let twice = if names[&(shown.clone(), row[8])] > 1 {
            ";"
        } else {
            ""
        };
        let hundredths = |degrees: &str| (degrees.parse::<f64>().expect("degrees") * 100.0).round();
        let people = row[14].parse::<u64>().expect("people") / 1000;
        let line = format!(
            "{shown}{twice}\t{}\t{}\t{people}\t{spellings}\n",
            hundredths(row[4]),
            hundredths(row[5]),
        );
        let section = (
            land.to_owned(),
            zone_at[row[17]],
            region.copied().unwrap_or_default().to_owned(),
        );
        // By name, then by GeoNames' own number: neighbours that look alike pack smaller.
        let place = format!("{main}\t{}", row[0]);
        sections.entry(section).or_default().insert(place, line);
    }
    let mut list = String::new();
    for ((land, zone, region), rows) in &sections {
        list += &format!("#{land} {zone} {region}\n");
        list.extend(rows.values().map(String::as_str));
    }

    let format = COMPRESSION_FORMAT_XPRESS_HUFF.0 | SMALLEST;
    let mut packed = vec![0; list.len() + 65_536];
    let (mut room, mut unused, mut size) = (0, 0, 0);
    // SAFETY: two live scalars to fill; then the list, a larger buffer and the workspace Windows asked for, all alive
    // for the call.
    unsafe {
        RtlGetCompressionWorkSpaceSize(format, &mut room, &mut unused)
            .ok()
            .expect("a workspace size");
        let workspace = vec![0u64; (room as usize).div_ceil(8)];
        RtlCompressBuffer(
            format,
            list.as_bytes(),
            &mut packed,
            4096,
            &mut size,
            workspace.as_ptr().cast(),
        )
        .ok()
        .expect("the list packs");
    }
    let mut file = (list.len() as u32).to_le_bytes().to_vec();
    file.extend_from_slice(&packed[..size as usize]);
    write("cities.bin", &file);
    write("zones.txt", zone_lines.as_bytes());
    write("countries.txt", countries.as_bytes());
    println!(
        "{} cities, {} zones, {} bytes unpacked, {} packed",
        sections.values().map(BTreeMap::len).sum::<usize>(),
        zones.len(),
        list.len(),
        file.len()
    );
}
