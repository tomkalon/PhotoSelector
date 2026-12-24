'use strict';
/** Korekta światła JPG. Obraz i zależności między suwakami liczy silnik, więc podgląd jest taki jak zapisany plik. */
/** Co zrobić ze światłami i cieniami przy zmianie ekspozycji: [nazwa, opis]. */
const TONES = {
  highlights: { plain: ['Zwykłe', 'Zmieniają się razem z ekspozycją'], keep: ['Zostaw', 'Jasne miejsca zostają takie, jak były'], auto: ['Auto', 'Program chroni jasne miejsca przed przepaleniem'], own: ['Ręcznie', 'Pokaż suwak'] },
  shadows: { plain: ['Zwykłe', 'Zmieniają się razem z ekspozycją'], keep: ['Zostaw', 'Ciemne miejsca zostają takie, jak były'], auto: ['Auto', 'Program wydobywa szczegóły z ciemnych miejsc'], own: ['Ręcznie', 'Pokaż suwak'] },
};
const FLAT = { exposure: 0, highlights: 0, shadows: 0, saturation: 0 };
let L = null;

const sign = v => v > 0 ? '+' : v < 0 ? '−' : '';
const percent = v => sign(v) + Math.round(Math.abs(v) * 100);
const untouched = () => Object.values(L.v).every(v => !v);
const tones = () => Object.fromEntries(Object.keys(TONES).map(k => [k, S.tones[k] === 'own' ? { own: L.own[k] } : S.tones[k]]));
function drawLight() {
  $('light-exposure').value = L.ev;
  $('light-exposure-text').textContent = `${sign(L.ev)}${Math.abs(L.ev).toFixed(2).replace('.', ',')} EV`;
  $('light-saturation').value = L.v.saturation;
  $('light-saturation-text').textContent = percent(L.v.saturation);
  for (const k in TONES) {
    put(document.querySelector(`[data-tone=${k}]`), Object.entries(TONES[k]).map(([m, [name, tip]]) => `<button class="h" data-mode="${m}" aria-pressed="${S.tones[k] === m}" title="${tip}">${name}</button>`).join(''));
    $('light-' + k).value = L.own[k];
    $('light-' + k + '-text').textContent = percent(L.own[k]);
    $('light-' + k).closest('.slide').hidden = S.tones[k] !== 'own';
  }
  $('lightPhoto').src = L.hold || !L.src ? L.original : L.src;
  $('lightTag').hidden = !L.hold;
  $('lightSaid').textContent = L.said;
  $('lightCopy').disabled = $('lightOver').disabled = L.wait || untouched();
}

/** Zawsze liczy się najwyżej jeden podgląd, a po nim od razu ostatnie ustawienie. */
async function previewLight() {
  const mine = L;
  if (mine.busy) { mine.again = true; return; }
  mine.busy = true;
  try {
    do {
      mine.again = false;
      const flat = untouched();
      const b = flat ? null : await invoke('light_view', { turn: S.turn, id: mine.id, light: { ...mine.v } });
      if (L !== mine) return;
      const old = mine.src;
      mine.src = b && URL.createObjectURL(new Blob([b], { type: 'image/jpeg' }));
      // najpierw dekodujemy, żeby obraz nie mrugał przy przesuwaniu
      if (mine.src) { const i = new Image(); i.src = mine.src; await i.decode().catch(() => {}); }
      if (L !== mine) { if (mine.src) URL.revokeObjectURL(mine.src); return; }
      drawLight();
      if (old) URL.revokeObjectURL(old);
    } while (mine.again);
  } catch (e) {
    if (L !== mine) return;
    report('podgląd światła: ' + e);
    mine.said = 'Nie udało się przygotować podglądu. ' + e;
    drawLight();
  } finally { mine.busy = false; }
}
/** Dobiera ustawienia do ekspozycji. `null` oznacza, że wybiera ją program. */
async function planLight(ev) {
  const mine = L, seq = ++L.seq;
  L.said = ev === null ? 'Sprawdzam światło…' : '';
  if (ev !== null) L.ev = ev;
  drawLight();
  try {
    const r = await invoke('light_plan', { turn: S.turn, id: L.id, exposure: ev, tones: tones() });
    if (L !== mine || seq !== L.seq) return;
    L.ev = r.exposure;
    L.v = { ...r.light, saturation: L.v.saturation };
    if (ev === null) {
      L.said = !L.ev ? (r.faces ? 'Twarze mają dobrą jasność.' : 'Zdjęcie ma dobrą jasność.')
        : `${r.faces ? 'Twarze' : 'Zdjęcie'} ${r.faces ? 'będą' : 'będzie'} ${L.ev > 0 ? 'jaśniejsze' : 'ciemniejsze'} o ${decimal(Math.abs(L.ev))} EV.`;
    }
    drawLight();
    previewLight();
  } catch (e) {
    if (L !== mine || seq !== L.seq) return;
    report('dobór światła: ' + e);
    L.said = 'Nie udało się dobrać ustawień. ' + e;
    drawLight();
  }
}

