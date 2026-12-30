'use strict';
/**
 * Tryb programisty i praca z Claude Code: ustawienia, przygotowanie zadania, oceny, propozycje i dziennik uwag.
 * Program nie łączy się z żadnym AI. Zapisuje małe kopie w folderze, a odpowiedzi Claude wczytuje z plików.
 */
Object.assign(ICONS, {
  ai: 'M12 4l1.700 5.300L19 11l-5.300 1.700L12 18l-1.700-5.300L5 11l5.300-1.700zM19 16.500v4M17 18.500h4', up3: 'M7 11v8H4v-8zM7 11l4-7a2 2 0 0 1 2.500 2.300L13 10h5a2 2 0 0 1 2 2.400l-1.100 5A2 2 0 0 1 17 19H7',
  down3: 'M7 13V5H4v8zM7 13l4 7a2 2 0 0 0 2.500-2.300L13 14h5a2 2 0 0 0 2-2.400l-1.100-5A2 2 0 0 0 17 5H7', shield: 'M12 4l7 2.500V12c0 4-3 6.700-7 8-4-1.300-7-4-7-8V6.500z', lock: 'M6 11h12v8.500H6zM8.500 11V8a3.500 3.500 0 0 1 7 0v3', note3: 'M6 4h12v16l-6-4-6 4z',
});
/** `state` to ostatnia odpowiedź programu, `page` to otwarta strona z wynikami. @type {any} */
const AI = { state: null, clicks: 0, task: null, page: null, timer: null, seen: new Map() };
const devOn = () => localStorage.getItem('dev') === '1', aiOn = () => devOn() && localStorage.getItem('devAi') !== '0';
const KINDS_AI = { ocena: { cmd: '/ocena-zdjec', open: 'Oceny AI' }, przerobka: { cmd: '/przerob-zdjecia', open: 'Propozycje AI' }, wybor: { cmd: '/wybierz-zdjecia', open: 'Wybór na sociale' } };
/** Od takiej różnicy między AI a programem zdjęcie jest pod „Największe różnice”. */
const BIG_GAP = 15;
const aiFail = (what, e) => { report(`${what}: ${e?.stack ?? e}`); return String(e?.message ?? e); };

/* Stan i czekanie na odpowiedzi */
async function loadAi() {
  if (!aiOn()) return;
  try { AI.state = await invoke('ai_state'); } catch (e) { AI.state = null; AI.said = aiFail('AI', e); return drawDev(); }
  AI.said = '';
  for (const j of AI.state.jobs) {
    const before = AI.seen.get(j.id);
    AI.seen.set(j.id, j.ready);
    if (before == null || before >= j.ready) continue;
    if (AI.page?.job === j.id) refreshPage().catch(showError);
    // komunikat dopiero na końcu, bo porcji bywa kilkadziesiąt
    else if (j.ready === j.total) { B.sent = { text: `${KINDS_AI[j.kind].open} do sesji „${j.session}” są gotowe: ${photosWord(j.total)}`, show: () => openJob(j.id) }; }
  }
  drawDev();
  if (S.lib && !AI.page && !KO && !IM.open) renderLib();
  watchAi();
}
/** Pliki sprawdzamy tylko wtedy, gdy na coś czekamy. */
function watchAi() {
  clearTimeout(AI.timer);
  const wait = aiOn() && AI.state?.jobs.some(j => j.ready < j.total);
  AI.timer = wait ? setTimeout(() => document.hidden ? watchAi() : loadAi(), 5000) : null;
}
const jobsOf = s => aiOn() ? (AI.state?.jobs ?? []).filter(j => j.sid === s.id && j.ready) : [];
/** Pozycje w menu „Więcej” przy sesji. */
function aiMenu(s) {
  if (!aiOn()) return '';
  const last = kind => jobsOf(s).find(j => j.kind === kind), row = (a, i, t, tip) => { const b = `<button class="opt pic" data-a="${a}">${icon(i)}${t}</button>`; return tip ? `<span class="told">${b}${about(tip)}</span>` : b; };
  return `<i class="line"></i>${row(`airate:${s.id}`, 'ai', 'Oceń z AI…', 'rate')}${row(`aipick:${s.id}`, 'ai', 'Wybierz na sociale z AI…', 'pick')}${row(`airework:${s.id}`, 'ai', 'Przerób z AI…', 'rework')}${['ocena', 'wybor', 'przerobka'].map(last).filter(Boolean).map(j => row(`aiopen:${j.id}`, 'note3', `${KINDS_AI[j.kind].open}${j.kind === 'wybor' ? '' : ` (${j.ready})`}`)).join('')}`;
}

