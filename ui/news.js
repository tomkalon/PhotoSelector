'use strict';
/**
 * Co się zmieniło w tej wersji. Okienko pokazuje się raz, przy pierwszym uruchomieniu po aktualizacji.
 * Ta sama treść jest na GitHubie w `upgrades.md` (pilnuje tego `tests/ui.cjs`), a obrazki w `ui/news`.
 */
const NEWS = {
  version: '0.12.1',
  items: [
    { title: 'Efekt na efekt', text: 'Pod efektami jest nowy przycisk „Nałóż kolejny”. Zostawia to, co widać, i pozwala nałożyć na wierzch następne efekty. Kolejność ma znaczenie, a zamienisz ją jednym kliknięciem.', pics: [['efekt-jeden', 'Jeden poziom'], ['efekt-dwa', 'Zdjęcie na starej kartce']] },
    { title: 'Tło pod zdjęciem', text: 'Nowa półka „Tło” kładzie zdjęcie na kartce: białej, kremowej, z zeszytu, z kartonu albo z albumu. Możesz też dodać własny obrazek. Kartka jest czysta albo ma swoje plamy i zagięcia.', pics: [['tlo-bez', 'Bez tła'], ['tlo-zeszyt', 'Kartka z zeszytu, z wadami']] },
    { title: 'Do pięciu LUT-ów naraz', text: '„Nałóż kolejny” dokłada LUT na poprzednie. Każdy ma swój wiersz i siłę, a kolejność zmienisz przeciąganiem. „Miksuj” dalej łączy dwa w wybranych proporcjach.', pics: [['luty-dwa', 'Klisza, a na to Retro'], ['luty-trzy', 'I jeszcze Wyblakły']] },
    { title: 'Tylko oryginały albo tylko korekty', text: 'Wybierzesz to pod przyciskiem „Wersje”, w sesji i w bibliotece.', pics: [['filtr', '']] },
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
