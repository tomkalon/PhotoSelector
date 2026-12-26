'use strict';
/**
 * Co się zmieniło w tej wersji. Okienko pokazuje się raz, przy pierwszym uruchomieniu po aktualizacji.
 * Ta sama treść jest na GitHubie w `zmiany/<wersja>.md` (pilnuje tego `tests/ui.cjs`), a obrazki w `ui/news`.
 */
const NEWS = {
  version: '0.12.0',
  items: [
    { title: 'Zapisaną kopię można dalej zmieniać', text: 'Otwórz Korektę kopii, a suwaki będą ustawione tak, jak przy zapisie. Program liczy zdjęcie od oryginału, więc jakość nie spada.', pics: [['kopia-przed', 'Zapisana kopia'], ['kopia-po', 'Ta sama kopia po zmianie']] },
    { title: 'Dwa LUT-y naraz', text: 'W Korekcie, nad suwakami koloru, jest podwójny przycisk. „Nałóż drugi” kładzie jeden LUT na drugi, a „Miksuj dwa” łączy je w wybranych proporcjach.', pics: [['lut-jeden', 'Klisza'], ['lut-dwa', 'Klisza, a na to Retro']] },
    { title: 'Jeden przycisk do cofania', text: 'Strzałka obok „Wyzeruj” otwiera listę. Jednym kliknięciem wrócisz do oryginału albo do zapisanej kopii.', pics: [['powroty', '']] },
    { title: 'Zdjęcia prosto do schowka', text: 'Na ekranie sesji wybierz „Więcej”, a potem „Kopiuj zdjęcia…”. Wkleisz je klawiszami Ctrl+V na Facebooku, w poczcie albo w folderze.', pics: [['schowek', '']] },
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
