'use strict';
/**
 * Co się zmieniło w tej wersji. Okienko pokazuje się raz, przy pierwszym uruchomieniu po aktualizacji.
 * Ta sama treść jest na GitHubie w `upgrades.md` (pilnuje tego `tests/ui.cjs`), a obrazki w `ui/news`.
 */
const NEWS = {
  version: '0.15.0',
  items: [
    { title: 'Cały kadr i kolorowe ramki', text: 'Miniatury w selekcji pokazują całe zdjęcie. Ramka mówi o decyzji: zielona zostaje, niebieska do edycji, czerwona odrzucone. Pasek pod zdjęciem mówi, czy to oryginał, korekta, czy niezapisana korekta. Przyciski decyzji stoją teraz w kolejności: Zostaw, Do edycji, Odrzuć.', pics: [['kafelki-przed', 'Przed'], ['kafelki-po', 'Po']] },
    { title: 'Uczciwa ostrość małych plików', text: 'Zdjęcie zapisane w małym pliku nie dostaje już wyższej oceny ostrości niż to samo zdjęcie w pełnym rozmiarze. Małe pliki ocenią się raz od nowa.', pics: [] },
    { title: 'Lepszy wybór z AI', text: 'AI porównuje podobne ujęcia między sobą i dobrze układa pierwsze pięć zdjęć, bo te widać najpierw. Kolejność zmienisz, przeciągając zdjęcia. Ostateczny wybór zawsze robi Sonnet.', pics: [['ai-kolejnosc', '']] },
    { title: 'Nazwy po kolei', text: 'Kopiowane zdjęcia mogą dostać nazwy z numerami, na przykład ppt44_01.jpg. Możesz je też zapisać od razu w wybranym folderze.', pics: [['nazwy-po-kolei', '']] },
    { title: 'JPG ze złą końcówką', text: 'Zdjęcie JPG, które ma w nazwie na przykład .png, też się wczyta. Gdy w dodanym folderze nic nie widać, program mówi dlaczego.', pics: [] },
  ],
};
/** Po aktualizacji z wersji `old`. Nowy użytkownik nie potrzebuje listy zmian. */
function showNews(old) {
  if (!old || S.version !== NEWS.version || old === S.version || localStorage.getItem('news') === NEWS.version) return;
  $('newsTitle').textContent = `Co nowego w ${NEWS.version}`;
  $('newsAll').innerHTML = NEWS.items.map(x => `<section><h3>${esc(x.title)}</h3><p>${esc(x.text)}</p>${x.pics.length ? `<div class="show${x.pics.length > 1 ? ' pair' : ''}">${x.pics.map(([f, t]) => `<figure><img alt="${esc(t || x.title)}" src="news/${f}.webp">${t ? `<figcaption>${esc(t)}</figcaption>` : ''}</figure>`).join('')}</div>` : ''}</section>`).join('');
  $('newsBox').showModal();
  $('newsAll').scrollTop = 0;
}
$('newsClose').onclick = () => $('newsBox').close();
// dopiero zamknięte okienko uznajemy za przeczytane
$('newsBox').addEventListener('close', () => { if (!$('newsBox').open) localStorage.setItem('news', NEWS.version); });
