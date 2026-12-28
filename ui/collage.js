'use strict';
/**
 * Kolaż: zdjęcia z biblioteki jako odbitki na jednej kartce. Odbitki i kartkę rysuje program, a okno tylko je przesuwa,
 * więc przeciąganie jest płynne. Gotowy plik program składa od nowa w pełnej wielkości.
 */
Object.assign(ICONS, {
  collage: 'M4.500 5.500l8-1.500 1.500 8-8 1.500zM11 13.500V20h9v-9h-6', turn2: 'M19 12a7 7 0 1 1-2.100-5M19 4v4h-4', up: 'M12 19V5M6 11l6-6 6 6', under: 'M12 5v14M6 13l6 6 6-6',
  drop3: 'M14.500 5.500l4 4M12.500 7.500l4 4M13.500 8.500 6 16l-1.500 3.500L8 18l7.500-7.500M15 6l1.500-1.500a1.800 1.800 0 0 1 3 0 1.800 1.800 0 0 1 0 3L18 9', desk: 'M4 5h16v11H4zM9 20h6M12 16v4', spread: 'M4 4h7v7H4zM13 4h7v7h-7zM4 13h7v7H4zM13 13h7v7h-7z',
});
/** Odbitki: [nazwa, opis, ramka dla silnika]. Zdjęcie natychmiastowe jest kwadratowe, a pozostałe mają swój kształt. */
const PRINTS = {
  instant: ['Natychmiastowa', 'Kwadratowe zdjęcie z szerokim białym paskiem na dole.', { kind: 'instant', color: 'white', width: .45 }],
  print: ['Biały brzeg', 'Całe zdjęcie z równym białym brzegiem.', { kind: 'print', color: 'white', width: .3 }],
  deckle: ['Ząbkowana', 'Biały brzeg przycięty w ząbki, jak na dawnych odbitkach.', { kind: 'deckle', color: 'white', width: .3 }],
  none: ['Bez ramki', 'Zdjęcie takie, jakie jest. Wykruszone brzegi pokazują kartkę.', null],
};
const COLLAGE_SHAPES = { '4:3': 4 / 3, Kwadrat: 1, '3:4': 3 / 4, '16:9': 16 / 9 };
const PHOTO_SHAPES = { 'Całe': null, Kwadrat: 1, '4:3': 4 / 3, '3:4': 3 / 4 };
const SWATCHES = ['#ffffff', '#f3e9d7', '#e9b8a8', '#d98b58', '#c9533f', '#8d2f3a', '#a9c6b6', '#5f9079', '#2f5d61', '#5a86b8', '#26416c', '#15161a'];
const COLLAGE_TABS = { photos: ['Zdjęcia', 'title'], layout: ['Układ', 'spread'], frames: ['Odbitki', 'copy'], ground: ['Tło', 'page'] };
/** Te same cienie co w silniku (`collage::SHADES`): przesunięcie, rozmycie i siła. */
const SHADES = [[.0010, .0024, .0026, .62], [.0035, .0080, .0085, .34]];
const MOST_PRINTS = 60;
const alike = (a, b) => Math.abs(a - b) < .004;
const hold = (v, a, b) => Math.min(b, Math.max(a, v));

/** Otwarty kolaż. @type {any} */
let KO = null;

/* Kształt i miejsce odbitek */
/** Brzegi ramki w krótszych bokach zdjęcia: lewy, górny, prawy, dolny. Tak samo liczy je silnik (`Effects::edges`). */
function rimOf(f) {
  if (!f) return [0, 0, 0, 0];
  const m = { print: .015 + .085 * f.width, deckle: .035 + .075 * f.width, instant: .035 + .05 * f.width }[f.kind] ?? 0;
  return [m, m, m, f.kind === 'instant' ? m * 3.6 : m];
}
/** Proporcje gotowej odbitki. */
function shapeOf(q) {
  const r = q.ratio ?? q.p.ratio, [a, b, c, d] = rimOf(PRINTS[q.frame][2]), s = Math.min(r, 1);
  return (r + (a + c) * s) / (1 + (b + d) * s);
}
const slots = () => [...KO.prints].sort((a, b) => a.slot - b.slot);
/** Miejsca z układu, w kolejności `slot`. */
const planned = () => spreadOut(KO.layout, slots().map(shapeOf), KO.ratio, KO.plan, KO.seed);
/** Układa zdjęcia. To, co ktoś przesunął albo obrócił ręcznie, zostaje przesunięte o tyle samo. */
function arrangePrints() {
  const spots = planned();
  slots().forEach((q, i) => {
    const s = spots[i], h = q.hand;
    Object.assign(q, { x: hold(s.x + h.x, -.2, 1.2), y: hold(s.y + h.y, -.2, 1.2), size: hold(s.size * h.size, .02, 2), turn: round180(s.turn + h.turn) });
  });
}
const round180 = d => { const v = ((d + 180) % 360 + 360) % 360 - 180; return Math.round(v * 10) / 10; };
/** Zapamiętuje, o ile ręczne ustawienie różni się od układu. */
function rememberHand(q) {
  const s = planned()[slots().indexOf(q)];
  q.hand = { x: q.x - s.x, y: q.y - s.y, size: q.size / s.size, turn: round180(q.turn - s.turn) };
}
/** Proporcje zdjęcia z proporcji gotowej odbitki. Zdjęcie z własną ramką ma inne niż w bibliotece. */
function ratioFrom(shape, f) {
  const [a, b, c, d] = rimOf(f), r = shape * (1 + b + d) - a - c;
  return r >= 1 ? r : shape / (1 + a + c - (b + d) * shape);
}
const freshHand = () => ({ x: 0, y: 0, size: 1, turn: 0 });
const newPrint = (p, slot, frame = 'instant') => ({ key: ++KO.made, p, slot, frame, ratio: frame === 'instant' ? 1 : null, x: .5, y: .5, size: .4, turn: 0, zoom: 1, at: [.5, .5], seed: 1 + Math.floor(Math.random() * 1e6), hand: freshHand() });

