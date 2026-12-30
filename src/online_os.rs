//! Whether Windows has a way to the internet, for the dock's status button. Windows calls back when that changes, so
//! nothing polls; the host reads the answer on its next pass.
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use windows::Win32::{
    Foundation::HANDLE,
    NetworkManagement::IpHelper::NotifyNetworkConnectivityHintChange,
    Networking::WinSock::{
        NL_NETWORK_CONNECTIVITY_HINT, NL_NETWORK_CONNECTIVITY_LEVEL_HINT,
        NetworkConnectivityLevelHintConstrainedInternetAccess,
        NetworkConnectivityLevelHintInternetAccess,
    },
    System::Threading::GetCurrentThreadId,
};

const CHANGED: u32 = windows::Win32::UI::WindowsAndMessaging::WM_APP + 125;
static HOST: AtomicU32 = AtomicU32::new(0);
static ONLINE: AtomicBool = AtomicBool::new(false);
static MOVED: AtomicBool = AtomicBool::new(false);

pub fn online() -> bool {
    ONLINE.load(Ordering::Relaxed)
}

/// Whether that changed since the last call.
pub fn changed() -> bool {
    MOVED.swap(false, Ordering::Relaxed)
}

/// Local access alone is a network without the internet.
fn reaches(level: NL_NETWORK_CONNECTIVITY_LEVEL_HINT) -> bool {
    [
        NetworkConnectivityLevelHintInternetAccess,
        NetworkConnectivityLevelHintConstrainedInternetAccess,
    ]
    .contains(&level)
}

/// Runs on a Windows thread: it touches only the statics and posts one wake.
unsafe extern "system" fn heard(
    _context: *const core::ffi::c_void,
    hint: NL_NETWORK_CONNECTIVITY_HINT,
) {
    let online = reaches(hint.ConnectivityLevel);
    if ONLINE.swap(online, Ordering::Relaxed) != online {
        MOVED.store(true, Ordering::Relaxed);
        let _ = crate::native_window::post_wake(HOST.load(Ordering::Relaxed), CHANGED);
    }
}

/// Asks once, from the host thread, for every change and for the state now. It lasts as long as ROQA does.
pub fn start() {
    let mut handle = HANDLE::default();
    // SAFETY: the callback is a plain function over statics, so it stays valid for the whole process; the handle is a
    // live out-pointer.
    let asked = unsafe {
        HOST.store(GetCurrentThreadId(), Ordering::Relaxed);
        NotifyNetworkConnectivityHintChange(Some(heard), None, true, &mut handle)
    };
    if let Err(error) = asked.ok() {
        eprintln!("Network state: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_way_to_the_internet_counts_as_online() {
        let online: Vec<i32> = (0..=5)
            .filter(|&level| reaches(NL_NETWORK_CONNECTIVITY_LEVEL_HINT(level)))
            .collect();
        assert_eq!(online, [3, 4], "internet, and internet behind a sign-in");
    }
}
