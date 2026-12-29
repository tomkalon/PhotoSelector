'use strict';
/**
 * Kilka LUT-ów na jednym zdjęciu. Klik w pasku zawsze zamienia wybrany LUT na inny, a następny dochodzi dopiero po
 * „Nałóż kolejny” albo „Miksuj”. Nałożony liczy się ze zdjęcia zmienionego już przez poprzednie, a w mieszance oba z tego samego.
 */
/** Ustawienia następnych LUT-ów, kiedy ich nie ma. */
const ONE = { second: '', mix: false, share: 1, more: [] };
/** Najwięcej LUT-ów naraz. Tak samo liczy silnik (`color::STACK`). */
const STACK = 5;

/** LUT-y po kolei: [{ style, power }]. W mieszance siła drugiego to jego udział. */
const lutsOf = c => [{ style: c.style, power: c.power }, { style: c.second, power: c.share }, ...c.more ?? []].filter(l => l.style);
/** Ustawienia koloru z takiej listy. @param {any[]} list */
const withLuts = (list, mix = false) => { const [a, b, ...more] = list; return ({ style: '', ...a, second: b?.style ?? '', share: b?.power ?? 1, mix: mix && !!b && !more.length, more }); };
/** Czy któryś LUT widać na zdjęciu. */
const styled = c => c.mix ? c.power > 0 : lutsOf(c).some(l => l.power > 0);
const lookNames = c => lutsOf(c).map(l => lookName(l.style)).join(' + ') || lookName('');
/** Czy LUT-y mają numery: jest ich kilka albo następny czeka na wybór. */
const lutRows = () => lutsOf(L.c).length > 1 || !!L.arm;
/** Który LUT zmienia klik w pasku. Czekający na wybór jest zawsze ostatni. */
const lutSlot = () => { const n = lutsOf(L.c).length; return L.arm ? n : Math.max(0, Math.min(L.slot, n - 1)); };
const lutMix = () => L.c.mix || L.arm === 'mix';
/** Lista z LUT-em `id` na wybranym miejscu. Zamieniony zostawia swoją siłę. */
function lutsWith(id, slot = lutSlot()) {
  const list = lutsOf(L.c);
  if (id) list[slot] = { style: id, power: list[slot]?.power ?? (slot ? lutMix() ? .5 : 1 : L.c.power) }; else list.splice(slot, 1);
  return list;
}