/* Otwieranie */
/** Nowy kolaż ze zdjęć z biblioteki. */
function openCollage(list) {
  const chosen = list.slice(0, MOST_PRINTS);
  if (!chosen.length) return;
  beginCollage({ home: chosen[0].s });
  KO.prints = chosen.map((p, i) => newPrint(p, i));
  arrangePrints();
  startCollage(list.length > MOST_PRINTS ? `Na jednej kartce mieści się najwyżej ${MOST_PRINTS} zdjęć, więc wzięto pierwsze ${MOST_PRINTS}.` : '');
}
/** Zdjęcie, którego biblioteka teraz nie pokazuje, na przykład przez filtr „tylko z RAW”. */
function hiddenPhoto(id, q, s) {
  const row = B.all.shots.find(x => x[0] === id);
  return { id, name: row?.[1] ?? q.name, ratio: row?.[4] ?? 1.5, s: row ? B.sessions[row[2]] : s, look: row?.[13] ?? 0, size: 0 };
}
/** Kolaż zapisany wcześniej w sesji. */
async function reopenCollage(p) {
  try {
    const { collage: c, ids, lost } = await busy('Otwieram kolaż', () => invoke('collage_open', { id: p.id }));
    const known = c.prints.map((q, i) => [q, ids[i]]).filter(x => x[1] != null);
    if (!known.length) { S.note = 'Nie ma już zdjęć, z których powstał ten kolaż, więc nie da się go poprawić.'; return note(); }
    beginCollage({ home: p.s, old: p, name: p.name, ratio: c.ratio, shade: c.shade, seed: c.seed, layout: c.plan.layout, plan: c.plan, ground: c.ground });
    KO.prints = known.map(([q, id]) => ({ key: ++KO.made, p: B.byId.get(id) ?? hiddenPhoto(id, q, p.s), slot: q.slot, frame: q.frame?.kind ?? 'none', ratio: q.ratio, x: q.x, y: q.y, size: q.size, turn: q.turn, zoom: q.zoom, at: q.at, seed: q.seed, hand: freshHand() }));
    slots().forEach((q, i) => { q.slot = i; });
    KO.prints.forEach(rememberHand);
    startCollage(lost.length ? `Nie ma już ${lost.length === 1 ? 'zdjęcia' : 'zdjęć'}: ${lost.join(', ')}.` : '');
  } catch (e) { showError(e); }
}
function beginCollage(from) {
  KO = { home: null, old: null, name: '', ratio: 4 / 3, shade: .4, seed: 1 + Math.floor(Math.random() * 1e6), layout: 'scatter', ground: { kind: 'card', card: 'cardboard', own: 0, old: false }, tint: '#2f5d61', worn: false,
    tab: 'layout', cur: null, crop: false, pipe: false, past: [], prints: [], made: 0, art: new Map(), asked: new Set(), failed: new Set(), cards: [], said: '', kind: 'png', ...from };
  KO.plan = { ...Object.fromEntries(Object.entries(PLAN_SLIDES).map(([k, v]) => [k, v[1]])), ...PLAN_START[KO.layout], ...from.plan };
  delete KO.plan.layout;
  if (KO.ground.kind === 'color') KO.tint = '#' + KO.ground.rgb.map(v => v.toString(16).padStart(2, '0')).join('');
  if (KO.ground.kind === 'card') KO.worn = KO.ground.old;
}
function startCollage(said = '') {
  KO.said = said;
  const mine = KO, room = $('collage');
  room.innerHTML = `<div class="kLeft"><div class="kArea"><div class="kPage"><div class="kSheet"><div class="kGround"></div><div class="kPrints"></div></div><div class="kGrip" hidden>${['0 0', '1 0', '0 1', '1 1'].map(g => `<i data-corner="${g}"></i>`).join('')}<b title="Przeciągnij, żeby obrócić">${icon('turn2')}</b></div></div></div>
    <div class="kStrip panel"><div class="kTiles"></div><div class="kTabs" role="group" aria-label="Co zmieniasz">${Object.entries(COLLAGE_TABS).map(([k, [t, i]]) => `<button data-k="tab:${k}">${icon(i)}<span>${t}</span></button>`).join('')}</div></div></div>
    <aside class="panel"><div class="kTop"></div><div class="kPanel"></div><div class="last"><div class="twin"><button class="soft" data-k="cancel" title="Zamknij bez zapisu (Esc)">Anuluj</button><button class="main" data-k="save">Zapisz kolaż…</button></div></div></aside><input class="kTint" type="color" hidden><input class="kCard" type="file" accept="image/*" hidden>`;
  room.hidden = false; lib.inert = true;
  KO.start = snapshot();
  KO.watch = new ResizeObserver(() => { if (KO === mine) drawPage(); });
  KO.watch.observe(room.querySelector('.kArea'));
  drawCollage();
  room.focus();
  invoke('card_list').then(all => { if (KO === mine) { KO.cards = all; drawStrip(); } }).catch(e => report('kartki: ' + e));
}
const kol = q => $('collage').querySelector(q);
async function leaveCollage(force = false) {
  if (!KO) return;
  if (!force && KO.start !== snapshot() && !await ask({ title: 'Zamknąć kolaż bez zapisu?', yes: 'Zamknij', text: ['Układ przepadnie. Zdjęcia zostaną bez zmian.'] })) return;
  if (!KO) return;
  KO.watch.disconnect();
  for (const a of KO.art.values()) URL.revokeObjectURL(a.src);
  KO = null;
  lib.inert = false;
  $('collage').hidden = true;
  $('collage').replaceChildren();
  invoke('collage_close').catch(e => report('kolaż: ' + e));
  renderLib();
}

