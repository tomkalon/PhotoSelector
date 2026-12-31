'use strict';
/**
 * Historia korekty: każda zmiana, którą widać na zdjęciu, to jeden krok z nazwą i miniaturą. Zapisuje się razem
 * z ustawieniami zdjęcia. Nadpisany JPG to nowe zdjęcie i zaczyna od czystej karty.
 */
Object.assign(ICONS, { undo: 'M8 5 4 9l4 4M4 9h10a5.500 5.500 0 0 1 0 11h-3', redo: 'M16 5l4 4-4 4M20 9H10a5.500 5.500 0 0 0 0 11h3', past: 'M4.500 12a7.500 7.500 0 1 0 2.300-5.400M4.500 4.500V8H8M12 8v4.300l3 1.800' });
/** Tyle kroków zapisuje się przy zdjęciu. Tak samo liczy silnik (`steps::MOST`). */
const PAST = 60;
/** Tyle bajtów stanu okna zapisuje się najwyżej. Tak samo liczy silnik (`steps::STATE`). */
const STATE_MOST = 30000;
const TONE_NAMES = { highlights: 'Światła', shadows: 'Cienie' };

/** Wygląd w jednej postaci, niezależnie od tego, czy przyszedł z okna, czy z zapisu. */
function canon({ light, color, effects, raw = null }) {
  const l = { ...FLAT, ...light }, c = { ...DULL, ...color }, near5 = v => typeof v === 'number' ? Math.round(v * 1e4) / 1e4 : v;
  if (!c.style) c.power = 1;
  if (!c.second) Object.assign(c, ONE);
  const flat = (e, start) => { const all = { layout: 0, ...start, ...e }; return Object.keys(all).sort().map(n => near5(all[n])); };
  const level = e => Object.keys(FX).filter(k => e?.[k]).map(k => [k, ...flat(e[k], FX[k].start)]), { back, page } = effects ?? {}, cap = effects?.caption;
  return JSON.stringify([Object.keys(FLAT).map(k => near5(l[k])), Object.keys(DULL).map(k => k === 'more' ? c.more.map(m => [m.style, near5(m.power)]) : near5(c[k])), level(effects), level(effects?.over),
    back ? [...flat({ ...back, old: 0 }, { kind: 'cream', shape: 'photo', size: .75, turn: 0, shade: .55 }), back.old ? flat(back.old, FX.paper.start) : 0] : 0,
    page ? [...flat({ ...page, old: 0 }, { kind: 'plain', shape: 'photo', size: .75 }), page.old ? flat(page.old, FX.paper.start) : 0] : 0, cap ? [cap.title ?? '', cap.author ?? '', cap.form ?? NOTE.form, near5(cap.size ?? NOTE.size), near5(cap.gap ?? NOTE.gap), near5(cap.lead ?? NOTE.lead), ...Object.values(leafOf(cap))] : 0, raw ? Object.keys(RAW).map(k => near5(raw[k] ?? RAW[k])) : 0]);
}
const STATE = ['v', 'ev', 'tones', 'hand', 'c', 'fx', 'rest', 'level', 'card', 'page', 'note', 'strength', 'preset', 'clean', 'under', 'pick', 'raw'];
/** Obecny stan okna jako krok. */
const takeStep = () => ({ at: Date.now(), what: '', how: '', light: { ...L.v }, ...looked(), ...(L.raw && { raw: { ...L.raw } }), state: JSON.stringify(Object.fromEntries(STATE.map(k => [k, L[k]]))) });
/** Stan okna z kroku. Krok wczytany z dysku ma sam wygląd, więc resztę odtwarzamy. */
function stepState(step) {
  if (step.state) return JSON.parse(step.state);
  const v = { ...FLAT, ...step.light }, own = k => v[k] ? 'own' : 'plain';
  return { v, ev: v.exposure, tones: { highlights: own('highlights'), shadows: own('shadows') }, hand: { highlights: v.highlights, shadows: v.shadows }, c: { ...DULL, ...step.color }, ...lookState(step.effects), strength: 1, preset: null, clean: null, under: null, pick: null, raw: step.raw ? { ...RAW, ...step.raw } : null };
}

