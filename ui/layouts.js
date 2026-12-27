'use strict';
/**
 * Rozkładanie zdjęć w kolażu. Same obliczenia, bez okna. Jednostką jest krótszy bok kartki, a wynik to dla każdego
 * zdjęcia środek jako część kartki, dłuższy bok odbitki i obrót. Ten sam numer układu daje zawsze to samo.
 */
/** Układy: [nazwa, opis, suwaki]. */
const LAYOUTS = {
  scatter: ['Rozrzucone', 'Zdjęcia leżą pod różnymi kątami i trochę na siebie nachodzą.', ['size', 'over', 'turn']],
  grid: ['Obok siebie', 'Zdjęcia leżą równo obok siebie, z małym cieniem.', ['gap', 'turn']],
  row: ['W rzędzie', 'Zdjęcia tej samej wysokości stoją w rzędzie, a gdy jest ich dużo, w kilku.', ['gap', 'turn']],
  hero: ['Jedno duże', 'Pierwsze zdjęcie jest duże, a pozostałe stoją obok.', ['gap', 'turn']],
  pile: ['Stos', 'Zdjęcia leżą jedno na drugim, więc w całości widać tylko wierzchnie.', ['size', 'turn']],
};
/** Suwaki układu: [nazwa, na start]. */
const PLAN_SLIDES = { size: ['Wielkość zdjęć', .62], over: ['Nachodzenie', .35], gap: ['Odstęp', .3], turn: ['Przechylenie', .45] };
/** Na start w każdym układzie: równe układy prawie bez przechyłu. */
const PLAN_START = { scatter: { size: .62, over: .35, turn: .45 }, grid: { gap: .3, turn: .1 }, row: { gap: .3, turn: .1 }, hero: { gap: .3, turn: .1 }, pile: { size: .62, turn: .45 } };

/** Liczba losowa od 0 do 1, zawsze ta sama dla tego samego układu i zdjęcia. */
function luck(seed, n, salt) {
  let h = Math.imul(seed + 1, 0x9E3779B1) ^ Math.imul(n + 1, 0x85EBCA77) ^ Math.imul(salt + 1, 0xC2B2AE3D);
  h = Math.imul(h ^ h >>> 15, 0x2C1B3C6D); h = Math.imul(h ^ h >>> 12, 0x297A2D39);
  return ((h ^ h >>> 15) >>> 0) / 4294967295;
}
/** Kartka w jednostkach krótszego boku. */
const paperOf = ratio => ratio >= 1 ? [ratio, 1] : [1, 1 / ratio];
/** Połowa szerokości i wysokości odbitki po obrocie. `shape` to szerokość przez wysokość, `size` dłuższy bok. */
function halfOf(shape, size, turn) {
  const [w, h] = shape >= 1 ? [size, size / shape] : [size * shape, size], a = Math.abs(turn) * Math.PI / 180, s = Math.abs(Math.sin(a)), c = Math.abs(Math.cos(a));
  return [(w * c + h * s) / 2, (w * s + h * c) / 2];
}
/** Największy dłuższy bok, przy którym obrócona odbitka mieści się w polu `w` × `h`. */
function fitIn(shape, turn, w, h) { const [x, y] = halfOf(shape, 1, turn); return Math.min(w / 2 / x, h / 2 / y); }

/** Ile kolumn, żeby zdjęcia były jak największe. */
function columnsFor(n, shape, w, h) {
  let best = 1, top = 0;
  for (let c = 1; c <= n; c++) { const s = fitIn(shape, 0, w / c, h / Math.ceil(n / c)); if (s > top * 1.001) { top = s; best = c; } }
  return best;
}
/**
 * Pola siatki w prostokącie: [x, y, szerokość, wysokość]. Niepełny ostatni rząd stoi na środku.
 * Z odstępem `gap` pola są dopasowane do zdjęć, więc przerwy są takie same w obu kierunkach.
 */
/** @param {number} n @param {number} shape @param {number[]} box @param {number | null} [gap] */
function cellsFor(n, shape, [x, y, w, h], gap = null) {
  const cols = columnsFor(n, shape, w, h), rows = Math.ceil(n / cols), out = [];
  if (gap != null) {
    const cw = w / cols, ch = h / rows, g = Math.min(gap, cw * .4, ch * .4), nw = Math.min(cw, (ch - g) * shape + g), nh = Math.min(ch, (cw - g) / shape + g);
    x += (w - nw * cols) / 2; y += (h - nh * rows) / 2; w = nw * cols; h = nh * rows;
  }
  for (let i = 0; i < n; i++) {
    const r = Math.floor(i / cols), here = r === rows - 1 ? n - r * cols : cols;
    out.push([x + (w - here * w / cols) / 2 + (i % cols + .5) * w / cols, y + (r + .5) * h / rows, w / cols, h / rows]);
  }
  return out;
}