/* Cofanie */
const snapshot = () => JSON.stringify({ prints: KO.prints.map(({ p, ...q }) => ({ ...q, id: p.id })), ratio: KO.ratio, shade: KO.shade, seed: KO.seed, layout: KO.layout, plan: KO.plan, ground: KO.ground, tint: KO.tint, worn: KO.worn });
/** Przed zmianą. Jedno przeciągnięcie albo ruch suwaka to jeden krok. */
function keepStep(tag = '') {
  if (tag && tag === KO.tag) return;
  KO.tag = tag;
  KO.past.push([snapshot(), new Map(KO.prints.map(q => [q.p.id, q.p]))]);
  if (KO.past.length > 100) KO.past.shift();
}
function undoCollage() {
  const step = KO.past.pop(); if (!step) return;
  const { prints, ...rest } = JSON.parse(step[0]);
  Object.assign(KO, rest, { tag: '', prints: prints.map(({ id, ...q }) => ({ ...q, p: step[1].get(id) })) });
  if (!KO.prints.some(q => q.key === KO.cur)) { KO.cur = null; KO.crop = false; }
  drawCollage();
}

/* Obrazy z programu */
/** To, z czego program rysuje odbitkę. */
const sheetJson = q => ({ frame: PRINTS[q.frame][2], seed: q.seed, slot: q.slot, x: q.x, y: q.y, size: hold(q.size, .02, 3), turn: q.turn, ratio: q.ratio, zoom: q.zoom, at: q.at });
const collageJson = () => ({ ratio: KO.ratio, ground: KO.ground, shade: KO.shade, seed: KO.seed, plan: { layout: KO.layout, ...KO.plan }, prints: KO.prints.map(sheetJson) });
let artRuns = 0;
/** @type {(() => Promise<void>)[]} */
const artQueue = [];
function runArt() {
  while (artRuns < 4 && artQueue.length) { artRuns++; artQueue.shift()().finally(() => { artRuns--; runArt(); }); }
}
/** Obraz z pamięci albo z programu. Póki go nie ma, `null`; gdy przyjdzie, `then` rysuje od nowa. `still` mówi, czy nadal jest potrzebny. */
function artOf(key, call, args, then, still = () => true) {
  const mine = KO, hit = KO.art.get(key);
  if (hit) return hit;
  if (KO.asked.has(key) || KO.failed.has(key)) return null;
  KO.asked.add(key);
  artQueue.push(async () => {
    try {
      if (KO !== mine || !still()) return;
      const src = URL.createObjectURL(new Blob([await invoke(call, args)])), img = new Image();
      img.src = src;
      await img.decode();
      if (KO !== mine) return URL.revokeObjectURL(src);
      KO.art.set(key, { src, w: img.naturalWidth, h: img.naturalHeight, img });
      trimArt();
      then();
    } catch (e) { mine.failed.add(key); if (KO === mine) { KO.said = String(e?.message ?? e); report('kolaż: ' + KO.said); drawKolPanel(); } } finally { mine.asked.delete(key); }
  });
  runArt();
  return null;
}
/** Najstarsze obrazy, których nic już nie pokazuje, zwalniają pamięć. */
function trimArt() {
  if (KO.art.size < 160) return;
  const used = new Set([...$('collage').querySelectorAll('img')].map(i => i.src));
  for (const [k, a] of KO.art) if (KO.art.size > 110 && !used.has(a.src)) { URL.revokeObjectURL(a.src); KO.art.delete(k); }
}
function sheetArt(q, px) {
  const long = hold(Math.ceil(px * devicePixelRatio / 160) * 160, 160, 2400);
  const key = JSON.stringify([q.p.id, q.p.look, q.frame, q.ratio, q.zoom, q.at, q.seed, long]);
  return artOf('s' + key, 'collage_sheet', { id: q.p.id, print: sheetJson(q), long }, drawPage, () => KO.prints.some(x => x.p.id === q.p.id && JSON.stringify([x.frame, x.ratio, x.zoom, x.at]) === JSON.stringify([q.frame, q.ratio, q.zoom, q.at])));
}
function groundArt(ground, ratio, side, then) {
  return artOf('g' + JSON.stringify([ground, ratio, KO.seed, side]), 'collage_ground', { collage: { ...collageJson(), ground, ratio, prints: [] }, side }, then);
}

