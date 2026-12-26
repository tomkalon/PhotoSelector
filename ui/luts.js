'use strict';
/**
 * Dwa LUT-y na jednym zdjęciu. Klik w pasku zawsze zamienia wybrany LUT na inny, a drugi dochodzi dopiero po włączeniu
 * „Nałóż” albo „Miksuj”. Nałożony liczy się ze zdjęcia zmienionego już przez pierwszy, a w mieszance oba z tego samego.
 */
/** Ustawienia drugiego LUT-u, kiedy go nie ma. */
const ONE = { second: '', mix: false, share: 1 };
/** Sposób: [napis, podpowiedź, od jakiej siły albo udziału zacząć]. */
const JOINS = { over: ['Nałóż drugi', 'Drugi LUT na zdjęcie zmienione już przez pierwszy', 1], mix: ['Miksuj dwa', 'Coś pomiędzy dwoma LUT-ami, w wybranych proporcjach', .5] };
Object.assign(ICONS, { swap: 'M6 8h12M15 5l3 3-3 3M18 16H6M9 13l-3 3 3 3' });

/** Czy któryś LUT widać na zdjęciu. */
const styled = c => !!(c.style && c.power || c.second && c.share && (!c.mix || c.power));
const lookNames = c => c.second ? `${lookName(c.style)} + ${lookName(c.second)}` : lookName(c.style);
/** Włączony sposób łączenia: „over”, „mix” albo nic. Drugi LUT może jeszcze czekać na wybór. */
const lutMode = () => L.c.second ? L.c.mix ? 'mix' : 'over' : L.c.style ? L.arm : '';
/** Który LUT zmienia klik w pasku: 0 albo 1. */
const lutSlot = () => lutMode() ? L.slot : 0;
/** Kolor z podanym drugim LUT-em. */
const withSecond = id => id ? { second: id, mix: lutMode() === 'mix', share: L.c.second ? L.c.share : JOINS[lutMode()][2] } : { ...ONE };
/** Kolor bez jednego z LUT-ów. Bez pierwszego jego miejsce zajmuje drugi, z tą samą siłą. */
const withoutLut = (c, slot) => slot ? { ...ONE } : c.second ? { style: c.second, power: c.mix ? c.power : c.share, ...ONE } : { style: '' };

