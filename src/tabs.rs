//! Notch tabs (features tabs-eyes): the pure rules for which tabs exist, which one shows and when the
//! hanging handle shows. No window, timer or thread.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    Media,
    Weather,
    Prayer,
    Timer,
    Shelf,
    /// Plan-limit percentages for Claude, Codex and Antigravity; off until the user switches it on.
    Limits,
    /// The page the notch opens on: the time, the date, weather, prayer, water and what is on. Always there.
    #[default]
    Now,
    /// The tasbih counter; off until the user switches it on.
    Dhikr,
}

/// One user switch per tab, in `Tab::ALL` order.
pub type Flags = [bool; 8];
/// Presentation order only; flags and Tab::ALL keep stable identities.
pub type Order = [Tab; 7];
pub const DEFAULT_ORDER: Order = [
    Tab::Now,
    Tab::Media,
    Tab::Weather,
    Tab::Prayer,
    Tab::Timer,
    Tab::Shelf,
    Tab::Dhikr,
];
/// Every tab once: Now first, then those `text` names, then the rest.
pub fn normalize_order(text: &str) -> Order {
    let mut result = DEFAULT_ORDER;
    let mut n = 0;
    for tab in [Tab::Now]
        .into_iter()
        .chain(text.split(',').filter_map(Tab::from_key))
        .chain(DEFAULT_ORDER)
    {
        if tab.available() && !result[..n].contains(&tab) {
            result[n] = tab;
            n += 1;
        }
    }
    result
}
pub fn order_line(order: Order) -> String {
    order.map(Tab::key).join(",")
}

impl Tab {
    pub const ALL: [Tab; 8] = [
        Tab::Media,
        Tab::Weather,
        Tab::Prayer,
        Tab::Timer,
        Tab::Shelf,
        Tab::Limits,
        Tab::Now,
        Tab::Dhikr,
    ];
    /// Every tab is on by default except Limits, which reads other tools' files and runs nothing until asked, and
    /// Dhikr, an optional counter.
    pub const DEFAULT: Flags = [true, true, true, true, true, false, true, false];

    /// Every tab but Limits shows in the notch, hidden only by its Settings switch. Limits lives in the dock
    /// now; its switch shows the dock button.
    pub fn available(self) -> bool {
        self != Tab::Limits
    }
    /// Whether the notch shows it with these switches. Now has no switch.
    fn shown(self, flags: &Flags) -> bool {
        self == Tab::Now || self.available() && flags[self.index()]
    }
    pub fn index(self) -> usize {
        self as usize
    }
    pub fn name(self) -> &'static str {
        [
            "Media", "Weather", "Prayer", "Timer", "Shelf", "Limits", "Now", "Dhikr",
        ][self.index()]
    }
    /// The store key suffix: `tab<key>=0|1`. Now took the place of a page called widgets.
    pub fn key(self) -> &'static str {
        [
            "media", "weather", "prayer", "timer", "shelf", "limits", "widgets", "dhikr",
        ][self.index()]
    }
    pub fn from_key(key: &str) -> Option<Tab> {
        Tab::ALL.into_iter().find(|tab| tab.key() == key)
    }
}

/// The tabs the bar shows, in order: available and switched on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Visible {
    tabs: [Tab; 8],
    len: usize,
}

impl Visible {
    pub fn ordered(flags: Flags, order: Order) -> Self {
        let mut visible = Self {
            tabs: Tab::ALL,
            len: 0,
        };
        for tab in order {
            if tab.shown(&flags) {
                visible.tabs[visible.len] = tab;
                visible.len += 1;
            }
        }
        visible
    }
    pub fn as_slice(&self) -> &[Tab] {
        &self.tabs[..self.len]
    }
    pub fn position(&self, tab: Tab) -> Option<usize> {
        self.as_slice().iter().position(|&t| t == tab)
    }
    pub fn slide(&self, previous: Tab, next: Tab, open: bool) -> Option<f32> {
        crate::motion::page_switch(self.position(previous)?, self.position(next)?, open)
    }
}

/// What the host keeps: switches, their order and the open pick.
#[derive(Clone, Copy, Debug)]
pub struct Tabs {
    pub flags: Flags,
    pub order: Order,
    pub choice: Option<Tab>,
    /// Where the notch opens: Media while a song plays, else Now. The host sets it only while every notch is closed.
    pub home: Tab,
    /// Clicks on another tab since ROQA opened, for the hint that the wheel does it too (`host/offers.rs`).
    pub clicks: u8,
}

