'use strict';
/**
 * Pole do pisania z nową linią, pogrubieniem, kursywą i trzema wielkościami liter. Krój widać od razu, a w zapisie są znaczniki, które rozumie silnik
 * (`effect::caption`): od znacznika krój zmienia się na drugi, najdalej do końca wiersza.
 */
const TO_BOLD = '\uE001', TO_ITALIC = '\uE002', TO_SMALL = '\uE003', TO_LARGE = '\uE004';
/** Krój i wielkość po znaczniku. Pogrubienie to 1, kursywa 2, mniejsze litery 4, a większe 8, więc te dwa się wykluczają. */
const restyled = (now, mark) => mark === TO_BOLD ? now ^ 1 : mark === TO_ITALIC ? now ^ 2 : mark === TO_SMALL ? (now ^ 4) & ~8 : (now ^ 8) & ~4;
/** Sama treść, bez znaczników. */
const bare = t => (t ?? '').replace(/[\uE001-\uE004]/g, '');
/** Treść w jednym wierszu, do historii i opisów. */
const oneLine = t => bare(t).trim().split(/\s*\n\s*/).join(' / ');
const lineCount = t => (t ?? '').trim() ? t.trim().split('\n').length : 0;

/** Ile razy większe od zwykłych są największe litery w wierszu. */
function tallest(line) {
  let now = 0, top = 0;
  for (const c of line) {
    if (/[\uE001-\uE004]/.test(c)) now = restyled(now, c);
    else if (c.trim()) top = Math.max(top, now & 4 ? .7 : now & 8 ? 1.4 : 1);
  }
  return top || 1;
}
/** Gdzie stoi pierwszy wiersz i gdzie kończy się ostatni, względem jednego zwykłego wiersza. Tak samo liczy silnik (`stack`). */
function stack(text, step) {
  const tall = (text ?? '').trim().split('\n').map(tallest), first = .72 * (tall[0] - 1);
  return [first, tall.slice(1).reduce((at, t, i) => at + step * (.3 * tall[i] + .7 * t), first) + .23 * (tall[tall.length - 1] - 1)];
}

const STYLES = { bold: ['B', 'Pogrubienie (Ctrl+B)'], italic: ['I', 'Kursywa (Ctrl+I)'], small: ['A', 'Mniejsze litery'], large: ['A', 'Większe litery'] };
/** Pole `id` z przyciskami.
 `most` to najwięcej znaków, `lines` wierszy, a `slant` znaczy, że zwykły krój jest tu pochyły. Wielkości nie ma tam, gdzie treść składa się w kolumny (`sizes`). */
const richField = (id, name, { most, lines = 0, slant = false, sizes = true, tip, cls = '' }) => `<div class="noteText"><div class="noteTop"><span id="${id}-name">${name}</span><div class="styles">${Object.entries(STYLES).filter(([k]) => sizes || k === 'bold' || k === 'italic').map(([k, [t, about]]) => `<button type="button" data-style="${k}" data-for="${id}" class="${k}" title="${about}" aria-label="${about}" aria-pressed="false">${t}</button>`).join('')}</div></div>
  <div id="${id}" class="rich ${slant ? 'slant ' : ''}${cls}" contenteditable="true" role="textbox" aria-multiline="true" aria-labelledby="${id}-name" spellcheck="false" data-most="${most}" data-lines="${lines}" data-tip="${esc(tip)}"></div></div>`;