/* Kartka */
function drawPage() {
  const area = kol('.kArea'), w0 = area.clientWidth - 72, h0 = area.clientHeight - 72, w = Math.max(80, Math.min(w0, h0 * KO.ratio)), h = w / KO.ratio, unit = Math.min(w, h);
  KO.unit = unit; KO.w = w; KO.h = h;
  Object.assign(kol('.kPage').style, { width: w + 'px', height: h + 'px' });
  const ground = kol('.kGround'), g = KO.ground;
  ground.className = 'kGround' + (g.kind === 'clear' ? ' none' : '');
  ground.style.backgroundColor = g.kind === 'color' ? KO.tint : g.kind === 'card' ? '#d9d2c4' : '';
  const art = g.kind === 'card' ? groundArt(g, KO.ratio, hold(Math.ceil(Math.max(w, h) * devicePixelRatio / 400) * 400, 400, 2400), drawPage) : null;
  if (g.kind !== 'card') ground.style.backgroundImage = ''; else if (art) ground.style.backgroundImage = `url(${art.src})`;
  const box = kol('.kPrints'), old = new Map([...box.children].map(e => [+e.dataset.key, e]));
  KO.prints.forEach((q, i) => {
    let el = old.get(q.key);
    if (!el) { el = document.createElement('div'); el.className = 'kPrint'; el.dataset.key = q.key; el.innerHTML = '<img alt="" draggable="false">'; }
    old.delete(q.key);
    if (box.children[i] !== el) box.insertBefore(el, box.children[i] ?? null);
    const shape = shapeOf(q), long = q.size * unit, [pw, ph] = shape >= 1 ? [long, long / shape] : [long * shape, long], short = Math.min(pw, ph), img = el.firstChild, art = sheetArt(q, long);
    Object.assign(el.style, { width: pw + 'px', height: ph + 'px', left: q.x * w - pw / 2 + 'px', top: q.y * h - ph / 2 + 'px', filter: KO.shade ? SHADES.map(([x, y, soft, power]) => `drop-shadow(${(x * short).toFixed(2)}px ${(y * short).toFixed(2)}px ${(soft * short).toFixed(2)}px rgba(0,0,0,${(power * KO.shade).toFixed(3)}))`).join(' ') : '' });
    img.style.transform = q.turn ? `rotate(${q.turn}deg)` : '';
    if (art && img.src !== art.src) img.src = art.src;
    if (art && q.ratio == null && Math.abs(art.w / art.h / shape - 1) > .03 && !q.p.true) { const p = { ...q.p, true: true, ratio: ratioFrom(art.w / art.h, PRINTS[q.frame][2]) }; for (const x of KO.prints) if (x.p.id === p.id) x.p = p; arrangePrints(); return drawPage(); }
    // zanim program narysuje odbitkę, widać miniaturę
    if (!art && !img.src) { img.src = pic(q.p); img.className = 'raw'; } else if (art) img.className = '';
    img.alt = q.p.name;
  });
  for (const el of old.values()) el.remove();
  const q = curPrint(), grip = kol('.kGrip');
  grip.hidden = !q;
  if (q) {
    const shape = shapeOf(q), long = q.size * unit, [pw, ph] = shape >= 1 ? [long, long / shape] : [long * shape, long];
    Object.assign(grip.style, { width: pw + 'px', height: ph + 'px', left: q.x * w - pw / 2 + 'px', top: q.y * h - ph / 2 + 'px', transform: `rotate(${q.turn}deg)` });
  }
  kol('.kArea').classList.toggle('crop', KO.crop); kol('.kArea').classList.toggle('pipe', KO.pipe);
}
const curPrint = () => KO.prints.find(q => q.key === KO.cur) ?? null;

/* Pasek na dole */
const tileOf = (k, name, on, shot, more = '') => `<button class="kTile" data-k="${k}" aria-pressed="${on}"${more}><span class="shot">${shot}</span><span class="name">${esc(name)}</span></button>`;
/** Mały obrazek układu z tylu białych odbitek, ile jest zdjęć. */
function layoutIcon(kind) {
  const n = hold(KO.prints.length, 2, 7), all = spreadOut(kind, Array(n).fill(kind === 'grid' || kind === 'row' ? 1.15 : 1), 1.75, { ...PLAN_START[kind] }, 4);
  return `<svg class="mini" viewBox="0 0 175 100">${all.map(s => { const long = s.size * 100, w = long, h = kind === 'grid' || kind === 'row' ? long / 1.15 : long; return `<rect x="${(-w / 2).toFixed(1)}" y="${(-h / 2).toFixed(1)}" width="${w.toFixed(1)}" height="${h.toFixed(1)}" transform="translate(${(s.x * 175).toFixed(1)} ${(s.y * 100).toFixed(1)}) rotate(${s.turn})"/>`; }).join('')}</svg>`;
}
const groundKey = g => g.kind === 'card' ? g.card === 'own' ? 'own:' + g.own : g.card : g.kind;
function drawStrip() {
  const box = kol('.kTiles'), at = groundKey(KO.ground), card = (k, name, ground) => { const a = groundArt(ground, 1.1, 240, () => { if (KO.tab === 'ground') drawStrip(); }); return tileOf('ground:' + k, name, at === k, a ? `<img alt="" src="${a.src}">` : ''); };
  put(box, KO.tab === 'photos' ? slots().map(q => tileOf('print:' + q.key, q.p.name, q.key === KO.cur, `<img alt="" src="${pic(q.p)}">`)).join('') + tileOf('add', 'Dodaj', false, icon('plus'), ' title="Dołóż zdjęcia do kolażu"')
    : KO.tab === 'layout' ? Object.entries(LAYOUTS).map(([k, [t]]) => tileOf('layout:' + k, t, KO.layout === k, layoutIcon(k))).join('')
    : KO.tab === 'frames' ? Object.entries(PRINTS).map(([k, [t]]) => tileOf('frames:' + k, t, KO.prints.every(q => q.frame === k), `<i class="fr ${k}"><img alt="" src="${pic(slots()[0].p)}"></i>`)).join('')
    : tileOf('ground:clear', 'Bez tła', at === 'clear', '<i class="checker"></i>') + tileOf('ground:color', 'Kolor', at === 'color', `<i style="background:${KO.tint}"></i>`)
      + Object.entries(CARDS).map(([k, [t]]) => card(k, t, { kind: 'card', card: k, own: 0, old: false })).join('') + KO.cards.map(c => card('own:' + c.id, c.name, { kind: 'card', card: 'own', own: c.id, old: false })).join('') + tileOf('newcard', 'Moja kartka', false, icon('plus'), ' title="Dodaj swój obrazek jako tło, na przykład zdjęcie papieru albo stołu"'));
  for (const b of kol('.kTabs').children) b.setAttribute('aria-pressed', b.dataset.k === 'tab:' + KO.tab);
}

