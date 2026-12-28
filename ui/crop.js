'use strict';
/**
 * Kadrowanie JPG. Zdjęcie jest obrócone wokół środka, a prostokąt zawsze stoi prosto.
 * Położenia są w pikselach oryginału względem środka zdjęcia, oś y w dół.
 */
const RATIOS = [['', 'Oryginał'], ['1', '1:1'], ['1.25', '5:4'], ['1.5', '3:2'], [String(16 / 9), '16:9'], ['free', 'Dowolne']];
const LIMIT = 15;
/** Nazwa, linie na ramce i opis propozycji; `at` to miejsce tematu, a `n` liczba twarzy. */
const IDEAS = {
  level: ['Wyprostowane', 'thirds', () => 'Bez zmiany kompozycji.'],
  thirds: ['Trójpodział', 'thirds', (at, n) => `${topic(n)} na ${cross(at, 1 / 3)} trójpodziału.`],
  golden: ['Złoty podział', 'golden', (at, n) => `${topic(n)} na ${cross(at, .382)} złotego podziału, bliżej środka niż w trójpodziale.`],
  center: ['Centralna', 'center', (at, n) => `${topic(n)} na środku kadru.`],
  close: ['Bliżej', 'thirds', (at, n) => `Mniej tła, a ${n > 1 ? 'twarze są większe' : 'twarz jest większa'}.`],
  tall: ['Pion 4:5', 'thirds', () => 'Pionowy kadr, dobry na telefon i Instagram.'],
  wide: ['Szeroki 16:9', 'thirds', () => 'Szeroki kadr, dobry na telewizor i monitor.'],
  keep: ['Bez zmian', 'thirds', () => C.best === 'keep' ? 'Ten kadr jest już dobry, program nic by w nim nie zmienił.' : 'Całe zdjęcie, tak jak wyszło z aparatu.'],
};
const topic = n => n > 1 ? 'Grupa jest' : n ? 'Twarz jest' : 'Najwięcej szczegółów jest';
const cross = ([, y], line) => Math.min(Math.abs(y - line), Math.abs(y - 1 + line)) < .02 ? 'przecięciu linii' : 'linii';
let C = null;

const spin = (a, x, y) => { const r = a * Math.PI / 180, s = Math.sin(r), c = Math.cos(r); return [c * x - s * y, s * x + c * y]; };
/** Połowa miejsca, jakie prostokąt zajmuje na nieobróconym zdjęciu. */
const extent = (a, w, h) => { const r = a * Math.PI / 180, s = Math.abs(Math.sin(r)), c = Math.abs(Math.cos(r)); return [(w * c + h * s) / 2, (w * s + h * c) / 2]; };
function inside(r) {
  const [px, py] = spin(-r.a, r.x, r.y), [ex, ey] = extent(r.a, r.w, r.h);
  return Math.abs(px) + ex <= C.W / 2 + .01 && Math.abs(py) + ey <= C.H / 2 + .01;
}
/** Najbliższy poprawny prostokąt: w razie potrzeby mniejszy, potem przesunięty. */
function settle(r) {
  let [ex, ey] = extent(r.a, r.w, r.h);
  const k = Math.min(1, C.W / 2 / ex, C.H / 2 / ey), hold = (v, max) => Math.max(-max, Math.min(max, v));
  ex *= k; ey *= k;
  const [px, py] = spin(-r.a, r.x, r.y), [x, y] = spin(r.a, hold(px, C.W / 2 - ex), hold(py, C.H / 2 - ey));
  return { a: r.a, x, y, w: r.w * k, h: r.h * k };
}
/** Proporcje kadru; `null`, gdy dowolne. */
function ratio() {
  if (C.ratio === 'free') return null;
  const v = C.ratio === '' ? Math.max(C.W / C.H, C.H / C.W) : +C.ratio;
  return C.tall ? 1 / v : v;
}
/** Największy kadr na środku zdjęcia. */
function largest(a, k = ratio() ?? C.W / C.H) {
  const [ex, ey] = extent(a, k, 1), h = Math.min(C.W / 2 / ex, C.H / 2 / ey);
  return { a, x: 0, y: 0, w: h * k, h };
}
/** Stan, od którego liczymy obrót suwakiem, żeby kadr po powrocie do zera wrócił do swojego rozmiaru. */
function base() {
  const r = C.r, m = largest(r.a), [x, y] = spin(-r.a, r.x, r.y), whole = ratio() && r.w > m.w * .985;
  C.base = whole ? largest(0) : { x, y, w: r.w, h: r.h };
}
function set(r, touched = true) { C.r = r; C.touched = touched; if (touched) C.pick = ''; base(); draw(); }
function rotate(a) {
  a = Math.round(Math.max(-LIMIT, Math.min(LIMIT, a)) * 10) / 10;
  const [x, y] = spin(a, C.base.x, C.base.y);
  C.r = settle({ a, x, y, w: C.base.w, h: C.base.h });
  C.touched = true; C.said = C.pick = '';
  draw();
}

