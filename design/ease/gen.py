"""Draws the pictures for the ease-of-use plan: python -I gen.py [names]. The icons are read from ROQA's own code."""
import json, os, re, subprocess, sys, concurrent.futures as cf
from PIL import Image, ImageChops
here = os.path.dirname(os.path.abspath(__file__))
work = os.path.join(here, '..', '..', 'artifacts', 'ease', 'pictures')
chrome = r'C:\Program Files\Google\Chrome\Application\chrome.exe'

def icons():
    text = open(os.path.join(here, '..', '..', 'src', 'graphics', 'glyphs', 'icons.rs'), encoding='utf-8').read()
    paths, dots, marks = text.split('pub(super) fn dot(')[0], text.split('pub(super) fn dot(')[1].split('pub(super) fn marks(')[0], text.split('pub(super) fn marks(')[1]
    out = {}
    for names, _, d in re.findall(r'((?:Glyph::\w+(?: \| )?)+) => (\{\s*)?"([^"]*)"', paths):
        for n in re.findall(r'Glyph::(\w+)', names): out[n] = dict(d=d, dot=None, marks=[])
    for names, x, y, s in re.findall(r'((?:Glyph::\w+(?: \| )?)+) => round\(([\d.]+), ([\d.]+), ([\d.]+)\)', dots):
        for n in re.findall(r'Glyph::(\w+)', names): out[n]['dot'] = [float(x), float(y), float(s)]
    for name, body in re.findall(r'Glyph::(\w+) => &\[(.*?)\],\n', marks, re.S):
        out[name]['marks'] = [[float(v) for v in m] for m in re.findall(r'\(([\d.]+), ([\d.]+), ([\d.]+)\)', body)]
    return out

def cell(title, js, note=''): return f'<div class=c><p>{title}{f"<em>{note}</em>" if note else ""}</p><div data-j="{js}"></div></div>'
def page(title, sub, cols, cells, width): return f"<h1>{title}</h1><h2>{sub}</h2><div class=g style='grid-template-columns:repeat({cols},1fr)'>{''.join(cells)}</div>", width
SHEETS = {}
exec(open(os.path.join(here, 'sheets.py'), encoding='utf-8').read())

def shot(name):
    body, width = SHEETS[name]
    os.makedirs(work, exist_ok=True)
    file = os.path.join(work, name + '.html')
    kit = open(os.path.join(here, 'kit.js'), encoding='utf-8').read()
    css = open(os.path.join(here, 'base.css'), encoding='utf-8').read()
    open(file, 'w', encoding='utf-8').write(f"<!doctype html><meta charset=utf-8><style>{css}</style><body style='width:{width}px'>{body}<script>const ICON={json.dumps(icons())};\n{kit}\ndocument.querySelectorAll('[data-j]').forEach(e=>e.innerHTML=eval(e.dataset.j))</script>")
    png = os.path.join(here, name + '.png')
    subprocess.run([chrome, '--headless=new', '--disable-gpu', '--hide-scrollbars', '--no-first-run', '--force-device-scale-factor=1.5', f'--user-data-dir={work}\\chrome-{name}', f'--window-size={width},3200', f'--screenshot={png}', 'file:///' + os.path.abspath(file).replace('\\', '/')], capture_output=True, timeout=90)
    im = Image.open(png).convert('RGB')
    box = ImageChops.difference(im, Image.new('RGB', im.size, (98, 108, 122))).getbbox()
    im.crop((0, 0, im.width, min(im.height, box[3] + 36))).save(png)
    return name, Image.open(png).size

if __name__ == '__main__':
    with cf.ThreadPoolExecutor(3) as pool:
        for result in pool.map(shot, sys.argv[1:] or list(SHEETS)): print(result)
