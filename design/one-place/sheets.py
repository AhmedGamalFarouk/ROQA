SHEETS['1-whole-screen'] = ("<h1>The whole screen</h1><h2>Read at the top, act at the bottom. Everything has one place.</h2>"
    "<h3>Today</h3><div data-j='scene(1)'></div><h3>Suggested</h3><div data-j='scene(0)'></div>", 1504)

ROWS = [('quiet', 'Nothing on', 'the same'), ('music', 'Music', 'narrower than today'), ('lyrics', 'Music with lyrics', 'the line moves under the clock'),
    ('timer', 'Timer', 'a little wider'), ('both', 'Music and a timer', 'today the timer is hidden'), ('prayer', 'Next prayer on', 'the date fills the left'),
    ('timerPrayer', 'Next prayer on, and a timer', 'today the prayer is hidden'), ('loads', 'System readings on', 'the same')]
side = lambda js: f'<div><i class=guide></i><div data-j="{js}"></div></div>'
SHEETS['2-closed-notch'] = (f"<h1>{'The closed notch'}</h1><h2>1. The clock never moves. Left of it is what is on now, right of it is what comes next.</h2>"
    "<style>.row{grid-template-columns:250px 1fr 1fr}.row>div{height:88px}.row.tall>div{height:104px}</style><div class='row head'><p></p><p>Today</p><p>Suggested</p></div>"
    + ''.join(f"<div class='row{' tall' if k == 'lyrics' else ''}'><p>{t}<em>{n}</em></p>{side(f'NOW_PILLS.{k}()')}{side(f'NEW_PILLS.{k}()')}</div>" for k, t, n in ROWS), 1120)

SHEETS['3-open-notch'] = page('The open notch', '2. Every tab says its name and is wider to press. 3. It always opens on Now, which takes over the Today tab.', 3, [
    cell('Now', "open(164,'Now',PAGES.now)", 'Press + to add a glass of water'), cell('Now, with a song', "open(208,'Now',p=>PAGES.now(p,[song]))", 'Pause or skip without another tab'),
    cell('Now, with a song and a timer', "open(252,'Now',p=>PAGES.now(p,[song,focus]))", 'It only grows downward'),
    cell('Media', "open(164,'Media',PAGES.media)", 'The time stays at the top right'), cell('Weather', "open(164,'Weather',PAGES.weather)", 'The city moves into the page'), cell('Prayer', "open(164,'Prayer',PAGES.prayer)", 'The Hijri date moves to Now'),
    cell('Timer', "open(164,'Timer',PAGES.timer)", 'The page is the same'), cell('Shelf', "open(228,'Shelf',PAGES.shelf)", 'The page is the same'), cell('Media, nothing playing', "open(164,'Media',PAGES.empty)", 'New: today this tab turns into Now'),
    cell('Dhikr off', "open(164,'Prayer',PAGES.prayer,{tabs:TABS.slice(0,6)})", 'As a new person gets it'), cell('Now in Light', "open(208,'Now',p=>PAGES.now(p,[song]),{theme:'light'})", 'The other themes follow too'), cell('Prayer in Light', "open(164,'Prayer',PAGES.prayer,{theme:'light'})", 'The accent darkens, as today'),
], 1360)

SHEETS['4-dock'] = ("<h1>The dock</h1><h2>4. Apps in the middle of the screen, or as near as they fit. 5. One button for Wi-Fi, sound and battery.</h2><div data-j='dockSheet()'></div>", 1360)