const signed = v => (v > 0 ? '+' : v < 0 ? '−' : '') + decimal(Math.abs(v)) + '°';
const whole = () => !C.r.a && C.r.w > C.W * .998 && C.r.h > C.H * .998;
function draw() {
  const { r, W, H } = C, st = $('cropStage'), box = extent(r.a, W, H);
  const k = C.k = Math.min(st.clientWidth / 2 / box[0], st.clientHeight / 2 / box[1]);
  const img = $('cropPhoto');
  Object.assign(img.style, { width: W * k + 'px', height: H * k + 'px', transform: `translate(-50%,-50%) rotate(${r.a}deg)` });
  const f = $('cropFrame');
  Object.assign(f.style, { width: r.w * k + 'px', height: r.h * k + 'px', transform: `translate(-50%,-50%) translate(${r.x * k}px,${r.y * k}px)` });
  f.classList.toggle('free', C.ratio === 'free');
  f.dataset.rule = C.pick ? IDEAS[C.pick][1] : 'thirds';
  // ten sam obraz, przycięty już tak jak plik, który powstanie
  const out = $('cropResult'), room = out.parentNode, z = Math.min(room.clientWidth / r.w, room.clientHeight / r.h);
  Object.assign(out.style, { width: r.w * z + 'px', height: r.h * z + 'px' });
  Object.assign(out.firstElementChild.style, { width: W * z + 'px', height: H * z + 'px', left: (r.w / 2 - r.x) * z + 'px', top: (r.h / 2 - r.y) * z + 'px', transform: `translate(-50%,-50%) rotate(${r.a}deg)` });
  $('cropAngle').value = r.a;
  $('cropAngleText').textContent = signed(r.a);
  put($('cropRatios'), RATIOS.map(([v, t]) => `<button class="h" data-ratio="${v}" aria-pressed="${C.ratio === v}">${C.tall ? t.split(':').reverse().join(':') : t}</button>`).join(''));
  $('cropSwap').disabled = C.ratio === 'free' || C.ratio === '1';
  put($('cropSwap'), icon('swap') + (C.tall ? 'Na poziomy' : 'Na pionowy'));
  $('cropSize').textContent = `${Math.round(r.w)} × ${Math.round(r.h)} px, ${Math.round(r.w * r.h / (W * H) * 100)}% zdjęcia${C.base0?.effects?.back ? ', bez tła' : C.base0?.effects?.page ? ', bez papieru' : framed(C.base0?.effects) ? ', bez ramki' : ''}`;
  $('cropPick').textContent = C.pick ? IDEAS[C.pick][0] : C.touched ? 'Twój kadr' : C.ideas ? 'Dobrany kadr' : 'Propozycje';
  $('cropBest').hidden = !C.pick || C.pick !== C.best;
  $('cropSaid').textContent = C.said;
  const old = hasCrop(C.base0);
  $('cropNote').textContent = whole() ? old ? 'Zdjęcie wróci do całego kadru.' : 'Zdjęcie się nie zmieni.' : C.note;
  $('cropSave').disabled = C.wait;
  $('cropCopy').disabled = C.wait || (C.recipe ? sameEdit(cropEdit(), C.recipe.edit) : whole());
  $('cropSave').textContent = whole() ? old ? 'Usuń kadr' : 'Zostaw, jak jest' : 'Zapisz ustawienia';
  $('cropSave').title = whole() ? 'Zamknij (Enter)' : 'Zapamiętaj kadr przy zdjęciu, bez zmiany pliku (Enter)';
  put($('cropIdeas'), strip());
  for (const b of $('cropIdeas').children) { b.setAttribute('aria-pressed', !!C.pick && b.dataset.idea === C.pick); b.disabled = !C.ideas; }
}
/** Pasek gotowych kadrów. Miniatury to to samo zdjęcie, obrócone i przycięte stylem. */
function strip() {
  const { W, H } = C, pc = v => (v * 100).toFixed(2) + '%';
  // zanim przyjdą propozycje, puste pola trzymają miejsce
  const list = C.ideas ?? Array.from({ length: 7 }, () => ({ r: { w: W, h: H } }));
  return list.map(({ kind, r }) => `<button${kind ? ` data-idea="${kind}" aria-label="${IDEAS[kind][0]}${kind === C.best ? ', polecany' : ''}"` : ' aria-hidden="true"'} style="--q:${(r.w / r.h).toFixed(4)}"><span class="shot${kind && kind === C.best ? ' best' : ''}">${kind ? `<img alt="" draggable="false" src="${url(S.work ? 'rtthumb' : 'tthumb', C.id)}" style="width:${pc(W / r.w)};height:${pc(H / r.h)};left:${pc(.5 - r.x / r.w)};top:${pc(.5 - r.y / r.h)};transform:translate(-50%,-50%) rotate(${r.a}deg)">` : ''}</span>${kind ? IDEAS[kind][0] : '&nbsp;'}</button>`).join('');
}
const placed = ({ angle: a, x, y, w, h }) => settle({ a, x: x * C.W, y: y * C.H, w: w * C.W, h: h * C.H });
const turned = a => a ? `Wyprostowano o ${decimal(Math.abs(a))}°.` : '';
/** Ustawia ramkę według propozycji z paska. */
function choose(kind) {
  const i = C.ideas?.find(i => i.kind === kind);
  if (!i) return;
  C.seq++;
  C.pick = kind;
  C.ratio = { tall: '1.25', wide: String(16 / 9) }[kind] ?? '';
  C.tall = kind === 'tall' || kind !== 'wide' && C.W < C.H;
  C.said = [IDEAS[kind][2](i.spot, C.faces), turned(i.r.a)].filter(Boolean).join(' ');
  set(i.r, false);
}
/** Kadry do wyboru, liczone raz po otwarciu okna. */
async function propose() {
  const mine = C, seq = ++C.seq;
  C.said = 'Szukam najlepszych kadrów…';
  draw();
  try {
    const r = await invoke('crop_ideas', { turn: S.turn, id: C.id, pattern: S.pattern, work: true });
    if (C !== mine) return;
    C.ideas = r.list.map(i => ({ ...i, r: placed(i.crop) }));
    C.best = r.best; C.faces = r.faces;
    // dobry kadr: „Bez zmian” na początek, reszta to tylko inne pomysły
    if (r.best === 'keep') C.ideas.sort((a, b) => +(b.kind === 'keep') - +(a.kind === 'keep'));
    // ręczna zmiana w trakcie szukania jest ważniejsza niż propozycja
    if (seq === C.seq) return choose(r.best);
  } catch (e) {
    if (C !== mine) return;
    report('propozycje kadru: ' + e);
    C.ideas = [{ kind: 'keep', spot: [.5, .5], r: largest(0, C.W / C.H) }];
    if (seq === C.seq) C.said = 'Nie udało się przygotować propozycji. Możesz skadrować ręcznie. ' + e;
  }
  draw();
}