const evText = v => `${sign(near(v))}${Math.abs(v).toFixed(2).replace('.', ',')}`;
/** Co zmieniło się między dwoma stanami, słowami: [nazwa, szczegół]. */
function describe(a, b) {
  if (b.preset && a.preset !== b.preset) return ['Preset: ' + (presetOf(b.preset)?.name ?? ''), 'gotowy styl i efekty'];
  // zmiana czegoś w środku presetu wpisuje jego siłę w ustawienia, a to nie jest osobna zmiana
  if (a.strength !== 1 && b.strength === 1 && JSON.stringify([a.c, levelsOf(a)]) !== JSON.stringify([b.c, levelsOf(b)])) a = weaken(a);
  const out = rawSteps(a.raw, b.raw), pct = v => Math.round(v * 100) + '%', add = (what, how = '') => out.push([what, how]);
  for (const k in TONE_NAMES) {
    if (a.tones[k] !== b.tones[k]) add(TONE_NAMES[k], TONES[k][b.tones[k]][0].toLowerCase());
    else if (b.tones[k] === 'own' && a.hand[k] !== b.hand[k]) add(TONE_NAMES[k], `${percent(a.hand[k])} → ${percent(b.hand[k])}`);
  }
  if (a.ev !== b.ev) add('Ekspozycja', `${evText(a.ev)} → ${evText(b.ev)} EV`);
  if (!out.length && JSON.stringify(a.v) !== JSON.stringify(b.v)) add('Światło');
  const luts = lutStep(a.c, b.c);
  if (luts) add(...luts);
  // siła każdego LUT-u osobno, a w mieszance siła całości i proporcje
  const [was, now] = [lutsOf(a.c), lutsOf(b.c)];
  if (!luts) now.forEach((l, i) => { if (was[i]?.power !== l.power) add(b.c.mix ? i ? 'Proporcje LUT-ów' : 'Siła mieszanki' : now.length > 1 ? `Siła: ${lookName(l.style)}` : HUES.power[0], `${pct(was[i]?.power ?? 1)} → ${pct(l.power)}`); });
  for (const k in HUES) if (!isPart(k) && a.c[k] !== b.c[k]) add(HUES[k][0], `${hueText(k, a.c[k])} → ${hueText(k, b.c[k])}`);
  const [low, high] = [levelsOf(a), levelsOf(b)];
  for (const [i, k] of [0, 1].flatMap(i => Object.keys(FX).map(k => /** @type {[number, string]} */ ([i, k])))) {
    const x = low[i]?.[k], y = high[i]?.[k], f = { ...FX[k], name: FX[k].name + (i ? ' (numer 2)' : '') }, from = out.length;
    if (!!x?.on !== !!y?.on) { add(f.name, y?.on ? 'włączone' : 'wyłączone'); continue; }
    if (!y?.on) continue;
    if (x.kind !== y.kind) add(f.name, `${f.kinds[x.kind]} → ${f.kinds[y.kind]}`);
    if (x.color !== y.color) add(f.name, `${f.colors[x.color]} → ${f.colors[y.color]}`);
    if ((x.layout ?? 0) !== (y.layout ?? 0)) add(f.name, 'inny układ');
    for (const [n, t] of f.sliders) if (x[n] !== y[n]) add(`${f.name}: ${t.toLowerCase()}`, `${pct(x[n])} → ${pct(y[n])}`);
    // kilka suwaków naraz to wczytany efekt
    if (out.length - from > 1) out.splice(from, out.length, [f.name, 'nowe ustawienia']);
  }
  for (const s of [...cardSteps(a.page, b.page, 'page'), ...cardSteps(a.card, b.card, 'back'), ...noteSteps(a.note, b.note)]) add(...s);
  if (a.strength !== b.strength) add('Siła presetu', `${pct(a.strength)} → ${pct(b.strength)}`);
  return out.length === 1 ? out[0] : out.length ? ['Kilka zmian', out.map(o => o[0]).join(', ')] : ['Zmiana', ''];
}