/**
 * @param {string} kind układ
 * @param {number[]} shapes proporcje gotowych odbitek
 * @param {number} ratio proporcje kartki
 * @param {any} plan suwaki od 0 do 1
 * @param {number} seed
 */
function spreadOut(kind, shapes, ratio, plan, seed) {
  const [W, H] = paperOf(ratio), n = shapes.length, edge = .045, mean = shapes.reduce((a, b) => a + b, 0) / (n || 1), p = { ...Object.fromEntries(Object.entries(PLAN_SLIDES).map(([k, v]) => [k, v[1]])), ...plan };
  // sąsiednie zdjęcia przechylają się na przemian, bo same losowe kąty często wypadają w tę samą stronę
  const lean = (i, most) => (i + (seed & 1) & 1 ? 1 : -1) * (.35 + .65 * luck(seed, i, 1)) * p.turn * most, near = v => Math.round(v * 10) / 10;
  const box = [edge, edge, W - 2 * edge, H - 2 * edge], gap = Math.min(.008 + p.gap * .13, kind === 'row' ? .06 : 1);
  const inside = (v, half, all) => half * 2 + .02 >= all ? all / 2 : Math.min(all - half - .01, Math.max(half + .01, v));
  const put = (i, x, y, size, turn) => {
    const [hx, hy] = halfOf(shapes[i], size, turn);
    return { x: inside(x, hx, W) / W, y: inside(y, hy, H) / H, size, turn: near(turn) };
  };
  if (kind === 'pile') {
    const s = Math.min(W, H) * (.38 + p.size * .62);
    return shapes.map((shape, i) => { const turn = i === n - 1 ? lean(i, 7) : lean(i, 30), size = Math.min(s, fitIn(shape, turn, W - .04, H - .04)); return put(i, W / 2 + (luck(seed, i, 2) - .5) * .09, H / 2 + (luck(seed, i, 3) - .5) * .07, size, turn); });
  }
  if (kind === 'scatter') {
    const cells = cellsFor(n, mean, box), pull = 1 - p.over * .5;
    return shapes.map((shape, i) => {
      const [x, y, w, h] = cells[i], turn = n === 1 ? lean(i, 9) : lean(i, 22), size = Math.min(fitIn(shape, 0, w, h) * (.62 + p.size * .85), Math.min(W, H) * .94, fitIn(shape, turn, W - .03, H - .03));
      return put(i, W / 2 + (x - W / 2) * pull + (luck(seed, i, 2) - .5) * w * .14, H / 2 + (y - H / 2) * pull + (luck(seed, i, 3) - .5) * h * .16, size, turn);
    });
  }
  const even = (i, [x, y, w, h]) => { const turn = lean(i, 12); const g = Math.min(gap, Math.min(w, h) * .4); return put(i, x, y, fitIn(shapes[i], turn, w - g, h - g), turn); };
  if (kind === 'row') {
    // jedna wysokość dla wszystkich, a szerokość według proporcji; ponad osiem zdjęć stoi w kilku rzędach
    const rows = Math.ceil(n / 8), per = n / rows, turns = shapes.map((_, i) => lean(i, 12)), wide = shapes.map((s, i) => halfOf(s, Math.max(s, 1), turns[i]));
    const lines = Array.from({ length: rows }, (_, r) => shapes.map((_, i) => i).filter(i => Math.floor(i / per + 1e-9) === r)), sum = (l, k) => l.reduce((a, i) => a + wide[i][0] * 2 * k, 0);
    const h = Math.min(...lines.map(l => (W - 2 * edge - gap * (l.length - 1)) / sum(l, 1)), ((H - 2 * edge) - gap * (rows - 1)) / rows / Math.max(...wide.map(x => x[1] * 2))), tall = h * Math.max(...wide.map(x => x[1] * 2)), out = [];
    lines.forEach((l, r) => {
      let at = (W - sum(l, h) - gap * (l.length - 1)) / 2;
      for (const i of l) { const half = wide[i][0] * h; out[i] = put(i, at + half, H / 2 + (r - (rows - 1) / 2) * (tall + gap), Math.max(shapes[i], 1) * h, turns[i]); at += half * 2 + gap; }
    });
    return out;
  }
  if (kind === 'hero' && n > 1) {
    const [x, y, w, h] = box, flat = W >= H, share = n < 4 ? .66 : .6, big = flat ? [x + w * share / 2, y + h / 2, w * share, h] : [x + w / 2, y + h * share / 2, w, h * share];
    const rest = flat ? [x + w * share, y, w * (1 - share), h] : [x, y + h * share, w, h * (1 - share)], cells = cellsFor(n - 1, mean, rest, gap);
    return shapes.map((_, i) => even(i, i ? cells[i - 1] : big));
  }
  const cells = cellsFor(n, mean, box, gap);
  return shapes.map((_, i) => even(i, cells[i]));
}
