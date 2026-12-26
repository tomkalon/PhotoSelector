'use strict';
/**
 * Wiersze z numerami w Korekcie: LUT-y i dwa poziomy efektów. Numer 1 leży najniżej. Efekty z numeru 2 liczą się
 * z gotowego obrazu, więc ramka z numeru 2 otacza wszystko, co jest w numerze 1.
 */
Object.assign(ICONS, { updown: 'M8 19V6M5 9l3-3 3 3M16 5v13M13 15l3 3 3-3', again: 'M18.500 8A7.500 7.500 0 1 0 19.500 13M18.500 4v4.500H14' });

/** Efekty obu poziomów, od najniższego. `fx` to poziom, który się teraz zmienia, a `rest` ten drugi. */
const levelsOf = s => !s.rest ? [s.fx] : s.level ? [s.rest, s.fx] : [s.fx, s.rest];
const onIn = fx => Object.keys(FX).filter(k => fx?.[k]?.on);
/** Efekt, od którego poziom bierze nazwę. Ramkę widać najbardziej. */
const mainOf = fx => fx?.frame?.on ? 'frame' : onIn(fx)[0] ?? null;

/** „Nałóż kolejny”: to, co widać, dostaje numer 1, a następne efekty numer 2. */
function addLevel() { bake(); Object.assign(L, { rest: L.fx, fx: {}, level: 1, pick: null }); relook(); }
function pickLevel(i) {
  if (i !== L.level) [L.fx, L.rest, L.level] = [L.rest, L.fx, i];
  L.pick = mainOf(L.fx); L.said = '';
  drawLight(); drawSheet(); showPicked();
}
function dropLevel(i) {
  bake();
  Object.assign(L, { fx: levelsOf(L)[1 - i], rest: null, level: 0, why: `Zdjęte efekty numer ${i + 1}` });
  L.pick = mainOf(L.fx);
  relook();
}
function swapLevels() { bake(); L.level = 1 - L.level; L.why = 'Zamieniona kolejność efektów'; relook(); }

function fxLayers() {
  return levelsOf(L).map((fx, i, all) => {
    const k = mainOf(fx), n = onIn(fx).length - 1, e = fx[k], f = FX[k];
    const sub = !k ? 'Wybierz na pasku' : k === 'frame' ? [f.kinds[e.kind], e.kind !== 'film' && f.colors[e.color].toLowerCase()].filter(Boolean).join(', ') : f.kinds?.[e.kind] ?? '';
    return { name: !k ? 'Bez efektów' : f.name + (n > 0 ? ` i ${n} ${n === 1 ? 'inny' : n < 5 ? 'inne' : 'innych'}` : ''), sub, on: i === L.level, tile: { color: looked().color, effects: fxJson(L.seed, i ? all : [fx]) ?? { seed: L.seed }, zoom: 1 } };
  });
}
const layersNow = () => L.kind === 'lut' && lutRows() ? lutLayers() : L.kind === 'fx' && L.rest ? fxLayers() : [];
/** Miniatury wierszy liczą się razem z kafelkami paska. */
const layerTiles = () => layersNow().map((r, i) => ({ id: `row:${L.kind}:${i}`, tile: r.tile })).filter(t => t.tile);
function drawLayers() {
  const box = $('layers'), rows = layersNow(), lut = L.kind === 'lut';
  box.hidden = !rows.length; $('colorPick').hidden = lut && !!rows.length;
  put(box, rows.map((r, i) => `<div class="layer"><button data-slot="${i}" title="${lut ? 'Zmień ten LUT' : 'Zmieniaj efekty z tego numeru'}"><b>${i + 1}</b><span class="shot" data-at="row:${L.kind}:${i}"></span><span class="txt"><strong>${esc(r.name)}</strong><small>${esc(r.sub)}</small></span></button><button data-unslot="${i}" title="Zdejmij" aria-label="Zdejmij numer ${i + 1}: ${esc(r.name)}">${icon('drop')}</button></div>`).join('')
    + (rows.length && !lut ? `<p class="dim">Kliknij numer, żeby zmieniać jego efekty. Efekty mają najwyżej dwa poziomy.</p><button id="levelSwap" class="soft">${icon('updown')}Zamień kolejność</button>` : ''));
  rows.forEach((r, i) => {
    const el = box.children[i], p = r.tile && L.tiles.get(`row:${L.kind}:${i}`);
    el.classList.toggle('on', r.on); el.firstElementChild.setAttribute('aria-pressed', r.on);
    el.querySelector('.shot').style.background = p ? shotOf(p) : '';
  });
}
/** Klik w wierszu. Zwraca prawdę, gdy to było coś stąd. */
function clickLayers(b) {
  const { slot, unslot } = b.dataset, lut = L.kind === 'lut';
  if (slot) (lut ? pickSlot : pickLevel)(+slot);
  else if (unslot) (lut ? dropSlot : dropLevel)(+unslot);
  else if (b.id === 'levelNew') addLevel();
  else if (b.id === 'levelSwap') swapLevels();
  else return false;
  return true;
}
/** Przeciąganie LUT-ów. Kolejność zmienia się dopiero po puszczeniu. Z klawiatury to samo robi Alt ze strzałką. */
$('layers').addEventListener('pointerdown', e => {
  const row = e.target.closest('.layer'), box = $('layers');
  if (e.button || !L || L.wait || L.kind !== 'lut' || lutMix() || !e.target.closest('[data-slot]')) return;
  const mine = L, rows = [...box.children], from = rows.indexOf(row), n = lutsOf(L.c).length, tall = n > 1 ? rows[1].offsetTop - rows[0].offsetTop : 0;
  if (from >= n || !tall) return;
  let moving = false, to = from;
  const move = m => {
    const d = m.clientY - e.clientY;
    if (!moving && Math.abs(d) < 6) return;
    moving = true;
    to = Math.max(0, Math.min(n - 1, from + Math.round(d / tall)));
    [...box.children].forEach((el, i) => { el.classList.toggle('held', i === from); el.style.translate = i === from ? `0 ${d}px` : i > from && i <= to ? `0 ${-tall}px` : i < from && i >= to ? `0 ${tall}px` : ''; });
  };
  const stop = x => {
    removeEventListener('pointermove', move); removeEventListener('pointerup', stop); removeEventListener('pointercancel', stop);
    for (const el of box.children) { el.classList.remove('held'); el.style.translate = ''; }
    if (!moving) return;
    // puszczenie wiersza to nie kliknięcie
    const hush = c => { c.stopPropagation(); c.preventDefault(); };
    addEventListener('click', hush, { capture: true, once: true }); setTimeout(() => removeEventListener('click', hush, true));
    if (x.type !== 'pointercancel' && L === mine && L.kind === 'lut') moveSlot(from, to);
  };
  addEventListener('pointermove', move); addEventListener('pointerup', stop); addEventListener('pointercancel', stop);
});
$('layers').addEventListener('keydown', e => {
  const by = { ArrowUp: -1, ArrowDown: 1 }[e.key], at = +e.target.dataset.slot;
  if (!by || !e.altKey || !L || L.wait || L.kind !== 'lut' || !lutsOf(L.c)[at]) return;
  e.preventDefault(); moveSlot(at, at + by);
  $('layers').querySelector(`[data-slot="${lutSlot()}"]`)?.focus();
});
