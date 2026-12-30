# Jak program ocenia

Wszystkie oceny są od 0 do 100. Liczy je komputer użytkownika z samego obrazu, bez AI i bez internetu.

## Razem

- Bez twarzy: 75% ostrość i 25% ekspozycja.
- Z twarzami: zamiast samej ostrości liczy się 60% ostrości głównych twarzy i 40% ostrości zdjęcia.

Ocena razem nie mówi, czy zdjęcie jest ładne. Nie zna tematu, chwili, emocji ani kompozycji.

## Ostrość

Program dzieli zdjęcie na małe pola i w najbardziej kontrastowych porównuje drobne szczegóły z czterokrotnie grubszymi. Rozmycie zabiera najpierw te drobne. Liczy się ostrzejsza część pól, więc rozmyte tło nie szkodzi. Szum i ziarno są odejmowane. Zdjęcia mniejsze niż 3000 pikseli są najpierw powiększane do tego rozmiaru, żeby mały plik nie dostawał więcej niż duży.

Znane słabości: mgła, dym, gładkie niebo, piasek, śnieg i woda mają mało drobnych krawędzi, więc ostre zdjęcie może dostać za mało. Zamierzone poruszenie zawsze wychodzi jako nieostrość.

## Twarze

Mały model na komputerze znajduje twarze i mierzy ich ostrość tą samą metodą. Zgaduje też, czy oczy są zamknięte. Bardzo małe twarze, poniżej 40 pikseli, są pomijane. Profile, okulary i mocny cień mogą go zmylić.

## Ekspozycja

Zaczyna się od 100 punktów. Odejmuje:

- za prześwietlenia, czyli punkty całkiem białe: 2,5 punktu za każdy procent zdjęcia, najwyżej 50,
- za zupełną czerń: 1,5 punktu za każdy procent, najwyżej 35,
- za różnicę od jasności, którą program uznałby za dobrą: 20 punktów za każdy stopień EV, najwyżej 60.

Znane słabości: noc, zmierzch, sceny pod światło i jasny śnieg są czasem oceniane jak błąd, choć są zamierzone.

## Pola w `zadanie.json`

`razem`, `ostrosc`, `ekspozycja`, `twarze` (ostrość głównych twarzy), `szum` (w poziomach jasności, więcej to gorzej), `przepalenia_procent` i `czern_procent`.