/** Propozycja programu dla wybranych proporcji. */
async function auto() {
  const mine = C, seq = ++C.seq;
  C.pick = '';
  C.said = 'Szukam najlepszego kadru…';
  draw();
  try {
    const r = await invoke('frame', { turn: S.turn, id: C.id, ratio: ratio(), pattern: S.pattern });
    if (C !== mine || seq !== C.seq) return;
    set(placed(r.crop), false);
    C.said = ['Najlepszy kadr w tych proporcjach.', turned(r.crop.angle),
      r.kept < r.faces && `W tych proporcjach mieści się ${r.kept} z ${r.faces} twarzy.`].filter(Boolean).join(' ');
  } catch (e) {
    if (C !== mine || seq !== C.seq) return;
    report('autokadr: ' + e);
    C.said = 'Nie udało się przygotować propozycji. Możesz skadrować ręcznie. ' + e;
  }
  draw();
}

function openCrop(id) {
  if (!S.shots[id]?.jpg) return;
  if (!S.shots[id].recipe) return startCrop(id, null);
  recipeOf(id).then(r => { if (!L && !C && !M) startCrop(id, r); }).catch(showError);
}
function startCrop(id, r) {
  const x = S.shots[id], { base: base0, recipe } = startOf(id, r), a = sizeOf(id), k = fullAspect(id), old = base0?.crop;
  // bez oceny nie znamy rozmiaru w pikselach, ale proporcje wystarczą
  C = { id, base0, recipe, W: a?.width ?? 6000 * Math.min(1, k), H: a?.height ?? 6000 / Math.max(1, 1 / k) / k, ratio: '', tall: k < 1, said: '', seq: 0, touched: false, note: '', ideas: null, best: '', pick: '', faces: 0 };
  C.r = largest(0); base();
  S.zoom = null;
  $('cropPhoto').src = $('cropResult').firstElementChild.src = url(S.work ? 'rtview' : 'tview', id);
  $('cropName').textContent = x.name;
  const copies = S.shots.filter(s => !s.raw && s.time === x.time && s.name.startsWith(x.name + '_kadr') && /^\d*$/.test(s.name.slice(x.name.length + 5))).length;
  C.note = r && copyNote(r, recipe) || '„Zapisz ustawienia” zapamiętuje kadr przy zdjęciu i nie zmienia pliku.' + (copies ? ` Zapisane wcześniej: ${pl(copies, 'kadr', 'kadry', 'kadrów')}.` : '');
  $('crop').hidden = false;
  $('crop').focus();
  $('cropIdeas').scrollLeft = 0;
  propose();
  if (old) {
    // kadr wybrany wcześniej jest ważniejszy niż propozycja
    C.seq++;
    const w = old.w * C.W, h = old.h * C.H, q = Math.max(w / h, h / w), near = v => Math.abs(q / v - 1) < .01;
    C.tall = w < h;
    C.ratio = near(Math.max(C.W / C.H, C.H / C.W)) ? '' : RATIOS.find(([v]) => +v && near(+v))?.[0] ?? 'free';
    C.said = 'To kadr zapisany w ustawieniach zdjęcia.';
    set(placed(old));
  }
}
/** Poprawka z kadrem, który jest teraz w oknie. */
function cropEdit() {
  const { r, W, H } = C, was = C.base0?.crop, crop = whole() ? null : { angle: r.a, x: r.x / W, y: r.y / H, w: r.w / W, h: r.h / H };
  // nietknięty kadr zostaje co do ułamka taki sam
  const same = was && crop && Object.keys(crop).every(k => Math.abs(crop[k] - was[k]) < 1e-6);
  return { ...C.base0, crop: same ? was : crop, auto_crop: false };
}
function closeCrop() { C = S.work = null; $('crop').hidden = true; render(); }
/** `copy`: od razu zapisuje osobny plik, bez czekania na zatwierdzenie. */
async function saveCrop(copy = false) {
  if (C.wait) return;
  const { id, recipe } = C, full = whole(), edit = cropEdit();
  if (full && (copy && !recipe || !hasCrop(C.base0))) return closeCrop();
  C.wait = true; draw();
  try {
    if (copy) await saveOne(id, edit, false);
    else await applyEdits([[id, recipe && sameEdit(edit, recipe.edit) ? null : edit]], full ? `Zdjęcie ${S.shots[id].name} jest znów w całości.` : `Kadr jest zapisany w ustawieniach zdjęcia ${S.shots[id].name}. Plik na dysku jest bez zmian.`);
    closeCrop();
  } catch (e) {
    report('zapis kadru: ' + e);
    C.wait = false; C.said = String(e); draw();
  }
}

