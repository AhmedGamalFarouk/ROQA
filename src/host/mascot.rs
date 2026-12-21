use super::*;

impl Desktop {
    /// The mascot: picks the mood from the facts and steps the running show, or starts the idle one whose
    /// deadline passed. With the setting off it returns at once. Returns the wait until the next step or show.
    #[inline(never)]
    pub(super) fn refresh_eyes(&mut self) -> u32 {
        self.refresh_greeting();
        let now = Instant::now();
        self.agents.prune(now);
        let (prayer_near, goal, rain) = self.widget_moods(now);
        let timer = self.pages.tabs.on(Tab::Timer) && self.timers.finished();
        let facts = eyes::Facts {
            agent: self.agents.state(now),
            playing: self
                .pages
                .track(&self.media)
                .is_some_and(|track| track.playing),
            alert: self.power.text().is_some(),
            timer_done: timer || goal,
            low: self.power.low_showing(),
            idle: now.saturating_duration_since(self.pages.last_input) >= eyes::IDLE_AFTER,
            adhan: self.prayer.adhan_until.is_some_and(|end| now < end) || prayer_near,
            rain,
            hour: self.pages.hour,
        };
        let lean = if self.timers.running() {
            7.0
        } else if facts.playing {
            -8.0
        } else {
            0.0
        };
        let Some(eyes) = &mut self.pages.eyes else {
            return INFINITE;
        };
        eyes.set_lean(lean);
        let responding = eyes.responding();
        let changed =
            eyes.set_mood(eyes::mood(facts), now) | eyes.cheer(timer, now) | eyes.tick(now);
        let due = self
            .agents
            .deadline()
            .map_or(eyes.due(), |end| end.min(eyes.due()));
        let due = self
            .pages
            .water_peek
            .filter(|end| *end > now)
            .map_or(due, |end| end.min(due));
        if changed {
            let panel = responding || eyes.responding();
            self.request_notches(Repaint::Full, |s| {
                !s.live && (panel || s.motion.value(now) < 0.1)
            });
        }
        milliseconds_until(due, now)
    }
}

pub(super) struct Pointer {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub dpi: u32,
    pub progress: f32,
    pub media: bool,
    pub page: Tab,
    pub active: bool,
    pub entered: bool,
}

impl Pointer {
    pub(super) fn react(self, eyes: &mut Eyes, now: Instant, memory: &mut eyes::Memory) -> bool {
        if !self.active || motion::calm() {
            return eyes.leave();
        }
        let closed = self.progress < 0.1;
        let mut changed = eyes.touch(now, closed);
        if self.entered {
            let local = prayer_os::local_now();
            if eyes.visit(
                now,
                prayer_tab::day_number(local.ymd),
                (local.secs / 3600) as u8,
                memory,
            ) {
                changed = true;
            } else if closed && !changed && !eyes.responding() {
                changed = eyes.poke(now);
            }
        }
        let scale = self.dpi as f32 / 96.0;
        let middle = self.width as f32 / (2.0 * scale);
        let (cx, cy) = if closed {
            let shape = layout::notch_shape(self.progress, self.media);
            (
                middle + eyes::pill_x(self.media, shape.width) - shape.width / 2.0,
                15.0,
            )
        } else if self.progress < 0.9 {
            return eyes.leave() || changed;
        } else {
            match self.page {
                Tab::Media if !self.media => (
                    middle - layout::NOTCH_EXPANDED.width / 2.0 + eyes::media_x(),
                    56.0,
                ),
                Tab::Media | Tab::Dhikr | Tab::Prayer => return eyes.leave() || changed,
                _ => (middle, layout::HEAD_Y + layout::HEAD_EYES.1 / 2.0),
            }
        };
        eyes.follow(
            now,
            self.x as f32 / scale - cx,
            self.y as f32 / scale - cy,
            memory,
        ) || changed
    }
}
