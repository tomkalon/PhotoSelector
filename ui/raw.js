'use strict';
/**
 * RAW w Korekcie. W bibliotece widać JPG, a gdy brakuje w nim świateł albo cieni, można edytować RAW z tej samej pary.
 * JPG i RAW mają osobne ustawienia i osobne LUT-y, więc przełączanie niczego nie gubi. Na RAW-ie działają LUT-y i suwaki.
 */
/** Od czego zaczyna RAW. Tak samo liczy silnik (`Raw::default`). */
const RAW = { recipe: true, denoise: .5, sharp: .5 };
const RAW_SLIDES = { denoise: ['Odszumianie', 'Wygładza ziarno, najbardziej w rozjaśnionych cieniach'], sharp: ['Ostrość', 'Wyostrza drobne szczegóły'] };
Object.assign(ICONS, { pair: 'M4.500 6h5v12h-5zM14.500 6h5v12h-5zM12 3.500v17', grip: 'M9 7.500 4.500 12 9 16.500M15 7.500l4.500 4.500-4.500 4.500' });

/** Czy zdjęcie ma RAW. Kopia zaczyna od oryginału, więc liczy się RAW oryginału. */
const hasRaw = (id, recipe) => recipe ? !!recipe.raw : !!S.shots[id].raw;
/** Foldery i kolejność kafelków. LUT-y do RAW-ów mają własne. */
const shelfKey = () => L.raw && L.kind === 'lut' ? 'raw' : L.kind;
/** Czy LUT jest z listy dla otwartego pliku. Wczytane przez użytkownika są na obu. */
const fitsMode = id => !id || !(id in LOOKS) || id.startsWith('raw:') === !!L.raw;

/** Wchodzi w stan z historii, z kopii albo z drugiego trybu. Ustawienia opuszczanego trybu czekają. */
function takeState(s) {
  if (!!s.raw !== !!L.raw) {
    keepStrip();
    L.parked = JSON.parse(takeStep().state);
    L.kind = s.raw ? 'lut' : S.shelf;
    L.slot = 0;
    if (!s.raw) L.pair = false;
  }
  Object.assign(L, s, { said: '', back: null, arm: '' });
}
/** Otwiera RAW i dowiaduje się, z jakim recipe powstał. `false`, gdy się nie udało albo zdjęcie już zamknięto. */
async function readRaw() {
  const mine = L;
  if (mine.about) return true;
  mine.opening = true; drawRaw();
  try {
    const about = await invoke('raw_open', { turn: S.turn, id: mine.id });
    mine.about = about;
  } catch (e) {
    report('wczytanie RAW: ' + e);
    mine.rawError = 'Nie udało się otworzyć pliku RAW. ' + (e?.message ?? e);
  }
  mine.opening = false;
  if (L !== mine) return false;
  drawRaw();
  return !!mine.about;
}
/** `mode`: „jpg”, „raw” albo „pair”, czyli oba obok siebie. */
async function pickMode(mode) {
  const mine = L, raw = mode !== 'jpg';
  if (raw && !mine.raw) {
    mine.wait = true; drawLight();
    const ok = await readRaw();
    mine.wait = false;
    if (L !== mine) return;
    if (!ok) { mine.said = mine.rawError; return drawLight(); }
  }
  if (mine.zoom && mode === 'pair') zoomTo(0);
  L.pair = mode === 'pair';
  if (raw === !!L.raw) return drawLight();
  settleStep();
  takeState(L.parked ?? stepState({ raw: raw ? RAW : null }));
  L.pair = mode === 'pair';
  L.why = raw ? 'Praca na RAW-ie' : 'Powrót do JPG';
  L.seq++; L.hues++;
  drawLight(); previewLight();
  if (L.tab === 'color') { drawSheet(); openStrip(); }
}
/** Zapisane ustawienia RAW-a bez pliku RAW: zostaje JPG, żeby było co poprawiać. */
function loseRaw(mine) {
  if (L !== mine || !L.raw) return;
  takeState(stepState({}));
  L.parked = null; L.said = mine.rawError ?? 'Nie ma już pliku RAW tego zdjęcia, więc zmieniasz JPG.';
  drawLight(); previewLight();
  if (L.tab === 'color') drawSheet();
}
function changeRaw(change) {
  L.raw = { ...L.raw, ...change }; L.said = '';
  drawLight(); previewLight();
}

const rawAbout = () => !L.raw.recipe ? 'Czysty RAW: bez stylu z aparatu. Dobry początek dla LUT-ów.' : `Recipe z aparatu${L.about?.recipe.length ? ': ' + L.about.recipe.join(', ') : ''}. LUT nakłada się na wierzch.`;
/** Co zmieniło się w samym wywołaniu, do historii. */
function rawSteps(a, b) {
  if (!a !== !b) return [[b ? 'Praca na RAW-ie' : 'Powrót do JPG', '']];
  if (!a) return [];
  return [...(a.recipe !== b.recipe ? [[b.recipe ? 'Recipe z aparatu' : 'Czysty RAW', '']] : []), ...Object.keys(RAW_SLIDES).filter(k => a[k] !== b[k]).map(k => [RAW_SLIDES[k][0], `${Math.round(a[k] * 100)}% → ${Math.round(b[k] * 100)}%`])];
}

