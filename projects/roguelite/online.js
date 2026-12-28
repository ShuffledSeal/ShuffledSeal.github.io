import init, { recommend_json, general_recommend_json, normalise_tiers_json, apply_csv_json } from './wasm/roguelite_engine_v6.js';

const TIER_KEY = 'roguelite-offline-board-v1';
const PREF_KEY = 'roguelite-next-run-online-v1';
const CSV_KEY = 'roguelite-next-run-steam-csv-v1';
const GENERAL = document.body.dataset.mode === 'general';
const GENERAL_URL_MOODS = {deckbuilding:'deckbuilder',coop:'co-op','online co-op':'co-op',quick:'short'};
const PAGE_SIZE = 60;
const $ = (selector) => document.querySelector(selector);
const esc = (value) => String(value ?? '').replace(/[&<>"']/g, (c) => ({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]));
let games = [], bundledGames = [], tiers = {version: 1, tiers: []}, result = null;
let preferences = readPreferences();
let filters = filtersFromURL();
let visibleLimit = PAGE_SIZE;
let currentDetail = new URLSearchParams(location.search).get('detail') || '';

function readText(key) { try { return localStorage.getItem(key); } catch { return null; } }
function writeText(key, value) { try { localStorage.setItem(key, value); return true; } catch { return false; } }
function removeText(key) { try { localStorage.removeItem(key); return true; } catch { return false; } }
function readJSON(key, fallback) {
  const value = readText(key);
  if (!value) return fallback;
  try { return JSON.parse(value); } catch { return fallback; }
}
function readPreferences() {
  const saved = readJSON(PREF_KEY, {});
  const source = saved && typeof saved === 'object' && !Array.isArray(saved) ? saved : {};
  const list = (value) => Array.isArray(value) ? [...new Set(value.filter((id) => typeof id === 'string'))] : [];
  return {shortlist: list(source.shortlist), dismissed: list(source.dismissed), completed: list(source.completed)};
}
function writePreferences() { return writeText(PREF_KEY, JSON.stringify(preferences)); }
function gameName(id) { return games.find((game) => game.id === id)?.name || 'Game'; }
function currentPreferenceIds(key) {
  const catalogue = new Set(games.map((game) => game.id));
  return preferences[key].filter((id) => catalogue.has(id));
}
function preferenceNotice(message) {
  notice(writePreferences() ? message : `${message} Browser storage is unavailable, so this change may not persist.`);
}
function filtersFromURL() {
  const p = new URLSearchParams(location.search);
  const cap = Number(p.get('cap') || 10);
  const requestedMood = p.get('mood');
  const mood = GENERAL ? GENERAL_URL_MOODS[requestedMood] || requestedMood : requestedMood;
  return {
    q: p.get('q') || '',
    mood: ['all','action','deckbuilder','tactical','quick','coop','adventure','rpg','strategy','puzzle','shooter','cozy','horror','platformer','simulation','story rich','open world','short','co-op'].includes(mood) ? mood : 'all',
    play: ['all','unplayed','started','queue'].includes(p.get('play')) ? p.get('play') : 'all',
    sort: ['match','rating','least','name'].includes(p.get('sort')) ? p.get('sort') : 'match',
    cap: [2,5,10].includes(cap) ? cap : 10,
    curiosity: ['familiar','balanced','surprising'].includes(p.get('curiosity')) ? p.get('curiosity') : 'balanced',
    reference: p.get('reference') || '',
    avoid: p.get('avoid') || '',
  };
}
function syncForm() {
  for (const [key, value] of Object.entries(filters)) {
    const input = document.getElementById(key);
    if (input) input.value = value;
  }
  document.querySelectorAll('[data-mood]').forEach((a) => a.classList.toggle('active', a.dataset.mood === filters.mood));
  document.querySelectorAll('[data-curiosity]').forEach((button) => button.setAttribute('aria-pressed', String(button.dataset.curiosity === filters.curiosity)));
}
function queryURL(detail = currentDetail) {
  const query = new URLSearchParams();
  for (const [key, value] of Object.entries(filters)) {
    if (!GENERAL || !['curiosity','reference','avoid'].includes(key)) query.set(key, value);
  }
  if (detail) query.set('detail', detail);
  return `${location.pathname}?${query}`;
}
function updateURL() { history.replaceState(null, '', queryURL()); }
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
function cover(game) {
  if (GENERAL && !game.general) return '';
  return `${GENERAL ? 'general-covers' : 'covers'}/${encodeURIComponent(game.id)}.jpg`;
}
function coverImage(game, alt = '', eager = false) {
  const src = cover(game);
  return src ? `<img src="${src}" alt="${esc(alt)}"${eager ? '' : ' loading="lazy"'}>` : '';
}
function detailURL(game) { return queryURL(game.id); }
function steamURL(game) { return `https://store.steampowered.com/app/${encodeURIComponent(game.id)}/`; }
function launchURL(game) { return `steam://run/${encodeURIComponent(game.id)}`; }
function steamRating(game) { return game.positive == null ? 'No Steam rating' : `${game.positive}% Steam`; }
const traitLabels = {deckbuilder:'Deckbuilding',action:'Action',tactical:'Tactical',platformer:'Platforming',shooter:'Shooter',bullet:'Dodge & survive',builds:'Build crafting',exploration:'Exploration',survival:'High stakes',coop:'Co-op',quick:'Quick runs',strategy:'Strategy',story:'Story',challenging:'Demanding',long_runs:'Longer runs',meta_progression:'Meta progression'};
function evidence(recommendation) {
  if (GENERAL || !recommendation.evidence) return '';
  const value = recommendation.evidence;
  return `<div class="evidence-note"><strong>Evidence: ${esc(value.level)}</strong><span>${esc(value.summary)}${value.path ? ` · ${esc(value.path)}` : ''}</span>${recommendation.percentile == null ? '' : `<small>P${recommendation.percentile} within the eligible library; not a probability.</small>`}</div>`;
}
function tradeoff(recommendation) {
  return !GENERAL && recommendation.tradeoff ? `<p class="tradeoff">Trade-off: ${esc(recommendation.tradeoff)}</p>` : '';
}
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
  const label = picked ? `Shortlisted: ${game.name}. Remove from shortlist` : `Shortlist: ${game.name}`;
  return `<button type="button" class="button shortlist ${picked ? 'selected' : ''} ${large ? 'large-shortlist' : ''}" data-shortlist="${esc(game.id)}" aria-label="${esc(label)}" aria-pressed="${picked}" title="${esc(label)}"><span aria-hidden="true">${picked ? '✓' : '+'}</span>${large ? (picked ? ' Shortlisted' : ' Shortlist') : ''}</button>`;
}
function completeButton(game, large = false) {
  const done = preferences.completed.includes(game.id);
  const label = done ? `Completed: ${game.name}. Restore to recommendations` : `Mark completed: ${game.name}`;
  return `<button type="button" class="button complete ${done ? 'selected completed' : ''} ${large ? 'large-complete' : 'compact-complete'}" data-complete="${esc(game.id)}" aria-label="${esc(label)}" aria-pressed="${done}" title="${esc(label)}"><span aria-hidden="true">✓</span>${large ? (done ? ' Completed' : ' Mark completed') : ''}</button>`;
}
function hero(recommendation) {
  if (!recommendation) return `<div class="hero empty-hero"><p class="eyebrow">NO MATCHES</p><h2>Nothing in this mood—yet.</h2><p>Try a broader playtime cap or choose For you.</p><button class="button primary" type="button" data-reset>Reset filters</button></div>`;
  const game = recommendation.game;
  return `<article class="hero"><div class="hero-glow" aria-hidden="true"></div><div class="hero-art"><span class="fallback">${esc(game.name)}</span>${coverImage(game, game.name + ' cover', true)}<span class="match-badge"><strong>${GENERAL ? `P${recommendation.score}` : `${recommendation.score}%`}</strong><small>${GENERAL ? 'LIBRARY PERCENTILE' : 'MATCH'}</small></span></div><div class="hero-copy"><p class="eyebrow">YOUR #1 NEXT RUN</p><h2>${esc(game.name)}</h2><div class="trait-list">${traits(recommendation)}</div><p class="reason">${esc(recommendation.reason)}</p>${tradeoff(recommendation)}${evidence(recommendation)}<p class="game-why">${esc(game.why)}</p><div class="game-stats">${stats(game)}</div><div class="hero-actions"><a class="button primary" href="${launchURL(game)}">Play on Steam</a>${shortlistButton(game, true)}${completeButton(game, true)}<button class="button ghost" type="button" data-detail="${esc(game.id)}">Why this?</button></div><p class="microcopy">${GENERAL ? 'Owned in your library · matched by community tags' : 'Owned in your library · ranked from your actual tiers'}</p></div></article>`;
}
function profile(profile, neighbourhoods = []) {
  const leanings = profile.leanings.map(([name,value]) => `<div class="leaning"><span>${esc(name)}</span><div class="meter" aria-hidden="true"><span style="width:${value}%"></span></div></div>`).join('');
  const anchors = profile.anchors.map((entry) => `<li><span class="anchor-rank">${GENERAL ? '↻' : esc(entry.tier)}</span><div><strong>${esc(entry.game.name)}</strong><small>${esc(playtime(entry.game))}${GENERAL ? '' : ` · ranked ${esc(entry.tier)}`}</small></div></li>`).join('');
  const network = !GENERAL && neighbourhoods.length ? `<details class="taste-network"><summary>Inspect taste neighbourhoods</summary>${neighbourhoods.map((group) => `<div><strong>${esc(group.tier)} · ${esc(group.anchor_name)}</strong><ul>${group.neighbours.map((item) => `<li><button type="button" class="text-button" data-reference="${esc(item.id)}">More like ${esc(item.name)}</button><small>${esc(item.shared.join(', ') || 'Bounded description link')}${item.semantic ? ' · semantic support' : ''}</small></li>`).join('')}</ul></div>`).join('')}</details>` : '';
  return `<p class="eyebrow">${GENERAL ? 'BUILT FROM YOUR LIBRARY HISTORY' : 'BUILT FROM YOUR TIER LIST'}</p><h2 id="profile-title">${GENERAL ? 'Your library profile' : 'Your ranked taste profile'}</h2><p class="muted">${GENERAL ? 'Playtime is compared with each game’s global median and weighted by confidence. All played games shape the profile; the nearest reference is never diluted.' : 'Your tiers lead. Robust playtime is weak secondary evidence; public mechanic and semantic links stay bounded and inspectable.'}</p><div class="leanings">${leanings}</div><h3>Strongest signals</h3><ol class="anchor-list">${anchors}</ol>${network}<a class="text-link" href="#how-it-works">How recommendations work ↓</a>`;
}
function contender(recommendation, rank) {
  const game = recommendation.game;
  return `<a class="contender" href="${detailURL(game)}" data-detail="${esc(game.id)}"><div class="contender-art"><span class="fallback">${esc(game.name)}</span>${coverImage(game)}</div><div class="contender-copy"><span class="rank-label">#${rank} · ${GENERAL ? `P${recommendation.score} library percentile` : `${recommendation.score}% match`}</span><h3>${esc(game.name)}</h3><p>${esc(recommendation.reason)}</p>${tradeoff(recommendation)}<small>${esc(playtime(game))} · ${esc(steamRating(game))}</small></div><span class="arrow" aria-hidden="true">↗</span></a>`;
}
function contrastCard(recommendation) {
  const game = recommendation.game;
  return `<a class="contender contrast" href="${detailURL(game)}" data-detail="${esc(game.id)}"><div class="contender-art"><span class="fallback">${esc(game.name)}</span>${coverImage(game)}</div><div class="contender-copy"><span class="rank-label">${recommendation.score}% CONTRAST</span><h3>${esc(game.name)}</h3><p>${esc(recommendation.reason)}</p>${tradeoff(recommendation)}<small>${esc(playtime(game))} · ${esc(steamRating(game))}</small></div><span class="arrow" aria-hidden="true">↗</span></a>`;
}
function card(recommendation) {
  const game = recommendation.game;
  return `<article class="game-card"><a class="card-art" href="${detailURL(game)}" data-detail="${esc(game.id)}" aria-label="About ${esc(game.name)}"><span class="fallback">${esc(game.name)}</span>${coverImage(game)}<span class="card-match">${GENERAL ? `P${recommendation.score}` : `${recommendation.score}%`}</span></a><div class="card-body"><div class="card-heading"><a href="${detailURL(game)}" data-detail="${esc(game.id)}"><h3>${esc(game.name)}</h3></a><span class="score" title="Wilson score from the Steam export">${game.score ?? '—'}</span></div><div class="trait-list small">${traits(recommendation)}</div><p class="card-reason">${esc(recommendation.reason)}</p><div class="card-footer"><small>${esc(playtime(game))}</small><div class="card-actions">${shortlistButton(game)}${completeButton(game)}</div></div></div></article>`;
}
function showDetail(id, push = false) {
  const dialog = $('#detail-dialog');
  const recommendation = result?.recommendations.find((entry) => entry.game.id === id);
  if (!recommendation) {
    if (dialog.open) dialog.close();
    if (currentDetail) { currentDetail = ''; updateURL(); }
    return;
  }
  const changed = currentDetail !== id;
  currentDetail = id;
  const game = recommendation.game;
  const dismissed = preferences.dismissed.includes(id);
  dialog.dataset.game = id;
  $('#detail-content').innerHTML = `<button class="dialog-close" type="button" data-close aria-label="Close details">×</button><article class="detail-card"><div class="detail-art"><span class="fallback">${esc(game.name)}</span>${coverImage(game, game.name + ' cover', true)}</div><div class="detail-copy"><p class="eyebrow">${GENERAL ? `P${recommendation.score} · LIBRARY PERCENTILE` : `${recommendation.score}% TIER-BASED MATCH`}</p><h1 class="detail-title" id="detail-title">${esc(game.name)}</h1><div class="trait-list">${traits(recommendation)}</div><p class="reason">${esc(recommendation.reason)}</p>${tradeoff(recommendation)}${evidence(recommendation)}<div class="game-stats">${stats(game)}</div><div class="detail-actions"><a class="button primary" href="${launchURL(game)}">Play on Steam</a>${shortlistButton(game, true)}${completeButton(game, true)}<a class="button ghost" href="${steamURL(game)}" target="_blank" rel="noreferrer">Steam page ↗</a></div>${GENERAL ? '' : `<div class="session-actions"><button class="button ghost" type="button" data-reference="${esc(game.id)}">More like this</button><button class="button ghost" type="button" data-avoid="${esc(game.id)}">Less like this · this session</button></div>`}<button class="text-button danger" type="button" data-dismiss="${esc(game.id)}">${dismissed ? 'Restore this recommendation' : 'Not for me — dismiss this game'}</button></div><div class="detail-description"><h2>Why it fits this list</h2><p>${esc(game.why)}</p><dl><div><dt>Category</dt><dd>${esc(game.group)}</dd></div><div><dt>Release date</dt><dd>${esc(game.release || 'Unknown')}</dd></div><div><dt>Steam app ID</dt><dd>${esc(game.id)}</dd></div><div><dt>Steam tags</dt><dd>${esc(game.tags.join(' · '))}</dd></div></dl><p class="microcopy">${GENERAL ? 'Library percentiles compare picks within this library; they are not probabilities.' : 'This score comes from your tiers, not sponsorship or a generic popularity list.'}</p></div></article>`;
  if (!dialog.open) dialog.showModal();
  if (push) {
    if (changed) history.pushState(null, '', queryURL(id));
    else updateURL();
  }
}
function emptyMessage() {
  if (filters.play === 'queue' && currentPreferenceIds('shortlist').length === 0) return 'Your shortlist is empty here. Add games with the + button, or choose All progress.';
  if (filters.q) return 'No titles or gameplay descriptions match that search. Clear the search or change the filters.';
  if (currentPreferenceIds('dismissed').length || currentPreferenceIds('completed').length) return 'Clear the search, change the filters, or restore dismissed and completed games above.';
  return 'Clear the search or change the play and mood filters to see more games.';
}
function renderSession() {
  if (GENERAL || !$('#session-context')) return;
  const parts = [];
  if (filters.reference) parts.push(`More like ${gameName(filters.reference)}`);
  if (filters.avoid) parts.push(`Less like ${gameName(filters.avoid)}`);
  $('#session-context').hidden = parts.length === 0;
  $('#session-context').innerHTML = parts.length ? `<span><strong>Session intent</strong> · ${esc(parts.join(' · '))}. This does not change your saved tiers or preferences.</span><button class="text-button" type="button" data-clear-session>Clear session intent</button>` : '';
}
function render() {
  const dialog = $('#detail-dialog');
  result = JSON.parse(GENERAL
    ? general_recommend_json(JSON.stringify(games), JSON.stringify(preferences), JSON.stringify(filters))
    : recommend_json(JSON.stringify(games), JSON.stringify(tiers), JSON.stringify(preferences), JSON.stringify(filters)));
  $('#hero').innerHTML = hero(result.recommendations[0]);
  $('#profile').innerHTML = profile(result.profile, result.neighbourhoods);
  const contenders = result.recommendations.slice(1,4);
  $('#contenders').innerHTML = contenders.length ? `<div class="section-heading compact"><div><p class="eyebrow">ALSO WORTH A RUN</p><h2 id="contenders-title">Strong contenders</h2></div><p>${GENERAL ? 'Relative playtime, your full profile and nearest played references drive these picks.' : 'Close mechanical matches, weighted by tier and left-to-right position.'}</p></div><div class="contender-grid">${contenders.map((entry,index) => contender(entry,index+2)).join('')}</div>` : '';
  $('#contrast').innerHTML = !GENERAL && result.contrast ? `<div class="section-heading compact"><div><p class="eyebrow">CONNECTED DISCOVERY</p><h2>A connected change of pace</h2></div><p>High quality and unranked, with a real shared mechanic and a meaningful difference.</p></div>${contrastCard(result.contrast)}` : '';
  const total = result.visible.length;
  const shown = Math.min(visibleLimit, total);
  $('#games').innerHTML = result.visible.slice(0, shown).map(card).join('');
  $('#result-count').textContent = shown < total ? `Showing ${shown} of ${total} games` : `${total} ${total === 1 ? 'game' : 'games'}`;
  $('#shortlist-count').textContent = currentPreferenceIds('shortlist').length;
  $('#cap-note').textContent = `Strictly under ${filters.cap} h played. Unplayed games count as zero.`;
  $('#empty').hidden = total > 0;
  $('#empty p').textContent = emptyMessage();
  $('#games').hidden = total === 0;
  const dismissed = currentPreferenceIds('dismissed');
  const completed = currentPreferenceIds('completed');
  $('#restore').hidden = dismissed.length === 0;
  $('#restore').textContent = `Restore ${dismissed.length} dismissed`;
  $('#restore-completed').hidden = completed.length === 0;
  $('#restore-completed').textContent = `Restore ${completed.length} completed`;
  $('#load-more').hidden = shown >= total;
  $('#load-more').textContent = `Show ${Math.min(PAGE_SIZE, total - shown)} more`;
  $('#tier-label').textContent = GENERAL ? `Shared CSV · ${result.engine} · no uploads` : `${result.ranked_games} ranked ${result.ranked_games === 1 ? 'game' : 'games'} · ${result.engine} · no uploads`;
  renderSession();
  syncForm();
  updateURL();
  $('#loading').hidden = true;
  $('#app').hidden = false;
  window.engineBooted = true;
  if (currentDetail) showDetail(currentDetail);
  else if (dialog.open) dialog.close();
}
function reset() { filters = {q:'',mood:'all',play:'all',sort:'match',cap:10,curiosity:'balanced',reference:'',avoid:''}; visibleLimit = PAGE_SIZE; render(); }
function focusAction(action, id, scope) {
  const dialog = $('#detail-dialog');
  const root = scope === 'detail' ? (dialog.open ? dialog : null) : scope === 'hero' ? $('#hero') : $('#games');
  const control = root ? [...root.querySelectorAll(`[data-${action}]`)].find((button) => button.dataset[action] === id) : null;
  const fallback = action === 'complete' && !$('#restore-completed').hidden ? $('#restore-completed') : $('#library-title');
  (control || fallback).focus({preventScroll: true});
}

function updateLibraryStatus(entries) {
  $('#library-status-title').textContent = 'Your saved Steam library';
  $('#library-status-copy').textContent = `${entries} entries are saved locally. Update with your Steam CSV (game and id headers; hours and ratings optional).`;
}

async function start() {
  let startupNotice = '';
  await init('./wasm/roguelite_engine_v6_bg.wasm');
  const catalogueResponse = await fetch(GENERAL ? 'data/general-library.json' : 'data/catalogue.json', {cache: 'no-store'});
  if (!catalogueResponse.ok) throw new Error('Could not load the bundled game catalogue.');
  games = await catalogueResponse.json();
  bundledGames = games;
  if (!GENERAL) {
    const tiersResponse = await fetch('data/tiers.json', {cache: 'no-store'});
    if (!tiersResponse.ok) throw new Error('Could not load the tier list.');
    tiers = await tiersResponse.json();
    loadTiers();
  }
  const savedCSV = readText(CSV_KEY);
  if (savedCSV) {
    try {
      const updated = JSON.parse(apply_csv_json(JSON.stringify(games), savedCSV));
      games = updated.games;
      $('#library-label').textContent = `${updated.entries}-game Steam library · saved locally`;
      updateLibraryStatus(updated.entries);
    } catch {
      removeText(CSV_KEY);
      startupNotice = 'The saved CSV was invalid and has been ignored. Bundled demo data is loaded; use Update CSV to replace it or Reset saved data.';
    }
  }
  const moods = GENERAL
    ? [['all','Anything'],['puzzle','Puzzle'],['strategy','Strategy'],['rpg','RPG'],['cozy','Cozy'],['story rich','Story rich'],['open world','Open world']]
    : [['all','Anything'],['action','Action'],['deckbuilder','Cards & builds'],['tactical','A thinker'],['quick','A quick hit'],['coop','Co-op']];
  $('#moods').innerHTML = '<span>I want:</span>' + moods.map(([value,label]) => `<a href="?mood=${value}" data-mood="${value}">${label}</a>`).join('');
  render();
  document.querySelectorAll('[data-file-target]').forEach((button) => { button.disabled = false; });
  if (startupNotice) notice(startupNotice);
}

$('#filters').addEventListener('submit', (event) => {
  event.preventDefault();
  const data = new FormData(event.currentTarget);
  filters = {q:String(data.get('q') || ''),mood:String(data.get('mood')),play:String(data.get('play')),sort:String(data.get('sort')),cap:Number(data.get('cap')),curiosity:String(data.get('curiosity') || filters.curiosity || 'balanced'),reference:filters.reference,avoid:filters.avoid};
  visibleLimit = PAGE_SIZE;
  render();
});
document.querySelectorAll('#filters select').forEach((select) => select.addEventListener('change', () => $('#filters').requestSubmit()));
$('#reset').addEventListener('click', reset);
$('#load-more').addEventListener('click', () => {
  const previous = visibleLimit;
  visibleLimit += PAGE_SIZE;
  render();
  const firstNew = $('#games').children[previous]?.querySelector('[data-detail]');
  (firstNew || $('#library-title')).focus();
});
document.addEventListener('click', (event) => {
  const fileButton = event.target.closest('[data-file-target]');
  if (fileButton) {
    event.preventDefault();
    document.getElementById(fileButton.dataset.fileTarget)?.click();
    return;
  }
  const curiosity = event.target.closest('[data-curiosity]');
  if (curiosity && !GENERAL) { event.preventDefault(); filters.curiosity = curiosity.dataset.curiosity; visibleLimit = PAGE_SIZE; render(); return; }
  const reference = event.target.closest('[data-reference]');
  if (reference && !GENERAL) {
    event.preventDefault(); filters.reference = reference.dataset.reference; currentDetail = ''; visibleLimit = PAGE_SIZE;
    if ($('#detail-dialog').open) $('#detail-dialog').close();
    render(); notice(`Session intent: more like ${gameName(filters.reference)}. Saved preferences are unchanged.`); return;
  }
  const avoid = event.target.closest('[data-avoid]');
  if (avoid && !GENERAL) {
    event.preventDefault(); filters.avoid = avoid.dataset.avoid; currentDetail = ''; visibleLimit = PAGE_SIZE;
    if ($('#detail-dialog').open) $('#detail-dialog').close();
    render(); notice(`Session intent: less like ${gameName(filters.avoid)}. The game was not dismissed.`); return;
  }
  if (event.target.closest('[data-clear-session]')) { filters.reference = ''; filters.avoid = ''; visibleLimit = PAGE_SIZE; render(); return; }
  const resetButton = event.target.closest('[data-reset]');
  if (resetButton) { event.preventDefault(); reset(); return; }
  const mood = event.target.closest('[data-mood]');
  if (mood) { event.preventDefault(); filters.mood = mood.dataset.mood; visibleLimit = PAGE_SIZE; render(); return; }
  const shortlist = event.target.closest('[data-shortlist]');
  if (shortlist) {
    event.preventDefault();
    const id = shortlist.dataset.shortlist;
    const adding = !shortlisted(id);
    const scope = shortlist.closest('#detail-dialog') ? 'detail' : shortlist.closest('#hero') ? 'hero' : 'games';
    preferences.shortlist = adding ? [...preferences.shortlist,id] : preferences.shortlist.filter((item) => item !== id);
    render();
    preferenceNotice(`${adding ? 'Added' : 'Removed'} ${gameName(id)} ${adding ? 'to' : 'from'} your shortlist.`);
    focusAction('shortlist', id, scope);
    return;
  }
  const complete = event.target.closest('[data-complete]');
  if (complete) {
    event.preventDefault();
    const id = complete.dataset.complete;
    const restoring = preferences.completed.includes(id);
    const wasShortlisted = shortlisted(id);
    const scope = complete.closest('#detail-dialog') ? 'detail' : complete.closest('#hero') ? 'hero' : 'games';
    preferences.completed = restoring ? preferences.completed.filter((item) => item !== id) : [...preferences.completed,id];
    if (!restoring) preferences.shortlist = preferences.shortlist.filter((item) => item !== id);
    render();
    preferenceNotice(restoring ? `Restored ${gameName(id)} to recommendations.` : `Marked ${gameName(id)} as completed; removed from recommendations${wasShortlisted ? ' and your shortlist' : ''}.`);
    focusAction('complete', id, scope);
    return;
  }
  const detail = event.target.closest('[data-detail]');
  if (detail) {
    if (detail.tagName === 'A' && (event.button !== 0 || event.metaKey || event.ctrlKey || event.shiftKey || event.altKey)) return;
    event.preventDefault(); showDetail(detail.dataset.detail, true); return;
  }
  if (event.target.closest('[data-close]')) { $('#detail-dialog').close(); return; }
  const dismiss = event.target.closest('[data-dismiss]');
  if (dismiss) {
    const id = dismiss.dataset.dismiss;
    const restoring = preferences.dismissed.includes(id);
    if (!restoring && !confirm('Dismiss this game from future recommendations?')) return;
    preferences.dismissed = restoring ? preferences.dismissed.filter((item) => item !== id) : [...preferences.dismissed,id];
    if (!restoring) preferences.shortlist = preferences.shortlist.filter((item) => item !== id);
    $('#detail-dialog').close();
    render();
    preferenceNotice(restoring ? `Restored ${gameName(id)} to recommendations.` : `Dismissed ${gameName(id)} from future recommendations.`);
    ($('#restore').hidden ? $('#library-title') : $('#restore')).focus({preventScroll: true});
    return;
  }
  const shortlistNav = event.target.closest('[data-nav="shortlist"]');
  if (shortlistNav) { event.preventDefault(); filters.play = 'queue'; visibleLimit = PAGE_SIZE; render(); $('#library').scrollIntoView(); }
});
$('#restore').addEventListener('click', () => {
  const ids = new Set(currentPreferenceIds('dismissed'));
  preferences.dismissed = preferences.dismissed.filter((id) => !ids.has(id));
  render();
  preferenceNotice(`Restored ${ids.size} dismissed ${ids.size === 1 ? 'game' : 'games'}.`);
  $('#library-title').focus({preventScroll: true});
});
$('#restore-completed').addEventListener('click', () => {
  const ids = new Set(currentPreferenceIds('completed'));
  preferences.completed = preferences.completed.filter((id) => !ids.has(id));
  render();
  preferenceNotice(`Restored ${ids.size} completed ${ids.size === 1 ? 'game' : 'games'} to recommendations.`);
  $('#library-title').focus({preventScroll: true});
});
$('#reset-saved').addEventListener('click', () => {
  if (!confirm('Reset the saved Steam CSV, shortlist, dismissed and completed preferences on both recommendation pages? Your tier list will be kept.')) return;
  if (removeText(CSV_KEY) && removeText(PREF_KEY)) location.reload();
  else notice('Browser storage is unavailable, so saved data could not be reset. Check your browser privacy settings.');
});
$('#detail-dialog').addEventListener('click', (event) => { if (event.target === $('#detail-dialog')) $('#detail-dialog').close(); });
$('#detail-dialog').addEventListener('close', () => { if (currentDetail) { currentDetail = ''; updateURL(); } });
document.addEventListener('error', (event) => {
  if (event.target instanceof HTMLImageElement) event.target.classList.add('image-error');
}, true);
$('#csv-file').addEventListener('change', async (event) => {
  const file = event.target.files[0]; event.target.value = ''; if (!file) return;
  try {
    const raw = await file.text();
    const updated = JSON.parse(apply_csv_json(JSON.stringify(bundledGames), raw));
    games = updated.games;
    const saved = writeText(CSV_KEY, raw);
    $('#library-label').textContent = `${updated.entries}-game Steam library · refreshed locally`;
    updateLibraryStatus(updated.entries);
    visibleLimit = PAGE_SIZE;
    render();
    notice(saved ? `CSV refreshed in Rust: ${updated.entries} Steam entries. Both recommendation pages will use it.` : `CSV applied for this tab, but browser storage is unavailable, so it was not saved.`);
  } catch (error) { notice(`Could not read that CSV: ${error}`); }
});
if ($('#tier-file')) $('#tier-file').addEventListener('change', async (event) => {
  const file = event.target.files[0]; event.target.value = ''; if (!file) return;
  try {
    const raw = await file.text();
    tiers = JSON.parse(normalise_tiers_json(raw));
    const board = JSON.parse(raw);
    const saved = board.groups && board.play && board.sort ? writeText(TIER_KEY, raw) : true;
    visibleLimit = PAGE_SIZE;
    render();
    const count = tiers.tiers.reduce((sum,tier) => sum + tier.games.length,0);
    notice(saved ? `Tier backup imported: ${count} ranked games now drive your recommendations.` : `Tier backup applied for this tab, but browser storage is unavailable, so it was not saved.`);
  } catch (error) { notice(`Could not import that tier backup: ${error}`); }
});
window.addEventListener('popstate', () => {
  filters = filtersFromURL();
  currentDetail = new URLSearchParams(location.search).get('detail') || '';
  visibleLimit = PAGE_SIZE;
  if (result) render();
});
window.addEventListener('storage', (event) => {
  if (event.key === PREF_KEY) { preferences = readPreferences(); if (result) render(); }
  if (event.key === TIER_KEY) { loadTiers(); if (result) render(); }
});
window.addEventListener('focus', () => { const before = JSON.stringify(tiers); loadTiers(); if (result && before !== JSON.stringify(tiers)) render(); });

start().catch((error) => {
  window.engineError(error);
  console.error(error);
});
