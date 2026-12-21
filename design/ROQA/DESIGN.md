# ROQA · A quiet nod

Open **ROQA.figcraft** with Figcraft 0.21 or later. Start on the twelve field-guide boards. Pages 02–05 contain the reusable artwork and controls. Play page 06 once to review the silent gesture. Page 07 holds the implementation notes below.

The editable native library is the source of truth. Use **tokens/roqa.json** for resolved values, **tokens/figcraft.json** for reimport, **tokens/roqa.css** for a web reference and **tokens/poses.json** for eye geometry. All app dimensions are in DIP. The guide’s large editorial type and wallpaper are presentation art.

The **assets** folder contains brand vectors, twelve 20-unit glyphs, twelve dark character specimens, four multi-size Windows icon families, and 2× panel references. The glyph SVGs have white strokes for Classic. Apply the current ink or accent role on other surfaces. Each SVG is standalone. Namespace clip IDs when inlining multiple files. The PNGs illustrate the layout. Render the controls with native text and hit areas.

## Competitive landscape

The first three references come from project history. The remaining five were selected independently. Each entry pairs a public visual observation with a design decision. Reviewed 17 December 2026.


### [Nusa](https://nusalabs.app/)

A black notch trades the clock for pale, blue-lit eyes. Hover opens music and widgets. The cat-shaped app icon uses a cool luminous rim.

**For ROQA**  A face in a pill is already familiar. Keep ROQA flat and warm. Lift one eye toward the result, then give the clock back.

### [Nectar](https://github.com/kua8/Nectar)

A white cat, green dot and album thumbnail flank the time. The black dock repeats bright app tiles, running marks and flared edges.

**For ROQA**  Let real app icons own the dock. Keep the companion in the notch or flyout so it never competes with a destination.

### [LumaBar](https://lumabar.xyz/widgets)

Its AI Limits tile pairs service logos with two green meters, reset times and bold percentages. The catalog shows dark and light variants.

**For ROQA**  Use aligned values for comparison. Leave the face out of dense readings and give the task one line of plain language.

### [Bongo Cat](https://store.steampowered.com/app/3419430/Bongo_Cat/)

A white outlined cat taps the taskbar on input. Hats and rewards give typing a playful rhythm.

**For ROQA**  Keep the clear cause and effect. React to a finished round instead of every key.

### [KuroCat](https://github.com/qianyiai/KuroCat)

A black cat with luminous eyes sits behind a keyboard. Input mirroring and agent progress share one character.

**For ROQA**  Signal a task change with a glance. Avoid implying that ROQA watches typing.

### [VPet Simulator](https://store.steampowered.com/app/1920960/VPetSimulator/)

An illustrated anime character uses expressive poses, touch interactions and workshop content to invite play.

**For ROQA**  Borrow pose clarity. Limit the moving area to two small shapes.

### [EarTrumpet](https://eartrumpet.app/)

The mixer uses small app icons, repeated slider rows and strong numeric endpoints on a tinted panel.

**For ROQA**  Keep actions aligned so repeated visits build muscle memory.

### [Twinkle Tray](https://twinkletray.com/)

A monitor glyph, hardware name and slider repeat in a compact flyout. One accent tracks brightness.

**For ROQA**  Make the current value easiest to find. Keep the character away from the slider thumb.

## What the character promises

### A considerate timekeeper

ROQA helps someone finish a task without losing their place. It knows when a timer ends, nods once and gives the clock back. Let warmth come from a small acknowledgement and useful words. Avoid commentary on productivity, daily streaks, typing or absence.

### Why the nod

Nusa already makes eyes out of a notch. Nectar and LumaBar already pack status into bars. Input-driven pets show the charm and cost of constant reactions. ROQA keeps its face still until a meaningful change, then lifts just the right eye. The person can miss it without missing information.

### Voice

Lead with the fact. Use sentence case, contractions and at most seven words for a routine notice. End a sentence with a period. Leave a live value, action label or unedited third-party title unpunctuated. Avoid exclamations, guilt, emoji and claims of listening.

### Examples

Timer ended → “Round done. Rest a little.”   •   Empty shelf → “Drop a file here.”
Failure → “Weather couldn’t update.”   •   Live value → “Volume 41%”
Keep the action specific. Use “Retry” and “Later” for a recoverable failure. Never promise a retry that hasn’t been scheduled.

