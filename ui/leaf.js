'use strict';
/**
 * Strona leksykonu w Korekcie: hasła w kolumnach, nagłówek i numer. Składa ją silnik (`effect::leaf`), a okno sprząta
 * wklejony tekst i liczy kształt strony.
 */
/** Tyle znaków mieści się w hasłach. Tak samo liczy silnik (`leaf::LONG`). */
const LONG = 6000;
/** Pola, które należą do jednego zdjęcia, a nie do wzoru ani presetu. Autor idzie za wzorem. */
const LEAF = { text: '', head: '', number: 0 };
const leafOf = c => Object.fromEntries(Object.entries(LEAF).map(([k, v]) => [k, c?.[k] || v]));
/** To, co z podpisu ma zapis zdjęcia: hasła, nagłówek i numer, o ile są. */
const leafJson = n => Object.fromEntries(Object.keys(LEAF).map(k => [k, typeof n[k] === 'string' ? n[k].trim() : n[k]]).filter(([, v]) => v));
const isLeaf = c => c?.form === 'lexicon' && !!(c.title || c.author || c.text || c.head || c.number);
const leafEntries = text => text.split('\n').map(p => p.trim()).filter(Boolean);

/** Nazwa hasła: słowa pisane wielkimi literami na jego początku, aż do przecinka. Tak samo robi silnik (`leaf::heading`). */
function leafName(entry) {
  const out = [];
  let least = 2;
  for (const word of entry.split(/\s+/)) {
    const letters = word.match(/\p{L}/gu) ?? [];
    if (!letters.length || letters.some(c => !/\p{Lu}/u.test(c)) || letters.length < least) break;
    out.push(word);
    // skrót z kropką nazwy nie kończy: „KOPUŁA ŚW. PIOTRA”
    const short = word.endsWith('.') && letters.length < 4;
    if (/[,.;:]$/.test(word) && !short) break;
    least = short ? 2 : 1;
  }
  return out.join(' ').replace(/[,.;:]+$/, '');
}
/** Nagłówek, który program robi sam: pierwsze i ostatnie hasło. */
function leafHead(text) {
  const names = leafEntries(text).map(leafName).filter(Boolean), [a, b] = [names[0], names.at(-1)];
  return !a ? '' : a === b ? a : `${a} — ${b}`;
}

/**
 * Tekst ze strony albo z PDF jako same hasła: bez przypisów, z całymi słowami i jednym akapitem na hasło.
 */
function tidyText(raw) {
  const s = raw.replace(/\r\n?/g, '\n').replace(/[\u00ad\u200b-\u200d\u2060\ufeff]/g, '').replace(/[\u00a0\u2000-\u200a\u202f\t]/g, ' ')
    .replace(/\[(?:\d{1,3}|[a-z]|przypis|potrzebny przypis|edytuj(?: \| edytuj kod)?)\]/gi, '')
    // słowo przeniesione do następnego wiersza
    .replace(/(\p{L})-[ ]*\n[ ]*(\p{Ll})/gu, '$1$2')
    .split('\n').map(l => l.replace(/ {2,}/g, ' ').trim()).join('\n').trim();
  if (/\n\n/.test(s)) return s.split(/\n{2,}/).map(joinLines).join('\n');
  return joinLines(s);
}
/** Skleja wiersze złamane w połowie zdania. Osobne hasła zostają osobno. */
function joinLines(block) {
  const lines = block.split('\n'), ends = l => /[.!?…:;][)”"»]*$/.test(l), low = l => /^\p{Ll}/u.test(l);
  if (lines.length < 2) return block;
  const long = Math.max(...lines.map(l => l.length)), broken = lines.slice(1).filter((l, i) => !ends(lines[i]) || low(l)).length;
  // gdy większość wierszy kończy się w pół zdania, to złamana kolumna i akapit kończy się dopiero krótszym wierszem
  const column = broken * 2 >= lines.length - 1;
  return lines.slice(1).reduce((all, l, i) => {
    const before = lines[i], apart = !low(l) && (column ? ends(before) && (!!leafName(l) || before.length < long * .8) : ends(before) || !!leafName(l));
    return all + (apart ? '\n' : ' ') + l;
  }, lines[0]);
}