/** Kafelki paska. Przy kilku LUT-ach każdy pokazuje zdjęcie ze wszystkimi. */
function lutTiles() {
  const rows = lutRows(), slot = lutSlot(), list = lutsOf(L.c), mix = lutMix();
  return (L.looks ?? Object.keys(LOOKS)).filter(fitsMode).map(id => ({
    id, data: 'look', name: rows && !id ? `Bez numeru ${slot + 1}` : lookName(id), on: id === (list[slot]?.style ?? ''), own: id in LOOKS ? null : ['lut', id],
    nth: !rows || !id ? '' : list.map((l, i) => l.style === id && i + 1).filter(Boolean).join(' i '),
    ...(rows && { tile: lutTile(lutsWith(id), mix) }),
  }));
}
const lutTile = (list, mix) => ({ color: { ...DULL, ...withLuts(list, mix) }, effects: { seed: L.seed }, zoom: 1 });
/** Zmienia listę LUT-ów i odświeża miniatury, które od niej zależą. */
function setLuts(list, mix = lutMix()) {
  const rows = lutRows();
  bake(); L.hues++; tint(withLuts(list, mix));
  if (rows || lutRows()) drawSheet();
}
/** Klik w kafelek: zamienia wybrany LUT, a w podświetlony go zdejmuje. */
function pickLut(id) {
  const slot = lutSlot(), had = lutsOf(L.c)[slot]?.style, mix = lutMix(), off = !id || id === had, last = slot && slot === lutsOf(L.c).length - 1;
  const list = lutsWith(off ? '' : id);
  L.slot = off ? Math.max(0, slot - 1) : slot;
  // po zdjęciu ostatniego można od razu wybrać inny
  L.arm = off && had && last ? mix ? 'mix' : 'over' : '';
  setLuts(list, mix);
}
/** „Nałóż kolejny” czeka na wybór w pasku, a „Miksuj” zmienia sposób łączenia dwóch. Drugi klik się wycofuje. */
function joinLuts(mode) {
  const list = lutsOf(L.c);
  if (mode === 'mix' && list.length === 2) { L.arm = ''; list[1].power = L.c.mix ? 1 : .5; setLuts(list, !L.c.mix); }
  else { L.arm = L.arm === mode ? '' : mode; L.said = ''; drawLight(); drawSheet(); }
  showPicked();
}
function pickSlot(slot) { L.arm = ''; L.slot = slot; L.said = ''; drawLight(); drawSheet(); showPicked(); }
function dropSlot(slot) {
  const list = lutsOf(L.c), was = lutSlot();
  if (slot === list.length) return pickSlot(slot - 1);
  list.splice(slot, 1);
  L.arm = ''; L.slot = Math.max(0, was > slot ? was - 1 : was);
  setLuts(list, false);
}
function moveSlot(from, to) {
  const list = lutsOf(L.c), at = Math.max(0, Math.min(list.length - 1, to));
  if (at === from || L.c.mix) return;
  list.splice(at, 0, ...list.splice(from, 1));
  L.arm = ''; L.slot = at;
  setLuts(list);
}
/** Siła wybranego LUT-u. W mieszance i przy jednym to siła całości. */
function lutPower(v) {
  const list = lutsOf(L.c), slot = lutSlot();
  if (L.c.mix || list.length < 2 || !list[slot]) return { power: v };
  return withLuts(list.map((l, i) => i === slot ? { ...l, power: v } : l));
}
/** Dwa słowa o tym, co widać na zdjęciu, albo co teraz zrobić. */
function lutAbout() {
  const c = L.c, [a, b] = lutsOf(c);
  if (L.arm) return L.arm === 'mix' ? `Wybierz na pasku LUT do zmieszania z „${lookNames(c)}”.` : `Wybierz na pasku LUT do nałożenia na „${lookNames(c)}”.`;
  if (c.mix) return `${lookName(a.style)} ${100 - Math.round(c.share * 100)}% i ${lookName(b.style)} ${Math.round(c.share * 100)}%.`;
  return b ? 'Kliknij numer, a pasek zmieni ten LUT. Przeciągnij, żeby zmienić kolejność.' : LOOKS[c.style]?.[1] ?? 'Styl z wczytanego pliku LUT.';
}
/** Wiersze z numerami. Miniatura pokazuje zdjęcie po tym LUT-cie i wszystkich pod nim. */
function lutLayers() {
  const list = lutsOf(L.c), slot = lutSlot(), mix = lutMix(), pct = v => Math.round(v * 100) + '%';
  return [...list.map((l, i) => ({ name: lookName(l.style), sub: mix ? pct(!L.c.mix ? 1 : i ? L.c.share : 1 - L.c.share) : pct(l.power), on: i === slot, tile: lutTile(mix ? [{ ...l, power: 1 }] : list.slice(0, i + 1)) })),
    ...(L.arm ? [{ name: 'Wybierz na pasku', sub: mix ? 'do zmieszania' : 'następny LUT', on: true, tile: null }] : [])];
}
function drawLuts() {
  const c = L.c, list = lutsOf(c), n = list.length, slot = lutSlot(), wait = !!L.arm, [over, mix] = $('lutJoin').children;
  const label = (k, t) => { $('color-' + k).closest('.slide').querySelector('span').textContent = t; };
  over.disabled = !n || c.mix || n === STACK; over.setAttribute('aria-pressed', L.arm === 'over');
  over.title = !n ? 'Najpierw wybierz LUT na pasku' : c.mix ? 'Najpierw wyłącz „Miksuj”' : n === STACK ? `Najwięcej ${STACK} LUT-ów naraz` : 'Zostawia to, co widać, i pozwala nałożyć na wierzch następny LUT';
  mix.disabled = !n || n > 2; mix.setAttribute('aria-pressed', lutMix());
  mix.title = !n ? 'Najpierw wybierz LUT na pasku' : n > 2 ? 'Zmiksować można tylko dwa LUT-y' : c.mix ? 'Kliknij, żeby drugi leżał na pierwszym' : 'Coś pomiędzy dwoma LUT-ami, w wybranych proporcjach';
  const p = c.mix || n < 2 ? c.power : list[slot]?.power ?? 1;
  $('color-power').value = p; $('color-power-text').textContent = hueText('power', p);
  $('color-power').closest('.slide').hidden = wait; $('color-share').closest('.slide').hidden = !c.mix || wait;
  label('power', c.mix ? 'Siła mieszanki' : n < 2 ? HUES.power[0] : `Siła: ${lookName(list[slot]?.style ?? '')}`);
  if (c.mix) label('share', `Udział: ${lookName(c.second)}`);
}
/** Zmiana LUT-ów jako krok historii albo nic, gdy się nie zmieniły. */
function lutStep(a, b) {
  const [x, y] = [a, b].map(c => lutsOf(c).map(l => l.style)), same = (p, q) => p.join('\n') === q.join('\n'), was = lookNames(a), now = lookNames(b);
  if (same(x, y)) return a.mix === b.mix ? null : [b.mix ? 'Miksowanie LUT-ów' : 'Nakładanie LUT-ów', now];
  if (y.length > 1 && same([...x].sort(), [...y].sort())) return ['Zamieniona kolejność LUT-ów', now];
  if (x.length && same(x, y.slice(0, -1))) return [`${b.mix ? 'Zmiksowany' : 'Nałożony'} LUT: ${lookName(y.at(-1))}`, `${b.mix ? 'z' : 'na'}: ${was}`];
  const gone = x.findIndex((s, i) => s !== y[i]);
  if (y.length && same(y, x.filter((_, i) => i !== gone))) return ['Zdjęty LUT: ' + lookName(x[gone]), 'zostaje: ' + now];
  if (y.length > 1 && x.length === y.length) return [`LUT ${gone + 1}: ${lookName(y[gone])}`, 'zamiast: ' + lookName(x[gone])];
  return [y.length ? (y.length > 1 ? 'LUT-y: ' : 'Styl: ') + now : 'Bez stylu', x.length ? 'zamiast: ' + was : ''];
}
/** Klik w panelu LUT-ów. Zwraca prawdę, gdy to było coś stąd. */
function clickLuts(b) {
  if ('look' in b.dataset) pickLut(b.dataset.look);
  else if (b.dataset.join) joinLuts(b.dataset.join);
  else return false;
  return true;
}
put($('lutJoin'), `<button data-join="over" class="soft next">${icon('plus')}Nałóż kolejny</button><button data-join="mix" class="soft">Miksuj</button>`);
