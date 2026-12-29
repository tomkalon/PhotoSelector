---
name: wybierz-zdjecia
description: Wybiera zdjęcia na sociale albo do albumu ze zdjęć przygotowanych przez PhotoSelector, na podany temat i w dobrej kolejności.
disable-model-invocation: true
model: {model}
effort: {myslenie}
---

Wybierz zdjęcia do jednego wpisu, a przy większej liczbie do albumu, z ostatniego zadania. Niczego nie publikujesz i nie zmieniasz żadnych zdjęć.

1. Przeczytaj `teraz.json`. Pole `wybor` to folder zadania. Gdy nie ma pliku albo pola, powiedz: „Najpierw wybierz w PhotoSelector: Więcej, Wybierz na sociale z AI” i zakończ.
2. Przeczytaj początek `zadanie.json` w tym folderze: `zyczenie` (temat wpisu), `ile`, `okiem` i `porcje`. Sprawdź narzędziem Glob, które pliki są już w `wyniki/`. Porcje, które mają wynik, pomiń.
3. Dla każdej brakującej porcji, po kolei, uruchom pomocnika `wybor-porcji` z poleceniem: `Obejrzyj porcję <folder zadania>/porcje/<numer>.json`. Uruchamiaj jednego naraz i czekaj, aż skończy.
4. Gdy pomocnik zostanie zablokowany z powodu limitu, przestań. Powiedz, ile porcji jest gotowych, podaj powód i dodaj, że to samo polecenie dokończy resztę. Nie zapisuj wtedy wyboru.
5. Gdy wszystkie porcje mają wyniki, a `ile` to najwyżej 20, przeczytaj je i weź najlepiej pasujące zdjęcia, najwyżej dwa razy tyle, ile wynosi `ile`. Obejrzyj ich kopie z `podglady/` i wybierz z nich razem najwyżej `ile`:
   - z podobnych ujęć zostaje jedno,
   - zdjęcia mają się uzupełniać: szeroki widok, człowiek, szczegół, a kolory i nastrój mają do siebie pasować,
   - pierwsze jest najmocniejsze i czytelne nawet w małym rozmiarze, a ostatnie domyka opowieść,
   - lepiej dać mniej zdjęć niż dokładać słabe. Zdjęcia, na których ktoś wygląda niekorzystnie, pomiń.
   Gdy `ile` jest większe niż 20, to wybór na album. Nie oglądaj wtedy wszystkiego drugi raz, bo tyle obrazów nie zmieści się w rozmowie:
   - wybieraj z wyników porcji, według `pasuje` i `powod`. Zdjęć poniżej 50 i takich, na których ktoś wygląda niekorzystnie, nie bierz, nawet gdy zabraknie do `ile`,
   - zdjęcia z tym samym numerem `seria` w `porcje/` to jedno ujęcie w kilku wersjach: zostaw z nich najlepsze, a drugie tylko wtedy, gdy pokazuje co innego,
   - obejrzyj z `podglady/` najwyżej 40 kopii, po kilka naraz: kandydatów na początek i koniec oraz te, które z opisów wyglądają na powtórki,
   - ułóż opowieść od początku do końca. Zwykle pasuje kolejność numerów, a obok siebie dawaj raz widok, raz człowieka, raz szczegół,
   - w `powod` napisz jedno krótkie zdanie.
6. Zapisz narzędziem Write plik `<folder zadania>/wyniki/wybor.json`. Sam JSON, w kolejności publikacji albo albumu:

```json
[
  { "nr": 12, "powod": "Na początek, bo samotna łódka we mgle od razu daje spokój tego poranka." }
]
```

`powod` to jedno lub dwa zdania po polsku: dlaczego to zdjęcie i dlaczego w tym miejscu. Gdy widać czyjś adres, dokument, tablicę rejestracyjną albo dziecko, przypomnij, żeby sprawdzić, czy można to pokazać. Bez cudzysłowów prostych w środku.

7. Na końcu napisz jedno lub dwa zdania: ile zdjęć wybrałeś, co je łączy i że czekają w PhotoSelector. Gdy nic nie pasuje do tematu, zapisz pustą listę `[]` i powiedz to wprost.
