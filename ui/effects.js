'use strict';
/**
 * Efekty i presety w Korekcie. Efekt to ziarno, ramka albo stara kartka z własnymi suwakami, a preset łączy styl
 * z efektami. Obraz liczy silnik, więc podgląd jest taki jak zapisany plik.
 */
/** Efekt: nazwa, opis, rodzaje, kolory, suwaki [klucz, nazwa], czy układ jest losowy, ustawienia na start i powiększenie na kafelku. */
const FX = {
  grain: { name: 'Ziarno', about: 'Jak na kliszy: najmocniejsze w średnich tonach, słabsze w bieli i czerni.', kinds: { fine: 'Drobne', classic: 'Klasyczne', coarse: 'Grube', colour: 'Kolorowe', emulsion: 'Popękana emulsja' }, sliders: [['amount', 'Ilość'], ['size', 'Wielkość']], start: { kind: 'classic', amount: .5, size: .4 }, zoom: 3.3 },
  paper: { name: 'Stara kartka', about: 'Odbitka, która przeleżała lata w szufladzie. Obejmuje też ramkę.', kinds: { middle: 'Róg i środek', edges: 'Wzdłuż brzegów', both: 'Wszędzie', half: 'Na pół', quarter: 'Na cztery' }, kindsName: 'Gdzie są zagięcia', sliders: [['yellow', 'Pożółknięcie'], ['texture', 'Plamy i faktura'], ['wear', 'Zagięcia i przetarcia']], random: true, start: { kind: 'middle', yellow: .6, texture: .5, wear: .45 } },
  stain: { name: 'Brud i plamy', about: 'Zacieki po wodzie i drobne rdzawe plamki, jak piasek. Leżą też na ramce.', kinds: { mixed: 'Mieszane', water: 'Zacieki', rust: 'Piasek' }, sliders: [['amount', 'Ilość'], ['size', 'Wielkość'], ['power', 'Siła']], random: true, start: { kind: 'mixed', amount: .5, size: .5, power: .6 } },
  chips: { name: 'Wykruszone brzegi', about: 'Emulsja odpada od brzegów, a rogi ciemnieją. Każde zdjęcie dostaje inny kształt.', sliders: [['amount', 'Wykruszenie'], ['size', 'Jak głęboko'], ['dark', 'Ciemne brzegi']], random: true, start: { amount: .55, size: .4, dark: .5 } },
  frame: { name: 'Ramka', about: 'Dokładana na zewnątrz, więc nie zasłania zdjęcia. Plik robi się trochę większy.', kinds: { print: 'Odbitka', instant: 'Natychmiastowa', deckle: 'Ząbkowana', film: 'Klisza' }, colors: { white: 'Biała', cream: 'Kremowa', black: 'Czarna' }, sliders: [['width', 'Szerokość'], ['yellow', 'Starość'], ['rim', 'Pożółkłe brzegi']], start: { kind: 'print', color: 'white', width: .45, yellow: 0, rim: 0 } },
  leak: { name: 'Zacieki światła', about: 'Światło, które wpadło do aparatu. Każde zdjęcie dostaje własny układ.', kinds: { orange: 'Pomarańcz', red: 'Czerwień', gold: 'Złoto' }, sliders: [['amount', 'Siła'], ['size', 'Szerokość']], random: true, start: { kind: 'orange', amount: .6, size: .5 } },
  glow: { name: 'Poświata', about: 'Jasne miejsca lekko się rozlewają. Filmowa ma czerwoną obwódkę, miękka działa jak filtr mgiełkowy.', kinds: { film: 'Filmowa', soft: 'Miękka' }, sliders: [['amount', 'Siła'], ['size', 'Zasięg']], start: { kind: 'film', amount: .55, size: .4 } },
  dust: { name: 'Kurz i rysy', about: 'Pyłki, włoski i rysy ze skanowanego negatywu.', kinds: { dust: 'Kurz', scratch: 'Rysy', both: 'Oba' }, sliders: [['amount', 'Ilość'], ['size', 'Wielkość']], random: true, start: { kind: 'both', amount: .45, size: .5 }, zoom: 1.8 },
};
/** Gotowe presety: skrót, nazwa, opis, kolor i efekty, najpierw w dawnym stylu, potem przyroda i ulica. Światła zdjęcia żaden z nich nie zmienia. */
const PRESETS = Object.fromEntries(/** @type {[string, string, string, object, object][]} */ ([
  ['album', 'Album 1974', 'Rodzinna odbitka: bursztyn, delikatne ziarno i kremowa ramka.', { style: 'retro', power: .95 }, { grain: { amount: .42, size: .35 }, leak: { amount: .4 }, paper: { yellow: .3, texture: .3, wear: 0 }, frame: { color: 'cream', width: .4 } }],
  ['instant', 'Natychmiastówka', 'Miękko i pastelowo, z szerokim dołem na podpis.', { style: 'faded', power: .75, warm: .18 }, { glow: { kind: 'soft', amount: .4, size: .5 }, leak: { kind: 'gold', amount: .3, size: .6 }, grain: { kind: 'fine', amount: .3 }, frame: { kind: 'instant', width: .5 } }],
  ['slide', 'Slajd z wakacji', 'Mocne kolory, czerwona poświata i perforacja kliszy.', { style: 'bold', power: .7, warm: .14 }, { glow: { amount: .5, size: .35 }, grain: { kind: 'fine', amount: .35 }, dust: { kind: 'dust', amount: .15 }, frame: { kind: 'film', width: .4 } }],
  ['portrait', 'Jasny portret', 'Bez postarzania: równa skóra, lekka mgiełka i ledwie widoczne ziarno.', { style: 'portrait' }, { glow: { kind: 'soft', amount: .35, size: .6 }, grain: { kind: 'fine', amount: .18, size: .3 } }],
  ['lexicon', 'Leksykon', 'Strona ze starej encyklopedii na papierze drzewnym. Tytuł i hasła wpiszesz w „Podpisie”.', { style: 'faded', power: .45, warm: .08 }, { grain: { kind: 'fine', amount: .25 }, page: { kind: 'pulp', shape: 'photo', size: .75, old: { yellow: .25, texture: .2, wear: 0 } }, caption: { form: 'lexicon' } }],
  ['drawer', 'Z szuflady prababci', 'Pożółkła odbitka z ząbkowanym brzegiem, zagięciem i kurzem.', { style: 'mono', contrast: -.2, vignette: .3 }, { grain: { amount: .35, size: .5 }, dust: { amount: .35 }, paper: { yellow: .8, texture: .7, wear: .65 }, frame: { kind: 'deckle', width: .45 } }],
  ['attic', 'Znalezione na strychu', 'Ciemna, mocna odbitka z popękaną emulsją i wykruszonymi brzegami.', { style: 'mono', contrast: .25, clarity: .35, vignette: .2 }, { grain: { kind: 'emulsion', amount: .5, size: .4 }, dust: { kind: 'dust', amount: .22 }, paper: { yellow: .28, texture: .25, wear: 0 }, chips: { amount: .65, size: .4, dark: .6 } }],
  ['report', 'Fotoreportaż', 'Czerń i biel z grubym ziarnem, jak z forsowanego filmu.', { style: 'mono', contrast: .3, vignette: .35 }, { grain: { kind: 'coarse', amount: .55, size: .3 } }],
  ['rain', 'Po deszczu', 'Soczyste liście na ciemnym tle, wyraźne krople i żyłki.', { style: 'forest', clarity: .3, vignette: .25 }, {}],
  ['summer', 'Letnia łąka', 'Jasna zieleń w miękkim, ciepłym świetle, z lekką mgiełką.', { style: 'meadow', clarity: -.12, vignette: .1 }, { glow: { kind: 'soft', amount: .28, size: .55 } }],
  ['sunset', 'Ostatnie słońce', 'Bursztynowe światło, które lekko się rozlewa, i ciemne, ciepłe cienie.', { style: 'golden', vignette: .3 }, { glow: { kind: 'soft', amount: .3, size: .6 } }],
  ['depot', 'Dworzec', 'Miasto po deszczu: stalowe cienie, rdza i cegła.', { style: 'rust', contrast: .1, clarity: .35, vignette: .35 }, { grain: { kind: 'fine', amount: .2, size: .3 } }],
  ['market', 'Targ w słońcu', 'Mocne słońce, głębokie cienie i czyste kolory ulicy.', { style: 'noon', clarity: .2, vignette: .15 }, { grain: { kind: 'fine', amount: .15, size: .3 } }],
]).map(([id, name, about, color, fx]) => [id, { name, about, color: { ...DULL, ...color }, effects: fx }]));
Object.assign(ICONS, { fx: 'M11 4l1.800 5.200L18 11l-5.200 1.800L11 18l-1.800-5.200L4 11l5.200-1.800zM18.500 16v4M16.500 18h4', layers: 'M12 4l8 4-8 4-8-4zM4 12l8 4 8-4M4 16l8 4 8-4' });
const SHELVES = { lut: ['LUT-y', 'color', 'Style kolorów'], preset: ['Presety', 'layers', 'Gotowe połączenia stylu i efektów'], fx: ['Efekty', 'fx', 'Ziarno, ramki, stara kartka i inne'], page: ['Papier', 'page', 'Strona, na której zdjęcie jest wydrukowane'], note: ['Podpis', 'caption', 'Tytuł i autor pod zdjęciem albo cała strona leksykonu'], back: ['Tło', 'lies', 'Na czym leży zdjęcie albo cała strona'] };
const WHAT = { lut: ['Styl', 'styl'], effect: ['Efekt', 'efekt'], preset: ['Preset', 'preset'], card: ['Tło', 'tło'], folder: ['Folder', 'folder'], kept: ['Preset', 'preset'] };