/* Ustawienia */
function drawDev() {
  const on = devOn(), use = aiOn(), s = AI.state;
  $('dev').hidden = !on;
  if (!on) return;
  $('devUse').checked = use;
  $('devParts').hidden = !use || !s;
  $('devSaid').hidden = !AI.said; $('devSaid').textContent = AI.said ?? '';
  if (!use || !s) return;
  $('devDir').textContent = parts2(s.dir).slice(-2).join('\\'); $('devDir').title = s.dir;
  for (const [id, v] of [['devFive', s.setup.five], ['devWeek', s.setup.week]]) {
    if (document.activeElement !== $(id)) $(id).value = v;
    slideAt(id);
  }
  $('devNotes').innerHTML = `${icon('note3')}Dziennik uwag (${s.notes})`;
  $('devJobsBox').hidden = !s.jobs.length;
  put($('devJobs'), s.jobs.slice(0, 12).map(j => `<div class="job"><button data-job="${j.id}"${j.ready ? '' : ' disabled'}><b>${KINDS_AI[j.kind].open}, ${esc(j.session)}</b><small>${j.ready < j.total ? `${j.ready ? `Gotowe ${j.ready} z ${j.total}` : 'Czeka na Claude Code'}` : photosWord(j.total)}, ${esc(whenJob(j.time))}</small></button><button class="x" data-forget="${j.id}" aria-label="Usuń zadanie: ${esc(j.session)}" title="Usuń zadanie i jego małe kopie">${icon('drop')}</button></div>`).join(''));
}
const whenJob = t => { const [d, h] = t.split(' '), [, m, day] = d.split('-'); return `${+day}.${m}, ${h.slice(0, 5)}`; };
function slideAt(id) {
  const i = $(id);
  $(id + 'Of').textContent = i.value + '%';
  i.style.setProperty('--at', (i.value - i.min) / (i.max - i.min));
}
async function keepLimit() {
  const { model, effort } = AI.state.setup;
  try { await invoke('ai_setup', { five: +$('devFive').value, week: +$('devWeek').value, model, effort }); await loadAi(); } catch (e) { AI.said = aiFail('próg AI', e); drawDev(); }
}
for (const id of ['devFive', 'devWeek']) { $(id).addEventListener('input', () => slideAt(id)); $(id).addEventListener('change', keepLimit); }
$('versionRow').onclick = async () => {
  if (devOn()) return;
  clearTimeout(AI.forget);
  AI.forget = setTimeout(() => { AI.clicks = 0; $('versionMore').textContent = ''; }, 4000);
  const left = 7 - ++AI.clicks;
  // dopiero po trzech kliknięciach, żeby przypadkowe niczego nie pokazało
  if (left > 0) { if (left < 5) $('versionMore').textContent = `Jeszcze ${pl(left, 'kliknięcie', 'kliknięcia', 'kliknięć')} do trybu programisty`; return; }
  AI.clicks = 0; $('versionMore').textContent = '';
  if (!await ask({ title: 'Włączyć tryb programisty?', yes: 'Włącz', text: ['W ustawieniach pojawi się część „Programista” z asystentem AI. Zwykły użytkownik nigdy jej nie zobaczy.', 'AI działa przez Twój Claude Code i jego plan, bez klucza i bez dopłat. Program tylko przygotowuje małe podglądy w folderze.'] })) return;
  localStorage.setItem('dev', '1'); localStorage.setItem('devAi', '1');
  await loadAi(); drawDev(); options(true);
  $('dev').scrollIntoView({ block: 'nearest' });
};
$('devUse').onchange = e => { localStorage.setItem('devAi', e.target.checked ? '1' : '0'); drawDev(); if (aiOn()) loadAi(); else { watchAi(); if (S.lib) renderLib(); } };
$('devOff').onclick = () => { localStorage.removeItem('dev'); clearTimeout(AI.timer); AI.state = null; drawDev(); if (S.lib) renderLib(); };
$('devPick').onclick = () => pickAi(false);
/** `log`: miejsce dziennika, a bez niego folder wymiany. */
async function pickAi(log) {
  const lost = !log && AI.state.jobs.length;
  if (lost && !await ask({ title: 'Zmienić folder wymiany?', yes: 'Zmień', text: ['Zadania z obecnego folderu znikną z listy. Same pliki w nim zostaną.'] })) return;
  try { if (await invoke('ai_folder', { log })) await loadAi(); } catch (e) { AI.said = aiFail('folder AI', e); drawDev(); if (AI.task) { AI.task.said = AI.said; drawTask(); } }
}
$('devNotes').onclick = () => { options(false); openNotes(); };
$('devJobs').onclick = async e => {
  const b = e.target.closest('button'); if (!b) return;
  if (b.dataset.job) { options(false); return openJob(b.dataset.job); }
  forgetJob(b.dataset.forget);
};
async function forgetJob(id) {
  const j = AI.state.jobs.find(x => x.id === id);
  if (!j || !await ask({ title: `Usunąć zadanie „${j.session}”?`, yes: 'Usuń', warn: true, text: ['Znikną małe kopie i odpowiedzi AI z folderu wymiany, także z dziennika ocen. Twoje zdjęcia i zapisane foldery zostaną.'] })) return false;
  try { await invoke('ai_forget', { id }); } catch (e) { showError(e); return false; }
  await loadAi();
  return true;
}

