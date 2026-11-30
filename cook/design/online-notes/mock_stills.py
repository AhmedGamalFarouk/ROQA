"""Static mocks for Online notes. Reuses the Settings mock renderer; never controls the desktop. Needs Pillow."""

import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / 'settings-redesign'))
import mock_stills as base  # noqa: E402
from mock_stills import CLASSIC, LIGHT, Still, button, pick, switch  # noqa: E402

# Approximate Midnight tokens for the mock only; the build takes them from theme.rs.
MIDNIGHT = dict(body='#0B1020', rail='#0E1428', panel='#141B33', control='#1E2745',
                selected='#283254', focused='#2E3960', ink='#E8EEFF', caption='#9AA3BF',
                icon='#DCE1EE', lamp='#FFB454', knob='#E5E7EC', on_knob='#0B1020',
                track='#151C33', thumb='#6E7896', chrome='#10162A')


class Mock(Still):
    def switch(self, right, mid, on):
        if on is not None:  # None = a Note row: text only, no control
            super().switch(right, mid, on)


base.HERE = HERE  # Still.save writes next to this script


def edit(label, value, caption, width=216):
    return label, caption, 'edit', value, width


def note(text):
    return text, '', 'switch', None, 0


DETECT = 'Shares your location with Open-Meteo. Hourly at most.'
CITY = 'Looked up once on Open-Meteo. Leave empty for no weather.'
PRAYER = 'Worked out on this PC. Uses the Weather location.'
CODEX = 'Codex asks OpenAI for your limits.'
AGY = 'Antigravity asks Google for your limits.'
ONLINE = 'Only Weather and Limits go online. The rest stays on this PC.'


def weather(detect=True, city='Cairo'):
    return (
        ('Location', '', [switch('Detect location automatically', detect, DETECT),
                          edit('Weather city', city, CITY)]),
        ('Units', '', [pick('Temperature units', 'Automatic', 170)]),
    )


def main():
    for title, sub, pal, groups, name, dpi, tabs in (
        ('Weather', 'Set your location and units.', CLASSIC, weather(), 'weather-classic.png', 1, ()),
        ('Weather', 'Set your location and units.', LIGHT, weather(False, ''), 'weather-light-off.png', 1, ()),
        ('Prayer', 'Tune prayer times and reminders.', MIDNIGHT,
         (('Reminders', '', [switch('Prayer reminders', True, PRAYER),
                             pick('Prayer method', 'Egyptian General Authority', 260),
                             pick('Heads-up before the prayer', '5 minutes before'),
                             switch('Pause media at prayer time', False,
                                    'Requires the Media tab. Never resumes.')]),),
         'prayer-midnight.png', 1, ()),
        ('Limits & agents', 'Manage limits and agent hooks.', CLASSIC,
         (('Dock', '', [switch('Show AI limits in the dock')]),
          ('Permissions', '', [switch('Run Codex on refresh', True, CODEX),
                               switch('Run Antigravity on refresh', False, AGY)]),
          ('Display', '', [pick('Antigravity models', 'All models', 240)])),
         'limits-classic.png', 1, (('Limits', True), ('Agents', False))),
        ('Limits & agents', 'Manage limits and agent hooks.', LIGHT,
         (('Permissions', '', [switch('Run Codex on refresh', True, CODEX),
                               switch('Run Antigravity on refresh', False, AGY)]),),
         'limits-compact-light.png', 1.25, (('Limits', True), ('Agents', False))),
        ('About', 'Version, backups and defaults.', CLASSIC,
         (('ROQA', '', [note('ROQA 0.1.0 (84771b3)')]),
          ('Online', '', [note(ONLINE)]),
          ('Settings and pins', '', [button('Export file', 'Export', 'Save a backup'),
                                     button('Import file', 'Import', 'Restore a backup')])),
         'about-classic.png', 1, ()),
    ):
        size = (600, 472) if dpi != 1 else (880, 680)
        window = Mock(*size, title, sub, pal, dpi=dpi, tabs=tabs)
        window.groups(groups)
        window.save(name)
    for line in (DETECT, CITY, PRAYER, CODEX, AGY, ONLINE):
        for sentence in line.replace('.', '.|').split('|'):
            assert len(sentence.split()) <= 7, sentence
            assert '!' not in sentence and '—' not in sentence


if __name__ == '__main__':
    main()