const near = v => Math.round(v * 100) / 100;
const fxOf = e => Object.keys(e?.effects ?? {}).filter(k => k in FX);
/** Numer zdjęcia: zawsze ten sam dla tego samego pliku, więc układ zagięć i kurzu się nie zmienia. */
function seedOf(id) { let h = 0x811c9dc5; for (const c of key(id)) h = Math.imul(h ^ c.charCodeAt(0), 0x01000193) >>> 0; return h; }
/** Efekty wzoru albo presetu z własnym układem zdjęcia. Bez efektów nic, żeby nie rósł zapis. */
function fxFor(id, effects) {
  // układ podpisu i autor idą za wzorem, a tytuł i hasła każde zdjęcie ma własne
  const own = S.edits[id]?.effects?.caption, { text: _, head: _h, number: _n, ...form } = effects?.caption ?? {}, caption = effects?.caption ? { ...form, title: own?.title ?? '', ...leafJson(leafOf(own)) } : own, all = { ...effects, seed: seedOf(id), ...(caption && { caption }) };
  return { effects: anyFx(all) ? all : undefined };
}
/** Czy zapis zawiera jakikolwiek efekt, na obu poziomach, papier albo tło. */
const anyFx = effects => fxOf({ effects }).length > 0 || fxOf({ effects: effects?.over }).length > 0 || !!effects?.page || !!effects?.back || !!(effects?.caption?.title || effects?.caption?.author) || isLeaf(effects?.caption);
/** Efekty z zapisu jako stan okna: każdy z pełnymi ustawieniami i włączony. */
const fxState = effects => Object.fromEntries(fxOf({ effects }).map(k => [k, { on: true, ...FX[k].start, ...effects[k] }]));
/** Cały wygląd odbitki z zapisu: oba poziomy efektów, papier i tło. Do zmiany otwiera się ten na wierzchu. */
const lookState = effects => ({ ...(fxOf({ effects: effects?.over }).length ? { fx: fxState(effects.over), rest: fxState(effects), level: 1 } : { fx: fxState(effects), rest: null, level: 0 }), card: cardState(effects?.back), page: pageState(effects?.page), note: noteState(effects?.caption) });
/** Czy wybrany efekt ma dokładnie takie ustawienia jak ten zapisany. */
function wears(k, e) { const is = { layout: 0, ...L.fx[k] }; return L.pick === k && !!is.on && Object.entries({ layout: 0, ...FX[k].start, ...e }).every(([n, v]) => is[n] === v); }
/** Włączone efekty z obu poziomów. */
const active = () => levelsOf(L).flatMap(onIn);