/* Panel z prawej */
const kSlide = (k, name, a = 0, b = 1, step = .01) => `<div class="slide" title="Dwa kliknięcia wracają do początku."><label for="k-${k}"><span>${name}</span><b id="k-${k}-text"></b></label><input id="k-${k}"${a < 0 ? '' : ' class="zero"'} type="range" min="${a}" max="${b}" step="${step}"></div>`;
const kSeg = (k, names, label) => `<div class="seg" role="group" aria-label="${label}">${names.map(([v, t]) => `<button data-k="${k}:${v}">${t}</button>`).join('')}</div>`;
const shapeSeg = () => `<div class="kField"><h3>Kształt kolażu</h3>${kSeg('shape', Object.keys(COLLAGE_SHAPES).map(k => [k, k]), 'Kształt kolażu')}</div>`;
const planSlides = () => LAYOUTS[KO.layout][2].map(k => kSlide(k, PLAN_SLIDES[k][0])).join('');
/** Suwaki: jak odczytać, jak ustawić, jak pokazać i dokąd wracają. */
const K_SLIDES = {
  shade: { get: () => KO.shade, set: v => { KO.shade = v; }, back: () => .4 },
  ...Object.fromEntries(Object.keys(PLAN_SLIDES).map(k => [k, { get: () => KO.plan[k], set: v => { KO.plan[k] = v; arrangePrints(); }, back: () => PLAN_START[KO.layout][k] ?? PLAN_SLIDES[k][1] }])),
  own: { get: () => curPrint().size, set: v => { const q = curPrint(); q.size = v; rememberHand(q); }, back: () => { const q = curPrint(); return planned()[slots().indexOf(q)].size; } },
  spin: { get: () => curPrint().turn, set: v => { const q = curPrint(); q.turn = v; rememberHand(q); }, back: () => 0, text: v => `${sign(v)}${String(Math.abs(v)).replace('.', ',')}°` },
  zoom: { get: () => curPrint().zoom, set: v => { curPrint().zoom = v; }, back: () => 1, text: v => `${decimal(v)}×` },
};
function drawKolPanel() {
  const q = curPrint(), g = KO.ground, name = t => `<div><h3 class="big">${t[0]}</h3><p class="dim">${t[1]}</p></div>`;
  put(kol('.kTop'), `${q ? `<button class="soft" data-k="${KO.crop ? 'cropend' : 'whole'}">${icon('chevron')}${KO.crop ? 'Gotowe' : 'Cały kolaż'}</button>` : '<h2>Kolaż</h2>'}<button class="undo" data-k="undo" aria-label="Cofnij" title="Cofnij (Ctrl+Z)">${icon('undo')}</button>`);
  kol('[data-k=undo]').disabled = !KO.past.length;
  const said = KO.said ? `<p class="note" role="status">${esc(KO.said)}</p>` : '';
  let html;
  if (q && KO.crop) html = `<div><h3 class="big">Kadr zdjęcia</h3><p class="dim">Przeciągnij zdjęcie w ramce, żeby pokazać inną jego część.</p></div>${kSlide('zoom', 'Zbliżenie', 1, 4, .05)}<div class="kField"><h3>Kształt zdjęcia</h3>${kSeg('ratio', Object.keys(PHOTO_SHAPES).map(k => [k, k]), 'Kształt zdjęcia')}</div>`;
  else if (q) html = `<div><h3 class="big" title="${esc(q.p.name)}">${esc(q.p.name)}</h3><p class="dim">Przeciągnij zdjęcie, a rogiem zmień wielkość.</p></div>${kSlide('own', 'Wielkość', .06, 1.4)}${kSlide('spin', 'Obrót', -180, 180, .5)}
    <div class="twin"><button class="soft" data-k="top">${icon('up')}Na wierzch</button><button class="soft" data-k="low">${icon('under')}Pod spód</button></div><hr>
    <div class="kField"><h3>Odbitka</h3><div class="twin">${Object.entries(PRINTS).map(([k, [t]]) => `<button class="soft pickd" data-k="frame:${k}">${t}</button>`).join('')}</div></div><button class="soft" data-k="crop">${icon('crop')}Zmień kadr</button><hr>
    <div class="twin"><button class="soft" data-k="other">Inne zdjęcie</button><button class="soft bad" data-k="off"${KO.prints.length < 2 ? ' disabled title="Na kartce musi zostać choć jedno zdjęcie"' : ' title="Zdejmij z kartki (Delete)"'}>${icon('bin')}Zdejmij</button></div>`;
  else if (KO.tab === 'photos') html = `${name(['Zdjęcia', `Na kartce: ${photosWord(KO.prints.length)}. Kliknij jedno z nich, żeby je przesunąć, obrócić albo zmienić.`])}<button class="soft" data-k="add">${icon('plus')}Dodaj zdjęcia</button>`;
  else if (KO.tab === 'frames') { const all = Object.keys(PRINTS).find(k => KO.prints.every(q => q.frame === k)); html = `${name(all ? PRINTS[all] : ['Różne odbitki', 'Wybór na pasku zmieni wszystkie zdjęcia naraz.'])}<div class="kField"><h3>Kształt zdjęć</h3>${kSeg('ratios', Object.keys(PHOTO_SHAPES).map(k => [k, k]), 'Kształt zdjęć')}</div>${kSlide('shade', 'Cień')}<p class="dim">Pojedyncze zdjęcie zmienisz po kliknięciu go na kartce.</p>`; }
  else if (KO.tab === 'layout') html = `${name(LAYOUTS[KO.layout])}${shapeSeg()}${planSlides()}${kSlide('shade', 'Cień')}<button class="soft" data-k="again">${icon('again')}Rozłóż inaczej</button><p class="dim">Kliknij zdjęcie na kartce, żeby je przesunąć, obrócić albo zmienić.</p>`;
  else if (g.kind === 'clear') html = `${name(['Bez tła, przezroczyste', 'Zostają same zdjęcia z cieniem. Szachownica pokazuje, gdzie nic nie ma, i nie trafi do pliku.'])}<hr><div class="kField"><h3>Brzegi pliku</h3>${kSeg('trim', [['1', 'Przytnij do zdjęć'], ['', 'Cały kształt']], 'Brzegi pliku')}</div>${kSlide('shade', 'Cień')}<hr><div class="kField"><h3>Plik</h3>${kSeg('kind', [['png', 'PNG'], ['webp', 'WebP']], 'Plik')}</div><p class="dim">JPG nie ma przezroczystości, dlatego taki kolaż zapisz jako PNG albo WebP, na pulpicie lub w innym miejscu. W sesji tło będzie białe.</p>`;
  else if (g.kind === 'color') html = `${name(['Kolor tła', 'Jednolity kolor zamiast kartki. Cień zdjęć zostaje.'])}<div class="swatches" role="group" aria-label="Kolor tła">${SWATCHES.map(c => `<button data-k="tint:${c}" style="background:${c}" aria-label="Kolor ${c}"></button>`).join('')}</div><div class="twin"><button class="soft pickd" data-k="pipe">${icon('drop3')}Ze zdjęcia</button><button class="soft" data-k="mix">${icon('color')}Inny kolor</button></div><p class="dim">„Ze zdjęcia” pobiera kolor z miejsca, które klikniesz na kolażu.</p><hr>${shapeSeg()}${kSlide('shade', 'Cień')}`;
  else html = `${name([g.card === 'own' ? KO.cards.find(c => c.id === g.own)?.name ?? 'Moja kartka' : cardNames(g.card)[1], 'Te same kartki co w „Tle”, także Twoja własna.'].map(esc))}${shapeSeg()}<hr><div class="kField"><h3>Stan kartki</h3>${kSeg('worn', [['', 'Czysta'], ['1', 'Z wadami']], 'Stan kartki')}</div><hr>${LAYOUTS[KO.layout][2].filter(k => k !== 'size').map(k => kSlide(k, PLAN_SLIDES[k][0])).join('')}${kSlide('shade', 'Cień')}`;
  put(kol('.kPanel'), said + html);
  for (const i of kol('.kPanel').querySelectorAll('input[type=range]')) {
    const s = K_SLIDES[i.id.slice(2)], v = s.get();
    if (+i.value !== v) i.value = v;
    if (i.classList.contains('zero')) i.style.setProperty('--at', (v - i.min) / (i.max - i.min));
    $(i.id + '-text').textContent = s.text ? s.text(v) : Math.round(v * 100) + '%';
  }
  const same = (a, b) => a == null ? b == null : b != null && alike(a, b), press = (k, on) => { for (const b of kol('.kPanel').querySelectorAll(`[data-k^="${k}:"]`)) b.setAttribute('aria-pressed', on(b.dataset.k.slice(k.length + 1))); };
  press('shape', v => alike(COLLAGE_SHAPES[v], KO.ratio));
  press('frame', v => q?.frame === v);
  press('ratio', v => !!q && same(PHOTO_SHAPES[v], q.ratio));
  press('ratios', v => KO.prints.every(q => same(PHOTO_SHAPES[v], q.ratio)));
  press('trim', v => !!v === !!g.trim); press('kind', v => v === KO.kind); press('worn', v => !!v === !!g.old); press('tint', v => v === KO.tint);
  kol('[data-k=pipe]')?.setAttribute('aria-pressed', KO.pipe);
}
function drawCollage() { drawPage(); drawStrip(); drawKolPanel(); }