/** Zmienia rozmiar tak daleko w stronę celu, jak pozwala brzeg zdjęcia. Przeciwny róg stoi w miejscu. */
function resize(from, sx, sy, w, h) {
  const at = t => { const nw = from.w + (w - from.w) * t, nh = from.h + (h - from.h) * t; return { a: from.a, w: nw, h: nh, x: from.x + sx * (nw - from.w) / 2, y: from.y + sy * (nh - from.h) / 2 }; };
  if (inside(at(1))) return at(1);
  let lo = 0, hi = 1;
  for (let i = 0; i < 20; i++) { const t = (lo + hi) / 2; if (inside(at(t))) lo = t; else hi = t; }
  return at(lo);
}
$('cropFrame').addEventListener('pointerdown', e => {
  if (e.button || !C || C.wait) return;
  e.preventDefault();
  C.seq++; // ręczna zmiana jest ważniejsza niż spóźniona propozycja
  const f = $('cropFrame'), [sx, sy] = (e.target.dataset.grip ?? '0 0').split(' ').map(Number), from = C.r, x0 = e.clientX, y0 = e.clientY, k = C.k;
  f.setPointerCapture(e.pointerId);
  const drag = e => {
    const dx = (e.clientX - x0) / k, dy = (e.clientY - y0) / k, q = ratio(), least = Math.min(C.W, C.H) * .08;
    let r;
    if (!sx && !sy) r = settle({ ...from, x: from.x + dx, y: from.y + dy });
    else {
      const w = Math.max(least, from.w + sx * dx), h = Math.max(least, from.h + sy * dy);
      if (q) { const n = Math.max(w, h * q, least * Math.max(1, q)); r = resize(from, sx, sy, n, n / q); }
      // boki osobno, żeby jeden mógł iść dalej, gdy drugi oparł się o brzeg
      else r = resize(resize(from, sx, 0, w, from.h), 0, sy, resize(from, sx, 0, w, from.h).w, h);
    }
    C.said = '';
    set(r);
  };
  const stop = () => { f.removeEventListener('pointermove', drag); f.removeEventListener('pointerup', stop); f.removeEventListener('pointercancel', stop); };
  f.addEventListener('pointermove', drag);
  f.addEventListener('pointerup', stop);
  f.addEventListener('pointercancel', stop);
});
/** Zmiana proporcji: ręczny kadr dopasowujemy w miejscu, a propozycję liczymy od nowa. */
function shape() {
  if (!C.touched) return auto();
  const q = ratio(), { r } = C;
  if (q) { const area = Math.sqrt(r.w * r.h); set(settle({ ...r, w: area * Math.sqrt(q), h: area / Math.sqrt(q) })); } else set(r);
}
$('crop').addEventListener('click', e => {
  e.stopPropagation(); // zdarzenia głównego okna nie dotyczą kadrowania
  const b = e.target.closest('button'); if (!b || !C || C.wait) return;
  if (e.detail) b.blur(); // żeby Enter zapisał kadr, a nie kliknął przycisk jeszcze raz
  if (b.dataset.idea) choose(b.dataset.idea);
  else if ('ratio' in b.dataset) { C.ratio = b.dataset.ratio; C.said = ''; shape(); }
  else if (b.id === 'cropSwap') { C.tall = !C.tall; shape(); }
  else if (b.id === 'cropSave') saveCrop();
  else if (b.id === 'cropCopy') saveCrop(true);
  else if (b.id === 'cropCancel') closeCrop();
});
$('cropAngle').addEventListener('input', e => { C.seq++; rotate(+e.target.value); });
$('cropAngle').addEventListener('dblclick', () => { C.seq++; rotate(0); });
document.addEventListener('keydown', e => {
  if (!C || C.wait || e.ctrlKey || e.altKey || e.metaKey) return;
  const k = e.key.toLowerCase(), act = { escape: closeCrop, enter: () => saveCrop(), a: () => choose(C.best), arrowleft: () => rotate(C.r.a - .1), arrowright: () => rotate(C.r.a + .1) }[k];
  // przycisk i suwak same obsługują swoje klawisze
  if (!act || k === 'enter' && e.target.closest('button') || k.startsWith('arrow') && e.target.id === 'cropAngle') return;
  if (k !== 'escape' && k !== 'a') C.seq++;
  e.preventDefault(); act();
});
window.addEventListener('resize', () => { if (C) draw(); });
