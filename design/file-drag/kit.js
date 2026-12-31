
// ---- a file in the hand. Windows draws the picture and the words; the rest is ROQA's.
const EXT={pdf:'#c0564a',jpg:'#4f8f7c',exe:'#5b86b0',folder:'#c99a3c'};
function held(x,y,kind,words,no){const w=textWidth(words,12)+34,g=kind=='folder'?'Folder':kind=='jpg'?'Display':'File';
 return `<div class="n" style="position:absolute;left:${x}px;top:${y}px;width:0;height:0;z-index:5"><i style="left:-24px;top:-46px;width:48px;height:56px;border-radius:9px;background:${EXT[kind]};opacity:.82;box-shadow:0 6px 14px rgba(0,0,0,.35)"></i>${(()=>{const p=new P();p.ic(g,-11,-29,22,1,{c:'#fff'});return p.h})()}
 <svg style="left:-2px;top:-6px;width:18px;height:24px" viewBox="0 0 18 24"><path d="M2 1 V18 L6.5 14 L9.5 21 L12.5 19.8 L9.6 13 H15.5 Z" fill="#fff" stroke="#111" stroke-width="1.3" stroke-linejoin="round"/></svg>
 ${words?`<i style="left:16px;top:12px;width:${w}px;height:24px;border-radius:5px;background:#fff;box-shadow:0 2px 8px rgba(0,0,0,.35)"></i><b style="left:22px;top:12px;height:24px;width:18px;line-height:24px;color:${no?'#c0392b':'#1763b8'};font-size:13px;font-weight:700">${no?'⦸':'→'}</b><b style="left:40px;top:12px;height:24px;line-height:24px;color:#1b1f26;font-size:12px">${words}</b>`:''}</div>`}
// A piece of the dock, 64 high, at the bottom of a piece of the screen.
const W3=400;
function piece(h,draw,over){const p=new P();p.box(0,h-64,W3,64,'#000',0);draw(p,h-64);return `<div class="screen" style="margin:0 auto;width:${W3}px;height:${h}px"><div class="n" style="left:0;margin:0;width:${W3}px;height:${h}px">${p.h}</div>${over}</div>`}
const appAt=(p,i,x,y,lit)=>{const [g,c]=APPS[i];if(lit)p.box(x+4,y+8,48,48,p.t.sel,14);p.box(x+8,y+12,40,40,c,11).ic(g,x+18,y+22,20,1,{c:'#fff'})};
const four=(p,y,lit=-1,from=88)=>[3,4,1,2].forEach((a,i)=>appAt(p,a,from+56*i,y,i==lit));
const overApp=()=>piece(170,(p,y)=>four(p,y,1),held(172,124,'pdf','Open with Media'));
const between=()=>piece(170,(p,y)=>{four(p,y);p.box(198,y+12,4,40,p.t.lamp)},held(200,124,'exe','Pin here'));
const overFolder=()=>piece(170,(p,y)=>{four(p,y);appAt(p,0,312,y,1);},held(340,124,'jpg','Move to Photos').replace(/left:16px;top:12px/,'left:-122px;top:12px').replace('left:22px;top:12px','left:-116px;top:12px').replace('left:40px;top:12px','left:-98px;top:12px'));
const groupTile=(p,x,y,lit)=>{if(lit)p.box(x+4,y+8,48,48,p.t.sel,14);p.box(x+8,y+12,40,40,'rgb(60,62,68)',11);[3,5,6,7].forEach((a,i)=>p.box(x+13+16*(i%2),y+17+16*(i>>1),14,14,APPS[a][1],4))};
const overGroup=()=>piece(250,(p,y)=>{four(p,y,-1,32);groupTile(p,256,y,1);p.box(190,y-92,188,76,'#000',26);[3,5,6].forEach((a,i)=>appAt(p,a,200+56*i,y-82,i==1))},held(284,124,'pdf','Open with Screens').replace(/left:16px;top:12px/,'left:-146px;top:12px').replace('left:22px;top:12px','left:-140px;top:12px').replace('left:40px;top:12px','left:-122px;top:12px'));
const overPlaces=()=>piece(250,(p,y)=>{p.box(12,y+10,44,44,p.t.sel);cellAt(p,'Drive',8,y);four(p,y,-1,120);p.box(12,y-138,232,124,'#000',26);
  [['Drive','Windows','212 GB free'],['Drive','Games','640 GB free'],['Trash','Recycle Bin','3 items']].forEach(([i,n,s],k)=>{const r=y-130+36*k;if(k==2)p.box(20,r,216,36,p.t.sel);p.ic(i,32,r+10,16,.85);p.tx(n,58,r,100,36,{b:600}).tx(s,140,r,86,36,{z:12,a:.7,al:'right'})})},held(176,144,'pdf','Move to Recycle Bin'));
const nowhere=()=>piece(170,(p,y)=>{cellAt(p,'Search',8,y);cellAt(p,'TaskView',60,y);four(p,y,-1,124)},held(86,124,'pdf','',1)+`<svg style="position:absolute;left:92px;top:116px;width:20px;height:20px;z-index:6" viewBox="0 0 20 20"><circle cx="10" cy="10" r="7.5" fill="#fff" stroke="#c0392b" stroke-width="2.6"/><path d="M5 5 L15 15" stroke="#c0392b" stroke-width="2.6"/></svg>`);
// The Shelf page while a file is over the notch: two places, the first much the larger.
const takes=on=>p=>{[['Shelf','Keep here','It will wait.',24,228],['Share','Share','Send it now.',260,116]].forEach(([g,a,b,x,w],i)=>{const lit=i==on;p.box(x,56,w,96,lit?p.t.sel:p.t.row,16).ic(g,x+w/2-11,70,22,lit?1:.7,{dot:lit?p.t.lamp:null}).tx(a,x,98,w,20,{b:600,al:'center'}).tx(b,x,118,w,18,{z:12,a:.7,al:'center'})});
 p.h+=held(on?356:220,146,'pdf','')};
const kept=p=>{p.box(24,54,160,32,p.t.row).box(24,54,80,32,p.t.sel).tx('Files 3',24,54,80,32,{z:12,b:600,al:'center'}).tx('Copied 9',104,54,80,32,{z:12,a:.75,al:'center'}).chip(240,54,96,32,{s:'Drag all 3',z:12}).box(344,54,32,32,p.t.row).ic('Add',351,61,18,1);
  [['Display','Harbour at dusk.jpg'],['Forward','Garden plan, example.com'],['File','Invoice March.pdf']].forEach(([g,s],i)=>{const y=96+36*i;if(i==0)p.box(24,y,352,36,p.t.sel).ic('Share',302,y+10,16,1).ic('Close',336,y+10,16,1);p.ic(g,36,y+10,16,.75).tx(s,64,y,220,36)})};
