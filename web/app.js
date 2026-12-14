// The Algorithm Wheel — page logic. Player-facing text stays in French (that is the product).
// F5 reloads the page: wheel reset, roles cleared, data re-read from the client.

const ROLES = ['Top', 'Jungle', 'Middle', 'Bottom', 'Support'];
const SEG = 360 / ROLES.length;
const SVG_NS = 'http://www.w3.org/2000/svg';
const SPIN_MS = 6000;

const ROLE_ICONS = {
  Top: '<path d="M3 3h15l-4 4H7v7l-4 4z"/><rect x="10" y="10" width="5" height="5"/><path d="M21 6v15H6l3-3h9V9z" opacity=".45"/>',
  Jungle: '<path d="M12 21c-1-5-1-10 0-18 1 8 1 13 0 18z"/><path d="M10.5 20C8 16 6 12 4 8c4 3 6 7 7.5 12z"/><path d="M13.5 20c1.5-5 3.5-9 6.5-12-2 4-4 8-6.5 12z"/>',
  Middle: '<path d="M16 3h5v5L8 21H3v-5z"/><path d="M3 3h9l-3 3H6v3l-3 3zM21 21h-9l3-3h3v-3l3-3z" opacity=".45"/>',
  Bottom: '<path d="M21 21H6l4-4h7v-7l4-4z"/><rect x="9" y="9" width="5" height="5"/><path d="M3 18V3h15l-3 3H6v9z" opacity=".45"/>',
  Support: '<path d="M12 9l3 3-3 9-3-9z"/><path d="M2 6h7l3 2.5L15 6h7l-4 4h-4l-2 1.5L10 10H6z"/>',
};

const state = {
  puuid: null,
  enemies: null,         // 5 champions (ROLES order), or null if no ranked game was found
  greyed: [false, false, false, false, false],
  picks: [],             // [{ role: index, champ }]
  rotation: 0,
  spinning: false,
  gameIndex: 0,          // 0 = latest ranked game, 1 = the one before…
};

const $ = (id) => document.getElementById(id);
const iconUrl = (id) => `/lcu/lol-game-data/assets/v1/champion-icons/${id}.png`;

function svg(tag, attrs = {}, parent) {
  const el = document.createElementNS(SVG_NS, tag);
  for (const [k, v] of Object.entries(attrs)) el.setAttribute(k, v);
  if (parent) parent.appendChild(el);
  return el;
}

// Point at angle `deg` (clockwise from the top) on radius `r`.
function polar(r, deg) {
  const a = (deg * Math.PI) / 180;
  return [r * Math.sin(a), -r * Math.cos(a)];
}

