//! The mascot on the desktop: which monitor and home it is on, its one small window, the pointer sensor, the hold, and
//! its moods. What it does with all that is in `companion.rs`.
use super::*;
use crate::{
    companion::{
        self, Companion, Drop as Dropped, Event, Ledge, Place, Spot, World,
        shape::{Outline, Skin, length, raster},
    },
    mouse_sense, taskbar,
};
use windows::Win32::{
    Foundation::{POINT, RECT},
    UI::Input::KeyboardAndMouse::{TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent},
};

/// The sensor is set again this long after a movement: near the creature, elsewhere on its monitor, on another one.
const NEAR_PAUSE: Duration = Duration::from_millis(60);
const FAR_PAUSE: Duration = Duration::from_millis(250);
const AWAY_PAUSE: Duration = Duration::from_secs(1);
/// Near enough that the next movement may matter at once.
const NEAR: f32 = 200.0;
/// How far inside the dock's rounded ends it still stands well, in DIPs.
const END: i32 = dock::RADIUS_DIPS + 20;

pub(super) struct Mascot {
    body: Companion,
    /// Made with the first picture and kept until the mascot is switched off.
    window: Option<NativeWindow>,
    /// The monitor it is on (its GDI name).
    monitor: String,
    /// Every monitor with its device path, the main one first, and the topology they were read for.
    paths: Vec<(String, String)>,
    known: Vec<Monitor>,
    /// The notch and the dock it last saw there: a rebuild takes them away for a moment.
    notch: Option<Outline>,
    dock: Option<Ledge>,
    greeted: bool,
    shown: bool,
    /// What the last picture was made of, besides the pose.
    painted: Option<(Palette, u8)>,
    /// The last step's surroundings without the pointer; a different one is a reason to step again.
    seen: Option<World>,
    pointer: Option<Point>,
    /// Its window is kept out of screen capture, for a glass theme.
    glass: bool,
    again: bool,
    stir: bool,
    due: Option<Instant>,
    /// When the sensor is set again; none while it is set or off.
    sense: Option<Instant>,
    /// The pointer is on it, as its window's own messages say.
    over: bool,
    /// The notch a file is held over.
    offered: Option<HWND>,
    /// Its window failed; it is tried again when the surfaces or the desktop come back.
    failed: Option<usize>,
}

fn scale(monitor: &Monitor) -> f32 {
    monitor.dpi as f32 / 96.0
}
fn inside(monitor: &Monitor, at: POINT) -> bool {
    let r = monitor.rect;
    (r.x..r.x + r.width).contains(&at.x) && (r.y..r.y + r.height).contains(&at.y)
}
/// A place on the screen in DIPs from the monitor's corner.
fn dips(monitor: &Monitor, x: f32, y: f32) -> Point {
    let k = scale(monitor);
    (
        (x - monitor.rect.x as f32) / k,
        (y - monitor.rect.y as f32) / k,
    )
}
fn pointer() -> Option<POINT> {
    let mut at = POINT::default();
    // SAFETY: writes one local POINT.
    unsafe { GetCursorPos(&mut at) }.is_ok().then_some(at)
}

