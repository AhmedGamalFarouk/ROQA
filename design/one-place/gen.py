"""Draws the pictures for the one-place layout: python -I gen.py [names]. The tools are design/ease's; the icons and figures
are read from ROQA's own code."""
import concurrent.futures as cf, importlib.util, json, os, re, sys
sys.dont_write_bytecode = True  # loading design/ease/gen.py would leave a cache folder beside it
here = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location('ease', os.path.join(here, '..', 'ease', 'gen.py'))
ease = importlib.util.module_from_spec(spec); spec.loader.exec_module(ease)
ease.here, ease.work, ease.SHEETS = here, os.path.join(here, '..', '..', 'artifacts', 'one-place', 'pictures'), {}
cell, page, SHEETS = ease.cell, ease.page, ease.SHEETS

def figures():
    text = open(os.path.join(here, '..', '..', 'src', 'graphics', 'numerals.rs'), encoding='utf-8').read()
    found = re.findall(r"""'(\\u\{b0\}|.)'(?: \| '[^']+')? => \(\s*([\d.]+),\s*"([^"]+)",?\s*\)""", text)
    return {'°' if c.startswith('\\') else c: [float(w), d] for c, w, d in found}

icons = ease.icons
ease.icons = lambda: dict(icons(), figures=figures())
exec(open(os.path.join(here, 'sheets.py'), encoding='utf-8').read())

if __name__ == '__main__':
    assert set('0123456789/%-+°') <= set(figures()), 'numerals.rs is written another way now'
    with cf.ThreadPoolExecutor(4) as pool:
        for result in pool.map(ease.shot, sys.argv[1:] or list(SHEETS)): print(result)
