// One DIP = one CSS px. Positions are the live ones: notch 400 wide, margin 24, gap 8, a 40 row to read, a 36 row to press;
// Settings 880 x 680, rail 184. ICON comes from src/graphics/glyphs/icons.rs.
const LAMP='#FFB454',ROW='rgb(23,23,25)',SEL='rgb(41,41,45)',RAIL='rgb(17,17,19)',ink=a=>`rgba(255,255,255,${a})`;
const DOCK={d:'M7 7.6H17A4.4 4.4 0 0 1 17 16.4H7A4.4 4.4 0 0 1 7 7.6ZM11.4 12H16',dot:[7.6,12,3.4],marks:[]};
class P{constructor(){this.h=''}
 box(x,y,w,h,c,r,more=''){this.h+=`<i style="left:${x}px;top:${y}px;width:${w}px;height:${h}px;background:${c};border-radius:${r??h/2}px;${more}"></i>`;return this}
 tx(s,x,y,w,h,{z=13,b=400,a=1,al='left',c,d,wrap}={}){this.h+=`<b class="${d||z>=20?'d':''}" style="left:${x}px;top:${y}px;width:${w}px;height:${h}px;line-height:${wrap?18:h}px;${wrap?'white-space:normal;':''}font-size:${z}px;font-weight:${b};color:${c||ink(a)};text-align:${al}">${s}</b>`;return this}
 ic(n,x,y,z,a=1,dot){const g=n=='Dock'?DOCK:ICON[n],c=ink(a);
  this.h+=`<svg viewBox="0 0 24 24" style="left:${x}px;top:${y}px;width:${z}px;height:${z}px" fill="none" stroke="${c}" stroke-width="${z<17?2.2:1.75}" stroke-linecap="round" stroke-linejoin="round">${g.d?`<path d="${g.d}"/>`:''}${g.dot?`<circle cx="${g.dot[0]}" cy="${g.dot[1]}" r="${g.dot[2]/2}" fill="${dot||c}" stroke="none"/>`:''}${g.marks.map(m=>`<circle cx="${m[0]}" cy="${m[1]}" r="${m[2]/2}" fill="${c}" stroke="none"/>`).join('')}</svg>`;return this}
 chip(s,x,y,w,h,{pri,ic,z=13,b=600,bg}={}){this.box(x,y,w,h,pri?'#fff':bg||ROW);
  this.h+=`<u style="left:${x}px;top:${y}px;width:${w}px;height:${h}px;color:${pri?'#111':'#fff'};font-size:${z}px;font-weight:${b};position:absolute">${ic?`<span style="position:relative;width:16px;height:16px">${new P().ic(ic,0,0,16,.75).h}</span>`:''}<span>${s}</span></u>`;return this}
}
// ---- the notch
const TABS=[['Clock','Now'],['PartlyCloudy','Weather'],['Prayer','Prayer'],['Timer','Timer'],['Shelf','Shelf'],['Calendar','Today'],['Dhikr','Dhikr']];
function shape(w,h,r,e){let p=`M${-e} 0 A${e} ${e} 0 0 1 0 ${e} V${h-r} A${r} ${r} 0 0 0 ${r} ${h} H${w-r} A${r} ${r} 0 0 0 ${w} ${h-r} V${e} A${e} ${e} 0 0 1 ${w+e} 0 Z`;
 const m=`M${r-6} ${h-1} C${r+3} ${h} ${r-2} ${h+9} ${r-2} ${h+16} A15.5 15.5 0 0 0 ${r+29} ${h+16} C${r+29} ${h+9} ${r+24} ${h} ${r+33} ${h-1} Z`;
 return `<svg class="shape" style="left:${-e}px;top:0;width:${w+2*e}px;height:${h+40}px" viewBox="${-e} 0 ${w+2*e} ${h+40}"><path d="${p}" fill="#000"/><path d="${m}" fill="#000"/><circle cx="${r+7.5}" cy="${h+15}" r="3" fill="${LAMP}"/><circle cx="${r+19.5}" cy="${h+15}" r="3" fill="${LAMP}"/></svg>`}
function open(h,active,label,draw){const p=new P();TABS.forEach(([g],i)=>{const x=23+30*i,on=i==active;if(on)p.box(x-6,8,30,30,'rgb(51,51,51)',15);p.ic(g,x+1,15,16,on?1:.62,on?LAMP:null)});
 p.tx(label,220,12,156,22,{z:13,b:600,al:'right'});draw(p);return `<div class="n" style="width:400px;height:${h+44}px">${shape(400,h,40,14)}${p.h}</div>`}
