//! Weather (features W1): the Windows half. One short-lived thread per job does the work that can block:
//! the WinHTTP calls (OS TLS, every wait bounded) and the WinRT `Geolocator`. The answer waits in a channel
//! and a thread message wakes the host loop, which polls it (`brightness.rs` pattern). Coordinates are never
//! logged; the only diagnostics are fixed strings. Nothing here has been run against the network.

use crate::chan::{Receiver, Sender, channel};
use crate::{
    cities::PcClock,
    cities_os,
    dialog::wide,
    weather::{
        FORECAST_HOST, Fail, GEOCODE_HOST, Job, Outcome, Place, Source, forecast_path,
        geocode_path, parse_forecast, parse_place, sources,
    },
};
use std::{ffi::c_void, mem::size_of};
use windows::{
    Devices::Geolocation::{GeolocationAccessStatus, Geolocator, PositionAccuracy},
    Foundation::TimeSpan,
    Win32::{
        Foundation::SYSTEMTIME,
        Globalization::{GetTimeFormatEx, GetUserDefaultLocaleName, TIME_NOMINUTESORSECONDS},
        Networking::WinHttp::*,
        System::{
            SystemInformation::GetTickCount,
            Threading::GetCurrentThreadId,
            WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize},
        },
        UI::{
            Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO},
            WindowsAndMessaging::WM_APP,
        },
    },
    core::{PCWSTR, w},
};

/// Thread message that only wakes the host loop; the answer waits in the channel.
const WAKE: u32 = WM_APP + 53;
/// Resolve, connect, send and receive each wait at most this long.
const TIMEOUT_MS: i32 = 8_000;
/// A reply is a few KB; anything bigger is refused.
const MAX_BODY: usize = 64 * 1024;
/// No keyboard or mouse input for this long counts as away: no background fetch.
pub const IDLE_AFTER_SECS: u64 = 600;

/// The host's end: starts jobs and collects their answers.
pub struct Io {
    host: u32,
    done: Sender<(u64, Outcome)>,
    results: Receiver<(u64, Outcome)>,
}
impl Io {
    /// Created on the host thread, whose id the workers wake.
    pub fn new() -> Self {
        let (done, results) = channel(usize::MAX);
        // SAFETY: plain query of the calling thread's id.
        let host = unsafe { GetCurrentThreadId() };
        Self {
            host,
            done,
            results,
        }
    }
    /// Starts the job on its own thread; false if the thread cannot be created.
    pub fn spawn(&self, job: Job) -> bool {
        let (done, host) = (self.done.clone(), self.host);
        std::thread::Builder::new()
            .name("roqa-weather".into())
            .spawn(move || {
                let id = job.id;
                let pc = cities_os::pc_clock();
                let listed = |city: &str| cities_os::find(city, pc, 1).pop();
                let get = |host: &str, path: &str| get(host, path, MAX_BODY);
                let outcome = run(job, pc, &locate, &listed, &get);
                if done.send((id, outcome)).is_ok() {
                    // A window post, so a message box or menu loop does not drop it (`native_window::post_wake`).
                    let _ = crate::native_window::post_wake(host, WAKE);
                }
            })
            .is_ok()
    }
    pub fn poll(&self) -> Option<(u64, Outcome)> {
        self.results.try_recv().ok()
    }
}

/// The job, with the device lookup, the city list and the web request it may use (the tests count them).
fn run(
    job: Job,
    pc: PcClock,
    locate: &dyn Fn() -> Option<Place>,
    listed: &dyn Fn(&str) -> Option<Place>,
    get: &dyn Fn(&str, &str) -> Result<String, Fail>,
) -> Outcome {
    let mut place = None;
    let mut missed = false;
    for source in sources(job.detect, job.known.is_some(), &job.city) {
        place = match source {
            Source::Detect => {
                let found = locate();
                missed = found.is_none();
                found
            }
            Source::Known => job.known.clone(),
            // ROQA's own list first: it has the towns, and the web the districts and villages.
            Source::City => match listed(&job.city).map_or_else(|| geocode(&job.city, pc, get), Ok)
            {
                Ok(place) => Some(place),
                Err(Fail::Unlocated) => None,
                Err(fail) => {
                    return Outcome {
                        place: None,
                        missed,
                        result: Err(fail),
                    };
                }
            },
        };
        if place.is_some() {
            break;
        }
    }
    let Some(place) = place else {
        return Outcome {
            place: None,
            missed,
            result: Err(Fail::Unlocated),
        };
    };
    let result = if job.forecast {
        get(FORECAST_HOST, &forecast_path(&place)).and_then(|body| {
            parse_forecast(&body, crate::timer::wall_now())
                .map(Some)
                .ok_or(Fail::Data)
        })
    } else {
        Ok(None)
    };
    Outcome {
        place: Some(place),
        missed,
        result,
    }
}

