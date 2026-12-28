'use strict';
/** Podpis w Korekcie: tytuł i autor wydrukowane pod zdjęciem, na „Papierze” albo na ramce. Rysuje je silnik. */
/** Układy znane z druku: [nazwa na pasku, opis]. */
const FORMS = {
  book: ['Książka', 'Tytuł od lewej, a pod nim autor, jak w albumie albo encyklopedii.'],
  plate: ['Tablica', 'Oba wiersze na środku, jak pod planszą w atlasie.'],
  postcard: ['Pocztówka', 'Autor po lewej, tytuł po prawej, w jednym wierszu.'],
  etching: ['Rycina', 'Autor drobno po lewej, tuż pod obrazem, a tytuł niżej na środku. Tak podpisywano dawne ryciny.'],
  press: ['Magazyn', 'Tytuł pod zdjęciem, a autor pionowo wzdłuż prawego boku.'],
  lexicon: ['Leksykon', 'Strona ze starej encyklopedii: zdjęcie, a pod nim hasła w dwóch kolumnach. Wklej je skądkolwiek, a program sam je złoży.'],
};
const NOTE = { form: 'book', size: .4, gap: .35 };
const NOTE_SLIDES = { size: 'Wielkość liter', gap: 'Odstęp od zdjęcia' };
Object.assign(ICONS, { caption: 'M5 4h14v10H5zM5 18h9M5 21h5' });

/** Podpis z zapisu jako stan okna. Autora program pamięta z poprzednich zdjęć. */
const noteState = c => ({ on: !!c, title: c?.title ?? '', author: c?.author || (c?.title ? '' : S.author), form: c?.form ?? NOTE.form, size: c?.size ?? NOTE.size, gap: c?.gap ?? NOTE.gap, ...leafOf(c) });
/** Podpis tak, jak rozumie go silnik. Pustego nie ma, a hasła czekają, gdy wybrany jest inny układ. */
function noteJson(n) {
  const c = { title: n.title.trim(), author: n.author.trim(), form: n.form, size: n.size, gap: n.gap, ...leafJson(n) };
  return n.on && (c.title || c.author || isLeaf(c)) ? c : undefined;
}
/** Słowa, które należą do tego zdjęcia, bez autora. */
const ownWords = n => ({ title: n.title, ...leafOf(n) });
/** Ramka, na której zmieści się podpis: ta na wierzchu. Na kliszy jest perforacja. */
const noteFrame = effects => { const f = effects?.over?.frame ?? effects?.frame; return !!f && f.kind !== 'film'; };
const hasPlace = effects => !!effects?.page || noteFrame(effects);
/** O ile podpis poszerza ramkę: najwęższy bok i dół w krótszych bokach zdjęcia. Tak samo liczy silnik (`Caption::margin`). */
function noteEdges(n) {
  const title = !!n?.title?.trim(), author = !!n?.author?.trim(), em = .02 + .042 * (n?.size ?? 0), old = n?.form === 'etching' && author;
  let tall = old ? .56 : 0;
  if (title) tall = (old ? 1.62 : .72) + .23;
  if (author && !['etching', 'press'].includes(n.form)) tall = Math.max(tall, (!title ? .5 : n.form === 'postcard' ? .72 : 1.66) + .16);
  return [n?.form === 'press' && author ? em * (.56 * 1.4 + .3) : 0, tall ? em * (tall + (.2 + 1.86 * (n?.gap ?? 0)) * (old ? .5 : 1) + .9) : 0];
}

function noteTiles() {
  const { color, effects } = looked(), { caption: _, ...rest } = /** @type {any} */ (effects ?? { seed: L.seed }), n = L.note;
  const page = { page: pageJson(leafPage()) };
  // pusty podpis nie miałby czego pokazać, a układ widać dopiero na papierze
  const words = { title: n.title.trim() || 'Tytuł zdjęcia', author: n.author.trim() || 'fot. Imię Nazwisko', size: n.size, gap: n.gap }, place = hasPlace(rest) ? {} : { page: pageJson(L.page) };
  const one = (id, name, on, more) => ({ id, data: 'note', name, on, own: null, tile: { color, effects: { ...rest, ...more }, zoom: 1 } });
  return [one('', 'Bez podpisu', !n.on, {}), ...Object.entries(FORMS).map(([k, [name]]) => one(k, name, n.on && n.form === k, { ...place, caption: { ...words, form: k }, ...(k === 'lexicon' && { ...page, caption: { ...words, ...(n.text.trim() ? leafJson(n) : { ...LEAF_SAMPLE, ...(n.title.trim() && { title: words.title }), author: words.author }), form: k } }) }))];
}
/** Strona leksykonu bez wybranego papieru jest na drzewnym, trochę pożółkłym. */
const leafPage = () => L.page.on ? L.page : { ...L.page, on: true, kind: 'pulp', ...(!isWorn(L.page) && { old: { ...L.page.old, yellow: .25, texture: .2 } }) };
/** Klik wybiera układ, a w podświetlonym zdejmuje podpis. Bez papieru i ramki od razu drukuje zdjęcie na papierze. */
function pickNote(form) {
  const n = L.note, off = !form || n.on && n.form === form, leaf = form === 'lexicon', had = leaf ? L.page.on : hasPlace(looked().effects);
  L.note = off ? { ...n, on: false } : { ...n, on: true, form };
  if (!off && !had) L.page = leaf ? leafPage() : { ...L.page, on: true };
  relook(!off && !had ? `Podpis potrzebuje papieru, więc zdjęcie jest wydrukowane na stronie: ${PAGES[L.page.kind][1].toLowerCase()}. Inny wybierzesz w „Papierze”.` : '');
  if (!off && (!n.title || leaf && !n.text)) $(n.title ? 'note-text' : 'note-title').focus();
}
function changeNote(change) { L.note = { ...L.note, ...change }; L.said = ''; drawLight(); previewLight(); }

