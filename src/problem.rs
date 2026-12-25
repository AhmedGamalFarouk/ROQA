//! "Report a problem": a page on GitHub with ROQA's and Windows' versions filled in, and nothing else about this PC.

use windows::{
    Win32::System::Registry::{
        HKEY_LOCAL_MACHINE, REG_ROUTINE_FLAGS, RRF_RT_REG_DWORD, RRF_RT_REG_SZ, RegGetValueW,
    },
    core::{PCWSTR, w},
};

/// The page a new report starts on.
pub fn page() -> String {
    let roqa = concat!(env!("CARGO_PKG_VERSION"), " (", env!("ROQA_COMMIT"), ")");
    link(roqa, &windows_build())
}

fn link(roqa: &str, windows: &str) -> String {
    let mut link = format!(
        "https://github.com/{}/issues/new?body=",
        crate::update::REPO
    );
    let body = format!(
        "What happened?\n\n\nWhat were you doing just before?\n\n\nROQA {roqa}, Windows {windows}\n"
    );
    crate::weather::encode(&mut link, &body);
    link
}

/// Windows' build as its own Settings shows it ("26100.4061").
fn windows_build() -> String {
    let (mut build, mut revision) = ([0u16; 16], 0u32);
    read(w!("CurrentBuild"), RRF_RT_REG_SZ, &mut build);
    read(w!("UBR"), RRF_RT_REG_DWORD, &mut revision);
    let end = build.iter().position(|&unit| unit == 0).unwrap_or(0);
    format!("{}.{revision}", String::from_utf16_lossy(&build[..end]))
}

/// One value of Windows' version key into `out`, which keeps what it holds when the value cannot be read.
fn read<T: Copy>(name: PCWSTR, kind: REG_ROUTINE_FLAGS, out: &mut T) {
    let mut size = size_of::<T>() as u32;
    // SAFETY: terminated names; Windows writes at most `size` bytes into `out`, plain numbers of either kind.
    let _ = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            w!("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion"),
            name,
            kind,
            None,
            Some(std::ptr::from_mut(out).cast()),
            Some(&mut size),
        )
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_report_starts_with_the_versions_and_nothing_else_about_the_pc() {
        assert_eq!(
            link("0.1.0 (21b4dc3)", "26100.4061"),
            "https://github.com/AhmedGamalFarouk/ROQA/issues/new?body=What%20happened%3F%0A%0A%0A\
             What%20were%20you%20doing%20just%20before%3F%0A%0A%0A\
             ROQA%200.1.0%20%2821b4dc3%29%2C%20Windows%2026100.4061%0A"
        );
    }

    #[test]
    fn windows_says_its_build() {
        let windows = windows_build();
        let (build, revision) = windows.split_once('.').unwrap();
        assert!(build.parse::<u32>().unwrap() >= 22_000, "{windows}");
        assert!(revision.parse::<u32>().is_ok(), "{windows}");
    }
}