function openLight(id) {
  const x = S.shots[id];
  if (!x?.jpg) return;
  L = { id, v: { ...FLAT }, ev: 0, own: { highlights: 0, shadows: 0 }, said: '', seq: 0, src: null, original: url('view', id) };
  S.zoom = null;
  $('lightName').textContent = x.name;
  $('light').hidden = false;
  $('light').focus();
  planLight(null);
}
function closeLight() {
  if (L.src) URL.revokeObjectURL(L.src);
  L = null;
  $('light').hidden = true;
  $('lightPhoto').removeAttribute('src');
  render();
}
async function saveLight(over) {
  if (L.wait || untouched()) return;
  const { id, v } = L, turn = S.turn;
  L.wait = true; drawLight();
  try {
    await busy(over ? 'Nadpisuję i oceniam zdjęcie' : 'Zapisuję i oceniam kopię', async () => {
      const { rel, shot } = await invoke('save_light', { turn, id, light: { ...v }, over });
      if (over) {
        // pod tym samym adresem przeglądarka pokazałaby stary obraz
        S.shots[id] = { ...shot, edited: (S.shots[id].edited ?? 0) + 1 };
        S.charts.delete(id);
        S.note = `Nadpisano ${rel}. Poprzednia wersja jest w Koszu Windows.`;
      } else {
        S.shots.push(shot);
        S.cur = shot.id; S.other = id;
        topVersion(shot.id);
        S.note = `Zapisano kopię obok oryginału: ${rel}`;
      }
      await refresh();
    });
    closeLight();
  } catch (e) {
    report('zapis światła: ' + e);
    L.wait = false; L.said = String(e); drawLight();
  }
}
const holdLight = on => { if (L && !!L.hold !== on) { L.hold = on; drawLight(); } };

$('light').addEventListener('input', e => {
  if (!L || L.wait) return;
  const { id } = e.target, k = id.split('-')[1];
  if (k === 'saturation') { L.v[k] = +e.target.value; L.said = ''; drawLight(); previewLight(); }
  else if (k === 'exposure') planLight(+e.target.value);
  else if (k) { L.own[k] = +e.target.value; planLight(L.ev); }
});
$('light').addEventListener('dblclick', e => {
  if (!L || L.wait || e.target.type !== 'range') return;
  e.target.value = 0;
  e.target.dispatchEvent(new Event('input', { bubbles: true }));
});
$('light').addEventListener('click', e => {
  e.stopPropagation(); // zdarzenia głównego okna nie dotyczą tej strony
  const b = e.target.closest('button'); if (!b || !L || L.wait) return;
  if ('mode' in b.dataset) {
    const k = b.parentNode.dataset.tone;
    // suwak zaczyna od tego, co widać, więc przejście na „Ręcznie” nie zmienia zdjęcia
    if (b.dataset.mode === 'own' && S.tones[k] !== 'own') L.own[k] = L.v[k];
    S.tones = { ...S.tones, [k]: b.dataset.mode };
    remember(); planLight(L.ev);
  }
  else if (b.id === 'lightAuto') planLight(null);
  else if (b.id === 'lightZero') { L.seq++; Object.assign(L, { v: { ...FLAT }, own: { highlights: 0, shadows: 0 } }); S.tones = { highlights: 'plain', shadows: 'plain' }; remember(); planLight(0); }
  else if (b.id === 'lightCopy') saveLight(false);
  else if (b.id === 'lightOver') saveLight(true);
  else if (b.id === 'lightCancel') closeLight();
});
$('lightHold').addEventListener('pointerdown', e => { e.currentTarget.setPointerCapture(e.pointerId); holdLight(true); });
for (const t of ['pointerup', 'pointercancel']) $('lightHold').addEventListener(t, () => holdLight(false));
document.addEventListener('keydown', e => {
  if (!L || L.wait || e.ctrlKey || e.altKey || e.metaKey) return;
  const k = e.key.toLowerCase(), act = { escape: closeLight, enter: () => saveLight(false), a: () => planLight(null), ' ': () => holdLight(true) }[k];
  if (!act || k === 'enter' && e.target.closest('button') || k === ' ' && e.target.closest('button:not(#lightHold)')) return;
  e.preventDefault(); if (!e.repeat) act();
});
document.addEventListener('keyup', e => { if (e.key === ' ' && L?.hold) { e.preventDefault(); holdLight(false); } });
window.addEventListener('blur', () => holdLight(false));
