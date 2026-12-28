'use strict';
/**
 * Co się zmieniło w tej wersji. Okienko pokazuje się raz, przy pierwszym uruchomieniu po aktualizacji.
 * Ta sama treść jest na GitHubie w `upgrades.md` (pilnuje tego `tests/ui.cjs`), a obrazki w `ui/news`.
 */
const NEWS = {
  version: '0.13.3',
  items: [
    { title: 'Strona jak z leksykonu', text: 'Nowy układ na półce „Podpis”: nagłówek, numer strony i hasła w dwóch kolumnach. Wklej tekst, a program sam go złoży. Jest też gotowy preset „Leksykon”.', pics: [['leksykon-strona', 'Cała strona'], ['leksykon-hasla', 'Z bliska']] },
    { title: 'Pożółkłe brzegi', text: 'Nowy suwak w „Papierze” i „Tle”: brzegi ciemnieją, a środek zostaje jasny. Na zerze niczego nie zmienia.', pics: [['brzegi-przed', 'Bez'], ['brzegi-po', 'Pożółkłe brzegi']] },
    { title: 'Zdjęcia do porównania w oknie', text: 'Przycisk w rogu listy otwiera ją w oknie, które można przesuwać i powiększać. Ma suwak wielkości zdjęć i sortowanie.', pics: [['lista-przed', 'Pod zdjęciami'], ['lista-po', 'W oknie']] },
    { title: 'Oryginał czy korekta', text: 'W porównaniu mały znaczek mówi, które zdjęcie jest które: aparat to oryginał, a różdżka to korekta.', pics: [['znaczek', '']] },
  ],
};
/** Po aktualizacji z wersji `old`. Nowy użytkownik nie potrzebuje listy zmian. */
function showNews(old) {
  if (!old || S.version !== NEWS.version || old === S.version || localStorage.getItem('news') === NEWS.version) return;
  $('newsTitle').textContent = `Co nowego w ${NEWS.version}`;
  $('newsAll').innerHTML = NEWS.items.map(x => `<section><h3>${esc(x.title)}</h3><p>${esc(x.text)}</p><div class="show${x.pics.length > 1 ? ' pair' : ''}">${x.pics.map(([f, t]) => `<figure><img alt="${esc(t || x.title)}" src="news/${f}.webp">${t ? `<figcaption>${esc(t)}</figcaption>` : ''}</figure>`).join('')}</div></section>`).join('');
  $('newsBox').showModal();
  $('newsAll').scrollTop = 0;
}
$('newsClose').onclick = () => $('newsBox').close();
// dopiero zamknięte okienko uznajemy za przeczytane
$('newsBox').addEventListener('close', () => { if (!$('newsBox').open) localStorage.setItem('news', NEWS.version); });
