import { element as el, replaceChildren, workLink } from "./ui.js";

// Only these literal paths are used to make icons. Catalogue text is always textContent.
const lines = {
  compass:'M22 12a10 10 0 1 1-20 0 10 10 0 1 1 20 0M16.5 7.5l-3 6-6 3 3-6z',
  library:'M4 4v16M9 4v16M14 4l5 16M3 7h7',
  bookmark:'M6 3h12v18l-6-4-6 4z',
  tiers:'M3 4h5v4H3zM11 4h10v4H11zM3 11h5v3H3zM11 11h7v3h-7zM3 17h5v3H3zM11 17h4v3h-4z',
  upload:'M12 16V3m-5 5 5-5 5 5M4 14v6h16v-6',
  spark:'m10 4 2.35 6.65L19 13l-6.65 2.35L10 22l-2.35-6.65L1 13l6.65-2.35zM19 2v6m-3-3h6',
  clock:'M22 12a10 10 0 1 1-20 0 10 10 0 1 1 20 0M12 6v6l4 2',
  gamepad:'M8 5h8q4 0 5 6l1 6q0 5-4 2l-3-3H9l-3 3q-4 3-4-2l1-6q1-6 5-6M8 8.5v5M5.5 11h5m5 1h.2m2.2-2.5h.2',
  smile:'M22 12a10 10 0 1 1-20 0 10 10 0 1 1 20 0M8 14q4 5 8 0M9 9h.1M15 9h.1',
  device:'M6 2h12v18l-2 2H6zM9 5h6v6H9zM8 16h4m-2-2v4m4-1h.1m1.8-2h.1',
  check:'M4 13l5 5L20 6',
  shuffle:'M3 6h3c5 0 6 12 12 12h3m-3-3 3 3-3 3M3 18h3c1 0 2-1 3-2.5M15 7c1-1 2-1 3-1h3m-3-3 3 3-3 3',
  search:'M18 10.5a7.5 7.5 0 1 1-15 0 7.5 7.5 0 1 1 15 0ZM16 16l5 5',
  sliders:'M4 7h5m4 0h7M4 17h10m4 0h2M13 7a2 2 0 1 1-4 0 2 2 0 1 1 4 0m5 10a2 2 0 1 1-4 0 2 2 0 1 1 4 0',
  left:'m15 6-6 6 6 6',right:'m9 6 6 6-6 6',arrow:'M4 12h16m-6-6 6 6-6 6',
  full:'M4 9V4h5m6 0h5v5m0 6v5h-5m-6 0H4v-5',x:'M5 5l14 14M19 5 5 19',
  reset:'M3 4v6h6M3 10a9 9 0 1 1 2 8',
  star:'M12 2l3 6.3 7 .9-5 5 1.2 7-6.2-3.4-6.2 3.4 1.2-7-5-5 7-.9z',
  heart:'M12 21 3.8 12A5.6 5.6 0 0 1 12 4.8 5.6 5.6 0 0 1 20.2 12Z',
  bolt:'M14 2 4 14h7l-1 8L20 9h-7Z',
  film:'M5 4v16l15-8Z',external:'M13 4h7v7m0-7L10 14M9 5H4v15h15v-5',
  people:'M13 8a4 4 0 1 1-8 0 4 4 0 1 1 8 0M2 20a7 6 0 0 1 14 0m0-16q6 4 0 8m2 2q4 1 4 6',
  grid:'M3 3h7v7H3zM14 3h7v7h-7zM3 14h7v7H3zM14 14h7v7h-7z',
  trophy:'M6 3h12v7a6 6 0 0 1-12 0zM6 5H2q0 7 5 7m11-7h4q0 7-5 7M12 16v5m-5 0h10',
};
export function icon(name) {
  const node=document.createElementNS("http://www.w3.org/2000/svg","svg");
  const path=document.createElementNS(node.namespaceURI,"path");
  node.setAttribute("viewBox","0 0 24 24");
  node.setAttribute("class","icon i-"+name);
  node.setAttribute("aria-hidden","true");
  path.setAttribute("d",lines[name] || lines.grid);
  node.append(path);
  return node;
}
export function action(label, name, cls, onClick) {
  const btn=el("button",{type:"button",class:cls,title:label,"aria-label":label},[name && icon(name),!cls.includes("icon-button") && label]);
  btn.addEventListener("click",onClick);
  return btn;
}
export const platformLabels={arcade:"Arcade",snes:"SNES",gba:"Game Boy Advance",gbc:"Game Boy Color",gc:"GameCube",psp:"PSP",psx:"PlayStation",ps2:"PlayStation 2",n64:"Nintendo 64",genesis:"Mega Drive",neogeo:"Neo Geo",gb:"Game Boy",ngpc:"Neo Geo Pocket Color",saturn:"Saturn",dreamcast:"Dreamcast",nes:"NES",jaguar:"Jaguar","ms-dos":"MS-DOS","pcengine-cd":"PC Engine CD",windows:"Windows",doom:"Doom engine"};
export const shortPlatform = p=>({gba:"GBA",gbc:"GBC",n64:"N64",gc:"GC",ps2:"PS2",psx:"PS1",ngpc:"NGPC"})[p]||platformLabels[p]||p;
export const human = word=>({"role-playing":"RPG","action-rpg":"Action RPG","turn-based-rpg":"Turn-based RPG","party-rpg":"Party RPG","fps":"First-person shooter","shmup":"Shoot ’em up","beat-em-up":"Beat ’em up","local-co-op":"Local co-op","online-co-op":"Online co-op","co-op-campaign":"Co-op campaign","score-chasing":"Score attack","grid-tactics":"Grid tactics","turn-based-strategy":"Turn-based strategy","run-and-gun":"Run and gun","life-simulation":"Life simulation","levels":"Stages","freeform":"Open play","party-game":"Party game","folder-construction":"Chip folders"})[word]||String(word||"").replaceAll("-"," ").replace(/^./,c=>c.toUpperCase());
export const tags = w=>[...new Set([...w.genres,...w.mechanics].map(human))];
export function requirementBadge(work){
  const req=work.requirements;
  if(!req)return null;
  const tone=req.lightweight===true?"yes":req.lightweight===false?"no":"unknown";
  const text=req.lightweight===true?"Expected lightweight · untested":req.lightweight===false?"Higher requirements":"Performance untested";
  return el("span",{class:"chip requirement-badge requirement-"+tone,title:req.performance_note,text});
}
export const fold = s=>s.normalize("NFKD").toLowerCase().replace(/[\u0300-\u036f]/g,"").replace(/&/g,"and").replace(/[^a-z0-9]+/g,"");
const index=new Map();
export const details = w=>index.get(w.id)||{};
export async function loadGuide(){
  document.querySelectorAll("[data-icon]").forEach(i=>i.replaceWith(icon(i.dataset.icon)));
  document.querySelectorAll("[data-close]").forEach(b=>b.addEventListener("click",()=>b.closest("dialog").close()));
  document.addEventListener("click",e=>{
    if(e.target.closest("[data-credits]"))credits();
  });
  try{
    const res=await fetch("./art/index.json",{credentials:"same-origin",referrerPolicy:"no-referrer"});
    if(!res.ok)throw Error("Game guide unavailable");
    for (const [key,data] of Object.entries(await res.json())) index.set(key,data);
  }catch(err){
    // Keep the recommendation and tier engines usable during a partial deployment.
    console.warn(err);
  }
}
export const external = (text,url,ic="external")=>{
  const target=new URL(url,document.baseURI);
  if(target.protocol!=="https:")throw Error("Only HTTPS reference links are allowed");
  return el("a",{class:"text-link",href:target.href,rel:"noopener noreferrer",referrerpolicy:"no-referrer",target:"_blank"},[text,icon(ic)]);
};
function credits(){
  const dlg=el("dialog",{class:"dialog utility","aria-label":"Art and data credits"});
  dlg.append(action("Close","x","icon-button close",()=>dlg.close()),
    el("h2",{text:"Art & data"}),
    el("p",{text:"Covers, arcade flyers, gameplay stills and title screens are credited to their respective rights holders. Some artwork depicts a different region of the same release."}),
    external("Libretro Thumbnails","https://github.com/libretro-thumbnails/libretro-thumbnails"),
    el("p",{text:"Studio, publisher, maximum player counts, ratings and reference links come from platform records in the LaunchBox Games Database (27 December 2026). Ratings are community averages out of five. Player counts may include alternating turns or linked systems."}),
    external("LaunchBox Games Database","https://gamesdb.launchbox-app.com/"),
    el("p",{text:"Release years can vary by region. The guide uses the listed system’s year. Session suggestions are editorial estimates. Match scores come from the local recommendation engine."}),
    el("a",{class:"text-link",href:"./art/credits.json",target:"_blank",rel:"noopener noreferrer",referrerpolicy:"no-referrer",text:"Image sources by game ↗"}));
  document.body.append(dlg);dlg.addEventListener("close",()=>dlg.remove(),{once:true});dlg.showModal();
}