/** Kafelki paska. Gdy wybiera się drugi LUT, każdy pokazuje zdjęcie z oboma. */
function lutTiles() {
  const slot = lutSlot(), mode = lutMode(), c = L.c;
  return (L.looks ?? Object.keys(LOOKS)).map(id => ({
    id, data: 'look', name: slot && !id ? 'Bez drugiego' : lookName(id), on: id === (slot ? c.second : c.style), own: id in LOOKS ? null : ['lut', id],
    nth: !mode || !id ? '' : [id === c.style && 1, id === c.second && 2].filter(Boolean).join(' i '),
    ...(slot && { tile: { color: { ...DULL, style: c.style, power: c.power, ...withSecond(id) }, effects: { seed: L.seed }, zoom: 1 } }),
  }));
}
/** Klik w kafelek: zamienia wybrany LUT, a w podświetlony go zdejmuje. */
function pickLut(id) {
  const slot = lutSlot(), mode = lutMode(), off = !id || id === (slot ? L.c.second : L.c.style);
  bake();
  const change = off ? withoutLut(L.c, slot) : slot ? withSecond(id) : { style: id };
  // po zdjęciu drugiego można od razu wybrać inny
  L.arm = slot ? mode : '';
  L.hues++; tint(change);
  if (mode) drawSheet();
}
/** Włącza łączenie, zmienia jego sposób, a drugi klik zostawia sam pierwszy LUT. */
function joinLuts(mode) {
  const was = lutMode();
  bake(); L.hues++;
  if (was === mode) { L.arm = ''; tint({ ...ONE }); }
  else {
    if (!was) L.slot = 1;
    L.arm = mode;
    tint(L.c.second ? { mix: mode === 'mix', share: JOINS[mode][2] } : {});
  }
  drawSheet(); showPicked();
}
function pickSlot(slot) { L.slot = slot; L.said = ''; drawSheet(); showPicked(); }
function swapLuts() {
  const { style, second, power, share } = L.c;
  bake(); L.hues++;
  tint({ style: second, second: style, power: share, share: power });
  drawSheet();
}
/** Dwa słowa o tym, co widać na zdjęciu. */
function lutAbout() {
  const c = L.c, mode = lutMode(), [a, b] = [lookName(c.style), c.second && lookName(c.second)];
  if (!mode) return LOOKS[c.style]?.[1] ?? 'Styl z wczytanego pliku LUT.';
  if (!b) return mode === 'mix' ? `Wybierz na pasku LUT do zmieszania z „${a}”.` : `Wybierz na pasku LUT do nałożenia na „${a}”.`;
  return mode === 'mix' ? `${a} ${100 - Math.round(c.share * 100)}% i ${b} ${Math.round(c.share * 100)}%.` : `Najpierw ${a}, a na to ${b}.`;
}
function drawLuts() {
  const c = L.c, mode = lutMode(), slot = lutSlot();
  for (const b of $('lutJoin').children) {
    const on = b.dataset.join === mode;
    b.disabled = !c.style; b.setAttribute('aria-pressed', on);
    b.title = !c.style ? 'Najpierw wybierz LUT na pasku' : on ? 'Kliknij, żeby został tylko pierwszy LUT' : JOINS[b.dataset.join][1];
  }
  $('lutTwo').hidden = !mode;
  $('lutTwo').classList.toggle('mix', mode === 'mix' || !c.second);
  put($('lutTwo'), `<button data-slot="0" title="Zmień pierwszy LUT"><b>1</b><span>${esc(lookName(c.style))}</span></button><button id="lutSwap" title="Zamień kolejność" aria-label="Zamień kolejność">${icon('swap')}</button><button data-slot="1" title="Zmień drugi LUT"><b>2</b><span>${c.second ? esc(lookName(c.second)) : 'wybierz'}</span></button>`);
  for (const b of $('lutTwo').querySelectorAll('[data-slot]')) b.setAttribute('aria-pressed', +b.dataset.slot === slot);
  $('color-share').closest('.slide').hidden = !c.second;
  $('color-power').closest('.slide').querySelector('span').textContent = !c.second ? HUES.power[0] : c.mix ? 'Siła mieszanki' : `Siła: ${lookName(c.style)}`;
  $('color-share').closest('.slide').querySelector('span').textContent = `${c.mix ? 'Udział' : 'Siła'}: ${c.second && lookName(c.second)}`;
}
/** Zmiana LUT-ów jako krok historii albo nic, gdy się nie zmieniły. */
function lutStep(a, b) {
  if (a.style === b.style && a.second === b.second && (a.mix === b.mix || !b.second)) return null;
  if (a.second && a.style === b.second && a.second === b.style) return ['Zamieniona kolejność LUT-ów', lookNames(b)];
  if (b.second && a.second === b.second && a.style === b.style) return [b.mix ? 'Miksowanie LUT-ów' : 'Nakładanie LUT-ów', lookNames(b)];
  if (b.second && a.second !== b.second) return [`${b.mix ? 'Zmiksowany' : 'Nałożony'} LUT: ${lookName(b.second)}`, `${b.mix ? 'z' : 'na'}: ${lookName(b.style)}`];
  if (a.second && !b.second && b.style) return ['Jeden LUT: ' + lookName(b.style), 'zamiast: ' + lookNames(a)];
  return [b.style ? 'Styl: ' + lookName(b.style) : 'Bez stylu', a.style ? 'zamiast: ' + lookName(a.style) : ''];
}
/** Klik w panelu LUT-ów. Zwraca prawdę, gdy to było coś stąd. */
function clickLuts(b) {
  if ('look' in b.dataset) pickLut(b.dataset.look);
  else if (b.dataset.join) joinLuts(b.dataset.join);
  else if (b.dataset.slot) pickSlot(+b.dataset.slot);
  else if (b.id === 'lutSwap') swapLuts();
  else return false;
  return true;
}
put($('lutJoin'), Object.entries(JOINS).map(([k, [name]]) => `<button data-join="${k}">${name}</button>`).join(''));