fn geocode(
    city: &str,
    pc: PcClock,
    get: &dyn Fn(&str, &str) -> Result<String, Fail>,
) -> Result<Place, Fail> {
    let path = geocode_path(city).ok_or(Fail::Unlocated)?;
    parse_place(&get(GEOCODE_HOST, &path)?, pc).ok_or(Fail::Unlocated)
}

/// A WinHTTP handle, closed on drop.
struct Handle(*mut c_void);
impl Handle {
    fn open(raw: *mut c_void) -> Result<Self, Fail> {
        (!raw.is_null()).then_some(Self(raw)).ok_or(Fail::Network)
    }
}
impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: a handle this struct opened and owns; closing it once, last.
        let _ = unsafe { WinHttpCloseHandle(self.0) };
    }
}

/// One open HTTPS request; the handles close child first (fields drop in declaration order).
pub struct Response {
    request: Handle,
    _connection: Handle,
    _session: Handle,
    pub status: u32,
    deadline: Option<std::time::Instant>,
}
impl Response {
    /// The next chunk of the body into `buffer`; 0 at its end.
    pub fn read(&self, buffer: &mut [u8]) -> Result<usize, Fail> {
        timeouts(self.request.0, self.deadline, 1)?;
        let mut got = 0;
        // SAFETY: a live request handle and a live buffer of the length passed.
        unsafe {
            WinHttpReadData(
                self.request.0,
                buffer.as_mut_ptr().cast(),
                buffer.len() as u32,
                &mut got,
            )
        }
        .map_err(|_| Fail::Network)?;
        Ok(got as usize)
    }
    /// The `Location` header of a redirect.
    pub fn location(&self) -> Option<String> {
        let mut buffer = [0u16; 2048];
        let mut size = (buffer.len() * 2) as u32;
        // SAFETY: a live request handle; `size` is the buffer's length in bytes.
        unsafe {
            WinHttpQueryHeaders(
                self.request.0,
                WINHTTP_QUERY_LOCATION,
                PCWSTR::null(),
                Some(buffer.as_mut_ptr().cast()),
                &mut size,
                std::ptr::null_mut(),
            )
        }
        .ok()?;
        Some(String::from_utf16_lossy(&buffer[..size as usize / 2]))
    }
}

/// Sends `GET https://host/path` through the OS stack (the system proxy and certificate checks apply). With
/// `follow` false a redirect comes back as its own response, for the caller to check (`update.rs`).
pub fn request(host: &str, path: &str, follow: bool) -> Result<Response, Fail> {
    request_until(host, path, follow, None)
}

fn timeouts(
    handle: *mut std::ffi::c_void,
    deadline: Option<std::time::Instant>,
    stages: i32,
) -> Result<(), Fail> {
    let remaining = match deadline {
        Some(due) => due
            .checked_duration_since(std::time::Instant::now())
            .map(|time| time.as_millis().min(TIMEOUT_MS as u128) as i32 / stages)
            .filter(|ms| *ms > 0)
            .ok_or(Fail::Network)?,
        None => TIMEOUT_MS,
    };
    // SAFETY: a live WinHTTP session or request; the bounded timeout is never the zero/infinite value.
    unsafe { WinHttpSetTimeouts(handle, remaining, remaining, remaining, remaining) }
        .map_err(|_| Fail::Network)
}