function notePanel(box) {
  const n = L.note;
  $('colorPick').textContent = n.on ? 'Podpis: ' + FORMS[n.form][0].toLowerCase() : 'Podpis';
  $('colorAbout').textContent = L.said || (!n.on ? 'Tytuł i autor wydrukowane pod zdjęciem, jak w starej książce. Wybierz układ na pasku.' : n.form === 'lexicon' && !L.page.on ? 'Strona z hasłami potrzebuje papieru, więc włącz „Papier”.' : hasPlace(looked().effects) || !noteJson(n) ? FORMS[n.form][1] : 'Nie ma go gdzie wydrukować. Włącz „Papier” albo ramkę inną niż klisza.');
  if (!n.on) return put(box, '');
  const field = (k, name, tip) => `<label class="noteText"><span>${name}</span><input id="note-${k}" type="text" maxlength="80" spellcheck="false" autocomplete="off" placeholder="${tip}"></label>`;
  put(box, `${field('title', 'Tytuł', 'Np. Bazylika Santa Croce, Florencja')}${field('author', 'Autor', 'Np. fot. Jan Kowalski')}<p class="dim">Autora program zapamięta na następne zdjęcia.</p>${n.form === 'lexicon' ? leafFields() : ''}${Object.entries(NOTE_SLIDES).map(([k, t]) => fxSlider('note-' + k, t)).join('')}`);
  for (const k of ['title', 'author']) if ($('note-' + k).value !== n[k]) $('note-' + k).value = n[k];
  if (n.form === 'lexicon') drawLeaf(n);
  for (const k in NOTE_SLIDES) { $('note-' + k).value = n[k]; $(`note-${k}-text`).textContent = Math.round(n[k] * 100) + '%'; }
}
/** Zmiany podpisu jako kroki historii: [[nazwa, szczegół]]. */
function noteSteps(a, b) {
  if (a.on !== b.on) return [['Podpis', b.on ? 'włączony' : 'wyłączony']];
  if (!b.on) return [];
  const out = [];
  if (a.form !== b.form) out.push(['Podpis', `${FORMS[a.form][0]} → ${FORMS[b.form][0]}`]);
  if (a.title !== b.title) out.push(['Podpis: tytuł', b.title.trim() || 'bez tytułu']);
  if (a.author !== b.author) out.push(['Podpis: autor', b.author.trim() || 'bez autora']);
  if (a.text !== b.text) { const many = leafEntries(b.text).length; out.push(['Podpis: hasła', many ? pl(many, 'hasło', 'hasła', 'haseł') : 'bez haseł']); }
  if (a.head !== b.head) out.push(['Podpis: nagłówek', b.head.trim() || 'z haseł']);
  if (a.number !== b.number) out.push(['Podpis: numer strony', b.number ? String(b.number) : 'bez numeru']);
  for (const k in NOTE_SLIDES) if (a[k] !== b[k]) out.push([`Podpis: ${NOTE_SLIDES[k].toLowerCase()}`, `${Math.round(a[k] * 100)}% → ${Math.round(b[k] * 100)}%`]);
  return out;
}
// Enter kończy pisanie, a autor zostaje na następne zdjęcia
$('light').addEventListener('keydown', e => { if (e.target.id === 'note-text' && e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); e.target.blur(); } });
$('light').addEventListener('keydown', e => { if (e.target.id?.startsWith('note-') && e.target.type === 'text' && ['Enter', 'Escape'].includes(e.key)) { e.preventDefault(); e.stopPropagation(); e.target.blur(); } });
$('light').addEventListener('change', e => {
  if (!L || !e.target.id?.startsWith('note-')) return;
  if (e.target.id === 'note-author') { S.author = L.note.author.trim(); remember(); }
  drawSheet();
});
