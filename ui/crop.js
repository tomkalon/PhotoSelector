'use strict';
/**
 * Kadrowanie JPG. Zdjęcie jest obrócone wokół środka, a prostokąt zawsze stoi prosto.
 * Położenia są w pikselach oryginału względem środka zdjęcia, oś y w dół.
 */
const RATIOS = [['', 'Oryginał'], ['1', '1:1'], ['1.25', '5:4'], ['1.5', '3:2'], [String(16 / 9), '16:9'], ['free', 'Dowolne']];
const LIMIT = 15;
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
function set(r, touched = true) { C.r = r; C.touched = touched; base(); draw(); }
function rotate(a) {
  a = Math.round(Math.max(-LIMIT, Math.min(LIMIT, a)) * 10) / 10;
  const [x, y] = spin(a, C.base.x, C.base.y);
  C.r = settle({ a, x, y, w: C.base.w, h: C.base.h });
  C.touched = true; C.said = '';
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
  // ten sam obraz, przycięty już tak jak plik, który powstanie
  const out = $('cropResult'), room = out.parentNode, z = Math.min(room.clientWidth / r.w, room.clientHeight / r.h);
  Object.assign(out.style, { width: r.w * z + 'px', height: r.h * z + 'px' });
  Object.assign(out.firstElementChild.style, { width: W * z + 'px', height: H * z + 'px', left: (r.w / 2 - r.x) * z + 'px', top: (r.h / 2 - r.y) * z + 'px', transform: `translate(-50%,-50%) rotate(${r.a}deg)` });
  $('cropAngle').value = r.a;
  $('cropAngleText').textContent = signed(r.a);
  put($('cropRatios'), RATIOS.map(([v, t]) => `<button class="h" data-ratio="${v}" aria-pressed="${C.ratio === v}">${t}</button>`).join(''));
  $('cropSwap').disabled = C.ratio === 'free' || C.ratio === '1';
  put($('cropSwap'), icon('swap') + (C.tall ? 'Na poziomy' : 'Na pionowy'));
  $('cropSize').textContent = `${Math.round(r.w)} × ${Math.round(r.h)} px, ${Math.round(r.w * r.h / (W * H) * 100)}% zdjęcia`;
  $('cropSaid').textContent = C.said;
  $('cropSave').disabled = C.wait || whole();
}

/** Propozycja programu dla wybranych proporcji. */
async function auto() {
  const mine = C, seq = ++C.seq;
  C.said = 'Szukam najlepszego kadru…';
  draw();
  try {
    const r = await invoke('frame', { turn: S.turn, id: C.id, ratio: ratio(), pattern: S.pattern });
    if (C !== mine || seq !== C.seq) return;
    const { angle: a, x, y, w, h } = r.crop;
    set(settle({ a, x: x * C.W, y: y * C.H, w: w * C.W, h: h * C.H }), false);
    const cut = Math.round((1 - w * h) * 100);
    C.said = [a ? `Wyprostowano o ${decimal(Math.abs(a))}°.` : 'Nie widać wyraźnego przechyłu.', cut > 0 ? `Odcięto ${cut}% zdjęcia.` : 'Kadr jest dobry, program nic by w nim nie zmienił.',
      r.kept < r.faces && `W tych proporcjach mieści się ${r.kept} z ${r.faces} twarzy.`].filter(Boolean).join(' ');
  } catch (e) {
    if (C !== mine || seq !== C.seq) return;
    report('autokadr: ' + e);
    C.said = 'Nie udało się przygotować propozycji. Możesz skadrować ręcznie. ' + e;
  }
  draw();
}

function openCrop(id) {
  const x = S.shots[id], a = S.info[id], k = aspect(id);
  if (!x?.jpg) return;
  // bez oceny nie znamy rozmiaru w pikselach, ale proporcje wystarczą
  C = { id, W: a?.width ?? 6000 * Math.min(1, k), H: a?.height ?? 6000 / Math.max(1, 1 / k) / k, ratio: '', tall: k < 1, said: '', seq: 0, touched: false };
  C.r = largest(0); base();
  S.zoom = null;
  $('cropPhoto').src = $('cropResult').firstElementChild.src = url('view', id);
  $('cropName').textContent = x.name;
  const old = S.shots.filter(s => !s.raw && s.time === x.time && s.name.startsWith(x.name + '_kadr') && /^\d*$/.test(s.name.slice(x.name.length + 5))).length;
  $('cropNote').textContent = 'Kopia trafi do folderu ze zdjęciem, a oryginał zostanie bez zmian.' + (old ? ` Zapisane wcześniej: ${pl(old, 'kadr', 'kadry', 'kadrów')}.` : '');
  $('crop').hidden = false;
  $('crop').focus();
  auto();
}
function closeCrop() { C = null; $('crop').hidden = true; render(); }
async function saveCrop() {
  if (C.wait || whole()) return;
  const { r, W, H, id } = C, turn = S.turn;
  C.wait = true; draw();
  try {
    await busy('Zapisuję i oceniam kadr', async () => {
      const { rel, shot } = await invoke('save_crop', { turn, id, crop: { angle: r.a, x: r.x / W, y: r.y / H, w: r.w / W, h: r.h / H } });
      S.shots.push(shot);
      // pokazujemy kadr z oceną, a w porównaniu obok niego oryginał
      S.cur = shot.id; S.other = id;
      topVersion(shot.id);
      S.note = `Zapisano kadr obok oryginału: ${rel}`;
      await refresh();
    });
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
  if ('ratio' in b.dataset) { C.ratio = b.dataset.ratio; C.said = ''; shape(); }
  else if (b.id === 'cropSwap') { C.tall = !C.tall; shape(); }
  else if (b.id === 'cropAuto') auto();
  else if (b.id === 'cropWhole') { C.seq++; C.ratio = ''; C.tall = C.W < C.H; C.said = ''; set(largest(0), false); }
  else if (b.id === 'cropSave') saveCrop();
  else if (b.id === 'cropCancel') closeCrop();
});
$('cropAngle').addEventListener('input', e => { C.seq++; rotate(+e.target.value); });
$('cropAngle').addEventListener('dblclick', () => { C.seq++; rotate(0); });
document.addEventListener('keydown', e => {
  if (!C || C.wait || e.ctrlKey || e.altKey || e.metaKey) return;
  const k = e.key.toLowerCase(), act = { escape: closeCrop, enter: saveCrop, a: auto, arrowleft: () => rotate(C.r.a - .1), arrowright: () => rotate(C.r.a + .1) }[k];
  // przycisk i suwak same obsługują swoje klawisze
  if (!act || k === 'enter' && e.target.closest('button') || k.startsWith('arrow') && e.target.id === 'cropAngle') return;
  if (k !== 'escape') C.seq++;
  e.preventDefault(); act();
});
window.addEventListener('resize', () => { if (C) draw(); });
