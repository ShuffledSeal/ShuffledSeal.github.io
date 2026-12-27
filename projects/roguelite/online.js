import init, { recommend_json, general_recommend_json, normalise_tiers_json, apply_csv_json } from './wasm/roguelite_engine.js';

const TIER_KEY = 'roguelite-offline-board-v1';
const PREF_KEY = 'roguelite-next-run-online-v1';
const CSV_KEY = 'roguelite-next-run-steam-csv-v1';
const GENERAL = document.body.dataset.mode === 'general';
const $ = (selector) => document.querySelector(selector);
const esc = (value) => String(value ?? '').replace(/[&<>"']/g, (c) => ({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]));
let games = [], tiers = {version: 1, tiers: []}, result = null;
let preferences = readJSON(PREF_KEY, {shortlist: [], dismissed: []});
preferences.shortlist = Array.isArray(preferences.shortlist) ? preferences.shortlist : [];
preferences.dismissed = Array.isArray(preferences.dismissed) ? preferences.dismissed : [];
let filters = filtersFromURL();

function readJSON(key, fallback) {
  try { const value = localStorage.getItem(key); return value ? JSON.parse(value) : fallback; } catch { return fallback; }
}
function writePreferences() { localStorage.setItem(PREF_KEY, JSON.stringify(preferences)); }
function filtersFromURL() {
  const p = new URLSearchParams(location.search);
  const cap = Number(p.get('cap') || 10);
  return {
    q: p.get('q') || '',
    mood: ['all','action','deckbuilder','tactical','quick','coop','adventure','rpg','strategy','puzzle','shooter','cozy','horror','platformer','simulation','story rich','open world'].includes(p.get('mood')) ? p.get('mood') : 'all',
    play: ['all','unplayed','started','queue'].includes(p.get('play')) ? p.get('play') : 'all',
    sort: ['match','rating','least','name'].includes(p.get('sort')) ? p.get('sort') : 'match',
    cap: [2,5,10].includes(cap) ? cap : 10,
  };
}
function syncForm() {
  for (const [key, value] of Object.entries(filters)) {
    const input = document.getElementById(key);
    if (input) input.value = value;
  }
  document.querySelectorAll('[data-mood]').forEach((a) => a.classList.toggle('active', a.dataset.mood === filters.mood));
}
function updateURL() {
  const query = new URLSearchParams();
  for (const [key, value] of Object.entries(filters)) query.set(key, value);
  history.replaceState(null, '', `${location.pathname}?${query}`);
}
function loadTiers() {
  const saved = readJSON(TIER_KEY, null);
  if (saved && Array.isArray(saved.tiers) && saved.tiers.length) tiers = {version: saved.version || 1, tiers: saved.tiers};
}
function notice(message) {
  const el = $('#notice');
  el.textContent = message;
  el.hidden = false;
  clearTimeout(notice.timer);
  notice.timer = setTimeout(() => { el.hidden = true; }, 5000);
}
function playtime(game) {
  if (!game.mins) return 'Unplayed';
  if (game.mins < 60) return `${game.mins} min played`;
  return `${(game.mins / 60).toFixed(1)} h played`;
}
function compact(number) {
  if (!number) return '—';
  if (number >= 1000000) return `${(number / 1000000).toFixed(1)}m`;
  if (number >= 1000) return `${(number / 1000).toFixed(1)}k`;
  return String(number);
}
function cover(game) { return `${GENERAL ? 'general-covers' : 'covers'}/${game.id}.jpg`; }
function detailURL(game) { return `?detail=${encodeURIComponent(game.id)}`; }
function steamURL(game) { return `https://store.steampowered.com/app/${game.id}/`; }
function steamRating(game) { return game.positive == null ? 'No Steam rating' : `${game.positive}% Steam`; }
const traitLabels = {deckbuilder:'Deckbuilding',action:'Action',tactical:'Tactical',platformer:'Platforming',shooter:'Shooter',bullet:'Dodge & survive',builds:'Build crafting',exploration:'Exploration',survival:'High stakes',coop:'Co-op',quick:'Quick runs',strategy:'Strategy',story:'Story'};
function traits(recommendation) {
  const priority = ['deckbuilder','tactical','bullet','platformer','shooter','quick','coop','builds','action','strategy'];
  const source = GENERAL ? recommendation.game.tags : recommendation.traits.filter((trait) => priority.includes(trait));
  return source.slice(0,3).map((trait) => `<span class="trait">${esc(traitLabels[trait] || trait)}</span>`).join('');
}
function stats(game) {
  return `<span><strong>${esc(playtime(game))}</strong><small>YOUR PLAYTIME</small></span><span><strong>${game.positive == null ? 'Not rated' : `${game.positive}%`}</strong><small>STEAM POSITIVE</small></span><span><strong>${compact(game.reviews)}</strong><small>REVIEWS</small></span>`;
}
function shortlisted(id) { return preferences.shortlist.includes(id); }
function shortlistButton(game, large = false) {
  const picked = shortlisted(game.id);
  return `<button type="button" class="button shortlist ${picked ? 'selected' : ''} ${large ? 'large-shortlist' : ''}" data-shortlist="${esc(game.id)}" aria-pressed="${picked}" title="${picked ? 'Remove from shortlist' : 'Add to shortlist'}"><span aria-hidden="true">${picked ? '✓' : '+'}</span>${large ? (picked ? ' Shortlisted' : ' Shortlist') : ''}</button>`;
}
function hero(recommendation) {
  if (!recommendation) return `<div class="hero empty-hero"><p class="eyebrow">NO MATCHES</p><h2>Nothing in this mood—yet.</h2><p>Try a broader playtime cap or choose For you.</p><button class="button primary" data-reset>Reset filters</button></div>`;
  const game = recommendation.game;
  return `<article class="hero"><div class="hero-glow" aria-hidden="true"></div><div class="hero-art"><span class="fallback">${esc(game.name)}</span><img src="${cover(game)}" alt="${esc(game.name)} cover"><span class="match-badge"><strong>${recommendation.score}%</strong><small>MATCH</small></span></div><div class="hero-copy"><p class="eyebrow">YOUR #1 NEXT RUN</p><h2>${esc(game.name)}</h2><div class="trait-list">${traits(recommendation)}</div><p class="reason">${esc(recommendation.reason)}</p><p class="game-why">${esc(game.why)}</p><div class="game-stats">${stats(game)}</div><div class="hero-actions"><a class="button primary" href="steam://run/${game.id}">Play on Steam</a>${shortlistButton(game, true)}<button class="button ghost" data-detail="${game.id}">Why this?</button></div><p class="microcopy">${GENERAL ? 'Owned in your library · matched by community tags' : 'Owned in your library · ranked from your actual tiers'}</p></div></article>`;
}
function profile(profile) {
  const leanings = profile.leanings.map(([name,value]) => `<div class="leaning"><span>${esc(name)}</span><div class="meter" aria-hidden="true"><span style="width:${value}%"></span></div></div>`).join('');
  const anchors = profile.anchors.map((entry) => `<li><span class="anchor-rank">${GENERAL ? '↻' : esc(entry.tier)}</span><div><strong>${esc(entry.game.name)}</strong><small>${esc(playtime(entry.game))}${GENERAL ? '' : ` · ranked ${esc(entry.tier)}`}</small></div></li>`).join('');
  return `<p class="eyebrow">${GENERAL ? 'BUILT FROM YOUR LIBRARY HISTORY' : 'BUILT FROM YOUR TIER LIST'}</p><h2 id="profile-title">${GENERAL ? 'Your library profile' : 'Your ranked taste profile'}</h2><p class="muted">${GENERAL ? 'Games with two or more hours become signals, with logarithmic weighting. Rare shared community tags matter most.' : 'Your S and A tiers lead every recommendation. Lower tiers contribute less; F-tier games count against similar picks.'}</p><div class="leanings">${leanings}</div><h3>Strongest signals</h3><ol class="anchor-list">${anchors}</ol><a class="text-link" href="#how-it-works">How recommendations work ↓</a>`;
}
function contender(recommendation, rank) {
  const game = recommendation.game;
  return `<a class="contender" href="${detailURL(game)}" data-detail="${game.id}"><div class="contender-art"><span class="fallback">${esc(game.name)}</span><img src="${cover(game)}" alt="" loading="lazy"></div><div class="contender-copy"><span class="rank-label">#${rank} · ${recommendation.score}% match</span><h3>${esc(game.name)}</h3><p>${esc(recommendation.reason)}</p><small>${esc(playtime(game))} · ${esc(steamRating(game))}</small></div><span class="arrow" aria-hidden="true">↗</span></a>`;
}
function contrastCard(recommendation) {
  const game = recommendation.game;
  return `<a class="contender contrast" href="${detailURL(game)}" data-detail="${game.id}"><div class="contender-art"><span class="fallback">${esc(game.name)}</span><img src="${cover(game)}" alt="" loading="lazy"></div><div class="contender-copy"><span class="rank-label">${recommendation.score}% CONTRAST</span><h3>${esc(game.name)}</h3><p>${esc(recommendation.reason)}</p><small>${esc(playtime(game))} · ${esc(steamRating(game))}</small></div><span class="arrow" aria-hidden="true">↗</span></a>`;
}
function card(recommendation) {
  const game = recommendation.game;
  return `<article class="game-card"><a class="card-art" href="${detailURL(game)}" data-detail="${game.id}" aria-label="About ${esc(game.name)}"><span class="fallback">${esc(game.name)}</span><img src="${cover(game)}" alt="" loading="lazy"><span class="card-match">${recommendation.score}%</span></a><div class="card-body"><div class="card-heading"><a href="${detailURL(game)}" data-detail="${game.id}"><h3>${esc(game.name)}</h3></a><span class="score" title="Wilson score from the Steam export">${game.score ?? '—'}</span></div><div class="trait-list small">${traits(recommendation)}</div><p class="card-reason">${esc(recommendation.reason)}</p><div class="card-footer"><small>${esc(playtime(game))}</small>${shortlistButton(game)}</div></div></article>`;
}
function showDetail(id) {
  const recommendation = result.recommendations.find((entry) => entry.game.id === id);
  if (!recommendation) return;
  const game = recommendation.game;
  const dismissed = preferences.dismissed.includes(id);
  $('#detail-content').innerHTML = `<button class="dialog-close" type="button" data-close aria-label="Close">×</button><article class="detail-card"><div class="detail-art"><span class="fallback">${esc(game.name)}</span><img src="${cover(game)}" alt="${esc(game.name)} cover"></div><div class="detail-copy"><p class="eyebrow">${recommendation.score}% ${GENERAL ? 'LIBRARY MATCH' : 'TIER-BASED MATCH'}</p><h1 class="detail-title">${esc(game.name)}</h1><div class="trait-list">${traits(recommendation)}</div><p class="reason">${esc(recommendation.reason)}</p><div class="game-stats">${stats(game)}</div><div class="detail-actions"><a class="button primary" href="steam://run/${game.id}">Play on Steam</a>${shortlistButton(game, true)}<a class="button ghost" href="${steamURL(game)}" target="_blank" rel="noreferrer">Steam page ↗</a></div><button class="text-button danger" data-dismiss="${game.id}">${dismissed ? 'Restore this recommendation' : 'Not for me — dismiss this game'}</button></div><div class="detail-description"><h2>Why it fits this list</h2><p>${esc(game.why)}</p><dl><div><dt>Category</dt><dd>${esc(game.group)}</dd></div><div><dt>Release date</dt><dd>${esc(game.release || 'Unknown')}</dd></div><div><dt>Steam app ID</dt><dd>${esc(game.id)}</dd></div><div><dt>Steam tags</dt><dd>${esc(game.tags.join(' · '))}</dd></div></dl><p class="microcopy">This score comes from your tiers, not sponsorship or a generic popularity list.</p></div></article>`;
  $('#detail-dialog').showModal();
}
function render() {
  result = JSON.parse(GENERAL
    ? general_recommend_json(JSON.stringify(games), JSON.stringify(preferences), JSON.stringify(filters))
    : recommend_json(JSON.stringify(games), JSON.stringify(tiers), JSON.stringify(preferences), JSON.stringify(filters)));
  $('#hero').innerHTML = hero(result.recommendations[0]);
  $('#profile').innerHTML = profile(result.profile);
  const contenders = result.recommendations.slice(1,4);
  $('#contenders').innerHTML = contenders.length ? `<div class="section-heading compact"><div><p class="eyebrow">ALSO WORTH A RUN</p><h2 id="contenders-title">Strong contenders</h2></div><p>${GENERAL ? 'Rarity-weighted community tags and engagement drive these picks.' : 'Close mechanical matches, weighted by tier and left-to-right position.'}</p></div><div class="contender-grid">${contenders.map((entry,index) => contender(entry,index+2)).join('')}</div>` : '';
  $('#contrast').innerHTML = !GENERAL && result.contrast ? `<div class="section-heading compact"><div><p class="eyebrow">OPPOSITE EXPERIENCE</p><h2>A deliberate change of pace</h2></div><p>High quality, unranked, and mechanically distant from your usual picks.</p></div>${contrastCard(result.contrast)}` : '';
  $('#games').innerHTML = result.visible.map(card).join('');
  $('#result-count').textContent = `${result.visible.length} games`;
  $('#shortlist-count').textContent = preferences.shortlist.length;
  $('#cap-note').textContent = `Strictly under ${filters.cap} h played. Unplayed games count as zero.`;
  $('#empty').hidden = result.visible.length > 0;
  $('#games').hidden = result.visible.length === 0;
  $('#restore').hidden = preferences.dismissed.length === 0;
  $('#restore').textContent = `Restore ${preferences.dismissed.length} dismissed`;
  $('#tier-label').textContent = GENERAL ? `Shared CSV · ${result.engine} · no uploads` : `${result.ranked_games} ranked games · ${result.engine} · no uploads`;
  syncForm();
  updateURL();
  $('#loading').hidden = true;
  $('#app').hidden = false;
}
function reset() { filters = {q:'',mood:'all',play:'all',sort:'match',cap:10}; render(); }

async function start() {
  await init();
  const catalogueResponse = await fetch(GENERAL ? 'data/general-library.json' : 'data/catalogue.json');
  if (!catalogueResponse.ok) throw new Error('Could not load the bundled game catalogue.');
  games = await catalogueResponse.json();
  if (!GENERAL) {
    const tiersResponse = await fetch('data/tiers.json');
    if (!tiersResponse.ok) throw new Error('Could not load the tier list.');
    tiers = await tiersResponse.json();
    loadTiers();
  }
  const savedCSV = localStorage.getItem(CSV_KEY);
  if (savedCSV) {
    const updated = JSON.parse(apply_csv_json(JSON.stringify(games), savedCSV));
    games = updated.games;
    $('#library-label').textContent = `${updated.entries}-game Steam library · saved locally`;
  }
  const moods = GENERAL
    ? [['all','Anything'],['puzzle','Puzzle'],['strategy','Strategy'],['rpg','RPG'],['cozy','Cozy'],['story rich','Story rich'],['open world','Open world']]
    : [['all','Anything'],['action','Action'],['deckbuilder','Cards & builds'],['tactical','A thinker'],['quick','A quick hit'],['coop','Co-op']];
  $('#moods').innerHTML = '<span>I want:</span>' + moods.map(([value,label]) => `<a href="?mood=${value}" data-mood="${value}">${label}</a>`).join('');
  render();
}

$('#filters').addEventListener('submit', (event) => {
  event.preventDefault();
  const data = new FormData(event.currentTarget);
  filters = {q:String(data.get('q') || ''),mood:String(data.get('mood')),play:String(data.get('play')),sort:String(data.get('sort')),cap:Number(data.get('cap'))};
  render();
});
document.querySelectorAll('#filters select').forEach((select) => select.addEventListener('change', () => $('#filters').requestSubmit()));
$('#reset').addEventListener('click', reset);
document.addEventListener('click', (event) => {
  const resetButton = event.target.closest('[data-reset]');
  if (resetButton) { event.preventDefault(); reset(); return; }
  const mood = event.target.closest('[data-mood]');
  if (mood) { event.preventDefault(); filters.mood = mood.dataset.mood; render(); return; }
  const shortlist = event.target.closest('[data-shortlist]');
  if (shortlist) {
    event.preventDefault();
    const id = shortlist.dataset.shortlist;
    preferences.shortlist = shortlisted(id) ? preferences.shortlist.filter((item) => item !== id) : [...preferences.shortlist,id];
    writePreferences(); render(); return;
  }
  const detail = event.target.closest('[data-detail]');
  if (detail) { event.preventDefault(); showDetail(detail.dataset.detail); return; }
  if (event.target.closest('[data-close]')) { $('#detail-dialog').close(); return; }
  const dismiss = event.target.closest('[data-dismiss]');
  if (dismiss) {
    const id = dismiss.dataset.dismiss;
    if (preferences.dismissed.includes(id)) preferences.dismissed = preferences.dismissed.filter((item) => item !== id);
    else {
      if (!confirm('Dismiss this game from future recommendations?')) return;
      preferences.dismissed.push(id); preferences.shortlist = preferences.shortlist.filter((item) => item !== id);
    }
    writePreferences(); $('#detail-dialog').close(); render(); return;
  }
  const shortlistNav = event.target.closest('[data-nav="shortlist"]');
  if (shortlistNav) { event.preventDefault(); filters.play = 'queue'; render(); $('#library').scrollIntoView(); }
});
$('#restore').addEventListener('click', () => { preferences.dismissed = []; writePreferences(); render(); });
$('#detail-dialog').addEventListener('click', (event) => { if (event.target === $('#detail-dialog')) $('#detail-dialog').close(); });
$('#csv-file').addEventListener('change', async (event) => {
  const file = event.target.files[0]; event.target.value = ''; if (!file) return;
  try {
    const raw = await file.text();
    const updated = JSON.parse(apply_csv_json(JSON.stringify(games), raw));
    games = updated.games; localStorage.setItem(CSV_KEY, raw);
    $('#library-label').textContent = `${updated.entries}-game Steam library · refreshed locally`;
    render(); notice(`CSV refreshed in Rust: ${updated.entries} Steam entries. Both recommendation pages will use it.`);
  } catch (error) { notice(`Could not read that CSV: ${error}`); }
});
if ($('#tier-file')) $('#tier-file').addEventListener('change', async (event) => {
  const file = event.target.files[0]; event.target.value = ''; if (!file) return;
  try {
    const raw = await file.text();
    tiers = JSON.parse(normalise_tiers_json(raw));
    const board = JSON.parse(raw);
    if (board.groups && board.play && board.sort) localStorage.setItem(TIER_KEY, raw);
    render(); notice(`Tier backup imported: ${tiers.tiers.reduce((sum,tier) => sum + tier.games.length,0)} ranked games now drive your recommendations.`);
  } catch (error) { notice(`Could not import that tier backup: ${error}`); }
});
window.addEventListener('storage', (event) => { if (event.key === TIER_KEY) { loadTiers(); render(); } });
window.addEventListener('focus', () => { const before = JSON.stringify(tiers); loadTiers(); if (before !== JSON.stringify(tiers)) render(); });

start().catch((error) => {
  $('#loading').innerHTML = `<h3>Could not start the recommendation engine</h3><p>${esc(error)}</p><a class="button" href="tier-list.html">Open the tier list instead</a>`;
  console.error(error);
});