function textWidth(s,font){const c=textWidth.c||(textWidth.c=document.createElement('canvas').getContext('2d'));c.font=font;return c.measureText(s).width}
function notice(icon,title,sub,buttons=[]){const p=new P(),f='"Segoe UI Variable Text"';
 const words=Math.max(textWidth(title,`600 13px ${f}`),sub?textWidth(sub,`400 12px ${f}`):0),bw=buttons.map(b=>Math.ceil(textWidth(b,`600 12px ${f}`))+32),all=bw.reduce((a,b)=>a+b+6,0);
 const w=Math.max(320,Math.ceil(56+words+(all?14+all-6:0)+20));
 p.ic(icon,27,22,16,1);sub?p.tx(title,56,14,words+4,18,{b:600}).tx(sub,56,31,words+4,16,{z:12,a:.72}):p.tx(title,56,20,words+4,20,{b:600});
 let x=w-20;for(let i=buttons.length-1;i>=0;i--){x-=bw[i];p.chip(buttons[i],x,16,bw[i],28,{pri:i==buttons.length-1,z:12,bg:'rgb(51,51,51)'});x-=6}
 return `<div class="n" style="width:${w}px;height:104px">${shape(w,60,28,14)}${p.h}</div>`}
// The notice row under an open page: 44 high, the words 44 in, buttons 28 high and 8 from the end.
function foot(p,y,icon,title,sub,buttons=[],pri=1){p.box(24,y,352,44,ROW).ic(icon,38,y+13,18,1);sub?p.tx(title,68,y+5,230,18,{b:600}).tx(sub,68,y+22,230,16,{z:12,a:.72}):p.tx(title,68,y+12,290,20,{b:600});
 let x=368;for(let i=buttons.length-1;i>=0;i--){const w=buttons[i].length>4?72:64;x-=w;p.chip(buttons[i],x,y+8,w,28,{pri:pri&&i==buttons.length-1,z:12,bg:'rgb(58,58,62)'});x-=6}return p}
const PRAYERS=[['Fajr','5:15'],['Dhuhr','11:55'],['Asr','2:42'],['Maghrib','5:01'],['Isha','6:24']];
function prayer(p){p.tx('5:01',24,50,120,40,{z:34,b:600}).tx('Maghrib in 1 h 20 min',200,53,176,18,{b:600}).box(200,79,100,3,'#fff').box(311,79,65,3,ink(.2)).box(301,76,9,9,LAMP);
 PRAYERS.forEach(([a,b],i)=>{const x=24+72*i;if(i==3)p.box(x,104,64,36,SEL);p.tx(a,x,107,64,15,{z:11.5,al:'center',a:i==3?1:.78,b:i==3?600:400}).tx(b,x,121,64,16,{b:600,al:'center'})});return p}
function timers(p,last){['5','10','15',last].forEach((n,i)=>{const w=Number(n)?`${n} <span style="font-size:12px;font-weight:400;opacity:.7">min</span>`:n;p.box(24+90*i,52,82,40,ROW).tx(w,24+90*i,52,82,40,{z:Number(n)?20:14,b:600,al:'center'})});
 return p.chip('Focus',24,104,112,36,{ic:'Focus'}).chip('Remind',144,104,112,36,{ic:'Bell'}).chip('Stopwatch',264,104,112,36,{ic:'Timer'})}
// ---- the small box (Remind's)
function small(title,typed,note,rows,ok,h){const p=new P(),W=400;let y=62+32+10;h=h||(rows?104+rows.length*36+52:172);
 p.tx(title,24,24,352,22,{z:14,b:600}).box(24,54,352,34,'rgb(58,58,62)').tx(typed+'<span style="display:inline-block;width:1px;height:16px;background:#fff;vertical-align:-3px;margin-left:1px"></span>',38,54,320,34,{z:14});
 if(rows)rows.forEach(([a,b],i)=>{const t=100+36*i;if(i==0)p.box(24,t,352,36,SEL);p.ic('Pin',38,t+10,16,.75).tx(a,64,t,170,36,{z:14}).tx(b,234,t,124,36,{a:.66,al:'right'})});
 else p.tx(note,24,98,352,20,{a:.78});
 const b=h-48;p.chip('Cancel',168,b,100,32,{bg:'rgb(58,58,62)',z:14}).chip(ok,276,b,100,32,{pri:1,z:14});
 return `<div class="n" style="width:${W}px;height:${h}px"><i style="inset:0;background:${RAIL};border-radius:24px;box-shadow:0 10px 30px rgba(0,0,0,.35)"></i>${p.h}</div>`}