### What stays out

No cat ears, speech tail, hands, orbit, ambient glow or sound cue for the nod. The warm landscape belongs to presentation artwork. Keep everyday panels flat so the readout is easy to scan.

## Where each behavior belongs

### Tray and recovery

Keep the tooltip “ROQA”. In standard mode left click restores hidden surfaces and otherwise does nothing. Preserve the native right-click order, Settings, Hide or Show dock and notch, Hide notch for 30 seconds, Restart ROQA, Quit ROQA. Keep Explorer restart registration. Never require the user to pin the tray icon.

### Optional tray-only mode

Only an explicit mode selection changes left click to a flyout toggle. Enter or Space mirrors activation. Menu key or Shift+F10 opens the context menu. Move focus to the primary action on keyboard opening. Escape or outside click dismisses. Return keyboard focus to the invoker on Escape. Outside clicks keep their destination.

### Anchoring

Use Shell_NotifyIconGetRect and the containing monitor’s work area. Fall back to the invocation point if unavailable. Place the flyout above a bottom taskbar, flip for top or side, then clamp on both axes. Recompute after display, DPI or work-area changes. Never duplicate across displays.

### The other edges

The top shows a live activity. Use a 150 × 30 closed clock or 360 × 128 expanded notch as reference sizes. Fit 10 / 14 DIP flares only on screen edges. Keep the lower dock for destinations and actions. A visible flyout and an expanded notch must never show the same event twice.

### Keyboard and text

Tab follows reading order. Shift+Tab reverses it. Use a visible focus ring and an accessible name for each control. Announce a new result once, politely. Exclude decorative eyes and ticking seconds from announcements. These are acceptance targets for new UI.

## How a message reaches the user

### 1    Choose a route

If the relevant view is visible, change its text in place. An explicitly requested timer or reminder may use one native notification when ROQA is in the background. Otherwise store the result for the next visit. Use in-app bubbles for local feedback only. Never make a passive notice activate a window.

### 2    Fit the copy

Use 288 × 56 for a one-line receipt, 12 inset and a 32 close target. Grow to 360 wide, then wrap to two lines and increase height by the line height. For an action use 320 × 104, 20 radius and two actions at most. Expand for scaled text and stack buttons before clipping. Route long details to the relevant panel.

### 3    Respect Windows

Windows owns toast size, font, timeout, app identity and placement. Target one title line, one short body and at most two buttons. Example title “Focus round complete” and body “Your five-minute break is ready.” Offer “Start break” only if available. Use silent audio and the default scenario. No simulated OS toast.

### 4    Manage time

Replace duplicate states in place by event ID. Keep one visible notice. A receipt expires after 7 seconds of unheld time. Pause on hover or keyboard focus. On dismissal, mark that event seen. An unanswered reminder remains available at its source. Explicit snooze creates a new deadline. Never assume consent on timeout.

### 5    Defer quietly

Respect Do not disturb, disabled notifications, screen sharing, fullscreen and lock. Suppress custom interruption during presentations. Redact sensitive detail on the lock screen. Resume with the latest relevant state only. Never replay a backlog or bypass a blocked toast.

## Implement the face

### Geometry

The 96 × 56 pose masters are samples. Draw two round bars 9.5 × 18 DIP, centered 25 apart around the available lane’s midpoint. Positive Y points down. Keep the lane fixed while lids change. The logo uses the tighter icon spacing and stays neutral. Use poses.json for the visible shape of each state.

### Priority

Keep the existing mood order. Prayer wins, then agent status, low battery, timer completion, power or device notice, rain, music, sleep and idle. A speaking gesture may overlay only a routine receipt. Higher priority messages cancel it. Never use the face as the only signal of failure or urgency.

### Nod timeline

Relative to rest, both eyes move down 2 DIP in 90 ms. By 210 ms the left returns and the right rises 4 DIP above rest. Hold to 330 ms. Return to rest by 540 ms. Ease out per moving segment. The study includes 200 ms of lead-in and 460 ms of stillness at 4×. Do not loop.

### Sleep and wake