/* Zmiany */
function setGround(k) {
  KO.pipe = false;
  if (k === 'clear') KO.ground = { kind: 'clear', trim: KO.ground.trim ?? true };
  else if (k === 'color') KO.ground = { kind: 'color', rgb: [1, 3, 5].map(i => parseInt(KO.tint.slice(i, i + 2), 16)) };
  else KO.ground = { kind: 'card', card: k.startsWith('own:') ? 'own' : k, own: k.startsWith('own:') ? +k.slice(4) : 0, old: KO.worn };
}
/** Zmiana ramki. Natychmiastowa jest kwadratowa, a po jej zdjęciu wraca kształt zdjęcia. */
function setFrame(q, frame) {
  if (q.frame === frame) return;
  if (frame === 'instant') q.ratio = 1; else if (q.frame === 'instant' && q.ratio === 1) q.ratio = null;
  q.frame = frame;
}
function takeOff(key) {
  if (KO.prints.length < 2) return;
  keepStep();
  KO.prints = KO.prints.filter(q => q.key !== key);
  slots().forEach((q, i) => { q.slot = i; });
  KO.cur = null; KO.crop = false;
  arrangePrints();
}
/** Dokłada zdjęcia na koniec układu. */
function addPrints(list) {
  const room = MOST_PRINTS - KO.prints.length, frame = KO.prints.every(q => q.frame === KO.prints[0].frame) ? KO.prints[0].frame : 'instant';
  if (!list.length) return;
  keepStep();
  KO.prints.push(...list.slice(0, room).map((p, i) => newPrint(p, KO.prints.length + i, frame)));
  KO.said = list.length > room ? `Na jednej kartce mieści się najwyżej ${MOST_PRINTS} zdjęć.` : '';
  KO.tab = 'photos';
  arrangePrints(); drawCollage();
}
const K_ACTS = {
  tab: v => { KO.tab = v; KO.cur = null; KO.crop = KO.pipe = false; },
  print: v => { KO.cur = KO.cur === +v ? null : +v; KO.crop = false; },
  whole: () => { KO.cur = null; },
  cropend: () => { KO.crop = false; },
  crop: () => { KO.crop = true; },
  undo: undoCollage,
  cancel: () => { leaveCollage().catch(showError); return false; },
  save: () => { openKolSave(); return false; },
  add: () => { openKolPick({ s: KO.home, use: addPrints, go: n => `Dodaj ${photosWord(n)}`, title: 'Dodaj zdjęcia do kolażu' }); return false; },
  other: () => { const q = curPrint(); openKolPick({ s: q.p.s, one: true, title: 'Wybierz inne zdjęcie', use: ([p]) => { keepStep(); Object.assign(q, { p, zoom: 1, at: [.5, .5] }); drawCollage(); } }); return false; },
  off: () => takeOff(KO.cur),
  top: () => { const q = curPrint(); if (KO.prints.at(-1) === q) return; keepStep(); KO.prints = [...KO.prints.filter(x => x !== q), q]; },
  low: () => { const q = curPrint(); if (KO.prints[0] === q) return; keepStep(); KO.prints = [q, ...KO.prints.filter(x => x !== q)]; },
  frame: v => { keepStep(); setFrame(curPrint(), v); arrangePrints(); },
  frames: v => { keepStep(); KO.prints.forEach(q => setFrame(q, v)); arrangePrints(); },
  ratio: v => { keepStep(); Object.assign(curPrint(), { ratio: PHOTO_SHAPES[v] }); arrangePrints(); },
  ratios: v => { keepStep(); KO.prints.forEach(q => { q.ratio = PHOTO_SHAPES[v]; }); arrangePrints(); },
  layout: v => { keepStep(); KO.layout = v; Object.assign(KO.plan, PLAN_START[v]); KO.prints.forEach(q => { q.hand = freshHand(); }); if (v !== 'pile' && v !== 'scatter') KO.prints = slots(); arrangePrints(); },
  again: () => { keepStep(); KO.seed = 1 + Math.floor(Math.random() * 1e6); KO.prints.forEach(q => { q.hand = freshHand(); }); arrangePrints(); },
  shape: v => { keepStep(); KO.ratio = COLLAGE_SHAPES[v]; arrangePrints(); },
  ground: v => { if (groundKey(KO.ground) === v) return; keepStep(); setGround(v); },
  trim: v => { keepStep(); KO.ground = { kind: 'clear', trim: !!v }; },
  kind: v => { KO.kind = v; },
  worn: v => { keepStep(); KO.worn = !!v; KO.ground = { ...KO.ground, old: KO.worn }; },
  tint: v => { keepStep(); KO.tint = v; setGround('color'); },
  pipe: () => { KO.pipe = !KO.pipe; },
  mix: () => { const i = kol('.kTint'); i.value = KO.tint; i.click(); return false; },
  newcard: () => { kol('.kCard').click(); return false; },
};
$('collage').addEventListener('click', e => {
  const b = e.target.closest('[data-k]'); if (!b || !KO || b.disabled) return;
  const i = b.dataset.k.indexOf(':'), name = i < 0 ? b.dataset.k : b.dataset.k.slice(0, i);
  if (!['cancel', 'save', 'undo'].includes(name)) KO.said = '';
  KO.tag = '';
  if (K_ACTS[name](i < 0 ? '' : b.dataset.k.slice(i + 1)) !== false && KO) drawCollage();
});
$('collage').addEventListener('input', e => {
  if (!KO) return;
  if (e.target.type === 'range') { keepStep(e.target.id); K_SLIDES[e.target.id.slice(2)].set(+e.target.value); drawPage(); drawKolPanel(); }
  if (e.target.type === 'color') { keepStep('tint'); KO.tint = e.target.value; setGround('color'); drawCollage(); }
});
$('collage').addEventListener('change', e => {
  if (!KO) return;
  KO.tag = '';
  if (e.target.type === 'file') { const f = e.target.files[0]; e.target.value = ''; if (f) addOwnCard(f); }
});
$('collage').addEventListener('dblclick', e => {
  if (!KO || e.target.type !== 'range') return;
  const s = K_SLIDES[e.target.id.slice(2)];
  keepStep(); s.set(s.back()); drawPage(); drawKolPanel();
});
async function addOwnCard(file) {
  const mine = KO;
  try {
    const id = await busy('Dodaję tło', () => sendCard(file)), all = await invoke('card_list');
    if (KO !== mine) return;
    KO.cards = all; keepStep(); setGround('own:' + id);
  } catch (e) { report('tło: ' + e); if (KO === mine) KO.said = String(e?.message ?? e); }
  if (KO === mine) drawCollage();
}

