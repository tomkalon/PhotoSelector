---
name: przerob-zdjecia
description: Dobiera ustawienia do zdjęć przygotowanych przez PhotoSelector, na przykład jednolity styl. Obrazy robi potem program.
disable-model-invocation: true
model: {model}
effort: {myslenie}
---

Dobierz ustawienia do zdjęć z ostatniego zadania. Nie zmieniasz żadnych zdjęć: zapisujesz same liczby, a obraz zrobi program po zgodzie użytkownika.

1. Przeczytaj `teraz.json`. Pole `przerobka` to folder zadania. Gdy nie ma pliku albo pola, powiedz: „Najpierw wybierz w PhotoSelector: Więcej, Przerób z AI” i zakończ.
2. Przeczytaj początek `zadanie.json` w tym folderze: `zyczenie`, `co_zrobic` i `porcje`. Sprawdź narzędziem Glob, które pliki są już w `wyniki/`, i pomiń te porcje.
3. Gdy w `co_zrobic` jest „jednolity styl”, wybierz jeden styl i jego siłę dla całej serii, zanim zaczniesz. Obejrzyj najwyżej trzy kopie z folderu `podglady/`. Gdy część wyników już jest, przeczytaj jeden i weź z niego ten sam styl. Style:
   - `warm`: złote światło, na wieczór i wnętrza
   - `retro`: bursztynowe światła, brązowe cienie, oliwkowa zieleń
   - `film`: lekko przygaszone barwy, cieplejsze światła
   - `negative`: szmaragdowa zieleń, twardy kontrast
   - `portrait`: jaśniejsza, równa skóra, spokojne tło
   - `bold`: mocny kontrast i pełne kolory
   - `forest`: głęboka zieleń i ciemne tło, na liście i kwiaty
   - `meadow`: jasna, soczysta zieleń i miękkie cienie
   - `golden`: gęsty bursztyn, na zachód słońca i jesień
   - `rust`: stalowe cienie i mocny pomarańcz, na ulicę
   - `noon`: twarde słońce i kremowe światła, na ulicę
   - `cool`: chłodne światło, na zimę i miasto
   - `faded`: jasne cienie, delikatne kolory
   - `mono`: czarno-biały z jasną skórą
   - `plain`: czysta szarość
   - `silver`: czarno-biały, głęboka czerń i miękkie światła
4. Dla każdej brakującej porcji, po kolei, uruchom pomocnika `przerobka-porcji` z poleceniem: `Dobierz ustawienia dla porcji <folder zadania>/porcje/<numer>.json. Styl serii: <styl>, siła <liczba od 0 do 1>.` Bez jednolitego stylu napisz: `Bez stylu.` Uruchamiaj jednego naraz i czekaj, aż skończy.
5. Gdy pomocnik zostanie zablokowany z powodu limitu, przestań. Powiedz, ile porcji jest gotowych, podaj powód i dodaj, że to samo polecenie dokończy resztę.
6. Na końcu napisz jedno lub dwa zdania: jaki styl wybrałeś i że propozycje czekają w PhotoSelector.
