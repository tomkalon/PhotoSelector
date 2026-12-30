// Rysowane postacie do testu okna z twarzami i do obrazków w „Co nowego”: nie ma na nich żadnej prawdziwej osoby.
const LOOKS = [
  { skin: '#f0c4a4', hair: '#3a2620', brow: '#3a2620', shirt: '#7d5ba6', kind: 'long' },
  { skin: '#e9b899', hair: '#d5d7dc', brow: '#a9adb5', shirt: '#3f5f7f', kind: 'glasses' },
  { skin: '#f6d2b4', hair: '#d9a94e', brow: '#b98a35', shirt: '#c65f4a', kind: 'kid' },
  { skin: '#d79f7c', hair: '#2a2321', brow: '#2a2321', shirt: '#4e7a5c', kind: 'beard' },
];
const HAIR = {
  long: 'M22 50c0-26 14-36 28-36s28 10 28 36c-8-4-14-14-17-20-8 10-24 14-39 20z', glasses: 'M22 46c-1-24 12-34 28-34s29 10 28 34c-3-10-7-15-12-17-10 3-22 3-32 0-5 2-9 7-12 17z',
  kid: 'M22 50c-3-28 12-38 29-38s29 10 27 38c-4-8-6-12-10-15-6 4-9 1-12-2-7 6-26 6-34 17z', beard: 'M22 48c-2-26 12-37 28-37s30 11 28 37c-3-11-6-16-13-18-9 4-22 3-30 1-7 2-10 7-13 17z',
};
/** Oko: 0 otwarte, 1 przymknięte, 2 zamknięte. */
const eye = (x, s, brow) => `<path d="M${x - 8} ${x < 50 ? 44 : 41}q${x < 50 ? 7 : 9} -5 16 ${x < 50 ? -3 : 3}" fill="none" stroke="${brow}" stroke-width="2.6" stroke-linecap="round"/>` + (s === 2 ? `<path d="M${x - 8} 54q8 6 16 0" fill="none" stroke="#3a2a24" stroke-width="2.6" stroke-linecap="round"/>`
  : `<ellipse cx="${x}" cy="54" rx="7.5" ry="${s ? 2.4 : 4.6}" fill="#fff"/><circle cx="${x}" cy="54" r="${s ? 2.2 : 3.9}" fill="#33261f"/><path d="M${x - 8} ${s ? 52 : 51}q8 ${s ? -2 : -6} 16 0" fill="none" stroke="#3a2a24" stroke-width="1.6" stroke-linecap="round"/>`);
/** Osoba `p` w polu 100 × 130. `t` lekko zmienia przechylenie głowy i uśmiech. */
function head(p, s, t) {
  const q = LOOKS[p];
  return `<path d="M10 130c2-26 20-34 40-34s38 8 40 34z" fill="${q.shirt}"/><g transform="rotate(${[-3, 2, 0, 3][(p + t) % 4]} 50 90)">${q.kind === 'long' ? `<path d="M20 56c-4-34 14-46 30-46s34 12 30 46c-1 18 4 34 2 44H18c-2-10 3-26 2-44z" fill="${q.hair}"/>` : ''}<path d="M41 80h18v18q-9 9-18 0z" fill="${q.skin}"/><ellipse cx="50" cy="56" rx="27" ry="33" fill="${q.skin}"/>${q.kind === 'beard' ? `<path d="M23 58c1 24 12 34 27 34s26-10 27-34c-5 10-9 12-14 11-8-3-18-3-26 0-5 1-9-1-14-11z" fill="${q.hair}"/>` : ''}<path d="${HAIR[q.kind]}" fill="${q.hair}"/>${eye(38, s, q.brow)}${eye(62, s, q.brow)}${q.kind === 'glasses' ? '<g fill="none" stroke="#2c2f36" stroke-width="2.2"><rect x="27" y="45" width="21" height="17" rx="7"/><rect x="52" y="45" width="21" height="17" rx="7"/><path d="M48 52h4"/></g>' : ''}<path d="M49 60q-3 7 2 8" fill="none" stroke="rgba(90,50,30,.45)" stroke-width="2" stroke-linecap="round"/><path d="M40 76q10 ${(p + t) % 3 ? 8 : 4} 20 0" fill="none" stroke="${q.kind === 'beard' ? '#f0c9b4' : '#a8503f'}" stroke-width="2.8" stroke-linecap="round"/></g>`;
}
const face = (p, s, t) => `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100" width="320" height="320"><rect width="100" height="100" fill="#5f737d"/>${head(p, s, t)}</svg>`;
/** Zdjęcie grupowe: `eyes` to oczy kolejnych osób, `null` to brak osoby. */
const group = (eyes, t) => `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 900 600" width="1800" height="1200"><rect width="900" height="600" fill="#6f8790"/><path d="M0 300q200-90 430-40t470-60v400H0z" fill="#58705f"/><path d="M0 410q260-60 900 0v190H0z" fill="#48604f"/>${eyes.map((s, p) => { const [x, y, k] = [[60, 250, 2.2], [255, 200, 2.4], [470, 290, 2], [640, 200, 2.4]][p]; return s == null ? '' : `<g transform="translate(${x} ${y}) scale(${k})">${head(p, s, t)}</g><rect x="${x + 10 * k}" y="${y + 129 * k}" width="${80 * k}" height="400" fill="${LOOKS[p].shirt}"/>`; }).join('')}</svg>`;
module.exports = { face, group };
