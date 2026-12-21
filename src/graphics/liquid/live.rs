use super::{
    Lens,
    capture::{Output, Readback},
    render::Renderer,
};
use crate::{
    icons::IconPixels,
    native_window::{GLASS_FRAME, glass_capture},
};
use std::{
    cell::RefCell,
    collections::HashMap,
    hash::{DefaultHasher, Hasher},
    rc::{Rc, Weak as RcWeak},
    sync::{
        Arc, Mutex, Weak,
        mpsc::{self, Receiver, RecvTimeoutError, Sender},
    },
    time::{Duration, Instant},
};
use windows::Win32::{
    Foundation::{HWND, LPARAM, RECT, WPARAM},
    Graphics::Gdi::{HMONITOR, MONITOR_DEFAULTTONEAREST, MonitorFromWindow},
    UI::WindowsAndMessaging::{
        GetWindowDisplayAffinity, GetWindowRect, IsWindowVisible, PostMessageW,
        WDA_EXCLUDEFROMCAPTURE,
    },
};

type Registration = Weak<Slot>;
thread_local! {
    // The last glass window on an output disconnects its worker.
    static WORKERS: RefCell<HashMap<isize, RcWeak<Sender<Registration>>>> = RefCell::default();
}

#[derive(Default)]
struct Mailbox {
    lens: Option<Lens>,
    // Only the newest frame matters. Some(None) clears stale pixels after capture loss.
    pending: Option<Option<IconPixels>>,
}
struct Slot {
    hwnd: isize,
    mail: Mutex<Mailbox>,
}

pub(super) struct Feed {
    slot: Arc<Slot>,
    _worker: Rc<Sender<Registration>>,
}

impl Feed {
    pub(super) fn new(hwnd: HWND) -> Option<Self> {
        // SAFETY: the UI thread owns this window until the canvas closes.
        let monitor = unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) }.0 as isize;
        let worker = WORKERS.with(|workers| {
            let mut workers = workers.borrow_mut();
            if let Some(worker) = workers.get(&monitor).and_then(RcWeak::upgrade) {
                return Some(worker);
            }
            let (tx, rx) = mpsc::channel();
            std::thread::Builder::new()
                .name("ROQA live glass".into())
                .spawn(move || run(monitor, rx))
                .ok()?;
            let worker = Rc::new(tx);
            workers.insert(monitor, Rc::downgrade(&worker));
            Some(worker)
        })?;
        let slot = Arc::new(Slot {
            hwnd: hwnd.0 as isize,
            mail: Mutex::default(),
        });
        glass_capture(hwnd, true).ok()?;
        let feed = Self {
            slot,
            _worker: worker,
        };
        feed._worker.send(Arc::downgrade(&feed.slot)).ok()?;
        Some(feed)
    }

    pub(super) fn ready(&self) -> bool {
        self.slot
            .mail
            .lock()
            .is_ok_and(|mail| mail.pending.is_some())
    }

    pub(super) fn take(&self, lens: Lens) -> Option<Option<IconPixels>> {
        let mut mail = self.slot.mail.lock().ok()?;
        mail.lens = Some(lens);
        mail.pending.take()
    }
}

impl Drop for Feed {
    fn drop(&mut self) {
        let _ = glass_capture(HWND(self.slot.hwnd as _), false);
    }
}

impl Slot {
    fn visible(&self) -> Option<(Lens, RECT)> {
        let hwnd = HWND(self.hwnd as _);
        let mut rect = RECT::default();
        let mut affinity = 0;
        // SAFETY: only scalar queries; a destroyed window fails closed.
        unsafe {
            if !IsWindowVisible(hwnd).as_bool() {
                return None;
            }
            GetWindowDisplayAffinity(hwnd, &mut affinity).ok()?;
            if affinity != WDA_EXCLUDEFROMCAPTURE.0 {
                return None;
            }
            GetWindowRect(hwnd, &mut rect).ok()?;
        }
        let lens = self.mail.lock().ok()?.lens?;
        let b = lens.bounds;
        rect.left += b.x;
        rect.top += b.y;
        rect.right = rect.left + b.width;
        rect.bottom = rect.top + b.height;
        Some((lens, rect))
    }

    fn publish(&self, pixels: Option<IconPixels>) {
        if let Ok(mut mail) = self.mail.lock()
            && mail.pending.replace(pixels).is_none()
        {
            // SAFETY: a wake only, with no pointers or frame data in the message.
            unsafe {
                let _ = PostMessageW(
                    Some(HWND(self.hwnd as _)),
                    GLASS_FRAME,
                    WPARAM(0),
                    LPARAM(0),
                );
            }
        }
    }
}

struct View {
    slot: Registration,
    cache: Readback,
    last: Option<(Lens, u64)>,
}
impl View {
    fn clear(&mut self) {
        if self.last.take().is_some()
            && let Some(slot) = self.slot.upgrade()
        {
            slot.publish(None);
        }
        self.cache = Readback::default();
    }
}

fn run(monitor: isize, rx: Receiver<Registration>) {
    let mut views: Vec<View> = Vec::new();
    let mut output = None;
    let mut renderer = None;
    let mut wait = Duration::ZERO;
    loop {
        match rx.recv_timeout(wait) {
            Err(RecvTimeoutError::Disconnected) => break,
            Ok(slot) => views.push(View {
                slot,
                cache: Readback::default(),
                last: None,
            }),
            Err(RecvTimeoutError::Timeout) => {}
        }
        views.retain(|view| view.slot.strong_count() > 0);
        if !views
            .iter()
            .any(|v| v.slot.upgrade().and_then(|s| s.visible()).is_some())
        {
            output = None;
            for view in &mut views {
                view.clear();
            }
            wait = Duration::from_millis(100);
            continue;
        }
        if output.is_none() {
            output = Output::open(HMONITOR(monitor as _)).ok();
        }
        let Some(screen) = &output else {
            wait = Duration::from_secs(2);
            continue;
        };
        let started = Instant::now();
        let mut changed = Vec::new();
        let acquired = screen.acquire(80);
        if acquired.is_err() {
            drop(acquired);
            for view in &mut views {
                view.clear();
            }
            output = None;
            wait = Duration::from_millis(500);
            continue;
        }
        if let Ok(Some(frame)) = acquired {
            for view in &mut views {
                let Some(slot) = view.slot.upgrade() else {
                    continue;
                };
                let Some((lens, rect)) = slot.visible() else {
                    view.clear();
                    continue;
                };
                let Ok(pixels) = frame.pixels(rect, &mut view.cache) else {
                    view.clear();
                    continue;
                };
                let mut hash = DefaultHasher::new();
                hash.write(&pixels);
                let key = Some((lens, hash.finish()));
                if key != view.last {
                    view.last = key;
                    changed.push((view.slot.clone(), lens, pixels));
                }
            }
        }
        // Release the desktop frame before any wgpu work, including device creation.
        for (slot, lens, pixels) in changed {
            if renderer.is_none() {
                let Ok(gpu) = Renderer::new() else { return };
                renderer = Some(gpu);
            }
            if let (Some(gpu), Some(slot)) = (&mut renderer, slot.upgrade()) {
                slot.publish(Some(gpu.render(lens, pixels)));
            }
        }
        wait = Duration::from_millis(33).saturating_sub(started.elapsed());
    }
}
