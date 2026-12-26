'use strict';
/**
 * Poprawki do zatwierdzenia: kadr, światło, kolor i znak wodny. Program pokazuje je na zdjęciu, a plik na dysku
 * zmienia się dopiero po zatwierdzeniu, dla wielu zdjęć naraz: jako kopie albo w miejscu oryginałów.
 */
const flatLight = l => !l || Object.values(l).every(v => !v);
/** Które rzeczy zmienia poprawka. */
const hasCrop = e => !!e?.crop, hasLook = e => !!e && (!flatLight(e.light) || !!e.color && !dull(e.color) || fxOf(e).length > 0);
const emptyEdit = e => !hasCrop(e) && !hasLook(e) && !e?.sign;
const fixed = () => Object.keys(S.edits).map(Number);
/** Znak wodny czeka w poprawkach albo jest już na stałe w pliku. Pliki z wersji 0.8.0 poznajemy po nazwie. */
const hasSign = id => !!S.edits[id]?.sign || inFile(id);
const inFile = id => !!S.shots[id].signed || SAYS_SIGN.test(S.shots[id].name);
/** `said`: nazwa wersji już mówi o znaku. Na małym zdjęciu wystarcza ikona. */
const signTag = (id, said, small) => hasSign(id) && !said ? `<span class="tag signed${small ? ' letter' : ''}" role="img" aria-label="Ma znak wodny" title="Ma znak wodny">${icon('sign')}${small ? '' : 'Ze znakiem'}</span>` : '';
const fixTag = id => S.edits[id] ? '<span class="tag fixed" title="To zapisane ustawienia, plik na dysku jest bez zmian. Ocena dotyczy zdjęcia sprzed poprawki.">Z poprawką</span>' : '';

/** Różnica w EV i barwie zwykłymi słowami, np. „−0,8 EV, chłodniej”. */
function lookWords({ light: l, color: c }) {
  const ev = Math.abs(l?.exposure ?? 0) >= .05 && `${sign(l.exposure)}${decimal(Math.abs(l.exposure))} EV`;
  const r = c?.red ?? 0, b = c?.blue ?? 0, w = (c?.warm ?? 0) + (r - b) * .055, t = (c?.tint ?? 0) + (r + b) * .035;
  return [ev, w >= .05 ? 'cieplej' : w <= -.05 ? 'chłodniej' : '', t >= .08 ? 'mniej zielono' : t <= -.08 ? 'mniej różowo' : '',
    Math.abs(c?.contrast ?? 0) >= .05 && (c.contrast > 0 ? 'większy kontrast' : 'mniejszy kontrast')].filter(Boolean).join(', ');
}
function fixWords(e) {
  const c = e.color ?? {}, hue = !dull({ ...DULL, ...c, style: '' });
  return [hasCrop(e) && 'kadr', !flatLight(e.light) && 'światło' + (Math.abs(e.light.exposure) >= .05 ? ` ${sign(e.light.exposure)}${decimal(Math.abs(e.light.exposure))} EV` : ''),
    c.style && c.power && `styl „${lookName(c.style)}”`, hue && 'kolor', fxOf(e).length && `efekty: ${fxOf(e).map(k => FX[k].name.toLowerCase()).join(', ')}`, e.sign && 'znak wodny'].filter(Boolean).join(', ').replace(/^./, x => x.toUpperCase());
}

/** Obrazy zdjęcia mają nowy adres po każdej zmianie, inaczej przeglądarka pokazałaby stare. */
function changed(id) {
  S.shots[id].edited = (S.shots[id].edited ?? 0) + 1;
  delete S.ratio[id];
  S.dirty = true;
}
/** Zapamiętuje poprawki: [[id, poprawka albo null]]. Zwraca to, co było wcześniej, żeby dało się cofnąć. */
async function setEdits(changes) {
  const turn = S.turn, before = changes.map(([id]) => [id, S.edits[id] ?? null]);
  changes = changes.map(([id, e]) => [id, emptyEdit(e) ? null : e]);
  await invoke('set_edits', { turn, changes });
  if (turn !== S.turn) throw new Error('Katalog wczytano ponownie.');
  for (const [id, e] of changes) {
    if (e) S.edits[id] = e; else delete S.edits[id];
    S.skip.delete(id);
    changed(id);
  }
  return before;
}
/** To samo z komunikatem i przyciskiem „Cofnij”. */
async function applyEdits(changes, text) {
  const turn = S.turn, before = await setEdits(changes);
  say(text, 'Cofnij', async () => {
    if (turn !== S.turn) return say('Katalog wczytano ponownie, więc tej zmiany nie da się już cofnąć.'), render();
    try { await setEdits(before); say('Cofnięto ostatnią zmianę.'); render(); } catch (e) { showError(e); }
  });
}

