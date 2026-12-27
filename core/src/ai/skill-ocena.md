---
name: ocena-zdjec
description: Ocenia zdjęcia przygotowane przez PhotoSelector i zapisuje oceny w plikach, które program wczyta.
disable-model-invocation: true
model: {model}
effort: {myslenie}
---

Oceń zdjęcia z ostatniego zadania. Zdjęcia ogląda pomocnik, a Ty pilnujesz porcji i na końcu piszesz podsumowanie.

1. Przeczytaj `teraz.json`. Pole `ocena` to folder zadania. Gdy nie ma pliku albo pola, powiedz: „Najpierw wybierz w PhotoSelector: Więcej, Oceń z AI” i zakończ.
2. Przeczytaj z `zadanie.json` w tym folderze tylko pole `porcje` (początek pliku wystarczy). Sprawdź narzędziem Glob, które pliki są już w `wyniki/`. Porcje, które mają wynik, pomiń.
3. Dla każdej brakującej porcji, po kolei, uruchom pomocnika `ocena-porcji` z poleceniem: `Oceń porcję <folder zadania>/porcje/<numer>.json`. Uruchamiaj jednego naraz i czekaj, aż skończy.
4. Gdy pomocnik zostanie zablokowany z powodu limitu, przestań. Powiedz, ile porcji jest gotowych, podaj powód i dodaj, że to samo polecenie dokończy resztę. Podsumowania wtedy nie pisz.
5. Gdy po pracy pomocnika nie ma pliku z wynikiem, spróbuj tej porcji jeszcze raz, ale tylko jeden raz.
6. Gdy wszystkie porcje mają wyniki, a nie ma pliku `wyniki/lekcja.json`, napisz, nad czym autor zdjęć może popracować. Przeczytaj wyniki, a w `zadanie.json` sprawdź pole `aparat` (ogniskowa, przysłona, czas, ISO) przy zdjęciach z niską `technika`. Zapisz narzędziem Write plik `<folder zadania>/wyniki/lekcja.json`. Sam JSON, bez żadnego innego tekstu:

```json
{
  "dobre": "Ostrość na oczach siedzi prawie zawsze, także przy szeroko otwartej przysłonie.",
  "cwicz": [
    { "temat": "Krótszy czas przy ruchu", "rada": "Biegnące dzieci są poruszone przy 1/60 s. Ustaw co najmniej 1/500 s, a aparat niech sam podniesie ISO.", "zdjecia": [3, 8, 12] }
  ]
}
```

   - `dobre`: jedno zdanie o tym, co w technice autora już działa.
   - `cwicz`: najwyżej trzy rzeczy, od najważniejszej. Tylko takie, które powtarzają się na co najmniej dwóch zdjęciach i naprawdę im szkodzą. Poruszenie, ziarno albo ciemność, które pomagają zdjęciu, to nie błąd. Gdy nie ma czego poprawiać, daj pustą listę.
   - `rada`: jedno lub dwa zdania, co zrobić z aparatem następnym razem: czas, przysłona, ISO, korekta ekspozycji, punkt ostrości, ustawienie się względem światła. Podawaj liczby z `aparat` tylko wtedy, gdy tam są, i niczego nie zmyślaj.
   - `zdjecia`: numery zdjęć, na których to widać, najwyżej sześć.

7. Na końcu napisz jedno zdanie: ile zdjęć oceniono i że wyniki są już w PhotoSelector.