For an already visible idle face, settle the lids over 900 ms after 20 seconds without input. Hold until a direct action. Preserve the deeper Sleepy context after 10 minutes idle or 23:00–04:59. Restore the clock after the interaction. Tray-only mode schedules no idle appearances.

### Motion budget

Use one event-driven clock per visible surface. Interruption starts at the sampled pose. Stop on hide, lock or dismissal. In fast mode scale noncharacter transitions by 0.6 and clamp overshoot. A reduced-motion pose crossfades in 120 ms. With effects off, replace immediately. No movement is required to read the state.

## Build and extend the system

### Sizing and depth

Use DIP at 96 DPI. Multiply by monitor DPI / 96 once, then round final edges. For pills, radius is half the short side. Inside an expanded notch use a 40 DIP lower corner with 26 inset for a 14 DIP tile. Use fill steps within a surface and a single outside shadow on detached flyouts. No stacked shadows.

### Theme and status

Classic and Light are the reference modes. Follow the existing theme palette for other skins. On glass, use a solid backing if text contrast fails. Preserve the blue water exception. Keep warning, busy and success legible with text and shape. At high contrast use system Window, WindowText, Highlight and HighlightText roles. Remove shadows.

### Text and input

Use Segoe UI Variable Display for titles, clock and timer. Use Text for labels, body and captions. Request the OS font, never bundle it. Reserve tabular widths and a stable number of digits. Buttons can grow from the 96 DIP example. Use the larger of 80 or label width plus 32. Display disabled reasons nearby.

### Narrow and translated content

At 200% text scale, allow the flyout to grow up to the smaller of 416 DIP and available height. Keep a scrollable body if needed. Respect the work area even below 280 wide. Mirror reading order and directional icons for RTL, preserve wordmark and nod handedness, test Arabic and long German labels.

### Review rule

Use an existing semantic role and the least interruptive surface first. A new token needs a documented gap, a name and values in both modes. Record its fallback and contrast. Add a sample and test keyboard, reduced motion, empty, error, offline and superseded states before publishing.

## Scope and acceptance

### Evidence and assumptions

The request contained no competitor names. The project history names Nusa and Nectar and includes a LumaBar study. The other five are independent comparisons. The survey uses public product materials and historical project notes. It does not measure live behavior, adoption or performance.

### Existing design constraints

The current Windows tray behavior, ROQA name, capsule mark, Lamp accent, focus timer, shelf and reminder examples come from the project. The earlier design notes were removed from the current tree. Treat them as historical context wherever the current code differs.

### Proposals to confirm

Assume Windows 11, mouse and keyboard first, and a user-selected tray-only option. The new wordmark, nod, tray inversions, flyout dimensions, alert routing, reduced-motion and accessibility behavior are design proposals. Speaking means a silent text cue. Confirm native notification registration before offering Windows alerts.

### Deliberate adjustments

Caption moves from 10.5 to 12 DIP for legibility. Muted and disabled roles use solid, tested colours for compact controls. The accent-inverted tray icon is for dark taskbars. Use the black-shell version for light taskbars. Fall back to the appropriate monochrome stencil in a system contrast theme.

### Release checks

Check 100, 125, 150, 175 and 200% DPI and remote desktop. Exercise taskbar overflow, Explorer restart, two monitors with different scale, lost focus, disabled toasts, and a long reminder. Verify no duplicate or missed action, focus theft or redraw while hidden. These runtime checks remain for implementation.

## Implementation references

- [Windows notification area and tray icons](https://learn.microsoft.com/en-us/windows/win32/shell/notification-area)
- [Windows app notification overview](https://learn.microsoft.com/en-us/windows/apps/develop/notifications/app-notifications/) and [toast content limits](https://learn.microsoft.com/en-us/windows/apps/develop/notifications/app-notifications/app-notifications-content)
- [Windows typography and Segoe UI Variable](https://learn.microsoft.com/en-us/windows/apps/design/signature-experiences/typography)
- Project history includes the original product description at b1fa147, the Nusa comparison at 13e8081, the LumaBar review at 4b901f8 and the brand notes in the parent of 5a141fc.
- Current integration points include the existing icon, tray registration and menu, host visibility and notices, theme palette, eye geometry, motion and native glyph drawing. The deliverable changes no running app behavior.
