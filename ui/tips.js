'use strict';
/** Znaki zapytania z objaśnieniem w dymku. Dymek jest jeden i stoi nad wszystkim, także nad otwartym okienkiem. */
const ABOUT = {
  save: ['Trzy sposoby zapisu', '„Zapisz” pamięta Twoje suwaki przy zdjęciu. Plik się nie zmienia, więc możesz je potem poprawić.\n„Zapisz kopię”, a przy RAW-ie „Zapisz jako JPG”, tworzy nowy plik.\n„Nadpisz JPG” podmienia zdjęcie. Oryginał zostaje schowany i da się go przywrócić.'],
  highlights: ['Światła', 'Co mają robić jasne miejsca, na przykład niebo, gdy ruszasz ekspozycją.\nZwykłe: jaśnieją i ciemnieją razem ze zdjęciem.\nZostaw: zostają takie, jak były.\nAuto: program pilnuje, żeby się nie przepaliły.\nRęcznie: ustawiasz je osobnym suwakiem.'],
  shadows: ['Cienie', 'Co mają robić ciemne miejsca, gdy ruszasz ekspozycją.\nZwykłe: zmieniają się razem ze zdjęciem.\nZostaw: zostają takie, jak były.\nAuto: program wydobywa z nich szczegóły.\nRęcznie: ustawiasz je osobnym suwakiem.'],
  saveCrop: ['Zapis kadru', '„Zapisz” pamięta kadr przy zdjęciu. Plik na dysku się nie zmienia, więc możesz go potem poprawić. „Zapisz od razu kopię” tworzy nowy plik obok oryginału.'],
  rate: ['Oceń z AI', 'AI ogląda każde zdjęcie i pisze, co w nim działa, jaka jest technika i co poprawić. Na końcu radzi, nad czym popracować. Zdjęcia zostają bez zmian.'],
  pick: ['Wybierz na sociale z AI', 'Podajesz temat wpisu, a AI wybiera pasujące zdjęcia i układa je w kolejności. Potem je skopiujesz albo złożysz w kolaż. Program niczego nie publikuje.'],
  rework: ['Przerób z AI', 'AI dobiera styl, światło i kadr, na przykład jednolite retro. Najpierw oglądasz propozycje, a wybrane program zapisuje jako kopie w nowym folderze.'],
  claude: ['Praca z Claude Code', 'Zdjęcia ogląda Twój własny Claude Code, w ramach Twojego planu. Program przygotowuje małe kopie i wczytuje odpowiedzi.'],
  folder: ['Folder wymiany', 'Program zostawia tu małe kopie i opis zadania, a Claude zapisuje odpowiedzi. W tym folderze otwierasz Claude Code.'],
  five: ['Limit 5 godzin', 'Plan Claude ma limit, który odnawia się co 5 godzin. Tu ustawiasz, jaką jego część mogą zużyć razem wszystkie zadania z programu.'],
  week: ['Limit tygodnia', 'Drugi limit planu Claude, liczony na cały tydzień. Zadania staną, gdy dojdą do któregokolwiek z tych dwóch progów.'],
  eye: ['Okiem jakiego fotografa', 'Decyduje, co AI ceni najbardziej i jakim głosem pisze. To samo zdjęcie może dostać inną ocenę jako kadr z ulicy, a inną jako rodzinna pamiątka.'],
  model: ['Model', 'Który Claude ogląda zdjęcia. Zacznij od Haiku. Gdy opisy są zbyt ogólne, sprawdź Sonnet na kilku ulubionych i porównaj.'],
  effort: ['Ile ma myśleć', 'Jak długo AI zastanawia się nad zdjęciami. „Średnio” zwykle wystarcza, a „Dużo” warto wybrać przy małej, ważnej sesji.'],
  log: ['Dziennik AI', 'Zbiera w pliku oceny AI, liczby programu i Twoje kciuki. Pokazuje, gdzie program myli się w ocenach.'],
  rules: ['Umiejętność', 'Zasady, według których AI ocenia zdjęcia. Możesz je zmienić po swojemu, a program zostawi Twoją wersję.'],
  sign: ['Znak wodny', 'Twoje logo albo podpis na zdjęciu, żeby było wiadomo, czyje jest. Znak trafia do ustawień zdjęcia, a plik zmieni się dopiero przy zapisie.'],
  signTwo: ['Dzienny i nocny', 'Ciemny znak ginie na ciemnym zdjęciu, a jasny na jasnym. Dlatego możesz mieć dwa, a program na każdym zdjęciu użyje tego, który lepiej widać.'],
  signPower: ['Krycie', 'Jak mocno widać znak. Przy małym kryciu prześwituje i mniej przeszkadza, ale łatwiej go przeoczyć.'],
  signBack: ['Pod znakiem', 'Cień, obrys albo tło pomagają odczytać znak tam, gdzie zdjęcie ma dużo szczegółów.'],
  signSpots: ['Miejsce', 'Kliknij jedno z dziewięciu miejsc. Znak stanie tak samo na wszystkich zdjęciach. Możesz go też przeciągnąć na zdjęciu.'],
  signSwap: ['Stary znak', 'Te zdjęcia mają już znak. „Podmień” wstawi nowy zamiast starego, a „Pomiń” zostawi je tak, jak są.'],
  signWrong: ['Program się pomylił?', 'Program zna tylko znaki dodane przez siebie. Tu powiesz mu, że zdjęcie ma już znak z innego programu albo że go nie ma.'],
};
const about = k => `<button type="button" class="what about" data-about="${k}" aria-label="${esc(ABOUT[k].join('. '))}"><em></em></button>`;
for (const e of document.querySelectorAll('i[data-tip]')) e.outerHTML = about(/** @type {HTMLElement} */ (e).dataset.tip);