impl Tabs {
    pub fn new(flags: Flags) -> Self {
        Self {
            flags,
            order: DEFAULT_ORDER,
            choice: None,
            home: Tab::Now,
            clicks: 0,
        }
    }
    pub fn visible(&self) -> Visible {
        Visible::ordered(self.flags, self.order)
    }
    pub fn on(&self, tab: Tab) -> bool {
        tab.shown(&self.flags)
    }
    /// The tab to show: the pick during this open while it is on, else where the notch opens.
    pub fn active(&self) -> Tab {
        [self.choice, Some(self.home)]
            .into_iter()
            .flatten()
            .find(|&tab| self.on(tab))
            .unwrap_or(Tab::Now)
    }
    /// The user (or a finished timer) picked `tab`; true when that changes what shows.
    pub fn select(&mut self, tab: Tab) -> bool {
        if !self.on(tab) {
            return false;
        }
        let before = self.active();
        self.choice = Some(tab);
        before != tab
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slide_follows_the_visible_order_not_the_stored_identity() {
        let order = normalize_order("shelf,weather,prayer,timer,media");
        let visible = Visible::ordered(Tab::DEFAULT, order);
        assert_eq!(visible.slide(Tab::Media, Tab::Shelf, true), Some(-1.0));
        assert_eq!(visible.slide(Tab::Shelf, Tab::Media, true), Some(1.0));
        assert_eq!(visible.slide(Tab::Shelf, Tab::Media, false), None);
        assert_eq!(visible.slide(Tab::Dhikr, Tab::Media, true), None);
        assert_eq!(visible.slide(Tab::Media, Tab::Dhikr, true), None);
    }

    #[test]
    fn an_own_order_keeps_hidden_slots_and_now_stays_first() {
        let mut flags = Tab::DEFAULT;
        flags[Tab::Weather.index()] = false;
        flags[Tab::Timer.index()] = false;
        let order = normalize_order("media,weather,shelf,timer,prayer,widgets,dhikr");
        assert_eq!(
            Visible::ordered(flags, order).as_slice(),
            &[Tab::Now, Tab::Media, Tab::Shelf, Tab::Prayer]
        );
        flags[Tab::Weather.index()] = true;
        assert_eq!(
            Visible::ordered(flags, order).position(Tab::Weather),
            Some(2)
        );
    }

    #[test]
    fn a_malformed_order_keeps_first_occurrences_and_adds_the_missing_tabs() {
        let order = normalize_order("shelf,unknown,timer,shelf,limits,widgets,media");
        assert_eq!(
            order,
            [
                Tab::Now,
                Tab::Shelf,
                Tab::Timer,
                Tab::Media,
                Tab::Weather,
                Tab::Prayer,
                Tab::Dhikr
            ]
        );
        assert_eq!(normalize_order(&order_line(order)), order);
        assert_eq!(normalize_order(""), DEFAULT_ORDER);
    }

    #[test]
    fn weather_and_prayer_switch_independently() {
        for (off, other) in [(Tab::Prayer, Tab::Weather), (Tab::Weather, Tab::Prayer)] {
            let mut flags = Tab::DEFAULT;
            flags[off.index()] = false;
            let tabs = Tabs::new(flags);
            assert!(tabs.on(other) && !tabs.on(off));
        }
    }

    #[test]
    fn now_is_there_with_every_switch_off_and_limits_never_is() {
        let none = Tabs::new([false; 8]);
        assert_eq!(none.visible().as_slice(), [Tab::Now]);
        assert_eq!(none.active(), Tab::Now);
        assert_eq!(
            Tabs::new([true; 8]).visible().as_slice(),
            DEFAULT_ORDER,
            "Limits lives in the dock"
        );
        for tab in Tab::ALL {
            assert_eq!(Tab::from_key(tab.key()), Some(tab));
        }
        assert_eq!(Tab::from_key("nope"), None);
    }

    #[test]
    fn a_pick_shows_until_the_notch_closes_and_then_it_is_now_again() {
        let mut tabs = Tabs::new(Tab::DEFAULT);
        assert_eq!(tabs.active(), Tab::Now);
        assert!(tabs.select(Tab::Shelf));
        assert_eq!(tabs.active(), Tab::Shelf);
        assert!(!tabs.select(Tab::Shelf), "same tab: nothing to repaint");
        tabs.flags[Tab::Timer.index()] = false;
        assert!(
            !tabs.select(Tab::Timer),
            "a switched-off tab cannot be picked"
        );
        assert_eq!(tabs.active(), Tab::Shelf);
        tabs.flags[Tab::Shelf.index()] = false;
        assert_eq!(tabs.active(), Tab::Now, "its switch went off meanwhile");
        // Closing the panel forgets the pick.
        tabs.flags = Tab::DEFAULT;
        tabs.choice = None;
        assert_eq!(tabs.active(), Tab::Now);
    }
    #[test]
    fn a_playing_song_opens_media_unless_a_tab_was_picked_or_media_is_off() {
        let mut tabs = Tabs::new(Tab::DEFAULT);
        tabs.home = Tab::Media;
        assert_eq!(tabs.active(), Tab::Media);
        assert!(tabs.select(Tab::Now));
        assert_eq!(tabs.active(), Tab::Now, "Now can still be picked");
        tabs.choice = Some(Tab::Timer);
        assert_eq!(tabs.active(), Tab::Timer, "a finished timer wins");
        tabs.choice = None;
        tabs.flags[Tab::Media.index()] = false;
        assert_eq!(tabs.active(), Tab::Now);
    }
}