// Index tuples hold [pack, byte offset, length]. Bounded, shared reads keep the full
// archive off the critical path. Cards outside the viewport never start image requests.
const packs=new Map();
function readPack(name) {
  if(packs.has(name)){
    const p=packs.get(name);packs.delete(name);packs.set(name,p);return p;
  }
  const promise=fetch("./art/"+name+".bin",{credentials:"same-origin",referrerPolicy:"no-referrer"}).then(res=>{
    if(!res.ok)throw Error("Missing artwork");
    return res.arrayBuffer();
  }).catch(err=>{packs.delete(name);throw err;});
  packs.set(name,promise);
  if(packs.size>14)packs.delete(packs.keys().next().value);
  return promise;
}
const pending = new WeakMap();
const lazy = new IntersectionObserver(entries=>entries.forEach(entry=>{
  if(entry.isIntersecting){ lazy.unobserve(entry.target);pending.get(entry.target)?.();pending.delete(entry.target); }
}),{rootMargin:"120px"});
const names={play:"Gameplay",cover:"Cover art",title:"Title screen",gba_play:"GBA gameplay",gba_cover:"GBA cover art",gba_title:"GBA title screen"};
export const labelFor=(w,t)=>t==="cover" && w.id==="nethack" ? "Title screen" : names[t];
export function gameArt(work,type="play",priority=false) {
  const box=el("div",{class:"shot shot-"+type.replace(/^gba_/,"")});
  const meta=details(work);
  const img=el("img",{alt:labelFor(work,type)+" · "+work.title,decoding:"async",draggable:"false"});
  box.append(img);
  async function load(t) {
    const coords=meta[t];
    try{
      if(!coords)throw Error("No art");
      const [part,start,size]=coords;
      const bytes=new Uint8Array(await readPack(t+part),start,size);
      if(!box.isConnected)return;
      const url=URL.createObjectURL(new Blob([bytes],{type:bytes[0]===137?"image/png":"image/webp"}));
      img.src=url;
      img.alt=labelFor(work,t)+" · "+work.title;
      try{
        await img.decode();
        box.dataset.shape=img.naturalWidth/img.naturalHeight<0.95?"portrait":img.naturalWidth/img.naturalHeight>1.65?"wide":"standard";
        if(img.naturalWidth<=400 && t!=="cover")img.classList.add("pixel");
        const ambient=img.cloneNode();ambient.alt="";ambient.className="ambient";ambient.setAttribute("aria-hidden","true");
        box.prepend(ambient);
        await ambient.decode().catch(()=>{});
        box.classList.add("ready");
      }finally{URL.revokeObjectURL(url);}
    }catch{
      if(t===type && meta[type==="play"?"cover":"play"])return load(type==="play"?"cover":"play");
      box.classList.add("missing","typographic-fallback");
      const initials=work.title.split(/\s+/).filter(Boolean).slice(0,2).map(word=>word[0]).join("").toUpperCase();
      box.replaceChildren(el("span",{class:"fallback-mark","aria-hidden":"true",text:initials}),el("strong",{text:work.title}),el("small",{text:shortPlatform(work.releases[0]?.platform)+" · "+work.releases[0]?.year}),el("small",{class:"fallback-note",text:"Artwork not listed · title fallback"}));
    }
  }
  if(priority)load(type);
  else {pending.set(box,()=>load(type));lazy.observe(box);}
  return box;
}
export function rating(w,full=false){
  const g=details(w); if(!g.rating)return null;
  return el("span",{class:"rating",title:"LaunchBox community average · "+g.votes.toLocaleString()+" ratings","aria-label":g.rating.toFixed(2)+" out of 5 from "+g.votes+" LaunchBox ratings"},[icon("star"),g.rating.toFixed(1),full&&el("small",{text:" / 5 · "+g.votes.toLocaleString()+" ratings"})]);
}
export function gallery(work,{zoom=false,initial="play"}={}){
  const list=["play","cover","title","gba_play","gba_cover","gba_title"].filter(t=>details(work)[t]);
  if(!list.length)list.push("play");
  let current=Math.max(0,list.indexOf(initial));
  const view=el("div",{class:"gallery",role:"group","aria-label":"Images of "+work.title});
  const frame=el("div",{class:"frame"});
  const choose=el("div",{class:"gallery-tabs"});
  const buttons=list.map((type,i)=>action(labelFor(work,type),null,"art-tab",()=>select(i)));
  choose.append(...buttons);
  function select(i){
    current=(i+list.length)%list.length;
    frame.replaceChildren(gameArt(work,list[current],true));
    view.dataset.active=list[current];
    buttons.forEach((b,j)=>b.setAttribute("aria-pressed",String(j===current)));
  }
  function expand(){
    const dlg=el("dialog",{class:"dialog zoom","aria-label":work.title+" gallery"});
    const full=gallery(work,{zoom:true,initial:list[current]});
    const close=action("Close gallery","x","icon-button close",()=>dlg.close());
    dlg.append(full,close);
    document.body.append(dlg);dlg.addEventListener("close",()=>dlg.remove(),{once:true});dlg.showModal();
    dlg.addEventListener("keydown",e=>{if(["ArrowLeft","ArrowRight"].includes(e.key)){e.preventDefault();full.step(e.key==="ArrowRight"?1:-1);}});
  }
  view.step=n=>select(current+n);
  let start;
  view.addEventListener("touchstart",e=>{start=e.touches[0].clientX;},{passive:true});
  view.addEventListener("touchend",e=>{const dx=e.changedTouches[0].clientX-start;if(Math.abs(dx)>55)view.step(dx<0?1:-1);},{passive:true});
  view.append(frame,choose);
  if(!zoom){view.append(action("Expand image","full","icon-button expand",expand));frame.addEventListener("click",expand);}
  else view.append(action("Previous image","left","icon-button prev",()=>view.step(-1)),action("Next image","right","icon-button next",()=>view.step(1)));
  select(current);
  return view;
}
export function picLink(w,kind="play"){
  const link=workLink(w.id,"");
  link.className="picture-link";link.setAttribute("aria-label","Details for "+w.title);
  link.append(gameArt(w,kind));return link;
}
