"""Stills for cook/design/settings-split.md. Reuses the settings-redesign mock helper; static mocks, not captures."""
import sys
from pathlib import Path

from PIL import Image, ImageDraw

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / 'settings-redesign'))
import mock_stills as ms  # noqa: E402

ms.HERE = HERE

ms.ROUTES = ('General', 'Appearance', 'Dock', 'Notch', 'Timers', 'Water', 'Weather',
             'Prayer', 'Limits', 'Agents', 'Hotkeys', 'About')
OLD = {0: 0, 1: 1, 2: 2, 3: 3, 4: 4, 6: 5, 7: 6, 8: 7, 10: 8, 11: 9}
GLASS = [[(5, 3), (15, 3), (14, 17), (6, 17), (5, 3)], [(6, 9), (14, 9)]]
PROMPT = [[(3, 4), (17, 4), (18, 5), (18, 15), (17, 16), (3, 16), (2, 15), (2, 5), (3, 4)],
          [(6, 8), (8, 10), (6, 12)], [(10, 12), (14, 12)]]
for palette in (ms.CLASSIC, ms.LIGHT):
    palette['dim'] = '#6B6B73' if palette is ms.CLASSIC else '#9A9EA8'
    palette['off'] = '#1C1C1F' if palette is ms.CLASSIC else '#E6E8EC'
    palette['backdrop'] = '#7A7F88'


class Still(ms.Still):
    def glyph(self, index, x, y):
        if index in OLD:
            return super().glyph(OLD[index], x, y)
        for path in GLASS if index == 5 else PROMPT:
            self.line(x, y, path)

    def rows(self, groups, at_end=False, focus=None):
        """Like the helper's groups, plus disabled rows ('d' prefix) and a two-button line ('pair')."""
        height = lambda row: 52 if row[1] else 42  # noqa: E731
        whole = sum(36 + sum(map(height, rows)) for _, rows in groups) + 16 + 16 * (len(groups) - 1)
        view = self.bottom - self.top
        offset = max(0, whole - view) if at_end else 0
        previous = self.canvas.copy()
        y = self.top + 4 - offset
        for heading, rows in groups:
            self.text(self.left, y + 11, heading, 15, 600, mid=True)
            y += 28
            self.rect((self.left, y, self.right, y + 8 + sum(map(height, rows))), 'panel', 16)
            y += 4
            for label, caption, kind, value, width in rows:
                mid = y + height((0, caption)) / 2
                right, left = self.right - 16, self.right - 16 - width
                dim = kind.startswith('d')
                kind = kind.lstrip('d')
                self.text(self.left + 16, mid - (8 if caption else 0), label, 13, 600,
                          color='dim' if dim else 'ink', mid=True)
                if caption:
                    self.text(self.left + 16, mid + 10, caption, 12, color='caption', mid=True)
                if kind == 'switch':
                    if dim:
                        self.rect((right - 42, mid - 12, right, mid + 12), 'off', 12)
                        self.rect((right - 38, mid - 8, right - 22, mid + 8), 'dim', 8)
                    else:
                        self.switch(right, mid, value)
                elif kind == 'pair':
                    (a, b), x = value, right - 84 - 8 - 84
                    for text, box in ((a, x), (b, x + 92)):
                        fill = 'focused' if text == focus else 'control'
                        self.rect((box, mid - 16, box + 84, mid + 16), fill, 16)
                        if text == focus:
                            self.rect((box + 6, mid - 10, box + 9, mid + 10), 'ink', 1.5)
                        self.text(box + 42, mid, text, 13, 600, mid=True, align='m')
                else:
                    self.rect((left, mid - 16, right, mid + 16),
                              'off' if dim else 'focused' if value == focus else 'control', 16)
                    ink = 'dim' if dim else 'ink'
                    if kind == 'pick':
                        self.text(left + 14, mid, value, 13, color=ink, mid=True)
                        self.chevron(right - 18, mid)
                    elif kind == 'edit':
                        self.text(right - 14, mid, value, 13, color=ink, mid=True, align='r')
                    else:
                        self.text((left + right) / 2, mid, value, 13, 600, color=ink, mid=True, align='m')
                y += height((0, caption))
            y += 20
        top_px, bottom_px = self.pt(0, self.top)[1], self.pt(0, self.bottom)[1]
        for start, end in [(0, top_px), (bottom_px, self.canvas.height)]:
            self.canvas.paste(previous.crop((0, start, self.canvas.width, end)), (0, start))
        if whole > view:
            track = view - 8
            thumb = max(28, track * view / whole)
            travel = (track - thumb) * offset / (whole - view)
            self.rect((self.right + 4, self.top + 4, self.right + 10, self.top + 4 + track), 'track', 3)
            self.rect((self.right + 4, self.top + 4 + travel, self.right + 10,
                       self.top + 4 + travel + thumb), 'thumb', 3)

    def footer(self, status):
        self.rect((184, self.bottom + 8, self.right - 92, self.bottom + 44), 'rail')
        self.text(self.left, self.bottom + 26, status, 12, color='caption', mid=True)


def sw(label, value=True, caption='', dim=False):
    return label, caption, 'dswitch' if dim else 'switch', value, 42


def pick(label, value, width=216, caption='', dim=False):
    return label, caption, 'dpick' if dim else 'pick', value, width


def btn(label, value, caption='', width=112, dim=False):
    return label, caption, 'dbutton' if dim else 'button', value, width


