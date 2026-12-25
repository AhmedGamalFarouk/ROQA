//! The city list's Windows half: it is unpacked for one search and dropped after it (about 10 ms and 3 MB, on the
//! caller's thread), and typed text has its accents split off by Windows.

use crate::{
    cities::{self, PcClock, Place},
    prayer_os, prayer_tab,
};
use windows::{
    Wdk::Storage::FileSystem::{RtlDecompressBufferEx, RtlGetCompressionWorkSpaceSize},
    Win32::{
        Globalization::{NormalizationKD, NormalizeString},
        Storage::FileSystem::COMPRESSION_FORMAT_XPRESS_HUFF,
    },
};

/// The list's length unpacked (4 bytes, little-endian), then the list packed (`cities/rebuild.rs`).
const PACKED: &[u8] = include_bytes!("../assets/cities/cities.bin");
const FORMAT: u16 = COMPRESSION_FORMAT_XPRESS_HUFF.0;

/// The cities `typed` may mean, the likeliest first and at most `most` (`cities::find`).
pub fn find(typed: &str, pc: PcClock, most: usize) -> Vec<Place> {
    list().map_or_else(Vec::new, |list| {
        cities::find(&list, &split_accents(typed), pc, most)
    })
}

/// A place the device located, by the name of the city it is in or near. Nothing leaves the PC.
pub fn named(place: Place) -> Place {
    let at = (f64::from(place.lat) / 1e4, f64::from(place.lon) / 1e4);
    let near = list().and_then(|list| cities::nearest(&list, at));
    place.named(near)
}

/// This PC's clock, as `cities::same_clock` compares it.
pub fn pc_clock() -> PcClock {
    let local = prayer_os::local_now();
    let (now, (year, month, _)) = (local.offset_min, local.ymd);
    let mid = |month| prayer_os::offset_at(prayer_tab::day_number((year, month, 15)) * 86_400, now);
    PcClock {
        now,
        january: mid(1),
        july: mid(7),
        month,
    }
}

/// The whole list, unpacked (3 MB): kept only while the box that searches it as people type is open.
pub fn list() -> Option<String> {
    let (length, packed) = PACKED.split_first_chunk::<4>()?;
    let mut list = vec![0; u32::from_le_bytes(*length) as usize];
    let (mut room, mut unused, mut got) = (0, 0, 0);
    // SAFETY: two live scalars to fill; then the packed list, a buffer of its unpacked length and the workspace Windows
    // asked for, all alive for the call.
    let status = unsafe {
        RtlGetCompressionWorkSpaceSize(FORMAT, &mut room, &mut unused)
            .ok()
            .ok()?;
        let workspace = vec![0u64; (room as usize).div_ceil(8)];
        RtlDecompressBufferEx(
            FORMAT,
            &mut list,
            packed,
            &mut got,
            Some(workspace.as_ptr().cast()),
        )
    };
    status.ok().ok()?;
    list.truncate(got as usize);
    String::from_utf8(list).ok()
}

/// `text` with every accent as a mark of its own ("é" as "e" and its accent), for `cities::find`.
pub fn split_accents(text: &str) -> String {
    let wide: Vec<u16> = text.encode_utf16().collect();
    // A letter splits into 18 marks at most, and a typed city is short.
    let mut split = vec![0; wide.len() * 18];
    // SAFETY: two live slices; Windows writes no more than the second holds.
    let length = unsafe { NormalizeString(NormalizationKD, &wide, Some(&mut split)) };
    usize::try_from(length)
        .ok()
        .filter(|length| *length > 0)
        .map_or_else(
            || text.to_owned(),
            |length| String::from_utf16_lossy(&split[..length]),
        )
}