/** Kolor i efekty takie, jakie widać. Siła presetu osłabia wszystko naraz oprócz ramki. */
const looked = () => lookOf(L);
function lookOf(s) {
  const { c, card, page } = s, w = weaken(s), effects = fxJson(s.seed, levelsOf(w)), caption = s.note && noteJson(s.note);
  return { color: s.strength === 1 ? { ...c } : w.c, effects: card?.on || page?.on || caption ? { ...effects ?? { seed: s.seed }, ...(page?.on && { page: pageJson(page) }), ...(card?.on && { back: cardJson(card) }), ...(caption && { caption }) } : effects };
}
/** Włączone efekty z podanych poziomów tak, jak rozumie je silnik. Bez nich nic. */
function fxJson(seed, levels) {
  const [a, b] = levels.map(fx => Object.fromEntries(onIn(fx).map(k => { const { on: _, ...e } = fx[k]; return [k, e]; }))), over = b && Object.keys(b).length > 0;
  return over || Object.keys(a).length ? { seed, ...a, ...(over && { over: b }) } : undefined;
}
/** Ten sam stan z siłą presetu wpisaną w ustawienia. */
function weaken(s) {
  const k = s.strength;
  if (k === 1) return s;
  const c = { ...s.c };
  for (const n in DULL) if (n !== 'style' && !(n in ONE) && (n !== 'power' || c.style)) c[n] = isShift(n) ? Math.round(c[n] * k) : near(c[n] * k);
  if (c.second && !c.mix) c.share = near(c.share * k);
  c.more = (c.more ?? []).map(l => ({ ...l, power: near(l.power * k) }));
  const soft = fx => fx && Object.fromEntries(Object.entries(fx).filter(([, e]) => k > 0 || !e.on).map(([n, all]) => {
    const e = { ...all };
    if (e.on && n !== 'frame') for (const a of n === 'stain' ? ['power'] : ['amount', 'yellow', 'texture', 'wear', 'dark']) if (a in e) e[a] = near(e[a] * k);
    return [n, e];
  }));
  return { ...s, strength: 1, c, fx: soft(s.fx), rest: soft(s.rest) };
}
/** Zmiana czegoś w środku presetu: jego siła wchodzi w ustawienia, żeby zdjęcie nie skoczyło. */
function bake() { const { c, fx, rest } = weaken(L); Object.assign(L, { c, fx, rest, strength: 1 }); }