/// A request whose network operations share an absolute deadline, including redirects managed by the caller.
pub fn request_until(
    host: &str,
    path: &str,
    follow: bool,
    deadline: Option<std::time::Instant>,
) -> Result<Response, Fail> {
    let (host, path) = (wide(host), wide(path));
    let agent = wide(concat!("ROQA ", env!("CARGO_PKG_VERSION")));
    // SAFETY: every handle is owned by a `Handle` that the `Response` keeps; the wide strings and the buffers
    // below outlive the calls using them.
    unsafe {
        let session = Handle::open(WinHttpOpen(
            PCWSTR(agent.as_ptr()),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        ))?;
        timeouts(session.0, deadline, 4)?;
        let connection = Handle::open(WinHttpConnect(session.0, PCWSTR(host.as_ptr()), 443, 0))?;
        let request = Handle::open(WinHttpOpenRequest(
            connection.0,
            w!("GET"),
            PCWSTR(path.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        ))?;
        let disabled = WINHTTP_DISABLE_COOKIES;
        WinHttpSetOption(
            Some(request.0),
            WINHTTP_OPTION_DISABLE_FEATURE,
            Some(&disabled.to_ne_bytes()),
        )
        .map_err(|_| Fail::Network)?;
        if !follow {
            let policy = WINHTTP_OPTION_REDIRECT_POLICY_NEVER;
            WinHttpSetOption(
                Some(request.0),
                WINHTTP_OPTION_REDIRECT_POLICY,
                Some(&policy.to_ne_bytes()),
            )
            .map_err(|_| Fail::Network)?;
        }
        let retries = 0u32;
        WinHttpSetOption(
            Some(request.0),
            WINHTTP_OPTION_CONNECT_RETRIES,
            Some(&retries.to_ne_bytes()),
        )
        .map_err(|_| Fail::Network)?;
        timeouts(request.0, deadline, 4)?;
        WinHttpSendRequest(request.0, None, None, 0, 0, 0).map_err(|_| Fail::Network)?;
        timeouts(request.0, deadline, 1)?;
        WinHttpReceiveResponse(request.0, std::ptr::null_mut()).map_err(|_| Fail::Network)?;
        let (mut status, mut size) = (0u32, size_of::<u32>() as u32);
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some(std::ptr::from_mut(&mut status).cast()),
            &mut size,
            std::ptr::null_mut(),
        )
        .map_err(|_| Fail::Network)?;
        Ok(Response {
            request,
            _connection: connection,
            _session: session,
            status,
            deadline,
        })
    }
}

/// `https://host/path`'s body as text, following redirects; a body over `cap` bytes is refused. The lyrics
/// fetch (`lyrics.rs`) and the update check (`update.rs`) use it too.
pub fn get(host: &str, path: &str, cap: usize) -> Result<String, Fail> {
    let response = request(host, path, true)?;
    if response.status != 200 {
        return Err(Fail::Network);
    }
    let (mut body, mut chunk) = (Vec::new(), [0u8; 4096]);
    loop {
        let got = response.read(&mut chunk)?;
        if got == 0 {
            break;
        }
        body.extend_from_slice(&chunk[..got]);
        if body.len() > cap {
            return Err(Fail::Data);
        }
    }
    String::from_utf8(body).map_err(|_| Fail::Data)
}

/// The device's position, coarse is enough; `None` when location is off, denied or unavailable. The
/// Windows privacy setting decides whether this is allowed.
fn locate() -> Option<Place> {
    // SAFETY: balanced below on this same thread when it succeeded; the apartment is this thread's own.
    let started = unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.is_ok();
    let found = (|| -> windows::core::Result<Option<Place>> {
        if Geolocator::RequestAccessAsync()?.join()? != GeolocationAccessStatus::Allowed {
            return Ok(None);
        }
        let locator = Geolocator::new()?;
        locator.SetDesiredAccuracy(PositionAccuracy::Default)?;
        let seconds = |s: i64| TimeSpan {
            Duration: s * 10_000_000,
        };
        let position = locator
            .GetGeopositionAsyncWithAgeAndTimeout(seconds(600), seconds(8))?
            .join()?
            .Coordinate()?
            .Point()?
            .Position()?;
        Ok(Place::located(position.Latitude, position.Longitude).map(cities_os::named))
    })();
    if started {
        // SAFETY: pairs the successful RoInitialize above.
        unsafe { RoUninitialize() };
    }
    found.ok().flatten()
}