def edit(label, value, caption='', width=80):
    return label, caption, 'edit', value, width


def greeting():
    """The first-launch surface: the notch pill's own hello, four lines, no Settings window."""
    scale, w, h = 2, 880, 300
    image = Image.new('RGB', (w * scale, h * scale), ms.CLASSIC['backdrop'])
    draw = ImageDraw.Draw(image)
    px = lambda v: round(v * scale)  # noqa: E731
    steps = (('Hover to open me.', 'Moves on when the notch opens.'),
             ('Pick a tab to switch.', 'Moves on at a tab change or close.'),
             ('Drop a file to keep it.', 'Moves on at a drop or close. Skipped when Shelf is off.'),
             ('Right-click for more.', 'Shows once, 5 s or any click.'))
    for i, (line, rule) in enumerate(steps):
        cx, top = 220 + 440 * (i % 2), 30 + 140 * (i // 2)
        font = ms.face(scale, 12, 600, 14)
        width = font.getlength(line) / scale + 30 + 28 + 18
        left = cx - width / 2
        draw.rounded_rectangle((px(left), px(top), px(left + width), px(top + 30)), px(15), fill='#000000')
        for ex in (left + 14, left + 14 + 9):
            draw.rounded_rectangle((px(ex), px(top + 8), px(ex + 5), px(top + 22)), px(2.5),
                                   fill=ms.CLASSIC['lamp'])
        draw.text((px(left + 44), px(top + 15)), line, fill='#FFFFFF', font=font, anchor='lm')
        label = ms.face(scale, 12, 400, 14)
        draw.text((px(cx), px(top + 50)), f'{i + 1}  {rule}', fill='#14161A', font=label, anchor='mm')
    draw.text((px(w / 2), px(h - 20)), 'Esc ends it. Clicking the line moves on. Settings stays closed.',
              fill='#14161A', font=ms.face(scale, 12, 600, 14), anchor='mm')
    image.resize((w, h), Image.Resampling.LANCZOS).save(HERE / 'first-run-notch.png', optimize=True)


def main():
    window = Still(880, 680, 'Timers', 'Timers and focus rounds.', ms.CLASSIC,
                   tabs=(('Timer', True), ('Pomodoro', False)))
    window.rows((('Timer', [sw('Finish sound', caption='Play a sound when a timer ends.'),
                            edit('Timer length', '25:00', 'Minutes, m:ss or h:mm:ss.', 128),
                            btn('Start timer', 'Start timer')]),))
    window.save('rail-timers-classic.png')

    window = Still(880, 680, 'Agents', 'Show when coding agents work.', ms.CLASSIC)
    agents = [sw('Show agent status', caption='Eyes show a coding agent working.'),
              btn('Add all', 'Add all', 'Every detected agent.')]
    agents += [btn(name, 'Add hook', state, dim=state == 'Not installed.') for name, state in
               (('Claude Code', 'Hook added.'), ('Codex', 'Detected.'), ('Gemini CLI', 'Not installed.'),
                ('Antigravity', 'Detected.'))]
    window.rows((('Hooks', agents),))
    window.save('agents-classic.png')

    window = Still(880, 680, 'General', 'Where ROQA shows up.', ms.CLASSIC)
    window.rows((('Startup and privacy', [
        sw('Start with Windows', caption='Open ROQA when you sign in.'),
        sw('Reminder sounds', False, 'Timer and prayer sounds.'),
        sw('Click through while holding a key', False, "Hold it to click what's behind ROQA."),
        pick('Click-through key', 'Alt', 120, 'Turn on Click through above.', dim=True)]),))
    window.footer('Changes apply as you go.')
    window.save('general-dependent-classic.png')

    window = Still(880, 680, 'Prayer', 'Tune prayer times and reminders.', ms.LIGHT)
    window.rows((('Reminders', [sw('Prayer reminders', caption='Worked out here from your Weather location.'),
                                sw('Pause media at prayer time', False, 'Turn on the Media tab first.', dim=True)]),
                 ('Sound', [pick('Prayer sound', 'Silent', 230),
                            btn('Browse...', 'Browse...', 'Choose a sound file.'),
                            btn('Test sound', 'Test sound', 'Choose a sound to test.', dim=True)])))
    window.save('prayer-dependent-light.png')

    window = Still(880, 680, 'About', 'Version, backups and defaults.', ms.CLASSIC)
    window.rows((('Settings and pins', [
        ('Review backup', 'roqa-backup.txt. Preview only. Nothing changed.', 'button', 'Cancel', 84),
        btn('Import backup', 'Import backup', 'Changes 12 settings and your pins.', 128)]),
        ('Diagnostics', [edit('Report file', '', 'Leave empty to turn off.', 220)]),
        ('Reset', [('Reset settings', 'Reset every setting? Pins stay.', 'pair', ('Keep', 'Reset'), 176)])),
        focus='Keep')
    window.save('about-reset-confirm-classic.png')

    window = Still(880, 680, 'About', 'Version, backups and defaults.', ms.CLASSIC)
    window.rows((('ROQA', [('ROQA 0.9.0 (f0b6c8f)', '', 'button', 'Replay the hello', 150)]),
                 ('Reset', [btn('Reset settings', 'Reset settings', 'Your pins stay.', 150)])),
                focus='Reset settings')
    window.footer('Settings reset. Your pins stayed.')
    window.save('about-after-reset-classic.png')

    greeting()


if __name__ == '__main__':
    main()