/** Zapisuje poprawki na dysku i czeka na wynik. `one`: pojedyncze zdjęcie, więc błąd przerywa. Zwraca { done, errors, left }. */
async function approve(jobs, over, text) {
  const turn = S.turn;
  let clock = null, out;
  try {
    out = await busy(text, async () => {
      if (jobs.length > 1) {
        const stop = $('busyStop');
        stop.hidden = stop.disabled = false;
        stop.onclick = () => { stop.disabled = true; invoke('approve_stop').catch(() => {}); };
        clock = setInterval(() => invoke('approve_state').then(([n, all]) => { if (clock && all) $('busytext').textContent = `${text}: ${n} z ${all}`; }).catch(() => {}), 400);
      }
      return invoke('approve', { turn, jobs, over });
    });
  } finally { clearInterval(clock); clock = null; $('busyStop').hidden = true; }
  if (turn !== S.turn) throw new Error('Katalog wczytano ponownie. Zapisane zdjęcia są już w folderze.');
  // numer zdjęcia to jego miejsce na liście
  const done = out.filter(o => o.shot).sort((a, b) => a.shot.id - b.shot.id), errors = out.filter(o => o.error);
  for (const { id, shot } of done) {
    delete S.edits[id];
    if (over) {
      S.shots[id] = { ...shot, edited: S.shots[id].edited };
      S.charts.delete(id);
      forgetLook(id);
    } else {
      S.shots.push(shot);
      topVersion(shot.id);
    }
    changed(id);
  }
  await refresh();
  return { done, errors, left: jobs.length - out.length };
}
/** Od razu zapisuje jedno zdjęcie, bez czekania na zatwierdzenie. */
async function saveOne(id, edit, over) {
  const { done: [d], errors: [e] } = await approve([[id, edit]], over, over ? 'Nadpisuję i oceniam zdjęcie' : 'Zapisuję i oceniam kopię');
  if (e) throw e.error;
  if (!d) throw new Error('Zapis przerwano.');
  if (!over) { S.cur = d.shot.id; S.other = id; }
  say(over ? `Nadpisano ${d.rel}. Poprzednia wersja jest w Koszu Windows.` : `Zapisano kopię obok oryginału: ${d.rel}`);
}

