import json,subprocess,sys,os,concurrent.futures as cf
here=os.path.dirname(os.path.abspath(__file__)); out=os.path.join(os.path.dirname(here),'out')
chrome=r'C:\Program Files\Google\Chrome\Application\chrome.exe'
def cell(l,js): return f"<div class=c><p>{l}</p><div class=edge data-j=\"{js}\"></div></div>"
def page(title,sub,cols,cells,w): return f"<h1>{title}</h1><h2>{sub}</h2><div class=g style='grid-template-columns:repeat({cols},1fr)'>{''.join(cells)}</div>",w
A=[('Now','now'),('Media','media'),('Weather','weather'),('Prayer','prayer'),('Timer','timer'),('Timer, running','run'),('Today','today'),('Dhikr','dhikr'),('Prayer in Ramadan','ramadan')]
S={}
for th in('dark','light'): S['pages-'+th]=(*page('Every open page','Same edges, same rows. The tabs sit at the top and never move.',3,[cell(l,f"panel('{n}','{th}')") for l,n in A],1410),0)
S['shelf-copied']=(*page('Shelf and Copied','Six items at a glance, the rest one scroll away. The page is only as tall as its list.',3,[cell('Files, 12 kept',"panel('files','dark')"),cell('Copied, 9 kept',"panel('copied','dark')"),cell('Copied, light',"panel('copied','light')"),cell('Files, 3 kept',"panel('filesFew','dark')"),cell('Shelf, empty',"panel('shelfEmpty','dark')"),cell('Files, light',"panel('files','light')")],1410),0)
S['steady']=(*page('What stays still','Pointing at a tab names it at the right. A taller page or an alert grows downward only.',3,[cell('Pointing at Shelf while on Timer',"panel('timer','dark',4)"),cell('Two reminders waiting',"panel('remind','dark')"),cell('An alert on Prayer',"panel('notice','dark')")],1410),0)
K=[('Off (as today)','plain'),('Next prayer','far'),('Within the last hour','near'),('Music playing','medp'),('System readings on, today','sys'),('System readings on, with prayer','sysp')]
S['closed']=(*page('Next prayer on the closed notch','Off by default. Sizes are the real ones, enlarged.',3,[cell(l,f"pill('{k}','{th}')") for th in('dark','light') for l,k in K],1110),0)
def old(n): return f"<div class=c><p>{n[0]}</p><div class=o style='background-image:url(../today/classic-{n[1]}.png)'><s style='left:36px'></s><s class=k style='left:40px'></s></div></div>"
def new(n): return f"<div class=c><p>{n[0]}</p><div class='edge v' data-j=\"panel('{n[1]}','dark')\"></div></div>"
S['before-after']=("<h1>Today</h1><h2>Two left edges: red at 16, blue at 20. Titles start at different heights, and the tabs drop when a page is taller.</h2><div class=g style='grid-template-columns:repeat(4,1fr)'>"+''.join(map(old,[('Weather','weather'),('Prayer','prayer'),('Timer','timer'),('Dhikr','dhikr')]))+"</div><h1>Proposed</h1><h2>One left edge, one row to read, one row to press.</h2><div class=g style='grid-template-columns:repeat(4,1fr)'>"+''.join(map(new,[('Weather','weather'),('Prayer','prayer'),('Timer','remind'),('Dhikr','dhikr')]))+'</div>',1840,0)
def scr(l,js,top): return f"<h2 style='padding:14px 28px 8px'>{l}</h2><div class=scr><div class=strip><q>Garden ideas</q><q>Recipes</q><q>Train times</q><q class=on>Weekend plans</q><q>Library</q><q>Maps</q><q>Photos</q><q>Notes</q></div><div class=addr></div><div class=doc><em></em><em></em><em></em><em></em></div><div class=nt data-j=\"{js}\"></div></div>"
S['true-size']=(scr('Second screen, 1920 wide, true size: Shelf open',"panel('files','dark')",0)+scr('Main screen, 1920 wide, true size: closed, next prayer and system readings on',"pill('sysp','dark')",0),1920,1)
def shot(n):
    body,w,one=S[n]; f=os.path.join(here,n+'.html')
    open(f,'w',encoding='utf-8').write(f"<!doctype html><meta charset=utf-8><link rel=stylesheet href=base.css><body style='width:{w}px'>{body}<script src=kit.js></script><script>document.querySelectorAll('[data-j]').forEach(e=>e.innerHTML=eval(e.dataset.j));document.title=document.body.scrollHeight</script>")
    base=[chrome,'--headless=new','--disable-gpu','--hide-scrollbars','--no-first-run',f'--force-device-scale-factor={1 if one else 1.5}',f'--user-data-dir={here}\\cd-{n}']
    u='file:///'+f.replace('\\','/')
    subprocess.run(base+[f'--window-size={w},1500',f'--screenshot={out}\\{n}.png',u],capture_output=True,timeout=40)
    from PIL import Image,ImageChops
    im=Image.open(f'{out}\\{n}.png').convert('RGB'); bg=Image.new('RGB',im.size,(98,108,122)); bb=ImageChops.difference(im,bg).getbbox(); im.crop((0,0,im.width,min(im.height,bb[3]+30))).save(f'{out}\\{n}.png'); return n,im.size,bb
if __name__=='__main__':
    names=sys.argv[1:] or list(S)
    with cf.ThreadPoolExecutor(3) as ex:
        for r in ex.map(shot,names): print(r)
