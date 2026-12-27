'use strict';
/**
 * Co się zmieniło w tej wersji. Okienko pokazuje się raz, przy pierwszym uruchomieniu po aktualizacji.
 * Ta sama treść jest na GitHubie w `upgrades.md` (pilnuje tego `tests/ui.cjs`), a obrazki w `ui/news`.
 */
const NEWS = {
  version: '0.13.0',
  items: [
    { title: 'Kolaż ze zdjęć', text: 'Zaznacz zdjęcia w bibliotece i naciśnij „Zrób kolaż”. Program sam je ułoży, a każde możesz przesunąć, obrócić i przyciąć.', pics: [['kolaz-rozrzucony', 'Rozrzucone'], ['kolaz-obok', 'Obok siebie']] },
    { title: 'Tło i odbitki', text: 'Zdjęcia leżą na starej kartce, na dowolnym kolorze albo na przezroczystym tle. Odbitki mają biały brzeg, ząbki albo są bez ramki.', pics: [['kolaz-kolor', 'Dowolny kolor'], ['kolaz-przezroczysty', 'Przezroczyste']] },
    { title: 'Zapis, gdzie chcesz', text: 'W sesji, na pulpicie albo w innym folderze, jako JPG, PNG lub WebP. Kolaż z sesji później poprawisz, a zdjęcia zostają bez zmian.', pics: [['kolaz-zapis', '']] },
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