/* Mysz na kartce */
/** Zdjęcie pod wskaźnikiem, od wierzchu, i miejsce w nim od 0 do 1. */
function printAt(e) {
  const r = kol('.kPage').getBoundingClientRect(), x = e.clientX - r.left, y = e.clientY - r.top;
  for (const q of [...KO.prints].reverse()) {
    const shape = shapeOf(q), long = q.size * KO.unit, [pw, ph] = shape >= 1 ? [long, long / shape] : [long * shape, long], a = q.turn * Math.PI / 180, dx = x - q.x * KO.w, dy = y - q.y * KO.h;
    const u = (dx * Math.cos(a) + dy * Math.sin(a)) / pw + .5, v = (dy * Math.cos(a) - dx * Math.sin(a)) / ph + .5;
    if (u >= 0 && u <= 1 && v >= 0 && v <= 1) return { q, u, v };
  }
  return null;
}
/** Kolor z obrazu w miejscu od 0 do 1. */
function colourAt(img, u, v) {
  const c = document.createElement('canvas'), g = c.getContext('2d');
  c.width = c.height = 1;
  g.drawImage(img, Math.min(img.naturalWidth - 1, Math.floor(u * img.naturalWidth)), Math.min(img.naturalHeight - 1, Math.floor(v * img.naturalHeight)), 1, 1, 0, 0, 1, 1);
  const d = g.getImageData(0, 0, 1, 1).data;
  return d[3] < 128 ? null : '#' + [...d].slice(0, 3).map(v => v.toString(16).padStart(2, '0')).join('');
}
function useKolPipe(e) {
  const at = printAt(e), img = at && kol(`[data-key="${at.q.key}"] img`);
  KO.pipe = false;
  const c = img?.naturalWidth && img.className !== 'raw' ? colourAt(img, at.u, at.v) : null;
  if (c) { keepStep(); KO.tint = c; setGround('color'); } else KO.said = 'Kliknij miejsce na jednym ze zdjęć.';
  drawCollage();
}
$('collage').addEventListener('pointerdown', e => {
  if (!KO || e.button || !e.target.closest('.kArea')) return;
  if (KO.pipe) return useKolPipe(e);
  const corner = e.target.closest('[data-corner]'), spin = e.target.closest('.kGrip b'), hit = printAt(e), area = kol('.kArea');
  let q = curPrint();
  if (!corner && !spin && (!KO.crop || hit?.q !== q)) {
    // zaznaczone zdjęcie da się chwycić także wtedy, gdy coś na nim leży
    KO.crop = false; q = hit?.q ?? null;
    if (KO.cur !== (q?.key ?? null)) { KO.cur = q?.key ?? null; if (q) KO.tab = 'photos'; drawCollage(); }
  }
  if (!q) return;
  const r = kol('.kPage').getBoundingClientRect(), cx = r.left + q.x * KO.w, cy = r.top + q.y * KO.h, from = { x: e.clientX, y: e.clientY, q: { ...q, at: [...q.at] }, far: Math.hypot(e.clientX - cx, e.clientY - cy), angle: Math.atan2(e.clientY - cy, e.clientX - cx) };
  let moved = false;
  area.setPointerCapture(e.pointerId);
  const move = m => {
    if (!KO || !moved && Math.hypot(m.clientX - from.x, m.clientY - from.y) < 3) return;
    if (!moved) { moved = true; keepStep(); area.classList.add('busy'); }
    const dx = m.clientX - from.x, dy = m.clientY - from.y;
    if (corner) q.size = hold(from.q.size * Math.hypot(m.clientX - cx, m.clientY - cy) / Math.max(8, from.far), .06, 2);
    else if (spin) { const d = round180(from.q.turn + (Math.atan2(m.clientY - cy, m.clientX - cx) - from.angle) * 180 / Math.PI); q.turn = m.shiftKey ? Math.round(d / 15) * 15 : Math.abs(d) < 1.2 ? 0 : d; }
    else if (KO.crop) panPrint(q, from.q, dx, dy);
    else { q.x = hold(from.q.x + dx / KO.w, -.1, 1.1); q.y = hold(from.q.y + dy / KO.h, -.1, 1.1); }
    drawPage(); drawKolPanel();
  };
  const end = () => {
    area.removeEventListener('pointermove', move); area.removeEventListener('pointerup', end); area.removeEventListener('pointercancel', end);
    area.classList.remove('busy');
    if (KO && moved && KO.prints.includes(q)) { if (!KO.crop) rememberHand(q); drawCollage(); }
  };
  area.addEventListener('pointermove', move); area.addEventListener('pointerup', end); area.addEventListener('pointercancel', end);
});
/** Przesuwa zdjęcie w ramce. Kadr nigdy nie wychodzi poza zdjęcie. */
function panPrint(q, old, dx, dy) {
  const full = q.p.ratio, r = q.ratio ?? full, [cw, ch] = full > r ? [r / full / q.zoom, 1 / q.zoom] : [1 / q.zoom, full / r / q.zoom], shape = shapeOf(q), long = q.size * KO.unit, [pw, ph] = shape >= 1 ? [long, long / shape] : [long * shape, long];
  const [a, b, c, d] = rimOf(PRINTS[q.frame][2]), s = Math.min(r, 1), iw = pw * r / (r + (a + c) * s), ih = ph / (1 + (b + d) * s), t = q.turn * Math.PI / 180, u = dx * Math.cos(t) + dy * Math.sin(t), v = dy * Math.cos(t) - dx * Math.sin(t);
  const put = (at, move, part) => Math.round(hold(hold(at, part / 2, 1 - part / 2) - move * part, part / 2, 1 - part / 2) * 1000) / 1000;
  q.at = [put(old.at[0], u / iw, cw), put(old.at[1], v / ih, ch)];
}
$('collage').addEventListener('wheel', e => {
  if (!KO) return;
  const tiles = e.target.closest('.kTiles');
  if (tiles && !e.deltaX && !e.shiftKey) { tiles.scrollLeft += e.deltaY; return e.preventDefault(); }
  if (!KO.crop || !e.target.closest('.kArea')) return;
  e.preventDefault();
  const q = curPrint(); keepStep('wheel'); q.zoom = hold(Math.round(q.zoom * (e.deltaY < 0 ? 1.08 : 1 / 1.08) * 100) / 100, 1, 4); drawPage(); drawKolPanel();
}, { passive: false });