/** Zaczyna historię otwartego zdjęcia i dokłada do niej to, co zapisano wcześniej. */
function startPast(old) {
  const mine = L, now = { at: Date.now(), light: { ...L.v }, ...looked(), ...(L.raw && { raw: { ...L.raw } }) };
  L.steps = [{ at: 0, what: 'Oryginał', how: 'zdjęcie bez korekty', light: { ...FLAT }, color: { ...DULL } }];
  if (L.recipe) { const { light, color, effects, raw } = L.recipe.edit, look = { ...(raw && { raw }), light: { ...FLAT, ...light }, color: { ...DULL, ...color }, ...(effects && { effects }) }; L.steps.push({ at: 0, what: 'Zapisana kopia', how: fixWords(look) || 'bez korekty', ...look }); }
  if (old && !S.work) L.steps.push({ ...now, what: 'Zapisane ustawienia', how: fixWords({ light: now.light, color: now.color, effects: now.effects, raw: now.raw }) });
  const first = L.steps.length;
  L.step = first - 1;
  invoke('steps', { turn: S.turn, id: L.id }).then(got => {
    if (L !== mine || !got?.length) return;
    // ustawienia mogły się zmienić poza tym oknem, na przykład dla wielu zdjęć naraz
    const last = mine.steps[first - 1], all = canon(got.at(-1)) === canon(last) ? got : [...got, { ...last, at: Date.now(), what: S.work ? 'Zapisana kopia' : old ? 'Zmienione poza korektą' : 'Bez korekty', how: old ? last.how : 'poprawkę usunięto albo zapisano w kopii' }];
    const calm = mine.steps.length === first;
    mine.step = Math.max(0, mine.step + all.length - first);
    mine.steps = [...all, ...mine.steps.slice(first)];
    drawPast();
    if (calm) wearPast(all.at(-1).state);
  }).catch(e => report('historia zmian: ' + e));
}
/** Preset z poprzedniego otwarcia: znów jest podświetlony i drugi klik zdejmuje go tak samo jak wtedy. Zdjęcie się nie zmienia. */
function wearPast(state) {
  if (!state) return;
  const was = canon(takeStep()), { c, fx, rest, level, strength } = L, old = { c, fx, rest, level, strength, preset: null, clean: null, under: null };
  let ok = false;
  try {
    const to = JSON.parse(state);
    if (typeof to.preset === 'string') Object.assign(L, Object.fromEntries(Object.keys(old).map(k => [k, to[k]])));
    // stan musi dawać dokładnie to, co jest na zdjęciu
    ok = !!L.preset && canon(takeStep()) === was;
  } catch (e) { report('preset z historii: ' + e); }
  if (!ok) { Object.assign(L, old); return; }
  L.start = allNow();
  dropLost();
  drawLight();
  if (L.tab === 'color') drawSheet();
}
/** Własny preset mógł zniknąć z programu, odkąd zdjęcie go dostało. Wtedy zostaje sam wygląd. */
function dropLost() { if (L.ownRead && L.preset && !presetOf(L.preset)) Object.assign(L, { preset: null, clean: null, under: null }); }

/** Po każdej zmianie. Krok powstaje dopiero, gdy ustawienie się ustali, więc ruch suwaka to jeden krok. */
function track() {
  const mine = L;
  clearTimeout(L.noting);
  L.noting = setTimeout(() => { if (L === mine) mine.sliding ? track() : addStep(); }, 400);
}
function addStep() {
  clearTimeout(L.noting); L.noting = 0;
  const next = takeStep(), cur = L.steps[L.step], why = L.why;
  L.why = '';
  // wyłączony efekt albo wybrana zakładka to nie krok, ale po powrocie ma być tak samo
  if (canon(next) === canon(cur)) { if (L.step) cur.state = next.state; return; }
  [next.what, next.how] = why ? [why, ''] : describe(stepState(cur), stepState(next));
  const before = L.steps[L.step - 1];
  // kilka szybkich ruchów tym samym suwakiem to też jeden krok
  if (!why && before && L.fresh === cur && L.step === L.steps.length - 1 && cur.what === next.what && next.how.includes('→') && next.at - cur.at < 1500) {
    if (canon(next) === canon(before)) { L.steps.pop(); L.step--; return drawPast(); }
    [next.what, next.how] = describe(stepState(before), stepState(next));
    L.step--;
  }
  L.fresh = next;
  // nowa zmiana po cofnięciu zastępuje cofnięte kroki
  L.steps = [...L.steps.slice(0, L.step + 1), next];
  L.step++;
  drawPast();
}
/** Zapisuje krok, który jeszcze czeka na ustalenie. */
const settleStep = () => { if (L.noting) addStep(); };
function goStep(i, said = '') {
  settleStep();
  if (!L.steps[i] || i === L.step) return;
  const to = stepState(L.steps[i]);
  if (to.raw && !L.canRaw) { L.said = 'Nie ma już pliku RAW tego zdjęcia, więc nie da się wrócić do tego kroku.'; return drawLight(); }
  L.step = i;
  takeState(to); Object.assign(L, { said, why: '' });
  if (to.raw) readRaw();
  L.seq++; L.hues++;
  drawLight(); previewLight();
  if (L.tab === 'color') drawSheet();
}
const undoStep = () => { settleStep(); const s = L.steps[L.step]; if (L.step) goStep(L.step - 1, `Cofnięto: ${s.what}.`); };
const redoStep = () => { settleStep(); const s = L.steps[L.step + 1]; if (s) goStep(L.step + 1, `Ponowiono: ${s.what}.`); };
/** Historia zostaje przy zdjęciu razem z ustawieniami. */
async function keepPast(mine) {
  const all = mine.steps.slice(0, mine.step + 1).map(({ at, what, how, light, color, effects, raw, state }, i) => ({ at, what: what.slice(0, 200), how: how.slice(0, 200), light, color, ...(effects && { effects }), ...(raw && { raw }), ...(i === mine.step && mine.preset && state && new Blob([state]).size <= STATE_MOST && { state }) }));
  try { await invoke('keep_steps', { turn: S.turn, id: mine.id, steps: all.length > PAST ? [all[0], ...all.slice(1 - PAST)] : all }); } catch (e) { report('zapis historii: ' + e); }
}