/** Kolejność ułożona przez użytkownika. Nowy kafelek z programu staje za swoim sąsiadem, a wczytany na końcu. */
function ordered(all, saved) {
  if (!saved.length) return all;
  const out = saved.map(id => all.find(t => t.id === id)).filter(Boolean);
  all.forEach((t, i) => { if (!out.includes(t)) out.splice(t.own ? out.length : i ? out.indexOf(all[i - 1]) + 1 : 0, 0, t); });
  return out;
}
/** Kafelki tego, co jest wybrane po prawej, w kolejności użytkownika. „Bez stylu”, „Bez papieru” i „Bez tła” zawsze są pierwsze. */
function lookTiles() {
  const [first, ...rest] = rawTiles();
  return first.id ? ordered([first, ...rest], S.order[shelfKey()]) : [first, ...ordered(rest, S.order[shelfKey()])];
}
function rawTiles() {
  if (L.kind === 'lut') return lutTiles();
  if (L.kind === 'back') return backTiles();
  if (L.kind === 'page') return pageTiles();
  if (L.kind === 'note') return noteTiles();
  if (L.kind === 'fx') {
    // na drugim poziomie widać efekt na tym, co jest w numerze 1, a powiększony ma pokazać samą fakturę
    const color = looked().color, low = L.level ? fxJson(L.seed, [weaken(L).rest]) : null;
    const tile = (k, e) => { const { on: _, ...s } = { ...FX[k].start, ...e }, zoom = FX[k].zoom ?? 1; return { color, effects: low && zoom === 1 ? { ...low, over: { [k]: s } } : { seed: L.seed, [k]: s }, zoom }; };
    return [...Object.keys(FX).map(k => ({ id: 'fx:' + k, data: 'fx', name: FX[k].name, on: L.pick === k && !!L.fx[k]?.on, tick: k, nth: L.rest && L.fx[k]?.on ? L.level + 1 : '', tile: tile(k, L.fx[k]) })),
      ...L.own.effects.map(({ name, effects }) => { const [k] = fxOf({ effects }); return { id: 'own-fx:' + name, data: 'fx', name, on: wears(k, effects[k]), own: ['effect', name], tile: tile(k, effects[k]) }; })];
  }
  return [...Object.entries(PRESETS).map(([k, p]) => ({ id: 'preset:' + k, data: 'preset', name: p.name, on: L.preset === 'preset:' + k, tile: { color: p.color, effects: { seed: L.seed, ...sampled(p.effects) }, zoom: 1 } })),
    ...L.own.presets.map(({ name, color, effects }) => ({ id: 'own-preset:' + name, data: 'preset', name, on: L.preset === 'own-preset:' + name, own: ['preset', name], tile: { color, effects: { ...sampled(effects), seed: L.seed }, preset: name, zoom: 1 } }))];
}
/** Preset strony leksykonu nie ma w sobie słów, więc kafelek pokazuje przykładowe. */
const sampled = effects => effects.caption?.form === 'lexicon' ? { ...effects, caption: { ...LEAF_SAMPLE, ...effects.caption } } : effects;
function drawTiles() {
  const all = lookTiles(), strip = $('lookTiles');
  drawView();
  strip.style.setProperty('--q', photoAspect(L.id).toFixed(4));
  put(strip, stripHtml(all));
  const n = active().length, luts = lutsOf(L.c).length, count = { lut: luts && [luts, luts > 1 ? 'Włączone LUT-y: ' + luts : 'Styl jest włączony'], fx: n && [n, 'Włączone efekty: ' + n], page: L.page.on && [1, 'Papier: ' + pageName(L.page)], back: L.card.on && [1, 'Tło: ' + cardName(L.card)], note: L.note.on && [1, 'Podpis: ' + FORMS[L.note.form][0]] };
  put($('lookKinds'), Object.entries(SHELVES).map(([k, [t, i, tip]]) => `<button data-kind="${k}" title="${L.raw && k !== 'lut' ? 'Działa na JPG. Na RAW-ie są LUT-y i suwaki' : tip}"${L.raw && k !== 'lut' ? ' disabled' : ''}>${icon(i)}<span>${t}</span>${count[k] ? `<i title="${count[k][1]}">${count[k][0]}</i>` : ''}</button>`).join(''));
  for (const b of $('lookKinds').querySelectorAll('[data-kind]')) b.setAttribute('aria-pressed', b.dataset.kind === L.kind);
  const by = new Map(all.map(t => [t.id, t]));
  for (const el of strip.querySelectorAll('.cell')) {
    const t = by.get(el.dataset.cell);
    if (el.classList.contains('add')) continue;
    el.firstElementChild.setAttribute('aria-pressed', t.on);
    el.dataset.nth = t.nth ?? '';
    if (t.tick) el.querySelector('.tick').setAttribute('aria-checked', lit(t));
    el.classList.toggle('changed', t.id === L.preset && presetChanged());
  }
  // nowe kafelki dostają obrazek dopiero z następnym arkuszem
  for (const s of strip.querySelectorAll('[data-at]')) { const p = L.tiles.get(s.dataset.at); s.style.background = p ? shotOf(p) : ''; }
  aimStrip();
}