// ---- Settings
const NAV=[['Gear','General'],['Theme','Appearance'],['Dock','Dock'],['Notch','Notch'],['Timer','Timers'],['Glass','Water'],['PartlyCloudy','Weather'],['Prayer','Prayer'],['Limits','AI limits'],['Prompt','Agents'],['Keys','Shortcuts'],['Info','About']];
const MARK=`<span class="d" style="font-weight:600;font-size:34px;letter-spacing:-.5px">roqa</span>`;
function win(at,sub,tabs,cards,{h=680,marks=[],bare}={}){const p=new P();
 if(bare){p.tx(at,212,22,360,40,{z:27,b:600}).tx(sub,212,64,360,20,{z:14,a:.66});const end=sheet(p,tabs,cards);
  return `<div class="w" style="width:696px;height:${end+6}px;background:#000"><div style="position:absolute;left:-184px;top:0;width:880px;height:${end}px">${p.h}</div></div>`}
 p.box(0,0,184,h,RAIL,0).tx(MARK,23,14,100,46,{z:34}).box(56,20,7,7,LAMP).box(67,20,7,7,LAMP);
 NAV.forEach(([g,n],i)=>{const y=74+44*i,on=n==at;if(on)p.box(12,y,160,38,SEL);p.ic(g,28,y+11,16,on?1:.85,on?LAMP:null).tx(n,58,y,110,38,{z:14,b:on?600:400})});
 p.tx(at,212,22,360,40,{z:27,b:600}).tx(sub,212,64,360,20,{z:14,a:.66});
 p.box(595,28,221,34,ROW).ic('Search',610,37,16,.8).tx('Search settings',638,28,160,34,{z:14,a:.66}).ic('Close',839,16,16,1);
 sheet(p,tabs,cards);
 p.box(184,h-58,696,58,RAIL,0).tx('Changes apply as you go',212,h-39,300,20,{z:14,a:.66}).chip('Close',754,h-45,98,34,{bg:SEL,z:14});
 marks.forEach(([s,x,ty])=>{p.h+=`<span class="tag" style="left:${x}px;top:${ty}px">${s}</span>`});
 return `<div class="w" style="width:880px;height:${h}px;background:#000">${p.h}</div>`}
// The Tabs strip as it is today: seven tiles, each with its switch.
const strip={h:104,draw:(p,y)=>TABS.forEach(([g,n],i)=>{const x=230+87*i,on=i<6,a=on?1:.45;p.ic(i?g:'Music',x+32,y+14,18,a).tx(i?n:'Media',x,y+44,82,20,{z:14,al:'center',a}).box(x+20,y+70,40,23,on?LAMP:'rgb(72,72,78)').box(on?x+40:x+23,y+73,17,17,on?'#17120a':'#fff')})};
// The tabs and cards of a page; returns where they end.
function sheet(p,tabs,cards){let y=96;if(tabs){let x=212;tabs.forEach(([n,on])=>{const w=Math.ceil(textWidth(n,'14px "Segoe UI Variable Text"'))+28;p.box(x,y,w,32,on?SEL:ROW).tx(n,x,y,w,32,{z:14,al:'center'});x+=w+6});y+=44}
 cards.forEach(c=>{p.tx(c.label,212,y+4,500,24,{z:14.5,b:600});let t=y+36;if(c.sub){p.tx(c.sub,212,t-6,560,20,{z:14,a:.66});t+=22}
  const rows=c.rows.map(r=>({...r,h:r.h||(r.cap?56:44)})),H=rows.reduce((a,r)=>a+r.h,0)+4;p.box(212,t,640,H,ROW,16);let ry=t+2;
  rows.forEach(r=>{row(p,r,ry);ry+=r.h});y=t+H+18});return y}
// Only a few rows of a page, close up.
function bit(rows){const p=new P();let y=18;const H=rows.reduce((a,r)=>a+(r.h||(r.cap?56:44)),0)+4;p.box(212,16,640,H,ROW,16);rows.forEach(r=>{r={...r,h:r.h||(r.cap?56:44)};row(p,r,y);y+=r.h});
 return `<div class="w" style="width:672px;height:${H+32}px;background:#000;border-radius:28px"><div style="position:absolute;left:-196px;top:0;width:880px;height:${H+32}px">${p.h}</div></div>`}