// ---------------------------------------------------------------- wheel
function buildWheel() {
  const root = $('wheel');
  root.innerHTML = '';
  const defs = svg('defs', {}, root);
  const grad = svg('radialGradient', { id: 'segFill', cx: '0', cy: '0', r: '190', gradientUnits: 'userSpaceOnUse' }, defs);
  svg('stop', { offset: '0.15', 'stop-color': '#0a1a26' }, grad);
  svg('stop', { offset: '0.75', 'stop-color': '#16364a' }, grad);
  svg('stop', { offset: '1', 'stop-color': '#1d4a60' }, grad);

  const R = 190;
  ROLES.forEach((role, i) => {
    const a0 = i * SEG, a1 = a0 + SEG, mid = a0 + SEG / 2;
    const g = svg('g', { class: 'seg', id: `seg-${i}` }, root);

    const [x0, y0] = polar(R, a0), [x1, y1] = polar(R, a1);
    svg('path', { class: 'slice', d: `M0 0 L${x0} ${y0} A${R} ${R} 0 0 1 ${x1} ${y1} Z` }, g);

    // Label curved along the rim.
    const tr = 152;
    const [tx0, ty0] = polar(tr, a0 + 3), [tx1, ty1] = polar(tr, a1 - 3);
    svg('path', { id: `arc-${i}`, d: `M${tx0} ${ty0} A${tr} ${tr} 0 0 1 ${tx1} ${ty1}`, fill: 'none' }, defs);
    const text = svg('text', {}, g);
    const tp = svg('textPath', { href: `#arc-${i}`, startOffset: '50%', 'text-anchor': 'middle', 'dominant-baseline': 'middle' }, text);
    tp.textContent = role;

    // Champion portrait, facing the center.
    const pg = svg('g', { transform: `rotate(${mid}) translate(0 -92)` }, g);
    svg('clipPath', { id: `clip-${i}` }, defs).appendChild(svg('rect', { x: -27, y: -27, width: 54, height: 54 }));
    svg('image', { id: `img-${i}`, x: -27, y: -27, width: 54, height: 54, 'clip-path': `url(#clip-${i})`, preserveAspectRatio: 'xMidYMid slice' }, pg);
    const q = svg('text', { id: `unk-${i}`, class: 'unknown', 'text-anchor': 'middle', 'dominant-baseline': 'central' }, pg);
    q.textContent = '?';
    svg('rect', { class: 'portrait-frame', x: -27, y: -27, width: 54, height: 54 }, pg);
  });

  for (let k = 0; k < 15; k++) {
    const [x, y] = polar(R - 6, k * (360 / 15) + SEG / 2);
    svg('circle', { class: 'rim-dot', cx: x, cy: y, r: 2.5 }, root);
  }
  svg('circle', { class: 'hub', r: 22 }, root);
  svg('circle', { class: 'hub-inner', r: 12 }, root);
}

function setSegmentChampion(i, champ) {
  const img = $(`img-${i}`);
  if (champ) {
    img.setAttribute('href', iconUrl(champ.championId));
    img.style.display = '';
    $(`unk-${i}`).style.display = 'none';
  } else {
    img.removeAttribute('href');
    img.style.display = 'none';
    $(`unk-${i}`).style.display = '';
  }
}

function renderWheel() {
  ROLES.forEach((_, i) => {
    setSegmentChampion(i, state.enemies?.[i]);
    $(`seg-${i}`).classList.toggle('greyed', state.greyed[i]);
  });
}

// ---------------------------------------------------------------- roles
function renderSlot(n) {
  const pick = state.picks[n];
  const row = $(`slot-${n}`);
  const [roleCell, champCell] = row.children;
  if (!pick) {
    roleCell.innerHTML = champCell.innerHTML = '';
    return;
  }
  const role = ROLES[pick.role];
  roleCell.innerHTML = `<div class="role-icon appear"><svg viewBox="0 0 24 24">${ROLE_ICONS[role]}</svg></div><span class="appear">${role}</span>`;
  champCell.innerHTML = pick.champ
    ? `<img class="champ-portrait appear" src="${iconUrl(pick.champ.championId)}" alt=""><span class="appear">${escapeHtml(pick.champ.name)}</span>`
    : `<div class="champ-portrait appear"></div><span class="appear">?</span>`;
}

function renderPicks() {
  renderSlot(0);
  renderSlot(1);
  $('ban').hidden = state.picks.length < 2 || !state.enemies;
}

function escapeHtml(s) {
  return String(s).replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
}

// ---------------------------------------------------------------- spin
async function spin() {
  if (state.spinning) return;
  state.spinning = true;
  $('spin').disabled = true;
  try {
    const res = await fetch('/api/spin', { method: 'POST' });
    const { degrees } = await res.json();
    state.rotation += degrees;
    $('rotor').style.transform = `rotate(${state.rotation}deg)`;
    await new Promise((r) => setTimeout(r, SPIN_MS + 100));
    land();
  } catch (e) {
    toast('Le serveur de la roue ne répond pas.');
  } finally {
    state.spinning = false;
    $('spin').disabled = false;
  }
}

function land() {
  // The pointer is at the top: it points at angle -rotation in the wheel's frame.
  const at = (((-state.rotation) % 360) + 360) % 360;
  const i = Math.floor(at / SEG) % ROLES.length;

  const seg = $(`seg-${i}`);
  seg.classList.remove('flash');
  void seg.getBoundingClientRect();
  seg.classList.add('flash');

  // Already greyed out, or both roles taken: nothing happens.
  if (state.greyed[i] || state.picks.length >= 2) return;
  state.greyed[i] = true;
  state.picks.push({ role: i, champ: state.enemies?.[i] ?? null });
  renderWheel();
  renderPicks();
}

