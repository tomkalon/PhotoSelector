// Wspólne dla testów okna: części idą równolegle, ale nie więcej niż pół liczby rdzeni.
// Na słabszym komputerze (GitHub ma 4 rdzenie) kilkanaście okien naraz przekraczało czas oczekiwania.
const os = require('node:os'), assert = require('node:assert/strict');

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

/** Każdy „?” w `where` pokazuje w całości swoje objaśnienie, a kliknięcie niczego obok nie rusza. */
exports.tellsAll = async (/** @type {import('playwright').Page} */ page, /** @type {string} */ where, /** @type {string[]} */ wanted) => {
  const all = page.locator(`${where} [data-about]:visible`), keys = await all.evaluateAll(l => l.map(b => /** @type {HTMLElement} */ (b).dataset.about));
  assert.deepEqual(keys, wanted, 'objaśnienia w ' + where);
  for (let i = 0; i < keys.length; i++) {
    const b = all.nth(i), pressed = () => page.evaluate(w => [...document.querySelectorAll(w + ' button')].map(x => x.getAttribute('aria-pressed')).join(), where), before = await pressed();
    await b.scrollIntoViewIfNeeded(); await b.hover();
    await page.waitForFunction(k => { const e = document.getElementById('about'), r = e.getBoundingClientRect(); return e.matches(':popover-open') && k.endsWith(e.textContent.slice(-30)) && r.width > 100 && r.left >= 0 && r.top >= 0 && r.right <= innerWidth && r.bottom <= innerHeight; }, await b.getAttribute('aria-label'));
    // spóźnione przewinięcie nie chowa dymka, dopóki kursor stoi na „?”
    await page.evaluate(() => document.dispatchEvent(new Event('scroll'))); assert.ok(await page.locator('#about').isVisible(), 'po przewinięciu ' + keys[i]);
    await b.click();
    assert.ok(await b.isVisible() && await page.locator('#about').isVisible(), 'kliknięte ' + keys[i]);
    assert.equal(await pressed(), before, 'kliknięte ' + keys[i]);
  }
  await page.mouse.move(1, 1); await page.locator('#about').waitFor({ state: 'hidden' });
};