impl Mascot {
    pub(super) fn new(now: Instant) -> Self {
        Self {
            body: Companion::new(now),
            window: None,
            monitor: String::new(),
            paths: Vec::new(),
            known: Vec::new(),
            notch: None,
            dock: None,
            greeted: false,
            shown: false,
            painted: None,
            seen: None,
            pointer: None,
            glass: false,
            again: false,
            stir: false,
            due: None,
            sense: None,
            over: false,
            offered: None,
            failed: None,
        }
    }
    /// The surface stays open or out for it: the pointer is on the creature that lives there, or it is loose above it.
    pub(super) fn keeps(&self, surface: &Surface) -> bool {
        let home = match surface.kind() {
            SurfaceKind::Notch => Place::Notch,
            SurfaceKind::Dock => Place::Dock,
        };
        surface.monitor == self.monitor
            && (self.body.loose() || self.over && self.shown && self.body.place() == home)
    }
    /// A file came over `notch`, or left.
    pub(super) fn offer(&mut self, notch: Option<HWND>) {
        self.offered = notch;
        self.stir = true;
    }
    pub(super) fn wait(&self) -> u32 {
        self.due
            .into_iter()
            .chain(self.sense)
            .min()
            .map_or(INFINITE, |due| milliseconds_until(due, Instant::now()))
    }
    fn hwnd(&self) -> Option<HWND> {
        self.window.as_ref().map(|window| window.0)
    }
    /// Off the screen, a hold included, with nothing left to wait for.
    fn conceal(&mut self) {
        if self.body.held() {
            self.body.vanish();
            self.let_go();
        }
        if std::mem::take(&mut self.shown)
            && let Some(window) = &self.window
        {
            window.hide();
        }
        mouse_sense::disarm();
        (self.sense, self.due, self.seen, self.pointer) = (None, None, None, None);
        (self.again, self.stir, self.over) = (false, false, false);
    }
    /// Its window failed while `surface` was the first one.
    fn fail(&mut self, surface: usize) {
        self.conceal();
        self.body.vanish(); // a fall would hold the dock and notch open
        (self.window, self.glass) = (None, false);
        self.failed = Some(surface);
    }
    /// Releases the pointer if its window still has it.
    fn let_go(&self) {
        // SAFETY: scalar capture query, then this thread's own capture goes only if it is this window's.
        unsafe {
            if self.hwnd().is_some_and(|window| GetCapture() == window) {
                let _ = ReleaseCapture();
            }
        }
    }
    /// The next pointer read: at once while the sensor is set, else after a pause that grows with the distance.
    fn listen(&mut self, wake: HWND, tripped: bool, now: Instant) {
        if self.again {
            // Every frame reads the pointer.
            mouse_sense::disarm();
            self.sense = None;
        } else if tripped {
            let near = |p: Point| {
                self.body
                    .look()
                    .is_some_and(|look| length((p.0 - look.head.0, p.1 - look.head.1)) < NEAR)
            };
            let pause = match self.pointer {
                Some(p) if near(p) => NEAR_PAUSE,
                Some(_) => FAR_PAUSE,
                None => AWAY_PAUSE,
            };
            self.sense = Some(now + pause);
        } else if self.sense.is_none() && !mouse_sense::armed() {
            // Set, then one more look: the mouse may have moved in between.
            self.stir |= mouse_sense::arm(wake);
        }
    }
    fn paint(&mut self, monitor: &Monitor, palette: &Palette, opacity: u8) -> Result<()> {
        let k = scale(monitor);
        let Some((look, at)) = self
            .body
            .look()
            .and_then(|look| Some((*look, look.bounds(k)?)))
        else {
            if let Some(window) = &self.window {
                window.hide();
            }
            self.shown = false;
            return Ok(());
        };
        let window = match &self.window {
            Some(window) => window,
            None => self
                .window
                .insert(NativeWindow::create_overlay("ROQA Mascot", None)?),
        };
        let glass = palette.sheen.is_some();
        if self.glass != glass {
            // Always, not only while it moves: the notch's own lens would show it and repaint with its every step.
            // An older Windows that refuses this has no live lens either.
            let _ = native_window::glass_capture(window.0, glass);
            self.glass = glass;
        }
        let screen = Bounds {
            x: at.x + monitor.rect.x,
            y: at.y + monitor.rect.y,
            ..at
        };
        let skin = Skin::new(palette);
        window.present_pixels(screen, opacity, |pixels| {
            raster(&look, k, &skin, at, pixels);
        })?;
        if !std::mem::replace(&mut self.shown, true) {
            window.show();
        }
        self.painted = Some((*palette, opacity));
        crate::diagnostics::PAINTS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        Ok(())
    }
}

/// Whether every input goes to what is behind it. In the hand it never does, or a key tapped during a drag would drop it.
fn passes(held: bool, through: bool, ducked: bool, peeks: bool) -> bool {
    !held && (through || ducked || peeks)
}

/// Passes every input on to what is behind the window, or stops that. The layered style stays: it is the picture.
fn pass_input(window: HWND, on: bool) {
    // SAFETY: our own live HWND on its own thread.
    unsafe {
        let style = GetWindowLongPtrW(window, GWL_EXSTYLE) as u32;
        let wanted = if on {
            style | WS_EX_TRANSPARENT.0
        } else {
            style & !WS_EX_TRANSPARENT.0
        };
        if wanted != style {
            SetWindowLongPtrW(window, GWL_EXSTYLE, wanted as isize);
        }
    }
}