// "My champion is banned": replace both champions with those of the previous ranked game, same roles.
async function banned() {
  const btn = $('ban');
  btn.disabled = true;
  try {
    const res = await fetch(`/api/enemies?skip=${state.gameIndex + 1}`);
    if (res.status === 404) {
      toast('Plus aucune ranked plus ancienne dans l\'historique : champions inchangés.');
      return;
    }
    if (!res.ok) throw new Error(await res.text());
    const data = await res.json();
    state.gameIndex = data.index;
    for (const pick of state.picks) {
      pick.champ = data.enemies[pick.role];
      state.enemies[pick.role] = pick.champ;
    }
    renderWheel();
    renderPicks();
    showGameInfo(data);
  } catch (e) {
    toast(`Impossible de lire la partie précédente (${e.message}).`);
  } finally {
    btn.disabled = false;
  }
}

// ---------------------------------------------------------------- data
async function load(summoner) {
  state.puuid = summoner.puuid;
  $('summoner').textContent = summoner.gameName || summoner.displayName || '';

  const [profile, enemies] = await Promise.all([
    fetch('/api/profile').then((r) => (r.ok ? r.json() : null)).catch(() => null),
    fetch('/api/enemies?skip=0').then(async (r) => (r.ok ? r.json() : { error: await r.text() })).catch((e) => ({ error: e.message })),
  ]);

  const rank = profile?.rank;
  $('rank-text').textContent = rank
    ? `${rank.tier} ${rank.division} | ${rank.leaguePoints} LP | ${rank.wins}W - ${rank.losses}L`.replace('  ', ' ')
    : 'Unranked';

  if (enemies?.enemies) {
    state.enemies = enemies.enemies;
    state.gameIndex = enemies.index;
    showGameInfo(enemies);
  } else {
    state.enemies = null;
    $('game-info').textContent = 'Aucune ranked solo dans l\'historique récent du client.';
  }
  renderWheel();
  renderPicks();
}

function showGameInfo(data) {
  const d = new Date(data.gameCreation);
  const when = isNaN(d) ? '' : ` du ${d.toLocaleDateString('fr-FR')} à ${d.toLocaleTimeString('fr-FR', { hour: '2-digit', minute: '2-digit' })}`;
  $('game-info').textContent = data.index === 0
    ? `Ennemis de ta dernière ranked solo${when}`
    : `Ennemis de la ranked n°-${data.index + 1}${when}`;
}

// ---------------------------------------------------------------- client connection
function showOverlay(title, text) {
  $('overlay-title').textContent = title;
  $('overlay-text').textContent = text;
  $('overlay').classList.remove('hidden');
}

function onStatus(s) {
  if (s.state === 'waiting') {
    showOverlay('En attente du client League of Legends', 'Lance le client et connecte-toi : la roue se chargera automatiquement sur ton compte.');
  } else if (s.state === 'connecting') {
    showOverlay('Client détecté', 'Chargement du compte en cours…');
  } else if (s.state === 'connected') {
    if (state.puuid && state.puuid !== s.summoner.puuid) {
      location.reload(); // another account: start over
      return;
    }
    $('overlay').classList.add('hidden');
    if (!state.puuid) load(s.summoner);
  }
}

let toastTimer;
function toast(msg) {
  const t = $('toast');
  t.textContent = msg;
  t.classList.add('show');
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => t.classList.remove('show'), 4000);
}

buildWheel();
renderWheel();
$('spin').addEventListener('click', spin);
$('ban').addEventListener('click', banned);

const events = new EventSource('/api/events');
events.onmessage = (e) => onStatus(JSON.parse(e.data));
events.onerror = () => showOverlay('Serveur de la roue arrêté', 'Relance the-algorithm-wheel.exe : la page se reconnectera toute seule.');