const stack=(...parts)=>parts.map(([t,n,h],i)=>`<p style="${i?'padding-top:40px':'padding-top:0'}">${t}<em>${n}</em></p>${h}`).join('');
function row(p,r,y){const mid=y+r.h/2,off=r.dim?.45:1;
 if(r.name){r.cap?p.tx(r.name,230,mid-20,420,20,{z:14,a:off}).tx(r.cap,230,mid,440,20,{z:14,a:.62*off}):p.tx(r.name,230,mid-11,440,22,{z:14,a:off})}
 if(r.tag)p.h+=`<span class="tag" style="left:${r.tagx||470}px;top:${mid-12}px">${r.tag}</span>`;
 if(r.on!=null){const l=794;p.box(l,mid-11.5,40,23,r.on?LAMP:'rgb(72,72,78)').box(r.on?l+20:l+3,mid-8.5,17,17,r.on?'#17120a':'#fff')}
 if(r.keys){let x=780;[...r.keys].reverse().forEach(k=>{const w=Math.max(24,Math.ceil(textWidth(k,'13px "Segoe UI Variable Text"'))+14);x-=w;p.box(x,mid-12,w,24,'rgb(58,58,62)',6).tx(k,x,mid-12,w,24,{al:'center'});x-=4})}
 if(r.press)p.box(604,mid-15,176,30,'rgb(58,58,62)',15,`box-shadow:0 0 0 2px ${LAMP}`).tx(r.press,604,mid-15,176,30,{al:'center'});
 if(r.btn){const w=Math.ceil(textWidth(r.btn,'14px "Segoe UI Variable Text"'))+36;p.chip(r.btn,834-w,mid-16,w,32,{bg:SEL,z:14,b:400,pri:r.pri})}
 if(r.btn2){const w=Math.ceil(textWidth(r.btn,'14px "Segoe UI Variable Text"'))+36,v=Math.ceil(textWidth(r.btn2,'14px "Segoe UI Variable Text"'))+36;p.chip(r.btn2,834-w-8-v,mid-16,v,32,{bg:SEL,z:14,b:400})}
 if(r.pick){const w=r.w||216;p.box(834-w,mid-16,w,32,SEL).tx(r.pick,834-w+14,mid-16,w-40,32,{z:14}).ic('Expand',834-28,mid-7,14,.9)}
 if(r.edit!=null){const w=r.w||70;p.box(834-w,mid-16,w,32,SEL).tx(r.edit,834-w+14,mid-16,w-28,32,{z:14,al:w>80?'left':'center'})}
 if(r.say)p.tx(r.say,470,mid-11,364,22,{z:14,a:.66,al:'right'});
 if(r.link)p.tx(r.link,534,mid-11,284,22,{z:14,a:.8,al:'right'}).ic('Forward',820,mid-7,14,.8);
 if(r.list)r.list.forEach(([a,b],i)=>{const t=y+4+36*i;if(i==0)p.box(520,t,314,36,SEL);p.ic('Pin',532,t+10,16,.75).tx(`${a} <span style="color:${ink(.62)}">${b}</span>`,556,t,270,36,{z:14})});
 if(r.draw)r.draw(p,y,mid)}
// ---- the dock and its menus
function menu(rows,x,W=256){const p=new P();let y=9;rows.forEach(r=>{if(r=='-'){y+=8;return}if(r.title){p.tx(r.title,20,y,216,30,{z:13,b:600});if(r.now)p.tx(r.now,120,y,W-140,30,{z:13,a:.66,al:'right'});y+=32;return}
  p.ic(r[0],22,y+11,14,.95).tx(r[1],50,y,190,36,{z:13});y+=36});const h=y+9;return [`<div style="position:absolute;left:${x}px;bottom:72px;width:${W}px;height:${h}px;background:#000;border-radius:26px;box-shadow:0 8px 24px rgba(0,0,0,.35)">${p.h}</div>`,h]}
function dock(menuRows,lift,letter,width=560,h=330){const p=new P(),x0=width-52*8-30;p.box(0,h-64,width,64,'#000',0);
 if(letter)p.box(40,h-52,40,40,'rgb(58,58,62)',12).tx(letter,40,h-52,40,40,{z:20,b:600,al:'center'}).box(56,h-9,8,3,'#fff');
 const names=['Limits','Sliders','Speaker','Sun','Battery','Chevron','Bell','Gear'];
 names.forEach((n,i)=>{const x=x0+52*i,up=n==lift;p.ic(n,x+(up?14:17),h-64+(up?16:23),up?22:18,1)});
 const at=lift?x0+52*names.indexOf(lift)+26:0,[m]=menu(menuRows,Math.min(width-266,Math.max(10,at-128)));
 return `<div class="n" style="width:${width}px;height:${h}px;background:linear-gradient(#c5ccd6,#aeb8c4);overflow:hidden">${p.h}${m}</div>`}