impl Desktop {
    /// The mascot's mood: picks it from the facts and steps the running show. With the setting off it returns at once.
    /// Returns the wait until the next step.
    #[inline(never)]
    pub(super) fn refresh_eyes(&mut self) -> u32 {
        self.refresh_greeting();
        let now = Instant::now();
        self.agents.prune(now);
        if self.pages.eyes.is_none() {
            return INFINITE;
        }
        let near = self.prayer_near();
        let timers = self.pages.tabs.on(Tab::Timer);
        let timer = timers && self.timers.finished();
        // A break is not work.
        let rests =
            self.timers.tagged_expiry().is_some() && self.pages.pomo.phase != pomo::Phase::Focus;
        let facts = eyes::Facts {
            agent: self.agents.state(now),
            done: timer,
            // Nuqta squints while the brightness line shows.
            low: self.power.low_showing()
                || matches!(
                    self.pages.pulled,
                    Some((crate::graphics::Pulled::Light(_), _))
                ),
            adhan: self.prayer.adhan_until.is_some_and(|end| now < end),
            focus: timers && self.timers.running() && !rests,
            song: self.pages.track(&self.media).is_some_and(|t| t.playing),
            dawn: self.nearly_dawn(),
        };
        let (quiet, quiet_end) = self.mascot_quiet(now);
        let resting = self.mascot.body.asleep() || !self.mascot.shown;
        let Some(eyes) = &mut self.pages.eyes else {
            return INFINITE;
        };
        eyes.hush(quiet || facts.adhan, resting);
        eyes.set_mood(eyes::mood(facts), now);
        eyes.cheer(timer, now);
        eyes.soon(near, now);
        eyes.tick(now);
        let due = [self.agents.deadline(), eyes.due(), quiet_end]
            .into_iter()
            .flatten()
            .filter(|due| *due > now)
            .min();
        due.map_or(INFINITE, |due| milliseconds_until(due, now))
    }
    /// The last hour before Fajr; without prayer times, the hour from four.
    fn nearly_dawn(&self) -> bool {
        let fajr = |e: &&prayer_tab::Event| e.prayer == crate::prayer::Prayer::Fajr && e.lead == 0;
        match self.prayer.events.iter().find(fajr) {
            _ if self.pages.hour > 7 => false,
            Some(fajr) => (fajr.at - 3600..fajr.at).contains(&prayer_os::local_now().secs),
            None => self.pages.hour == 4,
        }
    }
    /// The adhan is on, or a Dhikr or Adhkar page is being read; and when the adhan ends.
    fn mascot_quiet(&self, now: Instant) -> (bool, Option<Instant>) {
        let adhan = self.prayer.quiet_until.filter(|end| now < *end);
        (
            adhan.is_some() || self.pages.practice.reading.is_some(),
            adhan,
        )
    }
    /// The desktop came back (unlocked, the display on, a resume): it wakes, and a failed window is tried again.
    pub(super) fn wake_mascot(&mut self, now: Instant) {
        if let Some(eyes) = &mut self.pages.eyes {
            eyes.wake(now);
        }
        self.mascot.failed = None;
    }
    /// One pass of the creature: chooses its home, moves it when something around it changed, and paints it. True while
    /// it needs the next frame.
    pub(super) fn refresh_mascot(&mut self, now: Instant) -> bool {
        let again = self.step_mascot(now);
        self.part_notches() || again
    }
    #[inline(never)]
    fn step_mascot(&mut self, now: Instant) -> bool {
        let tripped = mouse_sense::moved();
        if self.pages.eyes.is_none() {
            if self.mascot.window.is_some() || !self.mascot.body.away() {
                self.mascot.conceal();
                self.mascot = Mascot::new(now);
            }
            return false;
        }
        let Some(monitor) = self.house_mascot(now) else {
            self.mascot.conceal();
            return false;
        };
        let mascot = &mut self.mascot;
        let mut tripped = tripped;
        if mascot.sense.is_some_and(|due| now >= due) {
            mascot.sense = None;
            tripped = false;
            mascot.stir = true;
            mouse_sense::arm(self.wake.0);
            crate::diagnostics::SENSOR_WAKES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
        let due = mascot.due.is_some_and(|due| now >= due);
        let asked = std::mem::take(&mut mascot.stir) || tripped || due || mascot.again;
        let mut world = self.mascot_world(&monitor, now);
        let mascot = &mut self.mascot;
        let changed = if asked || mascot.seen != Some(world) {
            mascot.seen = Some(world);
            let at = pointer().filter(|at| mascot.body.held() || inside(&monitor, *at));
            world.pointer = at.map(|at| dips(&monitor, at.x as f32, at.y as f32));
            let moved = std::mem::replace(&mut mascot.pointer, world.pointer) != world.pointer;
            let step = mascot.body.step(now, &world);
            (mascot.again, mascot.due) = (step.again, step.due);
            // A read that the sensor did not ask for and that finds the pointer elsewhere is a movement too.
            tripped |= moved && !mouse_sense::armed();
            if let Some(event) = step.event {
                self.mascot_event(event, &monitor, now);
            }
            step.changed
        } else {
            false
        };
        let fade = 1.0 - interactions::CLICK_THROUGH_FADE * self.through_fx.value(now);
        let opacity = (fade * 255.0).round() as u8;
        let palette = self.palette;
        let mascot = &mut self.mascot;
        if (changed || !mascot.shown || mascot.painted != Some((palette, opacity)))
            && let Err(error) = mascot.paint(&monitor, &palette, opacity)
        {
            eprintln!("Mascot window: {error}");
            mascot.fail(self.surfaces.first().map_or(0, |s| s.window.0.0 as usize));
            return false;
        }
        self.order_mascot(&monitor, world.ducked);
        self.mascot.listen(self.wake.0, tripped, now);
        self.mascot.again || self.mascot.stir
    }
    /// The edge line of the notch it hangs from stops at its neck, and that notch's clock gives it its two dots and gets
    /// them back; the other clocks light up while it is home. True when a notch has to be painted for it.
    fn part_notches(&mut self) -> bool {
        let mascot = &self.mascot;
        let monitor = self.monitors.iter().find(|m| m.device == mascot.monitor);
        let gap = mascot.body.look().filter(|_| mascot.shown);
        let gap = gap.and_then(|look| look.gap()).zip(monitor);
        let mut painting = false;
        for surface in &mut self.surfaces {
            if surface.kind() != SurfaceKind::Notch {
                continue;
            }
            let here = monitor.filter(|monitor| monitor.device == surface.monitor);
            let (left, top) = (surface.bounds.x, surface.bounds.y);
            let gap = gap
                .filter(|_| here.is_some())
                .map(|((left_end, right_end), monitor)| {
                    let at = |x: f32| x * scale(monitor) + (monitor.rect.x - left) as f32;
                    (at(left_end).floor(), at(right_end).ceil())
                });
            let colon = match here.filter(|_| mascot.shown) {
                Some(monitor) => {
                    let clock = mascot.body.clock();
                    let k = scale(monitor);
                    let dots = clock.dots.map(|dots| {
                        dots.map(|((x, y), across)| {
                            let x = x * k + (monitor.rect.x - left) as f32;
                            let y = y * k + (monitor.rect.y - top) as f32;
                            ((x, y), across * k)
                        })
                    });
                    Colon { dots, ..clock }
                }
                None => Colon {
                    lit: self.pages.eyes.is_some() && !mascot.shown,
                    ..Colon::default()
                },
            };
            let moved = std::mem::replace(&mut surface.colon, colon) != colon;
            if (surface.canvas.part_edge(gap) || moved) && surface.visible {
                (surface.live, painting) = (true, true);
            }
        }
        painting
    }
    /// The monitor it is on now, after moving it to the home it should have; `None` while it is not on the screen.
    fn house_mascot(&mut self, now: Instant) -> Option<Monitor> {
        if self.mascot.known != self.monitors {
            self.mascot.known = self.monitors.clone();
            let mut paths: Vec<_> = self
                .monitors
                .iter()
                .map(|m| (m.device.clone(), native_window::monitor_path(&m.device)))
                .collect();
            let main = self
                .monitors
                .iter()
                .find(|m| (m.rect.x, m.rect.y) == (0, 0))
                .map(|m| m.device.as_str());
            sort::by(&mut paths, |a, b| {
                (Some(a.0.as_str()) != main).cmp(&(Some(b.0.as_str()) != main))
            });
            self.mascot.paths = paths;
        }
        if self.mascot.failed.is_some_and(|was| {
            self.surfaces
                .first()
                .is_none_or(|s| s.window.0.0 as usize == was)
        }) || native_window::LOCKED.load(std::sync::atomic::Ordering::Relaxed)
        {
            return None;
        }
        self.mascot.failed = None;
        let want = self.mascot_home();
        self.tell_settings(want.as_ref().map(|want| want.0));
        let body = &self.mascot.body;
        let current = (body.place(), self.mascot.monitor.clone());
        // In a call its eyes go home into the clock and stay lit there.
        let call = self.pages.dots.used().mic;
        let monitor = self
            .monitors
            .iter()
            .find(|m| m.device == current.1)
            .cloned();
        if monitor.is_none() && !body.away() {
            self.mascot.body.vanish(); // its monitor is gone
            self.mascot.let_go();
        }
        if self.mascot.body.away() {
            let (place, device) = want.filter(|_| !call)?;
            let along = self.mascot_spot().on(place);
            if self.mascot.monitor != device {
                (self.mascot.notch, self.mascot.dock) = (None, None);
            }
            self.mascot.monitor = device;
            self.mascot.body.arrive(place, along, now);
            self.mascot.stir = true;
            if !std::mem::replace(&mut self.mascot.greeted, true)
                && let Some(eyes) = &mut self.pages.eyes
            {
                eyes.wake(now);
            }
        } else if self.mascot.body.settled() && (call || want.as_ref() != Some(&current)) {
            self.mascot.body.leave(now, motion::calm());
            self.mascot.stir = true;
        }
        let mascot = &mut self.mascot;
        if mascot.body.held() && mascot.body.loose() {
            // The monitor under the pointer is the one it is held over.
            if let Some(at) = pointer()
                && let Some(next) = self.monitors.iter().find(|m| inside(m, at))
                && next.device != mascot.monitor
                && let Some(was) = &monitor
            {
                let map = |p: Point| {
                    let k = scale(was);
                    dips(
                        next,
                        p.0 * k + was.rect.x as f32,
                        p.1 * k + was.rect.y as f32,
                    )
                };
                mascot.body.rebase(map, scale(was) / scale(next));
                mascot.monitor = next.device.clone();
                (mascot.notch, mascot.dock) = (None, None);
            }
        }
        let monitor = self
            .monitors
            .iter()
            .find(|m| m.device == self.mascot.monitor)?
            .clone();
        let place = self.mascot.body.place();
        let full = self.fullscreen.iter().any(|(_, d)| *d == monitor.device);
        // Its surface is about to come back (a new theme, a lost graphics device): it waits for it.
        let waits = self.mascot.body.settled() && self.mascot_surface(place).is_none();
        let away = self.hidden || place == Place::Notch && self.notch_away.is_some();
        (!full && !waits && !away).then_some(monitor)
    }
    /// The home it should have, from the settings and the monitors alone.
    fn mascot_home(&self) -> Option<(Place, String)> {
        let saved = self.store.home.as_ref().and_then(|spot| {
            let found = self.mascot.paths.iter().find(|p| p.1 == spot.monitor)?;
            Some(found.0.as_str())
        });
        let place = self.mascot_place();
        let monitors: Vec<_> = self.mascot.paths.iter().map(|p| p.0.as_str()).collect();
        companion::home(place, saved, &monitors, |place, monitor| {
            let kind = kind(place);
            self.shown.contains(&kind)
                && !self.settings.off_monitors.iter().any(|off| off == monitor)
                && !(place == Place::Dock && self.dock_away)
        })
        .map(|(place, monitor)| (place, monitor.to_owned()))
    }
    fn mascot_surface(&self, place: Place) -> Option<&Surface> {
        self.surfaces
            .iter()
            .find(|s| s.kind() == kind(place) && s.monitor == self.mascot.monitor)
    }
    /// What is around it, without the pointer.
    fn mascot_world(&mut self, monitor: &Monitor, now: Instant) -> World {
        let k = scale(monitor);
        let (mut notch_out, mut dock_out) = (false, false);
        let (mut popup, mut offered, mut colon) = (false, false, None);
        if let Some(surface) = self.mascot_surface(Place::Notch) {
            notch_out = surface.visible;
            offered = self.mascot.offered == Some(surface.window.0)
                && self.mascot.body.place() == Place::Notch;
            let (left, top) = (surface.bounds.x as f32, surface.bounds.y as f32);
            colon = surface
                .colon_at
                .filter(|_| notch_out)
                .map(|dots| dots.map(|(x, y)| dips(monitor, x + left, y + top)));
            if let Some([left, right, bottom, radius]) = surface.corners {
                let at = |x: f32, y: f32| {
                    dips(
                        monitor,
                        x + surface.bounds.x as f32,
                        y + surface.bounds.y as f32,
                    )
                };
                let ((left, _), (right, bottom)) = (at(left, 0.0), at(right, bottom));
                self.mascot.notch = Some(Outline {
                    left,
                    right,
                    bottom,
                    radius: radius / k,
                });
            }
        }
        if let Some(surface) = self.mascot_surface(Place::Dock) {
            dock_out = surface.visible && !surface.leaving;
            popup = self.interaction_owners().contains(&Some(surface.window.0));
            let b = surface.bounds;
            let end = dock::px(END, surface.dpi).min(b.width / 2);
            let slide = dock::slide_offset(surface.slide.value(now), b.height);
            let (left, top) = dips(monitor, (b.x + end) as f32, (b.y + slide) as f32);
            let (right, _) = dips(monitor, (b.x + b.width - end) as f32, 0.0);
            self.mascot.dock = Some(Ledge { left, right, top });
        }
        let eyes = self.pages.eyes.as_ref();
        let (work, rect) = (monitor.work, monitor.rect);
        World {
            pointer: None,
            notch: self.mascot.notch,
            notch_out,
            colon,
            dock: self.mascot.dock,
            dock_out,
            size: (rect.width as f32 / k, rect.height as f32 / k),
            top: (work.y - rect.y) as f32 / k,
            bottom: (work.y + work.height - rect.y) as f32 / k,
            frame: eyes.map_or(
                eyes::Frame {
                    mood: eyes::Mood::Idle,
                    pose: eyes::Pose::Rest,
                    alpha: 1.0,
                    look: 0.0,
                },
                Eyes::scene,
            ),
            event: eyes.is_some_and(Eyes::eventful),
            quiet: self.mascot_quiet(now).0,
            waiting: self.power.text().is_some()
                || self.agents.state(now) == Some(agent::State::Needs)
                || self.pages.tabs.on(Tab::Timer) && self.timers.finished(),
            calm: motion::calm(),
            ducked: popup && self.mascot.body.place() == Place::Dock,
            offered,
        }
    }
    fn mascot_event(&mut self, event: Event, monitor: &Monitor, now: Instant) {
        self.mascot.stir = true;
        let before = self.store.companion;
        let Some(eyes) = &mut self.pages.eyes else {
            return;
        };
        match event {
            Event::Visited => {
                let day = prayer_tab::day_number(prayer_os::local_now().ymd);
                if !eyes.visit(now, day, self.pages.hour, &mut self.store.companion)
                    && !motion::calm()
                {
                    eyes.poke(now);
                }
            }
            Event::Petted => eyes.pet(now, &mut self.store.companion),
            Event::Landed(along) => self.save_mascot_home(Place::Dock, monitor, Some(along), now),
            // The next pass brings it out where it belongs.
            Event::Lost | Event::Gone => {}
        }
        if self.store.companion != before {
            self.pending.mark(now);
        }
    }
    fn mascot_spot(&self) -> Spot {
        let saved = self.store.home.clone();
        saved.unwrap_or_else(|| Spot::new(String::new()))
    }
    /// It was left here: it lives here from now on.
    fn save_mascot_home(
        &mut self,
        place: Place,
        monitor: &Monitor,
        along: Option<f32>,
        now: Instant,
    ) {
        let path = self.mascot.paths.iter().find(|p| p.0 == monitor.device);
        let mut spot = Spot {
            monitor: path.map(|p| p.1.clone()).unwrap_or_default(),
            ..self.mascot_spot()
        };
        match (along, place) {
            (Some(along), Place::Notch) => spot.hang = along,
            (Some(along), Place::Dock) => spot.along = along,
            (None, _) => {}
        }
        self.store.home = Some(spot);
        self.settings.mascot_dock = place == Place::Dock;
        self.store.settings = self.settings.clone();
        self.pending.mark(now);
    }
    /// "Mascot lives" was chosen in Settings: it comes to the monitor that window is on.
    pub(super) fn call_mascot(&mut self) {
        let mut r = RECT::default();
        let window = self
            .settings_window
            .as_ref()
            .map(SettingsWindow::owner_hwnd);
        // SAFETY: reads our own live window's rectangle into a local.
        if window.is_none_or(|window| unsafe { GetWindowRect(window, &mut r) }.is_err()) {
            return;
        }
        let middle = POINT {
            x: (r.left + r.right) / 2,
            y: (r.top + r.bottom) / 2,
        };
        if let Some(monitor) = self.monitors.iter().find(|m| inside(m, middle)).cloned() {
            let place = self.mascot_place();
            self.save_mascot_home(place, &monitor, None, Instant::now());
        }
    }
    /// An open Settings window shows the home a drag chose, and why it is elsewhere for now.
    fn tell_settings(&mut self, now_at: Option<Place>) {
        let dock = self.settings.mascot_dock;
        let away = match (self.mascot_place(), now_at) {
            (Place::Dock, Some(Place::Notch)) if self.dock_away => {
                "The dock is put away, so it is on the notch for now."
            }
            (Place::Dock, Some(Place::Notch)) => "The dock is off, so it is on the notch for now.",
            (Place::Notch, Some(Place::Dock)) => "The notch is off, so it is on the dock for now.",
            (_, None) => "The notch and the dock are both off.",
            _ => "",
        };
        if let Some(window) = &mut self.settings_window {
            window.set_mascot(dock, away);
        }
    }
    fn mascot_place(&self) -> Place {
        if self.settings.mascot_dock {
            Place::Dock
        } else {
            Place::Notch
        }
    }
    /// Its place among the windows: right behind its home, in front of everything while it is loose or peeks (but
    /// behind the taskbar at the bottom); and whether it takes the pointer at all.
    fn order_mascot(&self, monitor: &Monitor, ducked: bool) {
        let Some(window) = self.mascot.hwnd().filter(|_| self.mascot.shown) else {
            return;
        };
        let body = &self.mascot.body;
        let homes =
            [Place::Notch, Place::Dock].map(|place| self.mascot_surface(place).map(|s| s.window.0));
        let home = match body.place() {
            Place::Notch => homes[0],
            Place::Dock => homes[1],
        };
        let bar = (body.peeks() && body.place() == Place::Dock && monitor.taskbar > 0)
            .then(|| taskbar::beside(window))
            .flatten();
        match (bar, home) {
            (Some(bar), _) => native_window::put_behind(window, bar),
            (None, Some(home)) if !body.loose() && !body.peeks() => {
                native_window::put_behind(window, home);
            }
            _ => {
                let homes: Vec<_> = homes.into_iter().flatten().collect();
                native_window::put_in_front(window, &homes);
            }
        }
        pass_input(
            window,
            passes(body.held(), self.through, ducked, body.peeks()),
        );
    }
    /// A message for its window; true when it was one that ends here.
    pub(super) fn mascot_message(&mut self, message: &MSG) -> bool {
        let Some(window) = self.mascot.hwnd().filter(|w| *w == message.hwnd) else {
            return false;
        };
        let now = Instant::now();
        let held = self.mascot.body.held();
        match message.message {
            WM_LBUTTONDOWN => {
                let monitor = self
                    .monitors
                    .iter()
                    .find(|m| m.device == self.mascot.monitor);
                let at = monitor.map(|m| dips(m, message.pt.x as f32, message.pt.y as f32));
                if at.is_some_and(|at| self.mascot.body.press(at, now)) {
                    // SAFETY: captures the pointer for this thread's own live window until the hold ends.
                    unsafe { SetCapture(window) };
                }
            }
            WM_LBUTTONUP if held => self.drop_mascot(now),
            // SAFETY: scalar capture query. A late word of an older loss finds the capture back: this hold goes on.
            native_window::PRESS_LOST if held && unsafe { GetCapture() } != window => {
                self.drop_mascot(now);
            }
            WM_MOUSEMOVE => {
                if held && message.wParam.0 & MK_LBUTTON == 0 {
                    self.drop_mascot(now); // the release was lost
                }
                if !self.mascot.over {
                    let mut leave = TRACKMOUSEEVENT {
                        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: window,
                        ..Default::default()
                    };
                    // SAFETY: requests one leave notification for this owned live HWND.
                    self.mascot.over = unsafe { TrackMouseEvent(&mut leave) }.is_ok();
                }
                self.pages.touch();
            }
            WM_MOUSELEAVE => self.mascot.over = false,
            // What a right click on its home does.
            WM_RBUTTONUP if !held => {
                let place = self.mascot.body.place();
                let at = self.mascot_surface(place).map(|surface| {
                    let x = (message.pt.x - surface.bounds.x) as u16;
                    (surface.window.0, LPARAM(isize::from(x as i16)))
                });
                if let Some((home, at)) = at {
                    match place {
                        Place::Notch => {
                            self.retire_menu_cue();
                            self.open_app_menu(home, at);
                        }
                        Place::Dock => self.open_menu(home, None, at),
                    }
                }
            }
            _ => return false,
        }
        self.mascot.stir = true;
        true
    }
    /// The one end of a hold.
    fn drop_mascot(&mut self, now: Instant) {
        let monitor = self
            .monitors
            .iter()
            .find(|m| m.device == self.mascot.monitor)
            .cloned();
        if let Some(monitor) = monitor {
            let mut world = self.mascot_world(&monitor, now);
            world.pointer = pointer().map(|at| dips(&monitor, at.x as f32, at.y as f32));
            let dropped = self.mascot.body.release(now, &world);
            let along = Some(self.mascot.body.along());
            match dropped {
                Dropped::Notch => self.save_mascot_home(Place::Notch, &monitor, along, now),
                // On the notch only while its dock is away, it still lives on the dock.
                Dropped::Slid if self.mascot_place() == Place::Dock => {}
                Dropped::Slid => self.save_mascot_home(Place::Notch, &monitor, along, now),
                Dropped::Back | Dropped::Falls => {}
            }
        }
        self.mascot.let_go();
    }
}

fn kind(place: Place) -> SurfaceKind {
    match place {
        Place::Notch => SurfaceKind::Notch,
        Place::Dock => SurfaceKind::Dock,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_passes_input_for_each_reason_alone_but_never_in_the_hand() {
        for reasons in 0..8 {
            let [through, ducked, peeks] = [1, 2, 4].map(|bit| reasons & bit != 0);
            assert_eq!(passes(false, through, ducked, peeks), reasons != 0);
            assert!(!passes(true, through, ducked, peeks));
        }
    }
    #[test]
    fn a_window_that_fails_in_a_fall_holds_no_surface_open() {
        let mut now = Instant::now();
        let mut mascot = Mascot::new(now);
        let mut world = World {
            pointer: None,
            notch: None,
            notch_out: false,
            colon: None,
            dock: Some(Ledge {
                left: 60.0,
                right: 652.0,
                top: 376.0,
            }),
            dock_out: true,
            size: (712.0, 440.0),
            top: 0.0,
            bottom: 440.0,
            frame: eyes::Frame {
                mood: eyes::Mood::Idle,
                pose: eyes::Pose::Rest,
                alpha: 1.0,
                look: 0.0,
            },
            event: false,
            quiet: false,
            waiting: false,
            calm: false,
            ducked: false,
            offered: false,
        };
        mascot.body.arrive(Place::Dock, 0.5, now);
        let mut frames = |mascot: &mut Mascot, world: &World| {
            for _ in 0..180 {
                now += Duration::from_millis(16);
                mascot.body.step(now, world);
            }
            now
        };
        let at = frames(&mut mascot, &world);
        world.pointer = mascot.body.look().map(|look| look.head);
        assert!(mascot.body.press(world.pointer.unwrap(), at));
        frames(&mut mascot, &world);
        world.pointer = Some((300.0, 150.0));
        let at = frames(&mut mascot, &world);
        mascot.body.release(at, &world);
        assert!(!mascot.body.held() && mascot.body.loose(), "it falls");
        mascot.fail(1);
        assert!(!mascot.body.loose());
    }
    #[test]
    fn its_size_follows_the_monitor_alone() {
        let r = Bounds {
            x: -1920,
            y: 40,
            width: 1920,
            height: 1080,
        };
        let monitor = Monitor {
            device: String::new(),
            work: r,
            rect: r,
            dpi: 144,
            taskbar: 0,
        };
        assert_eq!(dips(&monitor, -1770.0, 190.0), (100.0, 100.0));
        assert!(inside(&monitor, POINT { x: -1, y: 40 }));
        assert!(!inside(&monitor, POINT { x: 0, y: 40 }));
    }
}