/** Wysokość strony w jej szerokościach. `photo` to wysokość zdjęcia w jego szerokościach. Tak samo liczy silnik (`Leaf::made`). */
function leafHigh(n, photo, { shape, size }) {
  const fixed = { square: 1, portrait: 1.25 }[shape];
  if (fixed) return fixed;
  const text = (n.text ?? '').trim(), wide = .72 + .2 * (size - .4) / .55, edge = (1 - wide) / 2, title = .0115 + .038 * n.size, small = .76 * title, body = .6 * title, space = title * (.9 + 2.1 * n.gap);
  const top = n.head || n.number || leafHead(text) ? .72 * edge + (.9 + .62 + 1.1) * small : edge, words = [n.title, n.author].filter(Boolean).length;
  const below = !words ? text ? .8 * space : 0 : space + (words > 1 ? .95 * title : 0) + (text ? 1.35 : .25) * title;
  const cols = [...text].length < 160 ? 1 : 2, room = (wide - (cols - 1) * 2.1 * body) / cols / body;
  const rows = Math.ceil(leafEntries(text).reduce((sum, p) => sum + Math.ceil(([...p].length + 3) * .47 / room), 0) / cols);
  return Math.min(1.5, top + wide * photo + below + rows * 1.25 * body + 1.25 * edge);
}

/** Przykładowe hasła na kafelek, zanim zdjęcie dostanie własne. */
const LEAF_SAMPLE = { title: 'Tytuł zdjęcia', author: 'fot. Imię Nazwisko', number: 117, text: `ALBUM, księga o czystych kartach, do której wkleja się fotografie, rysunki albo zasuszone rośliny. Dawniej także zbiór wpisów przyjaciół i gości domu.
FOTOGRAFIA (gr. rysowanie światłem), utrwalanie obrazów na materiale czułym na światło. Pierwsze trwałe zdjęcie wymagało wielu godzin naświetlania.
KLISZA, płyta szklana albo błona pokryta emulsją, na której powstaje obraz odwrotny, czyli negatyw. Odbija się z niego dowolną liczbę pozytywów.
OBIEKTYW, zespół soczewek rzucających obraz na kliszę. Przysłona reguluje ilość światła i głębię ostrości.` };

/** Pola strony w panelu podpisu. */
const leafFields = () => `<label class="noteText"><span>Hasła</span><textarea id="note-text" rows="9" maxlength="${LONG}" spellcheck="false" placeholder="BAZYLIKA, w starożytnym Rzymie hala publiczna, miejsce sądów i handlu.&#10;BAZYLISZEK, w podaniach potwór o ciele węża i głowie koguta."></textarea></label>
  <p id="note-cut" class="fits" role="status"></p>
  <p class="dim">Każdy akapit to jedno hasło. Słowa WIELKIMI LITERAMI na jego początku będą pogrubione.</p>
  <div class="leafTop"><label class="noteText"><span>Nagłówek</span><input id="note-head" type="text" maxlength="80" spellcheck="false" autocomplete="off"></label><label class="noteText"><span>Strona</span><input id="note-number" type="text" inputmode="numeric" maxlength="4" autocomplete="off" placeholder="117"></label></div>`;
function drawLeaf(n) {
  $('note-text').value !== n.text && ($('note-text').value = n.text);
  $('note-head').value !== n.head && ($('note-head').value = n.head);
  $('note-number').value !== String(n.number || '') && ($('note-number').value = n.number || '');
  $('note-head').placeholder = leafHead(n.text) || 'Z pierwszego i ostatniego hasła';
  sayCut(); askCut();
}
/** Pyta silnik, czy wszystkie hasła mieszczą się na stronie. Nic nie może zniknąć po cichu. */
async function askCut() {
  const mine = L, { effects } = looked(), ratio = photoAspect(L.id);
  const key = effects?.page && isLeaf(effects.caption) ? JSON.stringify([ratio, effects.page, effects.frame, effects.over?.frame, effects.caption]) : '';
  if (mine.cutKey === key) return;
  mine.cutKey = key;
  if (!key) { mine.cut = ''; return sayCut(); }
  const cut = await invoke('page_cut', { effects, ratio }).catch(e => { report('strona: ' + e); return null; });
  if (L === mine && mine.cutKey === key) { mine.cut = cut ?? ''; sayCut(); }
}
function sayCut() {
  const p = $('note-cut');
  if (!p) return;
  p.hidden = !L.cut;
  p.textContent = L.cut ? `Nie mieści się od słów: „${L.cut}…”. Skróć tekst albo zmniejsz litery.` : '';
}
$('light').addEventListener('paste', e => {
  if (e.target.id !== 'note-text') return;
  const raw = e.clipboardData?.getData('text/plain');
  if (!raw) return;
  e.preventDefault();
  const box = /** @type {HTMLTextAreaElement} */ (e.target), text = tidyText(raw), room = LONG - box.value.length + box.selectionEnd - box.selectionStart;
  // tak wstawiony tekst można cofnąć przez Ctrl+Z
  document.execCommand('insertText', false, text.slice(0, room));
  if (text.length > room) { L.said = `Strona mieści najwyżej ${LONG} znaków, więc ostatnie ${text.length - room} się nie wkleiło.`; drawLight(); }
});