/** Treść pola ze znacznikami. Odstępy nie mają kroju, więc znacznik stoi zawsze tuż przed literą. */
function readRich(el) {
  const base = el.classList.contains('slant'), usual = parseFloat(getComputedStyle(el).fontSize);
  let out = '', now = 0, fresh = true, owed = false;
  const line = () => { out += '\n'; now = 0; fresh = true; owed = false; };
  const visit = node => {
    for (const n of node.childNodes) {
      if (n.nodeName === 'BR') { if (owed) line(); line(); continue; }
      if (n.nodeType === 1) {
        const block = n.nodeName === 'DIV' || n.nodeName === 'P';
        if (block && !fresh) line();
        visit(n);
        if (block) owed = !fresh;
        continue;
      }
      const text = bare(n.data).replace(/\u00a0/g, ' ');
      if (n.nodeType !== 3 || !text) continue;
      const css = getComputedStyle(n.parentElement), size = parseFloat(css.fontSize) / usual, want = (+css.fontWeight >= 600 ? 1 : 0) | (css.fontStyle !== 'normal' !== base ? 2 : 0) | (size < .9 ? 4 : size > 1.15 ? 8 : 0);
      if (owed) line();
      for (const c of text) {
        if (c === '\n') { line(); continue; }
        if (c.trim() && want !== now) { out += ((want ^ now) & 1 ? TO_BOLD : '') + ((want ^ now) & 2 ? TO_ITALIC : '') + ((want ^ now) & 12 ? (want || now) & 4 && !(want & 8) ? TO_SMALL : TO_LARGE : ''); now = want; }
        out += c; fresh = false;
      }
    }
  };
  visit(el);
  // ostatni koniec wiersza tylko robi miejsce na kursor
  return out.replace(/\n$/, '');
}
/** Wstawia treść ze znacznikami. Gdy już taka jest, nic się nie dzieje, żeby kursor i Ctrl+Z zostały. */
function writeRich(el, text) {
  if (readRich(el) !== text) {
    const slant = el.classList.contains('slant');
    el.innerHTML = text.split('\n').map(l => {
      let now = 0;
      return l.split(/([\uE001-\uE004])/).map(p => {
        if (/^[\uE001-\uE004]$/.test(p)) { now = restyled(now, p); return ''; }
        const t = now & 12 ? `<font size="${now & 4 ? 2 : 5}">${esc(p)}</font>` : esc(p), b = now & 1 ? `<b>${t}</b>` : t;
        return !p || !(now & 2) ? p && b : slant ? `<span style="font-style:normal">${b}</span>` : `<i>${b}</i>`;
      }).join('');
    }).join('<br>') + (text.endsWith('\n') ? '<br>' : '');
  }
  el.classList.toggle('blank', !bare(text));
}
const isRich = el => !!el?.classList?.contains('rich');
/** Ile znaków i wierszy jeszcze się zmieści, gdy zaznaczone zostaną zastąpione. */
function roomIn(el) {
  const text = bare(readRich(el)), gone = String(getSelection());
  return { letters: +el.dataset.most - text.length + gone.length, lines: +el.dataset.lines ? +el.dataset.lines - text.split('\n').length + gone.split('\n').length - 1 : Infinity };
}
/** Wielkości liter tak, jak zna je przeglądarka: 3 to zwykłe, tyle co w całym polu. */
const SIZES = { small: '2', large: '5' };
const hasStyle = style => SIZES[style] ? document.queryCommandValue('fontSize') === SIZES[style] : document.queryCommandState(style);
/** Zmienia krój albo wielkość zaznaczenia, a gdy nic nie jest zaznaczone w tym polu, całej treści. */
function setStyle(el, style) {
  if (document.activeElement !== el) {
    el.focus();
    getSelection().selectAllChildren(el);
  }
  if (SIZES[style]) document.execCommand('fontSize', false, hasStyle(style) ? '3' : SIZES[style]); else document.execCommand(style);
  showStyles();
}
/** Podświetla kroje i wielkości, które są tam, gdzie kursor. */
function showStyles() {
  for (const b of document.querySelectorAll('.styles button')) b.setAttribute('aria-pressed', document.activeElement?.id === b.dataset.for && hasStyle(b.dataset.style));
}
document.addEventListener('selectionchange', () => { if (isRich(document.activeElement)) showStyles(); });
document.addEventListener('focusout', e => { if (isRich(e.target)) setTimeout(showStyles); });
// klik w przycisk nie może zabrać zaznaczenia
document.addEventListener('mousedown', e => { if (e.target.closest('.styles button')) e.preventDefault(); });
document.addEventListener('click', e => { const b = e.target.closest('.styles button'); if (b) setStyle($(b.dataset.for), b.dataset.style); }, true);
document.addEventListener('beforeinput', e => {
  const el = /** @type {HTMLElement} */ (e.target);
  if (!isRich(el)) return;
  if (e.inputType === 'insertParagraph' || e.inputType === 'insertLineBreak') {
    // zwykły wiersz zamiast akapitu
    e.preventDefault();
    const room = roomIn(el);
    if (room.lines > 0 && room.letters > 0) document.execCommand('insertLineBreak');
  } else if (/^format(?!Bold|Italic)/.test(e.inputType) || e.inputType === 'insertFromDrop' || e.inputType === 'insertText' && roomIn(el).letters < (e.data ?? '').length) e.preventDefault();
});
/** Wkleja zwykły tekst, tyle, ile się zmieści. Zwraca, ile znaków zostało. Da się to cofnąć przez Ctrl+Z. */
function pasteRich(el, text) {
  const room = roomIn(el), rows = text.split('\n');
  const all = rows.length - 1 > room.lines ? [...rows.slice(0, room.lines), rows.slice(room.lines).join(' ')].join('\n') : text, put = all.slice(0, Math.max(0, room.letters));
  if (put) document.execCommand('insertHTML', false, put.split('\n').map(esc).join('<br>'));
  return all.length - put.length;
}
