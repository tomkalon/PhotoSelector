'use strict';
/**
 * Powiększenie w Korekcie. Silnik liczy tylko widoczny wycinek pełnego zdjęcia, z korektą i efektami, więc widać
 * prawdziwe punkty pliku, a suwaki nadal nadążają. Pod wycinkiem leży rozciągnięty podgląd, żeby przesuwanie nie czekało.
 */
/** Klik powiększa do pierwszego, kółko myszy przechodzi po kolei. */
const ZOOMS = [1, 2, 4];
/** Pierwszy stopień, przy którym zdjęcie naprawdę rośnie: małe w 100% bywa mniejsze niż dopasowane do okna. */
const firstZoom = (points, seen) => ZOOMS.find(k => points * k / devicePixelRatio > seen * 1.1) ?? ZOOMS[ZOOMS.length - 1];
/** Z Ctrl o stopień bliżej, a z najbliższego już nigdzie. */
const closerZoom = k => ZOOMS.find(z => z > k) ?? k;
const farthest = k => k === ZOOMS[ZOOMS.length - 1];
/** Trzymany Ctrl zmienia kursor na lupkę z plusem. Po powrocie z innego okna stan klawisza poprawia pierwszy ruch myszy. */
const showCloser = on => { document.documentElement.classList.toggle('closer', on); };
addEventListener('keydown', e => { if (e.key === 'Control') showCloser(true); }, true);
addEventListener('keyup', e => { if (e.key === 'Control') showCloser(false); }, true);
addEventListener('pointermove', e => showCloser(e.ctrlKey), true);
addEventListener('blur', () => showCloser(false));

/** Rozmiar gotowego zdjęcia z ramką. Dokładny podaje silnik razem z wycinkiem, a do tego czasu wystarczy policzony. */
function bigSize() {
  const a = sizeOf(L.id), c = editOf(L.id)?.crop, img = $('lightPhoto');
  if (L.parts.edit) return L.parts.edit.all;
  if (!a) return [img.naturalWidth || 1, img.naturalHeight || 1];
  const w = a.width * (c?.w ?? 1), h = a.height * (c?.h ?? 1), [gx, gy] = frameGrow(w / h, looked().effects);
  return [w * gx, h * gy];
}
/** Ustawia zdjęcie i dokładny wycinek na ekranie. */
function drawZoom() {
  const z = L.zoom, area = $('lightArea'), img = $('lightPhoto'), exact = $('lightExact');
  area.classList.toggle('zoomed', !!z); area.classList.toggle('far', farthest(z?.k));
  for (const b of $('lightZoom').children) b.setAttribute('aria-pressed', +b.dataset.scale === (z?.k ?? 0));
  const part = z && (L.hold && L.parts.bare || L.parts.edit);
  exact.hidden = !part;
  if (!z) { img.style.cssText = ''; return; }
  const [W, H] = bigSize(), k = z.k / devicePixelRatio, w = W * k, h = H * k, bw = area.clientWidth, bh = area.clientHeight;
  // zdjęcie nie wyjeżdża poza okno, a mniejsze od okna zostaje na środku
  const keep = (c, size, box) => size <= box ? .5 : Math.min(1 - box / 2 / size, Math.max(box / 2 / size, c));
  z.x = keep(z.x, w, bw); z.y = keep(z.y, h, bh);
  const left = bw / 2 - z.x * w, top = bh / 2 - z.y * h, box = (x, y, w, h) => ({ left: x + 'px', top: y + 'px', width: w + 'px', height: h + 'px' });
  Object.assign(img.style, box(left, top, w, h));
  if (!part) return;
  if (exact.src !== part.src) exact.src = part.src;
  // RAW bywa większy niż JPG, z którym się go porównuje
  const [sx, sy] = [w / part.all[0], h / part.all[1]];
  Object.assign(exact.style, box(left + part.box[0] * sx, top + part.box[1] * sy, part.box[2] * sx, part.box[3] * sy));
}
/** Czy ten wycinek pokazuje już wszystko, co widać, z obecnymi ustawieniami. */
function covers(part, now) {
  if (!part || part.now !== now) return false;
  const z = L.zoom, [W, H] = part.all, d = devicePixelRatio / z.k, area = $('lightArea'), [x, y, w, h] = part.box;
  const fits = (from, long, all, c, box) => from <= Math.max(0, Math.floor(c * all - box / 2)) && from + long >= Math.min(all, Math.ceil(c * all + box / 2));
  return fits(x, w, W, z.x, area.clientWidth * d) && fits(y, h, H, z.y, area.clientHeight * d);
}
/** Dokładny wycinek z obecnymi ustawieniami. Naraz liczy się jeden, a po nim od razu ostatni potrzebny. */
async function viewPart() {
  const mine = L;
  if (!mine?.zoom) return;
  if (mine.cutting) { mine.cutAgain = true; return; }
  mine.cutting = true;
  do {
    mine.cutAgain = false;
    const z = mine.zoom, slot = mine.hold ? 'bare' : 'edit', quick = !!mine.quick && !mine.hold, { color, effects } = looked(), now = JSON.stringify([mine.v, color, effects, mine.raw]);
    mine.quick = false;
    if (covers(mine.parts[slot], now) && !mine.parts[slot].quick) break;
    const area = $('lightArea'), size = [area.clientWidth, area.clientHeight].map(v => Math.min(8192, Math.max(1, Math.ceil(v * devicePixelRatio / z.k * (quick ? 1 : 1.3)))));
    try {
      const b = await invoke('light_part', { turn: S.turn, id: mine.id, raw: mine.raw, light: { ...mine.v }, color, effects: effects ?? null, sign: signNow(), at: [z.x, z.y], size, bare: slot === 'bare', quick });
      const n = [...new Uint32Array(b, 0, 6)], src = URL.createObjectURL(new Blob([new Uint8Array(b, 24)], { type: 'image/jpeg' })), img = new Image();
      img.src = src; await img.decode().catch(() => {});
      if (L !== mine || !mine.zoom) { URL.revokeObjectURL(src); break; }
      const old = mine.parts[slot];
      mine.parts[slot] = { src, now, quick, box: n.slice(0, 4), all: n.slice(4) };
      drawZoom();
      if (old) URL.revokeObjectURL(old.src);
    } catch (e) {
      if (L !== mine) return;
      report('powiększenie: ' + e);
      if (!mine.cutAgain) { mine.said = 'Nie udało się powiększyć zdjęcia. ' + e; drawLight(); break; }
    }
  } while (mine.cutAgain && mine.zoom);
  mine.cutting = false;
  // za suwakiem nadąża sam widok, a po chwili dochodzi pełna jakość i zapas dookoła
  clearTimeout(mine.fine);
  if (mine.parts.edit?.quick) mine.fine = setTimeout(() => { if (L === mine) viewPart(); }, 200);
}
function dropParts() {
  for (const p of Object.values(L.parts)) URL.revokeObjectURL(p.src);
  L.parts = {};
  $('lightExact').removeAttribute('src');
}
/** Miejsce zdjęcia (0..1) pod podanym punktem okna. */
function spotAt(cx, cy) {
  const r = $('lightArea').getBoundingClientRect(), img = $('lightPhoto'), i = img.getBoundingClientRect();
  if (L.zoom) return [(cx - i.left) / i.width, (cy - i.top) / i.height, cx - r.left - r.width / 2, cy - r.top - r.height / 2];
  const q = img.naturalWidth / img.naturalHeight || 1, w = Math.min(i.width, i.height * q), h = w / q, clip = v => Math.max(0, Math.min(1, v));
  return [clip((cx - i.left - (i.width - w) / 2) / w), clip((cy - i.top - (i.height - h) / 2) / h), cx - r.left - r.width / 2, cy - r.top - r.height / 2];
}
/** `k`: 0 to całe zdjęcie. Miejsce pod kursorem zostaje pod kursorem. */
function zoomTo(k, cx, cy) {
  if (!k) { L.zoom = null; dropParts(); drawZoom(); drawPair(); return previewLight(); }
  if (L.zoom?.k === k) return;
  const r = $('lightArea').getBoundingClientRect(), [x, y, dx, dy] = spotAt(cx ?? r.left + r.width / 2, cy ?? r.top + r.height / 2), [W, H] = bigSize(), d = devicePixelRatio / k;
  L.zoom = { k, x: x - dx * d / W, y: y - dy * d / H };
  L.zoomed = true;
  drawZoom(); drawPair(); viewPart();
}
/** Klik i klawisz: powiększa, a powiększone wraca do całości. Z `closer` (Ctrl) idzie dalej. */
function zoomStep(closer, cx, cy) {
  if (L.zoom) return zoomTo(closer ? closerZoom(L.zoom.k) : 0, cx, cy);
  const img = $('lightPhoto'), i = img.getBoundingClientRect(), q = img.naturalWidth / img.naturalHeight || 1;
  zoomTo(firstZoom(bigSize()[0], Math.min(i.width, i.height * q)), cx, cy);
}
const zoomKey = () => zoomStep(false);

