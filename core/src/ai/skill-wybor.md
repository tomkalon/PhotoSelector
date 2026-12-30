---
name: wybierz-zdjecia
description: Wybiera zdjęcia na sociale albo do albumu ze zdjęć przygotowanych przez PhotoSelector, na podany temat i w dobrej kolejności.
disable-model-invocation: true
model: sonnet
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
   - ułóż je tak, jak mówi punkt „Pierwsze pięć”, a ostatnie niech domyka opowieść,
   - lepiej dać mniej zdjęć niż dokładać słabe. Zdjęcia, na których ktoś wygląda niekorzystnie, pomiń.
   Gdy `ile` jest większe niż 20, to wybór na album. Nie oglądaj wtedy wszystkiego drugi raz, bo tyle obrazów nie zmieści się w rozmowie:
   - wybieraj z wyników porcji, według `pasuje` i `powod`. Zdjęć poniżej 50 i takich, na których ktoś wygląda niekorzystnie, nie bierz, nawet gdy zabraknie do `ile`,
   - zdjęcia z tym samym numerem `seria` w `porcje/` to jedno ujęcie w kilku wersjach: zostaw z nich najlepsze, a drugie tylko wtedy, gdy pokazuje co innego,
   - obejrzyj z `podglady/` najwyżej 40 kopii, po kilka naraz: najpierw około dziesięciu kandydatów na pierwsze pięć, potem zdjęcia z granicy wyboru, czyli ostatnie, które się mieszczą, i pierwsze, które odpadają, a na końcu te, które z opisów wyglądają na powtórki. Porcje oceniano osobno, więc na granicy kilka punktów różnicy nic nie znaczy i decyduje to, co widzisz,
   - pierwsze pięć ułóż tak, jak mówi punkt „Pierwsze pięć”. Od szóstego prowadź opowieść od początku do końca. Zwykle pasuje kolejność numerów, a obok siebie dawaj raz widok, raz człowieka, raz szczegół,
   - w `powod` napisz jedno krótkie zdanie.
6. Pierwsze pięć. Tyle zdjęć widać w większym wpisie, zanim ktoś go otworzy, więc to one decydują, czy ktoś się zatrzyma. Dotyczy to wpisu i albumu, a gdy wybierasz mniej niż pięć, wszystkich:
   - pierwsze jest najmocniejsze: od razu wiadomo, o co chodzi, także na małym ekranie, i widać na nim temat,
   - od drugiego do piątego każde pokazuje co innego: szeroki widok, człowieka, emocję albo gest, szczegół. Żadne dwa nie mogą być podobne,
   - każde z nich musi bronić się samo, bez reszty wpisu. Zdjęcia, które tylko łączą opowieść, dawaj dalej,
   - nie odkładaj mocnych zdjęć na koniec. Gdy szóste jest lepsze od czwartego, zamień je.
   Zanim zapiszesz, wyobraź sobie te pięć zdjęć obok siebie i sprawdź, czy opowiadają o temacie bez żadnego opisu.
7. Zapisz narzędziem Write plik `<folder zadania>/wyniki/wybor.json`. Sam JSON, w kolejności publikacji albo albumu:

```json
[
  { "nr": 12, "powod": "Na początek, bo samotna łódka we mgle od razu daje spokój tego poranka." }
]
```

`powod` to jedno lub dwa zdania po polsku: dlaczego to zdjęcie i dlaczego w tym miejscu. Gdy widać czyjś adres, dokument, tablicę rejestracyjną albo dziecko, przypomnij, żeby sprawdzić, czy można to pokazać. Bez cudzysłowów prostych w środku.

8. Na końcu napisz jedno lub dwa zdania: ile zdjęć wybrałeś, co je łączy i że czekają w PhotoSelector. Gdy nic nie pasuje do tematu, zapisz pustą listę `[]` i powiedz to wprost.