const clock = at => { const d = new Date(at), two = v => String(v).padStart(2, '0'); return !at ? '' : d.toDateString() === new Date().toDateString() ? `${two(d.getHours())}:${two(d.getMinutes())}` : `${two(d.getDate())}.${two(d.getMonth() + 1)}`; };
function drawPast() {
  const n = L.steps.length - 1;
  $('stepUndo').disabled = $('pastUndo').disabled = !L.step;
  $('stepRedo').disabled = $('pastRedo').disabled = L.step >= n;
  $('stepUndo').title = L.step ? `Cofnij: ${L.steps[L.step].what} (Ctrl+Z)` : 'Nie ma czego cofnąć';
  $('stepRedo').title = L.step < n ? `Ponów: ${L.steps[L.step + 1].what} (Ctrl+Y)` : 'Nie ma czego ponowić';
  $('pastCount').textContent = n || '';
  if (!$('past').open) return;
  $('pastOf').textContent = S.shots[L.id].name;
  const all = L.steps.map((s, i) => [s, i]).reverse();
  put($('pastAll'), all.map(([s, i]) => `<button data-step="${i}" style="--q:${photoAspect(L.id).toFixed(4)}"><span class="shot"></span><span class="txt"><b>${esc(s.what)}</b><small>${esc(s.how)}</small></span><time>${clock(s.at)}</time></button>`).join(''));
  for (const b of $('pastAll').children) {
    const i = +b.dataset.step, p = L.shots.get(canon(L.steps[i]));
    b.setAttribute('aria-current', i === L.step); b.classList.toggle('later', i > L.step);
    b.title = i === L.step ? 'To jest teraz na zdjęciu' : i > L.step ? 'Cofnięte. Kliknij, żeby przywrócić' : 'Wróć do tego kroku';
    b.querySelector('.shot').style.background = p ? shotOf(p) : '';
  }
}
/** Miniatury kroków, których jeszcze nie ma. */
async function shootPast() {
  const mine = L;
  if (mine.shooting) return;
  mine.shooting = true;
  try {
    for (;;) {
      const need = new Map(mine.steps.map(s => [canon(s), s]).reverse());
      for (const k of mine.shots.keys()) need.delete(k);
      // na jednym arkuszu są kroki z tego samego pliku
      const raw = need.values().next().value?.raw ?? null, part = [...need].filter(([, s]) => JSON.stringify(s.raw ?? null) === JSON.stringify(raw)).slice(0, SHEET);
      if (!part.length || !$('past').open) break;
      const b = await invoke('look_sheet', { turn: S.turn, id: mine.id, raw: mine.canRaw ? raw : null, light: { ...FLAT }, tiles: part.map(([, s]) => ({ preset: null, light: s.light, color: s.color, effects: s.effects ?? { seed: 0 }, zoom: 1 })) });
      if (L !== mine) return;
      const src = URL.createObjectURL(new Blob([b], { type: 'image/jpeg' }));
      part.forEach(([k], i) => mine.shots.set(k, { src, i, n: part.length }));
      drawPast();
    }
  } catch (e) { report('miniatury historii: ' + e); }
  mine.shooting = false;
}
function openPast() {
  settleStep();
  $('past').showModal(); drawPast(); shootPast();
  $('pastAll').querySelector('[aria-current=true]')?.scrollIntoView({ block: 'nearest' });
}

for (const [id, i] of [['stepUndo', 'undo'], ['stepRedo', 'redo'], ['pastUndo', 'undo'], ['pastRedo', 'redo'], ['pastOpen', 'past']]) $(id).insertAdjacentHTML('afterbegin', icon(i));
$('past').addEventListener('click', e => {
  e.stopPropagation();
  const b = e.target.closest('button');
  if (e.target === $('past') || b?.id === 'pastClose') return $('past').close();
  if (!b || !L || L.wait) return;
  if (b.id === 'pastUndo') undoStep(); else if (b.id === 'pastRedo') redoStep(); else if (b.dataset.step) goStep(+b.dataset.step);
});
// ruch suwaka od naciśnięcia do puszczenia to jeden krok
$('light').addEventListener('pointerdown', e => { if (L && e.target.type === 'range') L.sliding = true; });
for (const t of ['pointerup', 'pointercancel']) window.addEventListener(t, () => { if (L?.sliding) { L.sliding = false; if (L.noting) track(); } }, true);