$('lightZoom').addEventListener('click', e => { const b = e.target.closest('button'); if (b && L && !L.wait) zoomTo(+b.dataset.scale); });
$('lightArea').addEventListener('pointerdown', e => {
  if (!L || e.button || e.target.closest('button,.panel,#rawBar')) return;
  const mine = L, area = $('lightArea'), from = [e.clientX, e.clientY];
  let last = from, moved = false, wait = 0;
  area.setPointerCapture(e.pointerId);
  const move = e => {
    if (L !== mine) return;
    if (!moved && Math.hypot(e.clientX - from[0], e.clientY - from[1]) < 5) return;
    moved = true;
    if (!mine.zoom) return;
    area.classList.add('grab');
    const r = $('lightPhoto').getBoundingClientRect();
    mine.zoom.x -= (e.clientX - last[0]) / r.width; mine.zoom.y -= (e.clientY - last[1]) / r.height;
    last = [e.clientX, e.clientY];
    drawZoom();
    // w ruchu wystarcza zapas wycinka i podgląd pod nim
    clearTimeout(wait); wait = setTimeout(viewPart, 60);
  };
  const stop = e => {
    for (const t of ['pointerup', 'pointercancel']) area.removeEventListener(t, stop);
    area.removeEventListener('pointermove', move); area.classList.remove('grab');
    if (L !== mine || mine.wait || e.type === 'pointercancel') return;
    if (moved) viewPart(); else zoomStep(e.ctrlKey, e.clientX, e.clientY);
  };
  area.addEventListener('pointermove', move);
  for (const t of ['pointerup', 'pointercancel']) area.addEventListener(t, stop);
});
let rolled = 0, rolledAt = 0;
$('lightArea').addEventListener('wheel', e => {
  if (!L || L.wait) return;
  e.preventDefault();
  // gładzik wysyła wiele małych ruchów, a mysz jeden duży
  if (e.timeStamp - rolledAt > 250) rolled = 0;
  rolledAt = e.timeStamp; rolled += e.deltaY;
  if (Math.abs(rolled) < 60) return;
  const all = [0, ...ZOOMS], at = all.indexOf(L.zoom?.k ?? 0) + (rolled < 0 ? 1 : -1);
  rolled = 0;
  if (at in all) zoomTo(all[at], e.clientX, e.clientY);
}, { passive: false });
window.addEventListener('resize', () => { if (L?.zoom) { drawZoom(); viewPart(); } });