/** Zdjęcia zaznaczone do zatwierdzenia. Odrzuconych domyślnie nie zapisujemy. */
const chosen = () => fixed().filter(id => S.skip.has(id) === (markOf(id) === 'drop'));
async function approveAll(over) {
  const ids = chosen(), n = ids.length, of = k => k === n ? n : `${k} z ${n}`;
  if (!n || pending.length) return;
  const signed = ids.filter(id => S.edits[id].sign).length;
  try {
    if (over) {
      const crowded = await invoke('approve_check', { turn: S.turn, ids });
      if (!await ask({ title: `Nadpisać ${pl(n, 'oryginał', 'oryginały', 'oryginałów')}?`, yes: 'Nadpisz oryginały', warn: true, text: [
        'Poprawione zdjęcia zajmą miejsce JPG-ów, które są teraz w folderze. RAW-y się nie zmienią.',
        ...(signed ? [{ hot: `Znak wodny zostanie na stałe na ${signed === 1 ? 'jednym zdjęciu' : signed + ' zdjęciach'}, a wersji bez znaku nie będzie już w folderze.` }] : []),
        ...(crowded ? [{ hot: 'W Koszu jest mało miejsca. Windows może usunąć z niego na stałe najstarsze pliki.' }] : []),
        'Poprzednie wersje trafią do Kosza systemu Windows.'] })) return;
    }
    const { done, errors, left } = await approve(ids.map(id => [id, S.edits[id]]), over, over ? 'Nadpisuję i oceniam zdjęcia' : 'Zapisuję i oceniam kopie');
    S.view = fixed().length ? 'fix' : S.view === 'fix' ? 'all' : S.view;
    say([over ? `Nadpisano zdjęcia: ${of(done.length)}. Poprzednie wersje są w Koszu Windows.` : `Zapisano kopie obok oryginałów: ${of(done.length)}.`,
      errors.length && `Nie udało się zapisać: ${errors.length}. ${errors[0].error}`, left && `Przerwano. Na zatwierdzenie czeka jeszcze: ${left}.`].filter(Boolean).join(' '));
    render();
  } catch (e) { showError(e); }
}
async function dropFixes() {
  const ids = fixed();
  if (!await ask({ title: `Usunąć ${pl(ids.length, 'poprawkę', 'poprawki', 'poprawek')}?`, yes: 'Usuń poprawki', warn: true, text: ['Wszystkie zdjęcia wrócą do wyglądu z plików na dysku. Zaraz po tym będzie można to cofnąć.'] })) return;
  try { await applyEdits(ids.map(id => [id, null]), 'Usunięto wszystkie poprawki.'); render(); } catch (e) { showError(e); }
}
async function fixClick(what, id) {
  if (what === 'copies') return approveAll(false);
  if (what === 'over') return approveAll(true);
  if (what === 'none') return dropFixes();
  if (what === 'stay') { S.view = 'all'; say(`Ustawienia są zapisane przy zdjęciach: ${fixed().length}. Pliki na dysku są bez zmian.`); return render(); }
  if (what === 'tick') S.skip.has(id) ? S.skip.delete(id) : S.skip.add(id);
  else if (what === 'open') { S.cur = id; topVersion(id); S.view = 'one'; }
  else if (what === 'undo') { try { await applyEdits([[id, null]], `Cofnięto poprawkę zdjęcia ${S.shots[id].name}.`); } catch (e) { return showError(e); } }
  render();
}

function renderFix(ids) {
  const on = new Set(chosen()), n = on.size;
  put($('page'), `${head(ids.length ? 'Zdjęcia z poprawkami' : 'Nie ma zdjęć z poprawkami', ids.length ? `<button class="soft" data-fix="none">Usuń wszystkie</button><button class="soft" data-fix="over"${n ? '' : ' disabled'} title="Poprzednie wersje trafią do Kosza Windows">Nadpisz oryginały</button><button class="soft" data-fix="copies"${n ? '' : ' disabled'} title="Nowe pliki obok oryginałów">Zapisz jako kopie (${n})</button><button class="main" data-fix="stay" title="Pliki zostają bez zmian, a program pamięta poprawki">Zostaw jako ustawienia</button>` : '')}
  <p class="lead">${ids.length ? 'Poprawki są już zapisane w ustawieniach zdjęć, a pliki na dysku są bez zmian. Możesz tak zostawić. Gotowe pliki powstaną, gdy zapiszesz zaznaczone jako kopie albo nadpiszesz oryginały.' : 'Popraw światło, kolor albo kadr zdjęcia i wybierz „Zapisz ustawienia”. Tu znajdziesz wszystkie takie zdjęcia.'}</p>
  <div class="review fixes">${ids.map(id => `<div class="card${on.has(id) ? '' : ' off'}">
    <div class="duo2"><img loading="lazy" decoding="async" alt="${esc(S.shots[id].name)} z poprawką" src="${url('thumb', id)}"><img class="was" loading="lazy" decoding="async" alt="" src="${url('othumb', id)}"><span class="tag">Oryginał</span>
      <button class="tick" data-fix="tick" data-id="${id}" role="checkbox" aria-checked="${on.has(id)}" aria-label="Zatwierdź ${esc(S.shots[id].name)}" title="${on.has(id) ? 'Nie zapisuj tego zdjęcia' : 'Zapisz to zdjęcie razem z innymi'}">${icon('keep')}</button></div>
    <p><b>${esc(S.shots[id].name)}</b><br><span class="dim">${esc(fixWords(S.edits[id]))}</span></p>
    ${markOf(id) === 'drop' ? '<p class="note">To zdjęcie jest odrzucone.</p>' : ''}
    <div class="twin"><button class="soft" data-fix="open" data-id="${id}">Otwórz</button><button class="soft" data-fix="undo" data-id="${id}">Cofnij poprawkę</button></div></div>`).join('')}</div>`);
}