const fxSlider = (id, name, tip = '') => `<div class="slide" title="${tip}${tip && '. '}Dwa kliknięcia wracają do początku."><label for="${id}"><span>${name}</span><b id="${id}-text"></b></label><input id="${id}" class="zero" type="range" min="0" max="1" step="0.01"></div>`;
const fxChoice = (data, all, label) => `<div class="modes fit" role="group" aria-label="${label}">${Object.entries(all).map(([k, t]) => `<button class="h" data-${data}="${k}">${t}</button>`).join('')}</div>`;
/** Prawa strona dla efektu albo presetu. Najpierw stały układ, potem wartości, żeby suwak nie znikał spod kursora. */
function drawPanel() {
  const box = $('lookPanel'), lut = L.kind === 'lut';
  box.hidden = lut; $('colorLut').hidden = !lut;
  $('lightAuto').hidden = L.tab === 'color' && !lut;
  $('colorNew').hidden = L.kind !== 'preset' || !presetChanged();
  $('lightZero').title = L.tab === 'color' ? 'Usuń style, wszystkie efekty, papier, tło, podpis i ustawienia koloru' : '';
  drawLayers();
  if (lut) return;
  if (L.kind in LAYERS) return backPanel(box);
  if (L.kind === 'note') return notePanel(box);
  const fx = L.kind === 'fx' && L.pick && FX[L.pick], e = L.fx[L.pick], set = (id, v) => { $(id).value = v; $(id + '-text').textContent = Math.round(v * 100) + '%'; };
  if (L.kind === 'fx') {
    $('colorPick').textContent = fx ? fx.name : 'Efekty';
    $('colorAbout').textContent = L.said || (fx ? L.level && L.pick === 'frame' ? 'Otacza wszystko, co jest w numerze 1.' : fx.about : L.level ? 'Wybierz na pasku efekty, które mają leżeć na numerze 1.' : 'Kliknij efekt, żeby go włączyć i ustawić, a drugi raz, żeby go wyłączyć. Można łączyć kilka, a wyłączony pamięta swoje ustawienia.');
    const next = L.rest || !active().length ? '' : `<hr><div class="only"><button id="levelNew" class="soft next">${icon('plus')}Nałóż kolejny</button></div><p class="dim">Zostawia to, co widać, i pozwala nałożyć na wierzch następne efekty, od nowa.</p>`;
    if (!fx) return put(box, next);
    put(box, `<label class="fxOn"><span>Włączony</span><input id="fxOn" type="checkbox"></label><div id="fxAll">${fx.kinds ? fxChoice('fxkind', fx.kinds, fx.kindsName ?? 'Rodzaj') : ''}${fx.colors ? fxChoice('fxcolor', fx.colors, 'Kolor ramki') : ''}${fx.sliders.map(([k, t]) => fxSlider('fx-' + k, t)).join('')}${fx.random ? '<div class="only"><button id="fxRandom" class="soft" title="Wylosuj inny układ. Każde zdjęcie i tak ma własny.">Inny układ</button></div>' : ''}</div>${next}`);
    $('fxOn').checked = e.on; $('fxAll').inert = !e.on;
    for (const [k] of fx.sliders) set('fx-' + k, e[k]);
    // czarnego papieru i kliszy nie widać, że pożółkły
    if (L.pick === 'frame') for (const k of ['yellow', 'rim']) $('fx-' + k).parentElement.hidden = e.kind === 'film' || e.color === 'black';
    for (const b of box.querySelectorAll('[data-fxkind]')) b.setAttribute('aria-pressed', b.dataset.fxkind === e.kind);
    for (const b of box.querySelectorAll('[data-fxcolor]')) { b.setAttribute('aria-pressed', b.dataset.fxcolor === e.color); b.parentElement.hidden = e.kind === 'film'; }
    return;
  }
  const p = presetOf(L.preset);
  $('colorPick').textContent = p ? p.name : 'Presety';
  $('colorAbout').textContent = L.said || (p ? p.about ?? `Twój preset${folderOf(L.preset) ? `, folder „${folderOf(L.preset)}”` : ''}.` : 'Gotowe połączenia stylu i efektów. Kliknij jeden, a potem zmień w nim, co chcesz. Tło i podpis zostają.');
  const luts = lutsOf(L.c), any = luts.length || active().length || L.page.on || L.card.on || L.note.on;
  const part = (k, i) => `<button data-go="${k}" data-level="${i}" title="${FX[k].kinds?.[levelsOf(L)[i][k].kind] ?? FX[k].name}">${L.rest ? `${i + 1}. ` : ''}${FX[k].name}</button>`;
  put(box, `${p ? fxSlider('preset-strength', 'Siła presetu', 'Osłabia styl i efekty naraz, a ramka, papier i tło zostają') : ''}${any ? `<p class="dim">Z czego się składa. Kliknij, żeby zmienić:</p><div class="partsOf">${luts.length ? `<button data-go="lut">LUT: ${esc(lookNames(L.c))}</button>` : ''}${levelsOf(L).flatMap((fx, i) => onIn(fx).map(k => part(k, i))).join('')}${L.page.on ? `<button data-go="page">Papier: ${pageName(L.page)}</button>` : ''}${L.note.on ? '<button data-go="note">Podpis</button>' : ''}${L.card.on ? `<button data-go="back">Tło: ${cardName(L.card)}</button>` : ''}</div>` : ''}${p ? `<hr><button id="presetKeep" class="main green">${p.about ? 'Zapisz jako mój preset…' : 'Zapisz zmiany w presecie'}</button><div class="twin"><button id="presetCopy" class="soft" title="Osobny preset z tym, co teraz widać">${icon('copy')}Kopiuj…</button><button id="presetBack" class="soft" title="Wróć do ustawień presetu">Cofnij zmiany</button></div><p id="presetTip" class="dim">${p.about ? 'Gotowego presetu programu nie da się nadpisać, więc zapisze się jako Twój.' : 'Zdjęcia, które już mają ten preset, się nie zmienią.'}</p>` : ''}`);
  if (p) for (const id of ['presetKeep', 'presetBack', 'presetTip']) $(id).hidden = !presetChanged();
  if (p) set('preset-strength', L.strength);
}
/** Preset z paska: gotowy albo własny. */
const presetOf = id => !id ? null : id.startsWith('preset:') ? PRESETS[id.slice(7)] : L.own.presets.find(p => 'own-preset:' + p.name === id);