let aboutAt = null;
function tellAbout(b) {
  const box = $('about');
  if (!b) { if (aboutAt) { aboutAt = null; box.hidePopover(); } return; }
  if (b === aboutAt) return;
  const [title, text] = ABOUT[b.dataset.about];
  box.innerHTML = `<b>${esc(title)}</b>${esc(text)}`;
  // pokazany od nowa staje nad okienkiem, które otwarto w międzyczasie
  if (aboutAt) box.hidePopover();
  aboutAt = b; box.showPopover();
  placeAbout();
}
function placeAbout() {
  const box = $('about'), b = aboutAt, r = b.getBoundingClientRect(), w = box.offsetWidth, h = box.offsetHeight, under = r.bottom + 8;
  box.style.left = Math.max(12, Math.min(innerWidth - w - 12, r.left + r.width / 2 - w / 2)) + 'px';
  box.style.top = (under + h > innerHeight - 12 ? Math.max(12, r.top - 8 - h) : under) + 'px';
}
const aboutOf = e => e.target instanceof Element ? e.target.closest('[data-about]') : null;
document.addEventListener('pointerover', e => tellAbout(aboutOf(e)));
document.addEventListener('focusin', e => { if (e.target.matches(':focus-visible')) tellAbout(aboutOf(e)); });
// przewijanie bywa zgłaszane z opóźnieniem, więc dymek idzie za swoim „?”, a znika dopiero, gdy nikt na nim nie stoi
document.addEventListener('scroll', () => { if (aboutAt) { if (aboutAt.isConnected && aboutAt.matches(':hover,:focus-visible')) placeAbout(); else tellAbout(null); } }, { capture: true, passive: true });
document.addEventListener('close', () => tellAbout(null), true);
document.addEventListener('pointerleave', () => tellAbout(null));
addEventListener('blur', () => tellAbout(null));
addEventListener('keydown', e => { if (e.key === 'Escape') tellAbout(null); }, true);
// kliknięcie tylko pokazuje objaśnienie: nie zamyka menu i nie przełącza niczego obok
addEventListener('click', e => { const b = aboutOf(e); if (b) { e.preventDefault(); e.stopPropagation(); tellAbout(b); } }, true);