function drawRaw() {
  const on = !!L.raw;
  $('light').classList.toggle('onRaw', on);
  $('rawBar').hidden = !L.canRaw;
  for (const b of $('rawModes').children) { b.setAttribute('aria-pressed', b.dataset.rawmode === (on ? L.pair ? 'pair' : 'raw' : 'jpg')); b.disabled = L.wait; }
  $('rawModes').hidden = S.tucked; $('rawStyle').hidden = !on || S.tucked;
  // schowane przyciski zostawiają pod zdjęciem samą nazwę tego, co się edytuje
  $('rawBar').classList.toggle('tucked', S.tucked);
  put($('rawTuck'), (S.tucked ? `<span>${on ? L.pair ? 'Obok siebie' : 'RAW' : 'JPG'}</span>` : '') + icon('chevron'));
  $('rawTuck').title = S.tucked ? 'Pokaż przyciski JPG i RAW' : 'Schowaj przyciski, żeby nie zasłaniały zdjęcia';
  $('rawTuck').setAttribute('aria-label', $('rawTuck').title); $('rawTuck').setAttribute('aria-expanded', !S.tucked);
  for (const b of $('rawStyle').children) b.setAttribute('aria-pressed', (b.dataset.rawstyle === 'recipe') === !!L.raw?.recipe);
  $('rawWait').hidden = !L.opening;
  $('rawSlides').hidden = !on;
  for (const k in RAW_SLIDES) { const v = L.raw?.[k] ?? RAW[k]; $('raw-' + k).value = v; $('raw-' + k + '-text').textContent = Math.round(v * 100) + '%'; }
  // z RAW-a zawsze powstaje nowy plik
  $('lightOver').hidden = on; $('lightPattern').parentNode.hidden = on;
  $('lightOver').parentNode.style.gridTemplateColumns = on ? '1fr' : '';
  put($('lightCopy'), icon('copy') + (on ? 'Zapisz jako JPG' : 'Zapisz kopię'));
  put($('lightHold'), `${icon('eye')}Przytrzymaj, aby zobaczyć ${on ? 'JPG' : 'oryginał'}`);
  $('lightTag').textContent = on ? 'JPG z aparatu' : 'Oryginał';
  $('lightNote').textContent = L.note0; $('lightNote').hidden = !L.note0;
  // ciemny RAW wytrzymuje więcej niż JPG
  $('light-exposure').min = on ? -3 : -1.5; $('light-exposure').max = on ? 3 : 1.5;
  drawPair();
}
/** Kładzie JPG na lewej części podglądu, dokładnie tam, gdzie leży RAW. */
function drawPair() {
  const box = $('lightPair'), on = !!(L?.raw && L.pair && L.src && !L.zoom && !L.hold);
  box.hidden = !on;
  if (!on) return;
  const area = $('lightArea').getBoundingClientRect(), img = $('lightPhoto'), i = img.getBoundingClientRect(), q = img.naturalWidth / img.naturalHeight || photoAspect(L.id), w = Math.min(i.width, i.height * q), h = w / q;
  Object.assign(box.style, { left: i.left - area.left + (i.width - w) / 2 + 'px', top: i.top - area.top + (i.height - h) / 2 + 'px', width: w + 'px', height: h + 'px' });
  box.style.setProperty('--at', L.border * 100 + '%');
  if ($('pairPhoto').getAttribute('src') !== L.original) $('pairPhoto').src = L.original;
  $('pairGrip').setAttribute('aria-valuenow', Math.round(L.border * 100));
}
function moveBorder(v) { L.border = Math.max(.02, Math.min(.98, v)); drawPair(); }

put($('rawSlides'), Object.entries(RAW_SLIDES).map(([k, [name, tip]]) => `<div class="slide" title="${tip}. Dwa kliknięcia wracają do początku."><label for="raw-${k}"><span>${name}</span><b id="raw-${k}-text"></b></label><input id="raw-${k}" class="zero" type="range" min="0" max="1" step="0.01"></div>`).join(''));
$('rawModes').lastElementChild.insertAdjacentHTML('afterbegin', icon('pair'));
$('pairGrip').innerHTML = `<i>${icon('grip')}</i>`;
/** Klik na zdjęciu w przełącznikach. Zwraca prawdę, gdy to było coś stąd. */
function clickRaw(b) {
  if (b.dataset.rawmode) pickMode(b.dataset.rawmode);
  else if (b.dataset.rawstyle) { const recipe = b.dataset.rawstyle === 'recipe'; if (recipe !== L.raw.recipe) { changeRaw({ recipe }); if (L.tab === 'color') drawSheet(); } }
  else if (b.id === 'rawTuck') { S.tucked = !S.tucked; remember(); drawRaw(); }
  else return b.id === 'pairGrip';
  return true;
}
$('pairGrip').addEventListener('pointerdown', e => {
  if (!L || e.button) return;
  const mine = L, grip = $('pairGrip');
  grip.setPointerCapture(e.pointerId);
  const move = e => { if (L !== mine) return; const r = $('lightPair').getBoundingClientRect(); moveBorder((e.clientX - r.left) / r.width); };
  const stop = () => { grip.removeEventListener('pointermove', move); for (const t of ['pointerup', 'pointercancel']) grip.removeEventListener(t, stop); };
  grip.addEventListener('pointermove', move);
  for (const t of ['pointerup', 'pointercancel']) grip.addEventListener(t, stop);
});
$('pairGrip').addEventListener('keydown', e => {
  const by = { ArrowLeft: -.02, ArrowRight: .02 }[e.key];
  if (by && L) { e.preventDefault(); e.stopPropagation(); moveBorder(L.border + by); }
});
$('lightPhoto').addEventListener('load', () => { if (L) drawPair(); });
window.addEventListener('resize', () => { if (L) drawPair(); });