/** Pokazuje to, co zmienił klik, razem z miniaturami, które od tego zależą. */
function relook(said = '') { L.hues++; L.said = said; drawLight(); previewLight(); drawSheet(); }
function pickKind(kind) { showKind(kind); L.said = ''; L.gone && hideGone(); drawLight(); drawSheet(); openStrip(); }
/** Następne zdjęcie otworzy się na tej samej półce. */
function showKind(kind) { keepStrip(); L.kind = kind; if (!L.raw && S.shelf !== kind) { S.shelf = kind; remember(); } }
/** Klik włącza efekt albo pokazuje suwaki włączonego, a klik w podświetlony go wyłącza. */
function pickFx(id) {
  bake();
  if (id.startsWith('own-fx:')) {
    const own = L.own.effects.find(e => 'own-fx:' + e.name === id), [k] = fxOf(own);
    if (wears(k, own.effects[k])) return tickFx(k, false);
    L.pick = k; L.fx[k] = { on: true, ...FX[k].start, ...own.effects[k] };
  } else if (L.pick === id.slice(3) && L.fx[L.pick]?.on) return tickFx(L.pick, false);
  else { L.pick = id.slice(3); L.fx[L.pick] = { ...FX[L.pick].start, ...L.fx[L.pick], on: true }; }
  relook();
}
function tickFx(k, on = !L.fx[k]?.on) {
  bake();
  L.fx[k] = { ...FX[k].start, ...L.fx[k], on };
  if (on || !L.pick) L.pick = k;
  relook();
}
function changeFx(change) { bake(); Object.assign(L.fx[L.pick], change); L.said = ''; drawLight(); previewLight(); }
/** Klik w podświetlony preset go zdejmuje i wraca to, co było przed nim. `again`: od nowa ten sam, bez zmian zrobionych po drodze. */
async function pickPreset(id, again = false) {
  const mine = L;
  if (L.preset === id && !again) {
    Object.assign(L, { c: { ...DULL }, fx: {}, rest: null, level: 0 }, structuredClone(L.under), { preset: null, clean: null, under: null, strength: 1, pick: null, why: 'Bez presetu' });
    return relook();
  }
  let p = presetOf(id);
  if (!p) return;
  if (id.startsWith('own-preset:')) {
    // styl zapisany w presecie trafia przy tym do wczytanych LUT-ów
    L.wait = true;
    try { p = await invoke('preset_use', { name: p.name }); } catch (e) { if (L === mine) { L.wait = false; L.said = String(e); drawLight(); } return; }
    if (L !== mine) return;
    L.wait = false;
  }
  bake();
  // jego własny papier i tło mogły się zmienić po drodze
  if (again) for (const k in LAYERS) if (!p.effects[k]) L[LAYERS[k].at] = structuredClone(L.clean[LAYERS[k].at]);
  // preset bez papieru i tła zostawia te, które już są
  const { card, page, note, ...look } = lookState(p.effects), { c, fx, rest, level } = L, back = !!p.effects.back, print = !!p.effects.page, signed = !!p.effects.caption;
  // tytuł i hasła należą do zdjęcia, a nie do presetu
  Object.assign(note, { ...ownWords(L.note), author: L.note.author || S.author });
  // preset od kogoś innego nie ma w sobie jego obrazka
  if (card.kind === 'own' && !L.own.cards.some(x => x.id === card.own)) Object.assign(card, { kind: 'white', own: 0 });
  const was = { c, fx, rest, level, ...(back && { card: L.card }), ...(print && { page: L.page }), ...(signed && { note: L.note }) };
  Object.assign(L, { under: again ? L.under : L.preset ? { ...(back && { card: L.card }), ...(print && { page: L.page }), ...(signed && { note: L.note }), ...L.under } : structuredClone(was), preset: id, strength: 1, arm: '', slot: 0, c: { ...DULL, ...p.color }, ...look, ...(back && { card }), ...(print && { page }), ...(signed && { note }), pick: null, ...(again && { why: 'Powrót do presetu' }) });
  L.clean = cleanNow(p.effects);
  relook();
}
/** Wygląd zaraz po wybraniu presetu: po nim poznajemy, że coś w nim zmieniono. Pamięta też, czy papier i tło są jego częścią. */
function lookNow() {
  const { color, effects } = looked(), { on } = L.note;
  // same słowa nie są częścią presetu
  return canon({ light: FLAT, color, effects: { .../** @type {any} */ (effects), caption: on ? noteLook(L.note) : undefined } });
}
const cleanNow = effects => ({ look: lookNow(), card: structuredClone(L.card), page: structuredClone(L.page), has: { back: !!effects.back, page: !!effects.page } });
const presetChanged = () => !!L.preset && !!L.clean && lookNow() !== L.clean.look;
/** To, co widać, do zapisania w presecie. Papier i tło spoza niego, które zdjęcie już miało, do niego nie wchodzą. */
function presetLook() {
  const { color, effects = { seed: 0 } } = looked(), { page, back, caption: _, ...rest } = /** @type {any} */ (effects), was = L.clean, { on } = L.note;
  const own = k => !was || was.has[k] || JSON.stringify(was[LAYERS[k].at]) !== JSON.stringify(L[LAYERS[k].at]);
  return { color, effects: { ...rest, ...(page && own('page') && { page }), ...(back && own('back') && { back }), ...(on && { caption: noteLook(L.note) }) } };
}
/** Po zapisie widoczny wygląd jest już presetem, bez osobnej siły. */
function wearSaved(name, effects) {
  bake();
  if (!L.preset) L.under = null;
  Object.assign(L, { preset: 'own-preset:' + name, clean: cleanNow(effects) });
  L.tiles.delete(L.preset);
}
/** „Zapisz zmiany w presecie”: bez okna Windows, a poprzednie ustawienia można przywrócić. */
async function keepPreset() {
  const mine = L, p = presetOf(L.preset);
  if (p.about) return openCopy();
  const { name } = p, look = presetLook(), { clean } = L;
  L.wait = true;
  try {
    await invoke('preset_keep', { name, ...look });
    if (L !== mine) return;
    await readOwn(mine);
    if (L !== mine) return;
    L.wait = false;
    wearSaved(name, look.effects);
    L.gone = { what: 'kept', name, clean };
    keepGone(); drawGone();
    relook();
  } catch (e) { if (L !== mine) return; report('zapis zmian w presecie: ' + e); L.wait = false; L.said = String(e); drawLight(); }
}
/** Przywraca poprzednie ustawienia presetu. Zdjęcie zostaje takie, jakie jest. */
async function unkeepPreset() {
  const mine = L, { name, clean } = L.gone;
  clearTimeout(L.fade);
  L.wait = true;
  try {
    await invoke('preset_unkeep', { name });
    if (L !== mine) return;
    await readOwn(mine);
    if (L !== mine) return;
    L.wait = false;
    hideGone();
    L.tiles.delete('own-preset:' + name);
    if (L.preset === 'own-preset:' + name) L.clean = clean;
    relook();
  } catch (e) { if (L !== mine) return; report('cofnięcie zmian w presecie: ' + e); L.wait = false; L.said = String(e); hideGone(); drawLight(); }
}

