import { startApp } from "./app.js";
import { readLocalFileBytes } from "./engine.js";
import { byId as $, element as el, announce, captureFocus, emptyState, replaceChildren, restoreFocus, runAction, showNotice, stateLabel, workLink } from "./ui.js";
import { icon, action, external, human, tags, fold, details, loadGuide, gallery, gameArt, picLink, rating, shortPlatform, platformLabels, requirementBadge } from "./gallery.js";

const size=12, avoid=new Set(), library=new Map(), rank=new Map();
let deviceIds=new Set(),deviceTotal=0,explicitScope=false,tierLabels=[];
let engine, health, platforms, current, scope="discover", page=1, view="play", active=null, sequence=0;
const num=n=>n.toLocaleString("en-GB");
const title=(w,tag="h3")=>el(tag,{},workLink(w.id,w.title));
const chip=(t,cls="")=>el("span",{class:"chip "+cls,text:t});
const link=(w,label="Game details")=>{
  const item=workLink(w.id,label);
  item.className="button button--primary"; item.append(icon("arrow"));
  return item;
};
const releaseFor=(w,filter)=>w.releases.find(r=>r.platform===$(filter).value)||w.releases[0];
const infoLine=(w,full=false)=>{
  const r=full?releaseFor(w,"pick-platform"):w.releases[0],g=details(w);
  return el("div",{class:"meta"},[el("span",{text:platformLabels[r.platform]}),el("span",{text:r.year}),full&&g.studio&&el("span",{text:g.studio})]);
};
const chips=(w,n=4)=>el("div",{class:"chips"},[...tags(w).slice(0,n).map(t=>chip(t)),requirementBadge(w)]);
const row=w=>library.get(w.id)||{work:w,state:"active"};
const firstYear=w=>Math.min(...w.releases.map(r=>r.year));
const workState=(id,state,label,name,cls="button")=>{
  const b=el("button",{class:cls,type:"button",title:label,"aria-label":label,dataset:{action:"set-state",workId:id,state,focusKey:"state-"+id+"-"+state}},[name&&icon(name),!cls.includes("icon-button")&&label]);
  return b;
};
function bookmark(w,mini=false){
  const state=row(w).state;
  if(!w.recommendation_eligible)return null;
  const saved=state==="shortlist",other=state==="dismissed"||state==="completed";
  const b=workState(w.id,state==="active"?"shortlist":"active",other?"Restore":saved?"Shortlisted":"Shortlist",saved?"check":other?"reset":"bookmark",(mini?"icon-button pin":"button secondary")+(saved?" saved":""));
  b.title=(other?"Restore ":saved?"Remove from shortlist · ":"Shortlist ")+w.title;
  if(mini)b.setAttribute("aria-label",b.title);
  if(!other)b.setAttribute("aria-pressed",String(saved));
  return b;
}
function why(item){
  const raw=item.explanation?.split(" Match index")[0]||"";
  const match=raw.match(/^Shares (.+) with (.+)\.$/);
  if(match){
    return "Fits your taste for "+match[2].toLowerCase()+". "+item.work.session_fit.note;
  }
  if(raw.startsWith("A known-feature contrast"))return "A change of pace from "+current.top.work.title+" with "+tags(item.work).slice(0,2).join(" and ").toLowerCase()+".";
  if(raw.startsWith("Uses "))return "Closest to your "+raw.slice(5).split(" as the nearest")[0].toLowerCase()+" preferences.";
  if(raw.startsWith("Cold-start"))return "A starting point based on this game’s mechanics and your chosen session.";
  return raw||item.work.session_fit.note;
}
function hero(rec){
  const w=rec.work, g=details(w);
  const body=el("div",{class:"lead-copy"},[
    el("div",{class:"lead-kicker"},[el("span",{class:"eyebrow"},[icon("trophy"),"Top pick"]),rating(w,true)]),
    el("h2",{class:w.title.length>28?"long":"",text:w.title}),
    infoLine(w,true),chips(w,3),
    el("p",{class:"synopsis",text:w.description}),
    el("div",{class:"reason"},[icon("spark"),el("div",{},[el("strong",{text:"Why this pick"}),el("p",{text:why(rec)})])]),
    el("div",{class:"lead-actions"},[link(w),bookmark(w),workState(w.id,"dismissed","Dismiss "+w.title,"x","icon-button discard")]),
  ]);
  if(g.note)body.insertBefore(el("p",{class:"lang",text:g.note}),body.lastElementChild);
  return el("article",{class:"lead recommendation-lead",dataset:{workCard:w.id,availability:scope}},[gallery(w),body]);
}
function card(w,{pick=false,contrast=false,kind="play"}={}){
  const item=row(w),r=releaseFor(w,pick?"pick-platform":"library-platform"),state=item.state;
  const top=el("div",{class:"art-top"},[
    picLink(w,kind),
    el("span",{class:"system-badge",text:shortPlatform(r.platform)}),
    bookmark(w,true),
    contrast&&el("span",{class:"wild"},[icon("bolt"),"Wild card"])
  ]);
  const lines=el("div",{class:"card-info"},[
    el("div",{class:"card-data"},[el("span",{text:r.year+" · "+human(w.genres[0])}),rating(w)]),
    title(w),el("p",{class:"card-blurb",text:w.description}),requirementBadge(w),
    w.kind==="compilation"?chip("Collection"):state!=="active"?chip(stateLabel(state),"state-"+state):null,
  ]);
  return el("article",{class:"game-card",dataset:{workCard:w.id,availability:pick?scope:"library"}},[top,lines]);
}
function renderPicks(r){
  current=r;const out=$("recommendation-content");out.setAttribute("aria-busy","false");
  if(!r.top){
    const empty=emptyState("No games fit these filters","Try another platform or a more flexible session.");
    if(scope==="device"&&!health.device_loaded){
      empty.querySelector("h3").textContent="Choose from your handheld";
      empty.querySelector("p").textContent="Import your retro-library.csv to get picks from games on your device.";
      empty.append(action("Import CSV","upload","button button--primary",openImport));
    }else if(scope==="owned"&&![...library.values()].some(i=>i.owned_elsewhere)){
      empty.querySelector("p").textContent="Open a game in the library and mark it as owned elsewhere to add it here.";
      empty.append(el("a",{class:"button",href:"#library",text:"Browse library"}));
    }else empty.append(action("Reset picks","reset","button",()=>{$("pick-form").reset();refresh();}));
    out.replaceChildren(empty);return;
  }
  const picks=[...(r.contenders||[]),...(r.opposite?[r.opposite]:[])];
  const cards=picks.map(item=>card(item.work,{pick:true,contrast:item===r.opposite}));
  replaceChildren(out,hero(r.top),cards.length&&el("div",{class:"panel-heading more-heading"},[
    el("h2",{},[icon("spark"),"More picks"]),el("a",{href:"#library",class:"text-link"},["Explore library",icon("arrow")])]),
    cards.length&&el("div",{class:"card-grid alternatives"},cards));
}
async function refresh(another=false){
  const seq=++sequence;
  if(!another)avoid.clear();
  else if(current?.top)avoid.add(current.top.work.id);
  const content=$("recommendation-content");content.setAttribute("aria-busy","true");
  try{
    const r=await engine.getRecommendations({scope,request_kind:another?"another":"daily",platform:$("pick-platform").value||null,mood:$("pick-mood").value,minutes:Number($("session-time").value),avoid_work_ids:[...avoid],lightweight_only:$("lightweight-only").checked});
    if(seq!==sequence)return;
    renderPicks(r);
    announce(r.top?"Top pick, "+r.top.work.title:"No matches");
  }catch(e){
    if(seq!==sequence)return;
    content.setAttribute("aria-busy","false");showNotice(e.message,"error");
    content.replaceChildren(action("Retry picks","reset","button",()=>refresh()));
  }
}
function setScope(s,move=false,remember=true){
  scope=s;
  if(remember)explicitScope=true;
  if(remember)try{sessionStorage.setItem("retro-next-run.scope",s);}catch{}
  document.querySelectorAll("[data-scope]").forEach(tab=>{
    const selected=tab.dataset.scope===s;
    tab.setAttribute("aria-selected",String(selected));tab.tabIndex=selected?0:-1;
    if(selected){$("recommendations").setAttribute("aria-labelledby",tab.id);if(move)tab.focus();}
  });
  return refresh();
}
async function readDevice(){
  // Use only the work IDs from the local snapshot. No filenames or paths enter the DOM.
  let entries=[];
  if(health.device_loaded&&!health.repair_required){
    const snapshot=await engine.exportLocalData();
    entries=JSON.parse(snapshot.json).device?.entries||[];
  }
  deviceIds=new Set(entries.map(i=>i.catalogue_work_id).filter(Boolean));
  deviceTotal=new Set(entries.filter(i=>i.recommendation_eligible).map(i=>i.catalogue_work_id)).size;
  const option=$("library-collection").querySelector('[value="device"]');
  option.disabled=option.hidden=!health.device_loaded;
  if(option.disabled&&option.selected)$("library-collection").value="all";
}
async function readLibrary(){
  // Cache the engine's projections once. Search and sorting need the entire set,
  // including studio and media fields that aren't part of Rust's ranking data.
  let numPage=1, result;
  do{
    result=await engine.getLibrary({page:numPage++,page_size:100,collection:"all",query:"",platform:null});
    for(const item of result.items)library.set(item.work.id,item);
  }while(result.has_next);
  for(const item of library.values()){
    const w=item.work,g=details(w);
    item.search=fold([w.title,w.series,w.id,g.studio,g.publisher,...w.aliases.map(a=>a.name),...tags(w),...w.releases.map(r=>r.title)].filter(Boolean).join(" "));
  }
  const board=await engine.getTierBoard();
  tierLabels=board.tiers.map(({id,label})=>({id,label}));
  rank.clear();
  for(const t of board.tiers)for(const w of t.items)rank.set(w.id,t.id);
}
function libraryView(p=1,move=false){
  const query=$("library-search").value.trim().split(/\s+/).map(fold), platform=$("library-platform").value, genre=$("library-genre").value;
  const collection=$("library-collection").value, order=$("library-sort").value;
  const all=[...library.values()];
  const items=all.filter(i=>{
    const w=i.work;
    if(collection==="device"?!deviceIds.has(w.id):collection==="owned"?!i.owned_elsewhere:collection==="coop"?!details(w).coop:collection!=="all"&&i.state!==collection)return false;
    return (!platform||w.releases.some(r=>r.platform===platform))&&(!genre||w.genres.includes(genre))&&query.every(part=>i.search.includes(part));
  });
  const compare=new Intl.Collator("en",{numeric:true,sensitivity:"base"});
  const score=w=>{const g=details(w);return order==="votes"?g.votes||0:order==="rating"?(g.votes>=10?g.rating:0):order==="new"?firstYear(w):order==="old"?-firstYear(w):0;};
  items.sort((a,b)=>score(b.work)-score(a.work)||compare.compare(a.work.title,b.work.title));
  const pages=Math.max(1,Math.ceil(items.length/size));
  page=Math.min(pages,Math.max(1,p));
  const shortlisted=all.filter(i=>i.state==="shortlist").length;
  $("short-count").textContent=num(shortlisted);
  $("library-heading").textContent=collection==="shortlist"?"Your shortlist":"Game library";
  $("library-summary").textContent=num(items.length)+" "+(items.length===1?"result":"results")+(order==="rating"?" · Games with 10+ ratings first":"");
  const list=$("library-results");
  replaceChildren(list,items.length?items.slice((page-1)*size,page*size).map(i=>card(i.work,{kind:view})):emptyState(collection==="shortlist"?"Nothing shortlisted here":"No games found",collection==="shortlist"?"Use the bookmark on any game to save it here.":"Try removing a filter or searching a shorter title."));
  list.setAttribute("aria-busy","false");
  $("library-page").textContent="Page "+page+" of "+pages;
  $("library-previous").disabled=page===1;$("library-next").disabled=page===pages;
  $("library-page").parentElement.hidden=pages===1;
  if(move)$("library").scrollIntoView({block:"start"});
}
function similar(w){
  const weight=other=>{
    if(other.kind!=="game"||other.id===w.id||row(other).state==="dismissed")return -1;
    let value=w.mechanics.filter(t=>other.mechanics.includes(t)).length*3+w.genres.filter(t=>other.genres.includes(t)).length*1.5;
    if(w.series&&other.series===w.series)value+=6;
    const g=details(w),b=details(other);
    if(g.studio&&b.studio===g.studio)value+=1.25;
    if(other.releases[0].platform===w.releases[0].platform)value+=.25;
    return value+(b.rating||0)/10+Math.min(b.votes||0,200)/500;
  };
  const sorted=[...library.values()].map(({work})=>[work,weight(work)]).filter(([,v])=>v>1).sort((a,b)=>b[1]-a[1]);
  return sorted.slice(0,3).map(([item])=>{
    const a=workLink(item.id,"");a.className="related";a.append(gameArt(item),el("strong",{text:item.title}),el("small",{text:shortPlatform(item.releases[0].platform)+" · "+item.releases[0].year}));return a;
  });
}
function requirementsView(w){
  const req=w.requirements;
  if(!req)return null;
  const facts=[["Base / patch target",req.base],["Engine / source port",req.engine],["Release status",req.status],["Language",req.language],["Maps / content",req.maps],["Multiplayer / controls",req.multiplayer],["Content notes",req.content_notes]].filter(([,value])=>value);
  return el("aside",{class:"requirements-panel"},[
    el("h3",{text:"Project requirements"}),requirementBadge(w),
    el("dl",{class:"facts"},facts.flatMap(([key,value])=>[el("dt",{text:key}),el("dd",{text:value})])),
    el("p",{class:"setup-copy",text:req.setup}),el("p",{class:"small muted",text:req.performance_note}),
  ]);
}
function quickRank(w){
  const select=el("select",{"aria-label":"Your tier for "+w.title},[
    new Option("Unranked",""),...tierLabels.map(t=>new Option(t.label,t.id))
  ]);
  select.value=rank.get(w.id)||"";
  const label=el("label",{class:"select"},select);
  const status=el("span",{class:"tier-message",role:"status"});
  select.onchange=async()=>{
    select.disabled=true;
    const tier=select.value;
    try{
      await engine.tierAction(tier?{type:"rank",work_id:w.id,tier_id:tier}:{type:"unrank",work_id:w.id});
      if(tier)rank.set(w.id,tier);else rank.delete(w.id);
      status.textContent=tier?"Saved to "+tier+" tier":"Removed from tier list";
      await refresh();
    }catch(error){
      select.value=rank.get(w.id)||"";
      status.textContent=error.message;
    }finally{select.disabled=false;}
  };
  return el("div",{class:"quick-rank"},[el("strong",{text:"Your tier"}),label,status]);
}
function showDetail(w){
  const g=details(w),data=row(w),fit=w.session_fit;
  const close=action("Close details","x","icon-button close",closeWork);
  const rec=[current?.top,...(current?.contenders||[]),current?.opposite].find(rec=>rec?.work.id===w.id);
  const facts=[
    ["Developer",g.studio||(g.limited?"Not listed":null)],["Publisher",g.publisher||(g.limited?"Not listed":null)],["Players",g.players?(g.players===1?"1 player":"Up to "+g.players)+(g.coop?" · Co-op":""):g.coop?"Co-op":g.limited?"Not listed":""],
    ["Series",w.series&&w.series!==w.title?w.series:null],["Structure",human(fit.session)],["Handheld fit",human(fit.handheld_fit)],
    ["Easy to pause",({low:"Less forgiving",medium:"Between sections",high:"Yes"})[fit.interruption_tolerance]]
  ].filter(([,val])=>val);
  const links=[
    g.video&&external("Watch video","https://www.youtube.com/watch?v="+g.video,"film"),
    g.wiki&&external(w.requirements?"Get project / learn more":(g.wiki_label||"Wikipedia"),g.wiki),
    g.id&&external("LaunchBox","https://gamesdb.launchbox-app.com/games/dbid/"+g.id+"/"),
  ];
  const saved=data.state;
  const actions=w.recommendation_eligible?el("div",{class:"detail-actions"},[
    bookmark(w),
    saved!=="completed"&&workState(w.id,"completed","Mark completed","check"),
    saved!=="dismissed"&&workState(w.id,"dismissed","Dismiss","x","button button--quiet"),
    el("button",{type:"button",class:"button button--quiet","aria-pressed":String(data.owned_elsewhere),dataset:{action:"toggle-owned",workId:w.id}},[data.owned_elsewhere&&icon("check"),data.owned_elsewhere?"Owned elsewhere":"Own elsewhere"]),
  ]):null;
  const content=$("work-dialog-content");
  const fromThis=active===w.id&&content.querySelector(".detail-main")?.dataset.workId===w.id;
  const y=fromThis?$("work-dialog").scrollTop:0;
  replaceChildren(content,close,el("div",{class:"detail-main",dataset:{workId:w.id}},[
    gallery(w),
    el("div",{class:"detail-copy"},[
      el("div",{class:"lead-kicker"},[infoLine(w),rating(w,true)]),
      el("h2",{id:"work-dialog-title",text:w.title}),
      chips(w,12),el("p",{text:g.about||w.description}),
      rec&&el("p",{class:"why-detail",text:why(rec).replace(" "+fit.note,"")}),
      el("div",{class:"button-row sources"},links)
    ])
  ]),
  el("div",{class:"detail-body"},[
    el("div",{class:"detail-status"},[saved!=="active"&&chip(stateLabel(saved)),deviceIds.has(w.id)&&chip("On device"),!deviceIds.has(w.id)&&chip("Not installed"),w.kind==="compilation"&&chip("Collection"),g.limited&&chip("Limited metadata")]),
    actions,w.recommendation_eligible&&quickRank(w),requirementsView(w),
    g.tip&&el("aside",{class:"play-tip"},[el("strong",{},[icon("bolt"),"First move"]),el("p",{text:g.tip})]),
    el("div",{class:"facts-grid"},[
      el("div",{},[el("h3",{text:"Game info"}),el("dl",{class:"facts"},facts.flatMap(([k,v])=>[el("dt",{text:k}),el("dd",{text:v})]))]),
      el("div",{},[el("h3",{text:"Session guide"}),el("p",{text:fit.note}),g.note&&el("p",{class:"lang",text:g.note}),el("h3",{text:"Releases"}),...w.releases.map(r=>el("p",{class:"edition"},[el("strong",{text:r.year}),platforms[r.platform]?.name||r.platform,r.title!==w.title&&el("small",{text:r.title})]))])
    ]),
    w.aliases.length>0&&el("p",{class:"alias",text:"Also known as "+w.aliases.map(a=>a.name).join(" · ")}),
    el("h3",{text:"More like this"}),el("div",{class:"related-grid"},similar(w))
  ]));
  $("work-dialog").scrollTop=y;
  close.focus({preventScroll:true});
}
function closeWork(){
  if(history.state?.rnrWork){history.back();return;}
  const url=new URL(location.href);url.searchParams.delete("work");
  history.replaceState(null,"",url);syncDetail();
}
async function syncDetail(){
  const id=new URL(location.href).searchParams.get("work"),dialog=$("work-dialog");
  if(!id){active=null;if(dialog.open)dialog.close();return;}
  active=id;
  if(!dialog.open)dialog.showModal();
  try{
    const result=library.get(id)||await engine.getWork(id);
    if(active===id)showDetail(result.work);
  }catch(err){
    replaceChildren($("work-dialog-content"),el("h2",{id:"work-dialog-title",text:"Game unavailable"}),el("p",{text:err.message}),action("Close","x","button",closeWork));
  }
}
async function changeState(button){
  const {workId:id,state,action}=button.dataset, i=library.get(id);
  if(!i)return;
  const key=captureFocus(),previous=i.state;
  await runAction(button,async()=>{
    if(action==="toggle-owned"){
      await engine.setOwnedElsewhere(id,!i.owned_elsewhere);
      i.owned_elsewhere=!i.owned_elsewhere;
    }else{
      await engine.setWorkState(id,state);i.state=state;
    }
    libraryView(page);
    if(state==="dismissed"||state==="completed"||(state==="active"&&previous!=="shortlist")||action==="toggle-owned")await refresh();
    else if(current)renderPicks(current);
    if(active===id)showDetail(i.work);
    else restoreFocus(key,$("library-heading"));
    const message=action==="toggle-owned"?(i.owned_elsewhere?"Saved as owned elsewhere":"Removed from owned elsewhere"):state==="active"?"Restored":stateLabel(state);
    if(!active)showNotice(message+" · "+i.work.title,"success");else announce(message);
  },{busyLabel:""});
}
function showStatus(){
  const loaded=health.device_loaded;
  $("import-caption").textContent=health.repair_required?"Repair library":loaded?"Update CSV":"Import CSV";
  $("library-status-title").textContent=health.repair_required?"Repair saved library":loaded?num(health.device_files)+" files on device":"Import your library";
  $("library-status-copy").textContent=health.repair_required?"Your original backup is preserved. Retry the repair or choose a replacement CSV.":loaded?
    num(deviceTotal)+" eligible games · "+num(deviceIds.size)+" catalogue matches · "+num(health.device_unknown)+" unidentified files.":
    "Choose retro-library.csv to get recommendations for your handheld. Your file stays in this browser.";
  $("repair-library").hidden=!health.repair_required;$("view-device").hidden=!loaded;
  if(health.repair_required)$("library-import-status").textContent=health.repair_error+" No storage was overwritten.";
  else if(health.device_migration){
    const m=health.device_migration;
    $("library-import-status").textContent="Library migrated automatically from catalogue "+m.from_revision+" to "+m.to_revision+". "+num(m.files)+" files preserved · "+num(m.unknown)+" unknown.";
  }
}
function openImport(){
  showStatus();$("update-library").showModal();
}
async function importDevice(file){
  const btn=$("update-library-button");
  if(!file||btn.disabled)return;
  btn.disabled=true;btn.textContent="Checking…";$("library-import-status").textContent="Checking your CSV locally…";
  let result;
  try{
    result=await engine.importDevice({bytes:await readLocalFileBytes(file),filename:file.name});
  }catch(err){
    $("library-import-status").textContent="Import failed. "+err.message+" Your previous library is unchanged.";return;
  }finally{
    btn.disabled=false;btn.textContent="Choose CSV";$("device-csv").value="";
  }
  const s=result.summary;
  health=await engine.health();await readDevice();
  const msg=num(s.accepted)+" files accepted · "+num(deviceTotal)+" eligible games · "+num(s.unknown)+" unknown files";
  $("library-import-status").textContent=msg;
  showStatus();libraryView();$("update-library").close();showNotice(msg,"success");
  await setScope(explicitScope?scope:"device",false,false);window.scrollTo({top:0});
}
function navigate(hash){
  if(hash==="#library"||hash==="#shortlist"){
    $("library-form").reset();
    $("library-collection").value=hash==="#shortlist"?"shortlist":"all";
    libraryView(1,true);
  }else if(hash==="#update-library"){openImport();}
  else if(hash==="#top"){window.scrollTo({top:0});}
}
function events(){
  $("open-import").onclick=openImport;
  $("update-library-button").onclick=()=>$("device-csv").click();
  $("device-csv").onchange=e=>importDevice(e.target.files[0]);
  const drop=$("dropzone");
  drop.ondragover=e=>{e.preventDefault();drop.classList.add("over");};
  drop.ondragleave=()=>drop.classList.remove("over");
  drop.ondrop=e=>{e.preventDefault();drop.classList.remove("over");importDevice(e.dataTransfer.files[0]);};
  $("view-device").onclick=()=>{$("update-library").close();setScope("device");scrollTo({top:0});};
  $("repair-library").onclick=e=>runAction(e.currentTarget,async()=>{
    try{
      await engine.repairLibrary();
      health=await engine.health();await readDevice();libraryView();showStatus();
      $("library-import-status").textContent="Library repaired.";await setScope("device");
    }catch(error){
      $("library-import-status").textContent="Repair failed. "+error.message+" Your saved library is unchanged.";
    }
  });
  $("profile").onclick=()=>$("taste-dialog").showModal();
  $("pick-form").onchange=()=>refresh();
  $("pick-form").onsubmit=e=>{e.preventDefault();refresh(true);};
  const tabs=[...document.querySelectorAll("[data-scope]")];
  tabs.forEach((tab,i)=>{
    tab.onclick=()=>setScope(tab.dataset.scope);
    tab.onkeydown=e=>{
      const target={ArrowLeft:(i+tabs.length-1)%tabs.length,ArrowRight:(i+1)%tabs.length,Home:0,End:tabs.length-1}[e.key];
      if(target!=null){e.preventDefault();setScope(tabs[target].dataset.scope,true);}
    };
  });
  let searchTimer;
  $("library-form").onsubmit=e=>{e.preventDefault();clearTimeout(searchTimer);libraryView();};
  $("library-form").onchange=e=>{if(e.target.matches("select")){clearTimeout(searchTimer);libraryView();}};
  $("library-search").oninput=()=>{clearTimeout(searchTimer);searchTimer=setTimeout(()=>libraryView(),110);};
  $("clear-search").onclick=()=>{$("library-form").reset();libraryView();};
  $("display-mode").onclick=e=>{
    const b=e.target.closest("[data-view]");if(!b)return;
    view=b.dataset.view;
    document.querySelectorAll("[data-view]").forEach(btn=>btn.setAttribute("aria-pressed",String(btn===b)));
    libraryView(page);
  };
  $("library-previous").onclick=()=>libraryView(page-1,true);
  $("library-next").onclick=()=>libraryView(page+1,true);
  $("work-dialog").oncancel=e=>{e.preventDefault();closeWork();};
  for(const dlg of document.querySelectorAll("dialog"))dlg.addEventListener("click",e=>{
    if(e.target!==dlg)return;
    const rect=dlg.getBoundingClientRect();
    if(e.clientX<rect.left||e.clientX>rect.right||e.clientY<rect.top||e.clientY>rect.bottom)dlg=== $("work-dialog")?closeWork():dlg.close();
  });
  document.addEventListener("click",e=>{
    if(e.ctrlKey||e.metaKey||e.shiftKey||e.altKey||e.button!==0)return;
    const a=e.target.closest("a"),b=e.target.closest("[data-action]");
    if(a?.dataset.workLink){
      e.preventDefault();const u=new URL(location.href);u.searchParams.set("work",a.dataset.workLink);
      if(active)history.replaceState(history.state,"",u);
      else history.pushState({rnrWork:true},"",u);
      syncDetail();
    }else if(a?.getAttribute("href")?.startsWith("#")&&["#top","#library","#shortlist"].includes(a.hash)){
      e.preventDefault();history.replaceState(null,"",a.hash);navigate(a.hash);
    }else if(["set-state","toggle-owned"].includes(b?.dataset.action))changeState(b);
  });
  window.addEventListener("popstate",syncDetail);
  let externalSync=0;
  window.addEventListener("storage",event=>{
    if(event.key!=="retro-next-run.recommendations.v1")return;
    if(event.newValue===null){
      try{sessionStorage.removeItem("retro-next-run.scope");}catch{}
      window.location.reload();return;
    }
    const ticket=++externalSync;
    (async()=>{
      await readLibrary();await readDevice();health=await engine.health();
      if(ticket!==externalSync)return;
      if(scope==="device"&&!health.device_loaded)scope="discover";
      document.querySelectorAll("[data-scope]").forEach(tab=>{
        const selected=tab.dataset.scope===scope;tab.setAttribute("aria-selected",String(selected));tab.tabIndex=selected?0:-1;
        if(selected)$("recommendations").setAttribute("aria-labelledby",tab.id);
      });
      libraryView(page);await refresh();
      if(ticket===externalSync&&active){const item=library.get(active);if(item)showDetail(item.work);}
    })().catch(error=>showNotice("Local data changed in another tab; reload to synchronise. "+error.message,"error"));
  });
  window.addEventListener("keydown",e=>{
    if(e.ctrlKey||e.metaKey||e.altKey||e.target.matches("input,textarea,select")||document.querySelector("dialog[open]"))return;
    if(e.key==="/"){e.preventDefault();$("library").scrollIntoView();$("library-search").focus({preventScroll:true});}
  });
  const markNav=()=>{
    const where=$("library").getBoundingClientRect().top<innerHeight*.4?($("library-collection").value==="shortlist"?"shortlist":"library"):"top";
    for(const a of document.querySelectorAll("[data-nav]")){
      if(a.dataset.nav===where)a.setAttribute("aria-current","page");else a.removeAttribute("aria-current");
    }
  };
  window.addEventListener("scroll",markNav,{passive:true});
  $("library-collection").addEventListener("change",markNav);
}
async function mount(client,h){
  engine=client;health=h;
  const [systems,profile]=await Promise.all([engine.getPlatforms(),engine.getTasteProfile(),loadGuide()]);
  platforms=Object.fromEntries(systems.map(s=>[s.id,s]));
  await readLibrary();await readDevice();
  for(const id of ["pick-platform","library-platform"]){
    $(id).replaceChildren(new Option("All platforms",""),...systems.slice().sort((a,b)=>platformLabels[a.id].localeCompare(platformLabels[b.id])).map(s=>new Option(platformLabels[s.id],s.id)));
  }
  const genres=[...new Set([...library.values()].flatMap(({work})=>work.genres))].sort();
  $("library-genre").append(...genres.map(g=>new Option(human(g),g)));
  $("game-count").textContent=num(library.size)+" titles";
  $("system-count").textContent=systems.length+" platforms";
  $("evidence-chip").textContent=profile.baseline?"Saved starting preferences":profile.anchors.length?"Local preferences":"Neutral start";
  $("taste-profile").append(el("p",{text:profile.baseline?"Previously saved starting preferences remain only in this browser. Rank retro games to personalise the order.":profile.anchors.length?profile.summary:"Neutral start: no personal preference profile is built in. Public game features and your session choices drive initial picks; Retro tiers can personalise them."}),
    el("div",{class:"chips"},profile.anchors.map(a=>chip(a.label))),
    el("p",{text:"Discover leaves out games on your device or marked as owned. Shuffle skips a game until you change the filters. Session time is a guide to a sitting, not a completion estimate."}),
    el("a",{class:"button button--primary",href:"./tiers.html",text:"Rank games"}));
  let prev;
  try{prev=sessionStorage.getItem("retro-next-run.scope");}catch{}
  explicitScope=["owned","discover","device"].includes(prev)&&(prev!=="device"||h.device_loaded);
  events();showStatus();libraryView();
  await setScope(explicitScope?prev:h.device_loaded?"device":"discover",false,false);
  requestAnimationFrame(()=>{if(location.hash&&!location.search)navigate(location.hash);syncDetail();});
}
startApp(mount);