/// The two-letter region of the user's Windows locale ("US" for en-US), else empty.
pub fn region() -> String {
    let mut name = [0u16; 85];
    // SAFETY: the buffer is the documented LOCALE_NAME_MAX_LENGTH.
    let length = unsafe { GetUserDefaultLocaleName(&mut name) }.max(1) as usize - 1;
    String::from_utf16_lossy(&name[..length.min(name.len())])
        .rsplit('-')
        .next()
        .filter(|part| part.len() == 2)
        .map_or_else(String::new, str::to_uppercase)
}

/// Seconds since the last keyboard or mouse input anywhere in the session; 0 if Windows cannot say.
pub fn idle_secs() -> u64 {
    let mut info = LASTINPUTINFO {
        cbSize: size_of::<LASTINPUTINFO>() as u32,
        dwTime: 0,
    };
    // SAFETY: `info` is a local with its size set, as the call requires.
    unsafe {
        if GetLastInputInfo(&mut info).as_bool() {
            u64::from(GetTickCount().wrapping_sub(info.dwTime)) / 1000
        } else {
            0
        }
    }
}

/// The local date as a Unix day number: the Weather page shows the days after it.
pub fn today() -> i32 {
    crate::prayer_tab::day_number(crate::prayer_os::local_now().ymd) as i32
}

/// An hour of the day as the user's locale writes it ("2 PM", or "14").
pub fn hour_label(hour: u8) -> String {
    let time = SYSTEMTIME {
        wHour: u16::from(hour.min(23)),
        ..Default::default()
    };
    let mut text = [0u16; 32];
    // SAFETY: NULL locale = user default; the output is a bounded slice whose length includes the NUL.
    let length = unsafe {
        GetTimeFormatEx(
            PCWSTR::null(),
            TIME_NOMINUTESORSECONDS,
            Some(&time),
            PCWSTR::null(),
            Some(&mut text),
        )
    };
    String::from_utf16_lossy(&text[..(length.max(1) as usize - 1).min(text.len())])
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    /// The hosts a job asks, and where it ends up; the city list holds Tanta alone.
    fn asked(job: Job, found: Option<Place>) -> (Vec<String>, Outcome) {
        let hosts = RefCell::new(Vec::new());
        let get = |host: &str, _: &str| {
            hosts.borrow_mut().push(host.to_owned());
            if host == GEOCODE_HOST {
                Ok(r#"{"results":[{"name":"Cairo","latitude":30.0,"longitude":31.2}]}"#.into())
            } else {
                Err(Fail::Network)
            }
        };
        let listed = |city: &str| (city == "Tanta").then(|| Place::located(30.8, 31.0))?;
        let pc = cities_os::pc_clock();
        let outcome = run(job, pc, &|| found.clone(), &listed, &get);
        (hosts.into_inner(), outcome)
    }

    #[test]
    fn a_place_for_prayer_alone_never_asks_for_a_forecast() {
        let job = |detect, city: &str, forecast| Job {
            id: 1,
            detect,
            known: None,
            city: city.into(),
            forecast,
        };
        let here = Place::located(21.4, 39.8);
        let (hosts, outcome) = asked(job(true, "", false), here.clone());
        assert!(hosts.is_empty(), "{hosts:?}");
        assert!(outcome.place == here && matches!(outcome.result, Ok(None)) && !outcome.missed);
        let (hosts, outcome) = asked(job(false, "Cairo", false), None);
        assert_eq!(hosts, [GEOCODE_HOST]);
        assert!(outcome.place.is_some() && matches!(outcome.result, Ok(None)));
        let (hosts, outcome) = asked(job(false, "Tanta", false), None);
        assert!(hosts.is_empty() && outcome.place.is_some(), "ROQA has it");
        let (hosts, _) = asked(job(true, "", true), here);
        assert_eq!(hosts, [FORECAST_HOST], "Weather still gets it");
    }

    #[test]
    fn a_failed_lookup_keeps_the_held_place_before_the_typed_city() {
        let held = Place::located(30.0, 31.2);
        let job = Job {
            id: 1,
            detect: true,
            known: held.clone(),
            city: "Paris".into(),
            forecast: false,
        };
        let (hosts, outcome) = asked(job, None);
        assert!(hosts.is_empty() && outcome.missed && outcome.place == held);
    }
}