/** Klawisze w kolażu. Zwraca prawdę, gdy kolaż jest otwarty, więc biblioteka ich nie dostaje. */
function collageKey(e) {
  if (!KO) return false;
  if (document.querySelector('dialog[open]')) return true;
  const k = e.key.toLowerCase();
  if (e.ctrlKey && k === 'z') { e.preventDefault(); undoCollage(); return true; }
  if (e.ctrlKey || e.altKey || e.metaKey || e.target.tagName === 'INPUT' && k !== 'escape') return true;
  const q = curPrint(), step = { arrowleft: [-1, 0], arrowright: [1, 0], arrowup: [0, -1], arrowdown: [0, 1] }[k];
  if (k === 'escape') { e.preventDefault(); if (e.repeat) return true; if (KO.pipe) KO.pipe = false; else if (KO.crop) KO.crop = false; else if (q) KO.cur = null; else { leaveCollage().catch(showError); return true; } drawCollage(); }
  else if (q && k === 'delete') { takeOff(q.key); drawCollage(); }
  else if (q && step && !KO.crop) { e.preventDefault(); keepStep('keys'); const d = e.shiftKey ? .03 : .004; q.x = hold(q.x + step[0] * d / KO.w * KO.unit, -.1, 1.1); q.y = hold(q.y + step[1] * d / KO.h * KO.unit, -.1, 1.1); rememberHand(q); drawPage(); }
  return true;
}