/* Przygotowanie zadania */
const AI_SCOPES = { all: ['Cała sesja', () => true], keep: ['Zostaje', p => p.mark === 'keep'], edit: ['Do edycji', p => p.mark === 'edit'], fav: ['Ulubione', p => p.fav] };
const AI_TASKS = { style: ['Jednolity styl', 'Ten sam wygląd w całej serii'], light: ['Popraw ekspozycję', 'Jasność, światła i cienie'], crop: ['Dopasuj kadry', 'Prostuje i przycina, gdy to pomaga'] };
const AI_MODELS = { haiku: 'Haiku', sonnet: 'Sonnet' }, AI_EFFORTS = { low: 'Mało', medium: 'Średnio', high: 'Dużo' };
/** Okiem jakiego fotografa. Pełne opisy są w zasadach oceniania, pod tymi samymi nazwami. */
const AI_EYES = { world: ['Świat i natura', 'W duchu National Geographic: prawda, światło, opowieść o miejscu, ludziach i przyrodzie.'], street: ['Ulica', 'Ułamek sekundy, gest i humor. Ziarno i poruszenie to nie wada.'], family: ['Rodzina', 'Szczere miny, bliskość i drobiazgi ważne po latach.'], gallery: ['Galeria', 'Pomysł, forma, cisza i nastrój. Zdjęcie nie musi się tłumaczyć.'] };
const AI_COUNTS = { 1: '1', 3: '3', 5: '5', 10: '10', 20: '20', 50: '50', 100: '100' };
/** Najwięcej, ile można wpisać. Tyle samo przyjmuje program. */
const MOST_PICKS = 200;
/** Tyle zdjęć mieści jeden wpis na Instagramie. */
const ONE_POST = 20;
const AI_WORDS = { przerobka: ['Własnymi słowami, jeśli chcesz', 'Np. jednolite retro, jak ze starego filmu'], wybor: ['Temat wpisu', 'Np. spokojny poranek nad wodą. Bez tematu AI wybierze najmocniejsze zdjęcia.'] };
/** Przerobić da się tylko JPG, a kolaży nie ruszamy. */
const forAi = (t, k = t.scope) => t.s.photos.filter(p => !p.collage && (t.kind !== 'przerobka' || p.jpg) && AI_SCOPES[k][1](p));
async function openTask(s, kind) {
  if (!s) return;
  if (!AI.state) await loadAi();
  if (!AI.state) return showError(AI.said || 'Nie udało się przygotować folderu dla AI.');
  const { model, effort, eye } = AI.state.setup, t = AI.task = { s, kind, scope: 'all', model, effort, eye, count: 5, tasks: { style: true, light: true, crop: false }, words: '', rules: '', said: '', wait: false, done: null };
  if (kind === 'przerobka' && forAi(t, 'keep').length) t.scope = 'keep';
  $('aiWords').value = '';
  if (kind !== 'ocena') { $('aiWordsName').textContent = AI_WORDS[kind][0]; $('aiWords').placeholder = AI_WORDS[kind][1]; }
  drawTask();
  $('aiTask').showModal();
  if (kind === 'ocena') loadRules();
}
async function loadRules() {
  try { const text = await invoke('ai_rules'); if (AI.task) { AI.task.rules = text; drawTask(); } } catch (e) { aiFail('zasady oceniania', e); }
}
/** Zasady bez znaczników: nagłówki pogrubione, reszta zwykłym tekstem. */
const plainRules = text => text.split('\n').map(x => x.trim()).filter(x => x && !x.startsWith('# ')).map(x => x.startsWith('#') ? `<b>${esc(x.replace(/^#+\s*/, ''))}</b>` : `<p>${esc(x.replace(/[*`]/g, ''))}</p>`).join('');
const segAi = (key, all, now, off = k => !k) => `<div class="lseg" role="group" aria-label="${key}">${Object.entries(all).map(([k, t]) => `<button data-${key}="${k}" aria-pressed="${k === now}"${off(k) ? ' disabled' : ''}>${Array.isArray(t) ? t[0] : t}</button>`).join('')}</div>`;
const copyRow = (text, under, what) => `<div class="cmd">${icon('next')}<span><b>${esc(text)}</b><small>${under}</small></span><button class="soft" data-copy="${what}">Kopiuj</button></div>`;
const countWords = n => `Najwyżej tyle. Gdy pasuje mniej, AI wybierze mniej.${n > ONE_POST ? ` To wybór na album: jeden wpis na Instagramie mieści ${ONE_POST}.` : ''}`;
function drawTask() {
  const t = AI.task; if (!t) return;
  const rate = t.kind === 'ocena', pick = t.kind === 'wybor', n = forAi(t).length, name = esc(t.s.name), own = AI.state.own, cmd = KINDS_AI[t.kind].cmd, many = n > 1000;
  $('aiTaskTitle').innerHTML = `${icon('ai')}<span>${t.done ? 'Zadanie jest gotowe' : rate ? 'Przygotuj do oceny AI' : pick ? 'Wybierz na sociale' : 'Zadanie dla AI'}</span>${t.done ? '' : about(rate ? 'rate' : pick ? 'pick' : 'rework')}`;
  $('aiForm').hidden = !!t.done; $('aiDone').hidden = !t.done;
  $('aiWordsBox').hidden = rate;
  if (t.done) {
    put($('aiDone'), `<ol><li><b>Otwórz Claude Code w folderze wymiany.</b><p class="dim">W wierszu poleceń wklej te dwa wiersze. W aplikacji Claude wybierz ten folder jako miejsce pracy.</p>${copyRow('claude', esc(AI.state.dir), 'start')}<p class="dim">Za pierwszym razem Claude zapyta, czy ufasz temu folderowi. Potwierdź, bo od tego zależy pilnowanie limitu i zdjęć.</p><p class="dim"><b>Masz tu już otwartego Claude?</b> Wpisz od razu polecenie z punktu 2. Uruchom go od nowa tylko po zmianie modelu albo wysiłku.</p></li><li><b>Wpisz polecenie.</b>${copyRow(cmd, `${photosWord(t.done.n)} z sesji „${name}”`, 'cmd')}</li><li><b>Wróć tutaj.</b><p class="dim">Wyniki wczytają się same po każdej porcji. Znajdziesz je w ustawieniach oraz pod „Więcej” przy sesji.</p></li></ol>`);
  } else {
    const scopes = `<div class="fld"><b>Które zdjęcia</b>${segAi('scope', AI_SCOPES, t.scope, k => !forAi(t, k).length)}<small>${n ? `${photosWord(n)} z sesji „${name}”. Innych AI nie zobaczy.` : 'Nie ma tu takich zdjęć.'}</small></div>`;
    const file = (title, under, act, label) => `<div class="file">${icon('note3')}<span><b>${title}</b><small>${under}</small></span><button class="soft" data-do="${act}">${label}</button></div>`;
    const how = `<div class="fld"><b>Model${about('model')}</b>${segAi('model', AI_MODELS, t.model)}<small>${pick ? 'Haiku ogląda zdjęcia najtaniej, Sonnet dokładniej. Ostateczny wybór i kolejność zawsze robi Sonnet.' : 'Haiku zużywa najmniej limitu. Sonnet jest dokładniejszy.'}</small></div><div class="fld"><b>Ile ma myśleć${about('effort')}</b>${segAi('effort', AI_EFFORTS, t.effort)}<small>Więcej myślenia to dłuższe czekanie i więcej limitu.</small></div>`;
    const eye = `<div class="fld"><b>Okiem jakiego fotografa${about('eye')}</b>${segAi('eye', AI_EYES, t.eye)}<small>${AI_EYES[t.eye][1]}</small></div>`;
    put($('aiLeft'), scopes + (pick ? `<div class="fld"><b>Ile zdjęć wybrać</b><div class="many1">${segAi('count', AI_COUNTS, String(t.count))}<input id="aiCount" type="text" inputmode="numeric" maxlength="3" autocomplete="off" placeholder="Inna" aria-label="Inna liczba, od 1 do ${MOST_PICKS}" title="Wpisz liczbę od 1 do ${MOST_PICKS}" value="${AI_COUNTS[t.count] ? '' : t.count}"></div><small id="aiCountSaid">${countWords(t.count)}</small></div>${eye}` : rate ? eye + how + `<div class="fld"><b>Zapis w plikach${about('log')}</b>${file('Dziennik AI', AI.state.log === AI.state.dir ? 'W folderze wymiany' : esc(parts2(AI.state.log).slice(-2).join('\\')), 'log', 'Zmień…')}<small>Oceny i opisy, liczby programu, rady i Twoje kciuki.</small></div>`
      : `<div class="fld"><b>Co ma zrobić</b><div class="todo">${Object.entries(AI_TASKS).map(([k, [a, b]]) => `<button data-todo="${k}" aria-pressed="${t.tasks[k]}"><i>${icon('keep')}</i><span><b>${a}</b><small>${b}</small></span></button>`).join('')}</div></div>`));
    const face = [...forAi(t)].slice(0, 3).map(p => `<img alt="" src="${pic(p)}">`).join('');
    put($('aiRight'), rate ? `<div class="fld"><b>Umiejętność${about('rules')}</b>${file('Ocena zdjęć.md', own ? 'Twoja wersja' : 'Domyślna, dołączona do programu', 'rules', 'Edytuj')}</div><div class="rules">${plainRules(t.rules)}</div>`
      : pick ? `${how}<div class="fld"><b>Co dostaniesz</b><small>Zdjęcia w kolejności publikacji, z najmocniejszymi na początku i krótkim uzasadnieniem. Kolejność możesz zmienić. Potem jednym kliknięciem skopiujesz je do schowka albo folderu lub zrobisz z nich kolaż. Program niczego nie publikuje.</small></div>`
      : `<div class="fld"><b>Gdzie program zapisze</b><div class="where"><div><span class="pics3">${face}</span><b>${icon('lock')}<span>${name}</span></b><small>Zostaje bez zmian</small></div><div class="new"><span class="pics3">${face}</span><b>${icon('add')}<span>${name} AI</span></b><small>Kopia z przerobionymi</small></div></div></div>${how}`);
  }
  $('aiSaid').textContent = many ? 'Jedno zadanie może mieć najwyżej 1000 zdjęć.' : t.said; $('aiSaid').hidden = !many && !t.said;
  $('aiFoot').innerHTML = t.done ? '' : `Bez dopłat, najwyżej <b>${AI.state.setup.five}% limitu 5 godzin</b>.<br>${rate || pick ? 'Oceny programu i Twoje oznaczenia zostają bez zmian.' : 'Wynik najpierw obejrzysz, a zapis będzie na końcu.'}`;
  $('aiNo').textContent = t.done ? 'Pokaż folder' : 'Anuluj';
  $('aiGo').className = t.done ? 'main' : 'main green';
  $('aiGo').innerHTML = t.done ? 'Gotowe' : `${icon('ai')}Przygotuj ${photosWord(n)}`;
  $('aiGo').disabled = !t.done && (t.wait || !n || many || t.kind === 'przerobka' && !Object.values(t.tasks).some(Boolean));
}
async function sendTask() {
  const t = AI.task, ids = forAi(t).map(p => p.id);
  t.wait = true; t.said = ''; drawTask();
  try {
    const id = await overBox('aiTask', () => busyMany('Przygotowuję małe kopie, gotowe', ids.length, () => invoke('ai_prepare', { order: { kind: t.kind, ids, words: t.kind === 'ocena' ? '' : $('aiWords').value, tasks: t.tasks, model: t.model, effort: t.effort, eye: t.eye, count: t.count } })));
    t.done = { id, n: ids.length };
    await loadAi();
    t.done.n = AI.state?.jobs.find(j => j.id === id)?.total ?? ids.length;
  } catch (e) { t.said = aiFail('zadanie AI', e); }
  t.wait = false;
  drawTask();
}
async function copyText(b, text) {
  try { await navigator.clipboard.writeText(text); b.textContent = 'Skopiowano'; setTimeout(() => { if (b.isConnected) b.textContent = 'Kopiuj'; }, 1500); } catch (e) { AI.task.said = 'Nie udało się skopiować. ' + aiFail('schowek', e); drawTask(); }
}
/** Wpisana liczba. Pole zostaje to samo, żeby nie uciekł z niego kursor. */
$('aiTask').addEventListener('input', e => {
  const i = e.target; if (i.id !== 'aiCount' || !AI.task) return;
  const n = Math.min(MOST_PICKS, +i.value.replace(/\D/g, ''));
  i.value = n || '';
  if (n) AI.task.count = n;
  for (const b of $('aiLeft').querySelectorAll('[data-count]')) b.setAttribute('aria-pressed', +b.dataset.count === AI.task.count);
  $('aiCountSaid').textContent = countWords(AI.task.count);
  $('aiLeft')._html = null;
});
// puste pole wraca do liczby, która obowiązuje
$('aiTask').addEventListener('change', e => { if (e.target.id === 'aiCount' && AI.task) e.target.value = AI_COUNTS[AI.task.count] ? '' : AI.task.count; });
$('aiTask').addEventListener('click', e => {
  const b = e.target.closest('button'), t = AI.task; if (!b || !t || b.disabled || b.id === 'busyStop') return;
  if (b.id === 'aiNo') { if (t.done) invoke('ai_open', { what: 'dir' }).catch(x => { t.said = aiFail('folder AI', x); drawTask(); }); else $('aiTask').close(); return; }
  if (b.id === 'aiGo') { if (t.done) $('aiTask').close(); else sendTask(); return; }
  const d = b.dataset;
  if (d.copy) return copyText(b, d.copy === 'cmd' ? KINDS_AI[t.kind].cmd : `cd "${AI.state.dir}"\nclaude`);
  if (d.do === 'log') return pickAi(true).then(() => drawTask());
  if (d.do === 'rules') return invoke('ai_open', { what: 'rules' }).catch(x => { t.said = aiFail('zasady oceniania', x); drawTask(); });
  if (d.scope) t.scope = d.scope;
  if (d.model) t.model = d.model;
  if (d.effort) t.effort = d.effort;
  if (d.eye) t.eye = d.eye;
  if (d.count) t.count = +d.count;
  if (d.todo) t.tasks[d.todo] = !t.tasks[d.todo];
  drawTask();
});
$('aiTask').addEventListener('cancel', e => { if (AI.task?.wait) e.preventDefault(); });
$('aiTask').addEventListener('close', () => { if ($('aiTask').open) return; if (AI.task?.wait) return $('aiTask').showModal(); AI.task = null; });
// po powrocie z notatnika widać nowe zasady
window.addEventListener('focus', () => { if (AI.page && AI.page.kind !== 'uwagi') refreshPage().catch(e => aiFail('wyniki AI', e)); if (AI.task?.kind === 'ocena' && !AI.task.done && !AI.task.wait) loadAi().then(loadRules); });

/* Strony z wynikami */
const aiPage = $('aiPage');
/** Otwiera wyniki zadania. */
async function openJob(id) {
  const j = AI.state?.jobs.find(x => x.id === id);
  if (!j) return;
  await showPage({ kind: j.kind, job: id, rows: [], view: 'best', lesson: null, off: new Set(), art: new Map() });
}
const openNotes = () => showPage({ kind: 'uwagi', rows: [], part: '', good: false, art: new Map() });
async function showPage(p) {
  closePage();
  AI.page = p;
  try { await refreshPage(); } catch (e) { AI.page = null; return showError(e); }
  lib.inert = true;
  aiPage.hidden = false;
  aiPage.scrollTop = 0;
  aiPage.focus();
}
function closePage() {
  const p = AI.page; if (!p) return;
  AI.page = null;
  p.watch?.disconnect();
  for (const u of p.art.values()) if (typeof u === 'string') URL.revokeObjectURL(u);
  lib.inert = false;
  aiPage.hidden = true;
  put(aiPage, '');
  if (S.lib) renderLib();
}
async function refreshPage() {
  const p = AI.page, rows = await (p.kind === 'uwagi' ? invoke('ai_notes') : invoke({ ocena: 'ai_scores', wybor: 'ai_picks' }[p.kind] ?? 'ai_plans', { id: p.job })), lesson = p.kind === 'ocena' ? await invoke('ai_lesson', { id: p.job }) : null;
  if (AI.page !== p) return;
  p.rows = p.kind === 'wybor' ? inOwnOrder(p.job, rows) : rows; p.lesson = lesson; p.first = rows.map(r => r.nr);
  drawAiPage();
}
const jobNow = () => AI.state?.jobs.find(j => j.id === AI.page?.job);
const face2 = id => { const p = B.byId?.get(id); return p ? `<img loading="lazy" decoding="async" alt="" src="${pic(p)}">` : `<span class="none">${icon('title')}</span>`; };
const whole2 = v => v == null ? '–' : Math.round(v);
const thumbs = (good, key, part = '') => `<span class="judge">${[[true, 'up3', 'Trafne'], [false, 'down3', 'Nietrafne']].map(([v, i, t]) => `<button data-${key}="${part}${v ? 1 : 0}" aria-pressed="${good === v}" aria-label="${t}" title="${t}">${icon(i)}</button>`).join('')}</span>`;
const top2 = (title, under, right) => `<div class="ends"><div><h1>${title}</h1><p class="dim">${under}</p></div>${right}</div>`;
const closer = `<button class="soft ic" data-p="close" aria-label="Zamknij" title="Zamknij (Esc)">${icon('drop')}</button>`;
function drawAiPage() {
  const p = AI.page; if (!p) return;
  const top = aiPage.querySelector('main')?.scrollTop ?? 0;
  aiPage.className = p.kind;
  put(aiPage, { ocena: scoresPage, przerobka: plansPage, wybor: picksPage, uwagi: notesPage }[p.kind](p));
  aiPage.querySelector('main').scrollTop = top;
  if (p.kind === 'wybor') drawNumbers(p);
  if (p.kind !== 'uwagi') watchViews(p);
}
const left2 = j => j && j.ready < j.total ? ` Gotowe ${j.ready} z ${j.total}, reszta wczyta się sama.` : '';

/** Trzy oddzielne części oceny. Można pokazać wszystkie albo wybrane. */
const AI_PARTS = { photo: 'Zdjęcie', tech: 'Technika', fixes: 'Co poprawić' }, PART_AT = { photo: 0, tech: 1, fixes: 2 };
const shownParts = () => { const on = (localStorage.getItem('aiParts') ?? '').split(' ').filter(k => AI_PARTS[k]); return on.length ? on : Object.keys(AI_PARTS); };
const FIX_WORDS = { kadr: 'Kadr', poziom: 'Poziom', ekspozycja: 'Ekspozycja', kontrast: 'Kontrast', kolor: 'Kolor', styl: 'Styl', inne: 'Inne' };
const gapOf = r => r.program && r.tech != null ? Math.abs(r.tech - r.program.razem) : 0;
/** „Dobre mimo wad”: świetne zdjęcia, które program ocenił dużo niżej. */
const AI_VIEWS = {
  best: ['Najlepsze', () => true, (a, b) => (b.photo ?? b.tech) - (a.photo ?? a.tech)],
  gems: ['Dobre mimo wad', r => r.photo >= 70 && r.program && r.photo - r.program.razem >= BIG_GAP, (a, b) => b.photo - b.program.razem - (a.photo - a.program.razem)],
  gaps: ['Największe różnice', r => gapOf(r) >= BIG_GAP, (a, b) => gapOf(b) - gapOf(a)],
  fix: ['Do poprawienia', r => r.fixes.length > 0, (a, b) => (b.photo ?? 0) - (a.photo ?? 0)],
};
function scoresPage(p) {
  const j = jobNow(), on = shownParts(), [, fits, order] = AI_VIEWS[p.view], list = p.rows.filter(fits).sort((a, b) => order(a, b) || a.nr - b.nr);
  const PART = {
    photo: r => r.photo == null ? '' : `<b class="num">${whole2(r.photo)}</b><div><h3>Zdjęcie</h3><p>${esc(r.story)}</p></div>`,
    tech: r => r.tech == null ? '' : `<b class="num">${whole2(r.tech)}</b><div><h3>Technika${r.program ? ` <small${gapOf(r) >= BIG_GAP ? ' class="far"' : ''} title="Ostrość ${whole2(r.program.ostrosc)}, ekspozycja ${whole2(r.program.ekspozycja)}">program dał ${whole2(r.program.razem)}</small>` : ''}</h3><p>${esc(r.reason)}</p></div>`,
    fixes: r => r.fixes.length ? `<b class="num">${icon('crop')}</b><div><h3>Co poprawić</h3>${r.fixes.map(f => `<p><b>${FIX_WORDS[f.co]}.</b> ${esc(f.rada)}</p>`).join('')}</div>` : '',
  };
  const card = r => `<article class="row" data-nr="${r.nr}"><button class="see" data-p="big:${r.nr}" aria-label="Powiększ ${esc(r.name)}" title="${esc(r.name)}"><img alt="" data-view="${r.nr}:0"></button><div>${on.map(k => [k, PART[k](r)]).filter(x => x[1]).map(([k, html]) => `<section${k === 'photo' ? ' class="story"' : ''}>${html}${thumbs(r.mine[PART_AT[k]], 'mine', k + ':')}</section>`).join('') || '<p class="dim">Tej części AI tu nie napisało.</p>'}</div></article>`;
  const l = p.lesson, eye = j?.eye ? `, okiem: ${AI_EYES[j.eye][0]}` : '', judged = p.rows.flatMap(r => r.mine.filter(m => m != null)), good = judged.filter(Boolean).length;
  const lesson = l ? `${l.good ? `<p>${esc(l.good)}</p>` : ''}${l.work.map(w => `<div class="entry"><b>${esc(w.topic)}</b><p>${esc(w.advice)}</p>${w.photos.length ? `<div class="shots6">${w.photos.map(nr => `<button class="see" data-p="big:${nr}" aria-label="Powiększ przykład ${nr}">${face2(l.ids[nr])}</button>`).join('')}</div>` : ''}</div>`).join('') || '<p class="dim">Nic się nie powtarza na tyle, żeby to ćwiczyć.</p>'}`
    : `<p class="dim">${j && j.ready < j.total ? 'Pojawi się, gdy AI obejrzy całą sesję.' : 'W tym zadaniu AI tego nie napisało. Wpisz w Claude jeszcze raz /ocena-zdjec, a dopisze samo podsumowanie.'}</p>`;
  return `<main>${top2('Oceny AI', `${esc(j?.session)}, ${photosWord(p.rows.length)}${eye}.${left2(j)}`, '')}
    <div class="bars2"><div class="lseg" role="group" aria-label="Kolejność">${Object.entries(AI_VIEWS).map(([k, [t, f]]) => { const n = p.rows.filter(f).length; return `<button data-p="view:${k}" aria-pressed="${p.view === k}"${n || p.view === k ? '' : ' disabled'}>${t}${k === 'best' ? '' : ` (${n})`}</button>`; }).join('')}</div>
      <div class="show3" role="group" aria-label="Co pokazać"><span class="dim">Pokaż</span>${Object.entries(AI_PARTS).map(([k, t]) => `<button data-p="show:${k}" aria-pressed="${on.includes(k)}">${icon('keep')}${t}</button>`).join('')}</div></div>
    ${list.map(card).join('') || '<p class="dim none">Nie ma tu takich zdjęć.</p>'}</main>
  <aside class="panel"><div class="ends"><div><h2>Nad czym popracować</h2></div>${closer}</div>
    <div class="entries">${lesson}</div>
    <p class="dim">${judged.length ? `Twoje kciuki, trafne: ${good}, nietrafne: ${judged.length - good}.` : 'Kciukiem zaznaczasz, czy AI ma rację.'} Oceny, rady i kciuki są w pliku Dziennik AI.</p><button class="soft" data-p="log">${icon('dir')}Pokaż dziennik w folderze</button><button class="main" data-p="export">Zapisz do poprawek…</button>${p.said ? `<p class="note" role="status">${esc(p.said)}</p>` : ''}</aside>`;
}

/** Tyle zdjęć widać w dużym wpisie, zanim ktoś go otworzy. */
const FRONT = 5;
/** Kolejność ułożona przez użytkownika, osobno dla każdego zadania. */
const ownOrders = () => { try { const all = JSON.parse(localStorage.getItem('aiOrder') ?? '[]'); return Array.isArray(all) ? all : []; } catch { return []; } };
/** Po nowym wyborze AI dawna kolejność już nie pasuje i nie obowiązuje. */
function inOwnOrder(job, rows) {
  const own = ownOrders().find(x => x[0] === job)?.[1];
  return own?.length === rows.length && rows.every(r => own.includes(r.nr)) ? own.map(nr => rows.find(r => r.nr === nr)) : rows;
}
const moved = p => p.rows.some((r, i) => r.nr !== p.first[i]);
/** Stawia zdjęcie `nr` przed zdjęciem `next`, a bez niego na końcu. */
function movePick(nr, next) {
  const p = AI.page, r = p.rows.find(x => x.nr === nr);
  if (!r || nr === next) return;
  p.rows = p.rows.filter(x => x !== r);
  const at = p.rows.findIndex(x => x.nr === next);
  p.rows.splice(at < 0 ? p.rows.length : at, 0, r);
  const rest = ownOrders().filter(x => x[0] !== p.job);
  localStorage.setItem('aiOrder', JSON.stringify((moved(p) ? [[p.job, p.rows.map(x => x.nr)], ...rest] : rest).slice(0, 30)));
  const box = aiPage.querySelector('.deals'), card = x => box.querySelector(`[data-p="pick:${x}"]`);
  box.insertBefore(card(nr), next == null ? null : card(next));
  drawPicks();
}
/** Numery bez odznaczonych zdjęć, takie same jak potem w nazwach plików. */
function drawNumbers(p) {
  let n = 0;
  for (const c of aiPage.querySelectorAll('.deal')) {
    const b = c.querySelector('.pair i'), on = !p.off.has(+c.dataset.p.slice(5));
    b.textContent = on ? String(++n) : '';
    b.classList.toggle('front', on && n <= FRONT);
  }
  aiPage.querySelector('[data-p=asai]').hidden = !moved(p);
}
/** Zdjęcia wybrane do wpisu, w kolejności publikacji. */
function picksPage(p) {
  const j = jobNow(), n = p.rows.filter(r => !p.off.has(r.nr)).length, wait = j && j.ready < j.total, no = n ? '' : ' disabled';
  return `<main>${top2('Wybór na sociale', `${esc(j?.session)}${j?.words ? `, temat: „${esc(j.words)}”` : ''}. ${wait ? `AI obejrzało ${j.ready} z ${j.total}, wybór pojawi się na końcu.` : p.rows.length ? `${p.rows.length > FRONT ? 'Pierwsze pięć widać od razu, więc są najważniejsze. ' : ''}Przeciągnij zdjęcie, żeby zmienić kolejność, a kliknij, żeby je odznaczyć.` : ''}`, `<button class="soft" data-p="asai"${moved(p) ? '' : ' hidden'}>Przywróć kolejność AI</button>${closer}`)}
    <div class="deals">${p.rows.map(r => `<button class="deal" data-p="pick:${r.nr}" aria-pressed="${!p.off.has(r.nr)}" title="${esc(r.name)}"><span class="pair"><span><img alt="" draggable="false" data-view="${r.nr}:0"><i></i></span></span><span class="why2"><span>${esc(r.reason)}</span><i>${icon('keep')}</i></span></button>`).join('') || (wait ? '' : '<p class="dim none">AI nie znalazło zdjęć, które pasują do tego tematu.</p>')}</div></main>
  <div class="saveBar">${icon('shield')}<p>${p.said ? `<b class="note" role="status">${esc(p.said)}</b>` : 'Program niczego nie publikuje. Skopiowane zdjęcia wkleisz do wpisu klawiszami Ctrl+V.'}</p><button class="soft" data-p="select"${no}>Zaznacz w bibliotece</button><button class="soft" data-p="collage"${no}>Zrób kolaż…</button><button class="main" data-p="copy"${no}>Kopiuj ${photosWord(n)}…</button></div>`;
}
/** Przekazuje zaznaczone zdjęcia dalej, w tej samej kolejności. */
function usePicks(go) {
  const p = AI.page, all = p.rows.filter(r => !p.off.has(r.nr)), list = all.map(r => B.byId?.get(r.id)).filter(Boolean);
  if (list.length < all.length) { p.said = list.length ? '' : 'Tych zdjęć nie ma już w bibliotece.'; if (!list.length) return drawAiPage(); }
  closePage();
  go(list[0].s, list);
}

/** Ustawienia propozycji słowami: „Retro, cienie +0,4”. */
function planWords(r) {
  const { light: l, color: c } = r.edit, plus = v => (v > 0 ? '+' : '−') + String(Math.abs(v)).replace('.', ','), pct = v => (v > 0 ? '+' : '−') + Math.round(Math.abs(v) * 100);
  const out = [c.style && LOOKS[c.style][0], l.exposure && `jasność ${plus(l.exposure)}`, l.highlights && `światła ${plus(l.highlights)}`, l.shadows && `cienie ${plus(l.shadows)}`, c.contrast && `kontrast ${pct(c.contrast)}`, c.saturation && `nasycenie ${pct(c.saturation)}`, c.warm && `ciepło ${pct(c.warm)}`, r.crop && 'nowy kadr'].filter(Boolean).join(', ');
  return out ? out[0].toUpperCase() + out.slice(1) : 'Bez zmian';
}
function plansPage(p) {
  const j = jobNow(), n = p.rows.filter(r => !p.off.has(r.nr)).length, name = esc(j?.session), styles = [...new Set(p.rows.map(r => r.edit.color.style).filter(Boolean))];
  return `<main>${top2(`Propozycje AI${styles.length === 1 ? `: jednolite ${esc(LOOKS[styles[0]][0].toLowerCase())}` : ''}`, `${name}, ${photosWord(p.rows.length)}. AI dobrało ustawienia, a obraz przerabia program. Odznacz te, których nie chcesz.${left2(j)}`, `<button class="soft" data-p="none">Odznacz wszystkie</button><button class="soft" data-p="all">Zaznacz wszystkie</button>${closer}`)}
    <div class="deals">${p.rows.map(r => `<button class="deal" data-p="pick:${r.nr}" aria-pressed="${!p.off.has(r.nr)}" title="${esc(r.name)}"><span class="pair"><span><img alt="" data-view="${r.nr}:0"><i>Przed</i></span><span><img alt="" data-view="${r.nr}:1"><i>Po</i></span></span><span class="why2"><span><b>${esc(planWords(r))}.</b> ${esc(r.reason)}</span><i>${icon('keep')}</i></span></button>`).join('')}</div></main>
  <div class="saveBar">${icon('shield')}<p>${p.said ? `<b class="note" role="status">${esc(p.said)}</b>` : j?.saved ? `<b>Zapisano już w „${esc(j.saved)}”.</b> Kolejny zapis utworzy następny folder.` : `<b>Zapis tylko w nowym folderze „${name} AI”.</b> Folder „${name}” zostaje bez zmian, a każdą poprawkę otworzysz potem w Korekcie.`}</p><button class="soft" data-p="forget">Odrzuć wszystko</button><button class="main" data-p="save"${n ? '' : ' disabled'}>Zapisz ${photosWord(n)}</button></div>`;
}
/** Obrazy „przed” i „po” powstają dopiero, gdy je widać, po trzy naraz. */
function watchViews(p) {
  p.watch?.disconnect();
  p.queue = []; p.run ??= 0;
  const next = () => {
    while (p.run < 3 && p.queue.length && AI.page === p) {
      const img = p.queue.shift();
      if (!img.isConnected) continue;
      p.run++;
      viewOf(p, img.dataset.view).then(u => { if (u && img.isConnected) img.src = u; }).finally(() => { p.run--; next(); });
    }
  };
  p.watch = new IntersectionObserver(list => { for (const x of list) if (x.isIntersecting) { p.watch.unobserve(x.target); p.queue.push(x.target); } next(); }, { root: aiPage.querySelector('main'), rootMargin: '300px' });
  for (const img of aiPage.querySelectorAll('[data-view]')) { const u = p.art.get(img.dataset.view); if (typeof u === 'string') img.src = u; else p.watch.observe(img); }
}
function viewOf(p, key) {
  const old = p.art.get(key);
  if (old) return Promise.resolve(old);
  const [nr, after] = key.split(':').map(Number), wait = invoke('ai_view', { id: p.job, nr, after: !!after }).then(b => {
    if (AI.page !== p) return null;
    const u = URL.createObjectURL(new Blob([b], { type: 'image/jpeg' }));
    p.art.set(key, u);
    return u;
  }, e => { p.art.delete(key); aiFail('podgląd AI', e); return null; });
  p.art.set(key, wait);
  return wait;
}
async function savePlans() {
  const p = AI.page, nrs = p.rows.filter(r => !p.off.has(r.nr)).map(r => r.nr);
  p.said = '';
  try {
    const r = await busyMany('Zapisuję kopie, gotowe zdjęcia', nrs.length, () => invoke('ai_save', { id: p.job, nrs }));
    await loadAi();
    if (r.failed) { p.said = `Zapisano ${r.done} w „${r.folder}”. Nie udało się: ${r.failed}. ${r.error}`; return drawAiPage(); }
    closePage();
    B.sent = { text: `${r.done < nrs.length ? 'Przerwano. ' : ''}Zapisano ${photosWord(r.done)} w „${r.folder}”`, show: () => { const s = B.sessions.filter(x => x.name === r.folder).at(-1); if (s) { B.view = 'photos'; B.f = {}; renderLib(); jump(s); } } };
    renderLib();
    await again();
  } catch (e) { p.said = aiFail('zapis kopii AI', e); drawAiPage(); }
}

/* Dziennik uwag */
const NOTE_PARTS = { ostrosc: 'Ostrość', twarze: 'Twarze i oczy', ekspozycja: 'Ekspozycja', kadr: 'Kadr', inne: 'Inne' }, NOTE_RATE = { ostrosc: 'ostrosc', twarze: 'twarze', ekspozycja: 'ekspozycja' };
function notesPage(p) {
  const list = p.rows.filter(r => (!p.part || r.part === p.part) && (!p.good || r.good)), topics = [...new Set(list.map(r => r.topic))], tab = (k, t, n) => `<button class="soft" data-p="part:${k}" aria-pressed="${p.part === k}">${t} ${n}</button>`;
  const row = r => `<div class="row" data-id="${esc(r.id)}"><span class="see">${face2(r.shot)}</span><b class="num">${whole2(r.program?.[NOTE_RATE[r.part] ?? 'razem'] ?? r.program?.razem)}</b><p><b>${esc(r.text)}</b><span>${esc(r.reason)}</span></p>${thumbs(r.good, 'good')}</div>`;
  return `<main>${top2('Dziennik uwag', `${pl(p.rows.length, 'uwaga', 'uwagi', 'uwag')} AI do ocen programu. Z tego pliku poprawiamy potem algorytmy.`, `<button class="soft" data-p="notes"${p.rows.length ? '' : ' disabled'}>${icon('dir')}Pokaż plik</button><button class="main" data-p="export"${p.rows.length ? '' : ' disabled'}>Zapisz do poprawek…</button>${closer}`)}
    <div class="tabs2">${tab('', 'Wszystkie', p.rows.length)}${Object.entries(NOTE_PARTS).map(([k, t]) => [k, t, p.rows.filter(r => r.part === k).length]).filter(x => x[2]).map(x => tab(...x)).join('')}<button class="soft" data-p="good" aria-pressed="${p.good}">Tylko trafne</button></div>
    ${topics.map(t => { const own = list.filter(r => r.topic === t); return `<section><h2>${esc(t)}<small>${pl(own.length, 'uwaga', 'uwagi', 'uwag')}</small></h2>${own.map(row).join('')}</section>`; }).join('') || `<p class="dim none">${p.rows.length ? 'Nic tu nie pasuje.' : 'Nie ma jeszcze uwag. Powstają, gdy w Claude Code zapytasz, skąd taka ocena.'}</p>`}
    ${p.said ? `<p class="note" role="status">${esc(p.said)}</p>` : ''}<p class="dim">Do poprawek trafiają: ocena programu, uwaga AI, Twoja ocena i liczby z pomiaru. Zdjęć w pliku nie ma.</p></main>`;
}

const P_ACTS = {
  close: () => closePage(),
  view: v => { AI.page.view = v; drawAiPage(); aiPage.querySelector('main').scrollTop = 0; },
  show: v => { const on = shownParts(), next = Object.keys(AI_PARTS).filter(k => (k === v) !== on.includes(k)); if (next.length) { localStorage.setItem('aiParts', next.join(' ')); drawAiPage(); } },
  good: () => { AI.page.good = !AI.page.good; drawAiPage(); }, part: v => { AI.page.part = v; drawAiPage(); },
  none: () => { AI.page.off = new Set(AI.page.rows.map(r => r.nr)); drawPicks(); }, all: () => { AI.page.off.clear(); drawPicks(); },
  pick: v => { const { off } = AI.page; if (!off.delete(+v)) off.add(+v); drawPicks(); },
  asai: () => { const p = AI.page; for (const nr of p.first) movePick(nr, null); },
  log: () => invoke('ai_open', { what: 'log' }), notes: () => invoke('ai_open', { what: 'notes' }),
  export: async () => { const to = await invoke('ai_export'); if (to && AI.page) { AI.page.said = 'Zapisano: ' + to; drawAiPage(); } },
  forget: async () => { const { job } = AI.page; if (await forgetJob(job)) closePage(); },
  save: () => savePlans(),
  copy: () => usePicks((s, list) => openTake(s, list)), collage: () => usePicks((_, list) => openCollage(list)),
  select: () => usePicks((s, list) => { B.view = 'photos'; B.f = {}; B.picked = new Set(list.map(x => x.id)); renderLib(); jump(s); }),
  big: async v => { const u = await viewOf(AI.page, v + ':0'); if (!u) return; $('aiBigPic').src = u; $('aiBig').showModal(); },
};
/** Samo zaznaczenie nie przerysowuje kart, więc obrazy nie migają. */
function drawPicks() {
  const p = AI.page, top = aiPage.querySelector('main').scrollTop, n = p.rows.filter(r => !p.off.has(r.nr)).length, b = aiPage.querySelector('[data-p=save]') ?? aiPage.querySelector('[data-p=copy]');
  for (const c of aiPage.querySelectorAll('[data-p^="pick:"]')) c.setAttribute('aria-pressed', !p.off.has(+c.dataset.p.slice(5)));
  b.textContent = `${b.dataset.p === 'save' ? 'Zapisz' : 'Kopiuj'} ${photosWord(n)}${b.dataset.p === 'save' ? '' : '…'}`;
  for (const x of aiPage.querySelectorAll('.saveBar [data-p]:not([data-p=forget])')) x.disabled = !n;
  if (p.kind === 'wybor') drawNumbers(p);
  aiPage._html = null;
  aiPage.querySelector('main').scrollTop = top;
}
async function judge(b) {
  const p = AI.page, row = b.closest('.row'), key = 'mine' in b.dataset ? 'mine' : 'good', id = row.dataset.nr ?? row.dataset.id, r = p.rows.find(x => String(key === 'mine' ? x.nr : x.id) === id);
  const [part, v] = key === 'mine' ? b.dataset.mine.split(':') : ['', b.dataset.good], at = PART_AT[part], old = key === 'mine' ? r.mine[at] : r.good, now = old === (v === '1') ? null : v === '1';
  const set = x => { if (key === 'mine') r.mine[at] = x; else r.good = x; };
  const back = aiPage.contains(document.activeElement);
  set(now);
  drawAiPage();
  if (back) [...aiPage.querySelectorAll('.row')].find(x => (x.dataset.nr ?? x.dataset.id) === id)?.querySelector(`[data-${key}="${b.dataset[key]}"]`)?.focus({ preventScroll: true });
  try { await (key === 'mine' ? invoke('ai_mark', { id: p.job, nr: r.nr, part, good: now }) : invoke('ai_note', { id: r.id, good: now })); } catch (e) { set(old); p.said = aiFail('ocena AI', e); if (AI.page === p) drawAiPage(); }
}
aiPage.addEventListener('click', async e => {
  const b = e.target.closest('button'); if (!b || b.disabled || !AI.page) return;
  if ('mine' in b.dataset || 'good' in b.dataset) return judge(b);
  const p = AI.page, [a, ...v] = (b.dataset.p ?? '').split(':');
  try { await P_ACTS[a]?.(v.join(':')); } catch (x) { p.said = aiFail('AI', x); if (AI.page === p) drawAiPage(); }
});
/** Przeciąganie w wyborze. Kreska pokazuje nowe miejsce, a kolejność zmienia się dopiero po puszczeniu. */
aiPage.addEventListener('pointerdown', e => {
  const p = AI.page, held = e.target.closest('.deal');
  if (p?.kind !== 'wybor' || !held || e.button || e.pointerType === 'touch') return;
  const main = aiPage.querySelector('main'), box = held.parentElement, mark = document.createElement('i'), from = [e.clientX, e.clientY + main.scrollTop];
  mark.className = 'mark';
  let x = e.clientX, y = e.clientY, moving = false, frame = 0, drop = null;
  const nrOf = c => +c.dataset.p.slice(5);
  const place = () => {
    held.style.translate = `${x - from[0]}px ${y + main.scrollTop - from[1]}px`;
    const far = r => Math.hypot(Math.max(r.left - x, x - r.right, 0), Math.max(r.top - y, y - r.bottom, 0));
    const all = [...box.querySelectorAll('.deal')].filter(c => c !== held), [near, r] = all.map(c => /** @type {const} */ ([c, c.getBoundingClientRect()])).sort((a, b) => far(a[1]) - far(b[1]))[0] ?? [];
    if (!near) return;
    const after = x > r.left + r.width / 2, next = after ? all[all.indexOf(near) + 1] : near, home = box.getBoundingClientRect();
    drop = { next: next ? nrOf(next) : null };
    Object.assign(mark.style, { left: `${Math.max(0, (after ? r.right + 8 : r.left - 8) - home.left - 2)}px`, top: `${r.top - home.top}px`, height: `${r.height}px` });
  };
  // przy brzegu lista sama się przewija
  const roll = () => {
    const r = main.getBoundingClientRect(), by = y < r.top + 60 ? -14 : y > r.bottom - 60 ? 14 : 0, was = main.scrollTop;
    if (by && held.isConnected) { main.scrollTop = was + by; if (main.scrollTop !== was) place(); }
    frame = requestAnimationFrame(roll);
  };
  const move = e => {
    x = e.clientX; y = e.clientY;
    if (!moving) {
      if (Math.hypot(x - from[0], y + main.scrollTop - from[1]) < 7) return;
      moving = true; box.setPointerCapture(e.pointerId); box.classList.add('drag');
      // zmniejsza się w stronę kursora i nie zasłania miejsca, w którym stanie
      const r = held.getBoundingClientRect(); held.style.transformOrigin = `${from[0] - r.left}px ${from[1] - main.scrollTop - r.top}px`;
      held.classList.add('held'); box.append(mark);
      frame = requestAnimationFrame(roll);
    }
    place();
  };
  const stop = e => {
    removeEventListener('pointermove', move); removeEventListener('pointerup', stop); removeEventListener('pointercancel', stop);
    if (!moving) return;
    cancelAnimationFrame(frame); mark.remove(); box.classList.remove('drag'); held.classList.remove('held'); held.style.translate = held.style.transformOrigin = '';
    // puszczenie zdjęcia to nie kliknięcie
    const hush = e => { e.stopPropagation(); e.preventDefault(); };
    addEventListener('click', hush, { capture: true, once: true }); setTimeout(() => removeEventListener('click', hush, true));
    if (e.type === 'pointerup' && drop && AI.page === p && held.isConnected) movePick(nrOf(held), drop.next);
  };
  addEventListener('pointermove', move); addEventListener('pointerup', stop); addEventListener('pointercancel', stop);
});
$('aiBig').addEventListener('click', () => $('aiBig').close());
function aiKey(e) {
  if (document.querySelector('dialog[open]')) return;
  if (e.key === 'Escape') { e.preventDefault(); return closePage(); }
  // z klawiatury: Shift i strzałka
  const card = AI.page?.kind === 'wybor' && e.shiftKey && document.activeElement?.closest('.deal'), by = { ArrowLeft: -1, ArrowRight: 1 }[e.key];
  if (!card || !by) return;
  e.preventDefault();
  const { rows } = AI.page, nr = +card.dataset.p.slice(5), i = rows.findIndex(r => r.nr === nr);
  if (rows[i + by]) { movePick(nr, by < 0 ? rows[i - 1].nr : rows[i + 2]?.nr ?? null); card.focus(); }
}
Object.assign(ACTS, {
  airate: id => { openTask(session(id), 'ocena'); return false; },
  aipick: id => { openTask(session(id), 'wybor'); return false; },
  airework: id => { openTask(session(id), 'przerobka'); return false; },
  aiopen: id => { openJob(id).catch(showError); return false; },
});
drawDev();
loadAi();