/* Okno „Kopiuj preset” */
/** Wybrany folder: numer, -1 to „Bez folderu”, a -2 nowy. */
let copyTo = -1;
function openCopy() {
  const p = presetOf(L.preset), taken = new Set([...Object.values(PRESETS), ...L.own.presets].map(x => x.name.toLowerCase())), base = p.name.replace(/ \d{1,2}$/, '');
  let n = 2; while (taken.has(`${base} ${n}`.toLowerCase())) n++;
  $('copyName').value = `${base} ${n}`;
  $('copyPic').src = $('lightPhoto').src;
  copyTo = S.folders.preset.list.findIndex(f => f.ids.includes(L.preset));
  $('copyFolder').value = ''; $('copySaid').textContent = '';
  drawCopy();
  $('copyBox').showModal();
  $('copyName').focus(); $('copyName').select();
}
function drawCopy() {
  put($('copyFolders'), [...S.folders.preset.list.map((f, n) => [n, f.name]), [-1, LOOSE], [-2, 'Nowy folder…']].map(([n, name]) => `<button data-copyto="${n}">${icon(n === -2 ? 'plus' : 'folders')}<span>${esc(name)}</span>${icon('keep')}</button>`).join(''));
  for (const b of $('copyFolders').children) b.setAttribute('aria-pressed', +b.dataset.copyto === copyTo);
  $('copyNew').hidden = copyTo !== -2;
}
/** `file`: po skopiowaniu Windows zapyta jeszcze, gdzie zapisać plik. */
async function copyPreset(file) {
  const mine = L, name = $('copyName').value.trim(), look = presetLook(), folder = $('copyFolder').value.trim().slice(0, 40) || 'Nowy folder', to = copyTo;
  if (!name) { $('copySaid').textContent = 'Podaj nazwę kopii.'; return $('copyName').focus(); }
  L.wait = true;
  let got;
  try { got = await invoke('preset_copy', { name, ...look }); } catch (e) { if (L === mine) { L.wait = false; $('copySaid').textContent = String(e); } return; }
  if (L !== mine) return;
  $('copyBox').close();
  await readOwn(mine);
  if (L !== mine) return;
  L.wait = false;
  wearSaved(got, look.effects);
  const { list } = S.folders.preset, id = L.preset;
  if (to === -2) { S.grouped = true; changeFolders([...list, { name: folder, ids: [id] }]); }
  else if (to >= 0) changeFolders(list.map((f, i) => i === to ? { ...f, ids: [...f.ids, id] } : f));
  relook(`Zapisano jako „${got}”.`); showPicked();
  if (!file) return;
  L.wait = true;
  try { const path = await invoke('preset_file', { name: got }); if (L === mine && path) L.said = `Zapisano jako „${got}”, a plik jest tutaj: ${path}`; } catch (e) { if (L === mine) L.said = String(e); }
  if (L === mine) { L.wait = false; drawLight(); }
}
$('copyBox').addEventListener('click', e => {
  e.stopPropagation();
  const b = e.target.closest('button');
  if (e.target === $('copyBox') || b?.id === 'copyNo') return $('copyBox').close();
  if (!b || !L || L.wait) return;
  if (b.dataset.copyto) { copyTo = +b.dataset.copyto; drawCopy(); if (copyTo === -2) $('copyFolder').focus(); }
  else if (b.id === 'copyYes') copyPreset(false);
  else if (b.id === 'copyFile') copyPreset(true);
});
$('copyBox').addEventListener('keydown', e => { if (e.key === 'Enter' && e.target.tagName === 'INPUT') { e.preventDefault(); if (L && !L.wait) copyPreset(false); } });
/** Małe menu obok paska: wczytanie plików i zapis tego, co widać. */
function drawAdd() {
  const any = !L.raw && (!dull(L.c) || active().length || L.page.on || L.card.on || L.note.on), one = L.kind === 'fx' && L.fx[L.pick]?.on;
  $('addMenu').hidden = !L.add;
  put($('addMenu'), [['lookLoad', 'Wczytaj z plików', 'LUT-y, presety i efekty'], ['presetSave', 'Zapisz preset', any ? 'Wszystko, co teraz widać: style, efekty, papier i tło, a z podpisu sam układ' : L.raw ? 'Presety działają na JPG' : 'Najpierw wybierz styl albo efekt', !any], ...(one ? [['fxSave', 'Zapisz efekt', `Tylko „${FX[L.pick].name}”, z tymi suwakami`]] : [])]
    .map(([id, name, tip, off]) => `<button id="${id}" class="kind"${off ? ' disabled' : ''}><b>${name}</b><small>${tip}</small></button>`).join(''));
}
function openAdd(on) { L.add = on; L.zero = L.web = false; drawLight(); if (on) $('addMenu').firstElementChild.focus(); }
/** Wczytuje pliki użytkownika i od razu używa ostatniego. */
async function loadLook() {
  const mine = L;
  L.wait = true; drawLight();
  try {
    const r = await invoke('look_load');
    if (L !== mine) return;
    L.wait = false;
    const said = r.errors.join(' ');
    if (r.effects.length || r.presets.length) await readOwn(mine);
    if (L !== mine) return;
    if (L.raw && !r.styles.length) { if (r.effects.length || r.presets.length) L.said = 'Wczytane. Presety i efekty działają na JPG.'; }
    else if (r.presets.length && !L.raw) { showKind('preset'); await pickPreset('own-preset:' + r.presets.at(-1)); }
    else if (r.effects.length && !L.raw) { showKind('fx'); pickFx('own-fx:' + r.effects.at(-1)); }
    else if (r.styles.length) { showKind('lut'); const list = lutsWith(r.styles.at(-1)), mix = lutMix(); L.slot = lutSlot(); L.arm = ''; setLuts(list, mix); relook(); }
    if (L === mine) { L.said ||= said; drawLight(); showPicked(); }
  } catch (e) { if (L !== mine) return; L.wait = false; L.said = String(e); drawLight(); }
}
/** Własne efekty i presety z danych programu. */
async function readOwn(mine = L) {
  try {
    const [r, cards] = await Promise.all([invoke('preset_list'), invoke('card_list')]);
    if (L === mine) { Object.assign(L, { ownRead: true, own: { effects: r.effects.filter(e => fxOf(e).length), presets: r.presets, cards } }); dropLost(); }
  } catch (e) { report('lista presetów: ' + e); }
}
/** `kind`: „effect” zapisuje sam wybrany efekt, a „preset” styl i wszystkie włączone. */
async function saveLook(kind) {
  const mine = L, { color, effects } = looked(), one = kind === 'effect', { on: _, ...e } = L.fx[L.pick] ?? {};
  const name = one ? 'Moje: ' + FX[L.pick].name.toLowerCase() : presetOf(L.preset) ? presetOf(L.preset).name + ' (mój)' : 'Mój preset';
  L.wait = true;
  try {
    const got = await invoke('preset_save', { kind, name: name.replace(': ', ' '), color: one ? { ...DULL } : color, effects: one ? { seed: 0, [L.pick]: e } : presetLook().effects });
    if (L !== mine) return;
    L.wait = false;
    if (got == null) return drawLight();
    await readOwn(mine);
    if (L !== mine) return;
    if (!one) wearSaved(got, effects ?? {});
    relook(`Zapisano ${WHAT[kind][1]} „${got}”. Jest ${S.grouped ? 'w „Bez folderu”' : 'na końcu paska'}, a plik możesz komuś wysłać.`);
  } catch (e) { if (L !== mine) return; report('zapis presetu: ' + e); L.wait = false; L.said = String(e); drawLight(); }
}
/** Kliknięcia w pasku i w panelu efektów. Zwraca prawdę, gdy to było coś stąd. */
function clickLook(b) {
  const d = b.dataset;
  if (clickStrip(b) || clickLayers(b) || clickBack(b)) return true;
  if (d.kind) pickKind(d.kind);
  else if (d.fx) pickFx(d.fx);
  else if ('note' in d) pickNote(d.note);
  else if (d.tick) tickFx(d.tick);
  else if (d.preset) pickPreset(d.preset);
  else if (d.go) { bake(); showKind(d.go in SHELVES ? d.go : 'fx'); if (d.go in FX) { pickLevel(+d.level); L.pick = d.go; } L.said = ''; drawLight(); drawSheet(); showPicked(); }
  else if (d.fxkind) { changeFx({ kind: d.fxkind }); drawSheet(); }
  else if (d.fxcolor) { changeFx({ color: d.fxcolor }); drawSheet(); }
  else if (b.id === 'fxRandom') { changeFx({ layout: (L.fx[L.pick].layout ?? 0) + 1 }); drawSheet(); }
  else if (b.id === 'presetKeep') keepPreset();
  else if (b.id === 'presetCopy') openCopy();
  else if (b.id === 'presetBack') pickPreset(L.preset, true);
  else if (b.id === 'addOpen') openAdd(!L.add);
  else if (b.id === 'fxSave') { openAdd(false); saveLook('effect'); }
  else if (b.id === 'presetSave') { openAdd(false); saveLook('preset'); }
  else if (b.id === 'lookLoad') { openAdd(false); loadLook(); }
  else return false;
  return true;
}

