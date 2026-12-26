// Wspólne dla testów okna: części idą równolegle, ale nie więcej niż pół liczby rdzeni.
// Na słabszym komputerze (GitHub ma 4 rdzenie) kilkanaście okien naraz przekraczało czas oczekiwania.
const os = require('node:os');

/** Ile czekać na element. Udany test nigdy tyle nie czeka, więc długi czas niczego nie spowalnia. */
exports.WAIT = 20000;

/** Uruchamia wszystkie części i zwraca błędy tych, które się nie udały. */
exports.runParts = async (/** @type {[string, () => Promise<unknown>][]} */ parts) => {
  const left = [...parts], bad = [];
  const worker = async () => {
    for (let p = left.shift(); p; p = left.shift()) {
      try { await p[1](); } catch (e) { const err = e instanceof Error ? e : new Error(String(e)); err.message = p[0] + ': ' + err.message; bad.push(err); }
    }
  };
  await Promise.all(Array.from({ length: Math.max(2, os.availableParallelism() >> 1) }, worker));
  return bad;
};

/** Otwiera stronę, a przy ponownym otwarciu przenosi zapisane ustawienia. Zajęty Chrome potrafi nie zdążyć ich przekazać. */
exports.visit = async (/** @type {import('playwright').Page} */ page, /** @type {string} */ url) => {
  if (page.url() === url) {
    const kept = await page.evaluate(() => [localStorage, sessionStorage].map(s => ({ ...s })));
    // zostaje przy następnych otwarciach, a ostatni wygrywa
    await page.addInitScript(kept => { [localStorage, sessionStorage].forEach((s, i) => { s.clear(); for (const k in kept[i]) s.setItem(k, kept[i][k]); }); }, kept);
  }
  await page.goto(url, { timeout: exports.WAIT });
};
