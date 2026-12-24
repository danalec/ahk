# Co poprawia SIMD, a czego nie

| [English](../simd.md) | [Español](../es/simd.md) | [Português (Brasil)](../pt-BR/simd.md) | [Français](../fr/simd.md) | [Italiano](../it/simd.md) | [Polski](simd.md) | [Türkçe](../tr/simd.md) | [Deutsch](../de/simd.md) | [Русский](../ru/simd.md) | [日本語](../ja/simd.md) | [中文（简体）](../zh/simd.md) | [繁體中文](../zh-Hant/simd.md) | [한국어](../ko/simd.md) |

Language: Polski


Drzewo **nie ma ręcznie pisanych intrinsiców SIMD**. Każdy zysk z budowania SIMD
pochodzi z dwóch miejsc: autowektoryzatora LLVM, który zamienia ciasną pętlę
w instrukcje wektorowe, oraz własnych wektoryzowanych prymitywów biblioteki
standardowej (wyszukiwanie bajtów pod `str::find`, `memcpy`/`memmove`,
konwersje UTF). Budowanie SIMD włącza je przez podniesienie bazowego poziomu
procesora; nie dodaje nowej ścieżki kodu.

To właśnie robią te budowania:

| Budowanie | Flagi | Gdzie |
|---|---|---|
| zadanie `simd` w CI | `x86-64-v2` / `v3` / `v4`, `neoverse-n1`, `apple-m1` | `.github/workflows/ci.yml` |
| AUR `ahk-git` | `-C target-cpu=native` (budowane na maszynie użytkownika) | `packaging/aur-git/PKGBUILD` |
| Nix `ahk-simd` | `x86-64-v3` / `neoverse-n1` / `apple-m1` (odtwarzalne) | `flake.nix` |

Zwykły pakiet `ahk` pozostaje przenośną bazą (`x86-64`, tylko SSE2); budowania
SIMD są opcjonalne i wymieniają przenośność na szybkość. `v2` dodaje
SSE4.2/popcnt, `v3` dodaje AVX2/FMA/BMI2, `v4` dodaje AVX-512; na ARM baza NEON
jest już włączona, a wymienione procesory dodają szersze rozszerzenia.

Poniższe sekcje wymieniają funkcje, których gorąca ścieżka jest pętlą, którą
wektoryzator może poszerzyć, wraz z plikiem, który ją zawiera. Zysk jest
kształtem, a nie benchmarkiem: zależy od danych (tekst ASCII się wektoryzuje;
ciąg znaków astralnych nie, bo `char` ma cztery bajty, a pętla biegnie po
punktach kodowych, nie po bajtach).

- [Wyszukiwanie i zamiana tekstu](#wyszukiwanie-i-zamiana-tekstu)
- [Skanowanie tekstu i wielkość liter](#skanowanie-tekstu-i-wielkość-liter)
- [Kodowania](#kodowania)
- [Kolekcje i przenoszenie pamięci](#kolekcje-i-przenoszenie-pamięci)
- [Ekran](#ekran)
- [Czego SIMD nie poprawia](#czego-simd-nie-poprawia)

---

## Wyszukiwanie i zamiana tekstu

`InStr`, `StrReplace`, `StrSplit` (oraz `find` z rozszerzeń `ks`) przechodzą
przez `find_in_sense` (`crates/ahk/src/builtins.rs`). W wariancie
z rozróżnianiem wielkości liter jest to `text.find(needle)` — dwukierunkowe
wyszukiwanie podłańcucha z biblioteki standardowej, którego wewnętrzne
porównanie bajtów jest wektoryzowanym skanem w stylu `memchr` z `core`. Na bazie
SIMD ten skan czyta 16/32 bajty naraz zamiast jednego, więc zysk widać przy
długim przeszukiwanym tekście z rzadko występującą igłą.

Warianty bez rozróżniania wielkości liter przechodzą przez
`find_ignoring_case`, pętlę składania i porównywania po tekście. To pętla,
którą wektoryzator potrafi poszerzyć dla ciągów ASCII, ale składanie rozgałęzia
się na wielkości liter każdego znaku, więc zysk jest mniejszy niż w ścieżce
wrażliwej.

`StrReplace` powtarza wyszukiwanie w pozostałej części tekstu raz na każdą
zamianę, więc dziedziczy zysk wyszukiwania pomnożony przez liczbę trafień.

## Skanowanie tekstu i wielkość liter

`StrLen`, `Trim`, `LTrim`/`RTrim`, `StrLower`/`StrUpper` oraz podział w
`StrSplit` to skany po znakach lub bajtach łańcucha
(`crates/ahk/src/builtins.rs`). Test białych znaków w `Trim` i składanie
wielkości liter w ASCII to predykaty bajtowe, które wektoryzator poszerza;
liczenie w `StrLen` po łańcuchu UTF-8 to pętla dekodowania, która poszerza się
na ciągach ASCII (jeden bajt na znak) i wraca do trybu skalarnego na sekwencjach
wielobajtowych.

## Kodowania

Konwersje UTF-8 ↔ UTF-16 (`crates/ahk/src/text16.rs` oraz kodowanie
i dekodowanie warstwy plików w `crates/ahk/src/files.rs`) to pętle po
jednostkach kodu. Szybka ścieżka ASCII — ciąg jednostek poniżej 0x80 — to
kopiowanie z poszerzeniem lub zwężeniem, które wektoryzator zamienia
w instrukcję pack/unpack, więc czytanie i zapis pliku w większości ASCII to
miejsce, gdzie budowanie SIMD się opłaca. Obsługa surogatów w `text16.rs`
(obszar prywatnego użytku, który zastępuje samotny surogat) to rozgałęzienie na
jednostkę i pozostaje skalarna.

## Kolekcje i przenoszenie pamięci

`Array.Clone`, wycinek `Array`, `Join` oraz rozrastanie tabel `Array`/`Map`
przenoszą wektory `Value` przez `memcpy`/`memmove`, które są SIMD na każdej
bazie godnej wymienienia. `Sort` (`crates/ahk/src/builtins.rs`) to sortowanie
przez porównania: same porównania są skalarne, ale przenoszenie elementów
i wydobycie klucza sortowania (tekst lub liczba na element) korzystają
z wektoryzowanych przeniesień i ze skanów tekstu opisanych wyżej. `Map` to
`BTreeMap`, więc jej wyszukiwania to drzewa porównań, a nie hash SIMD.

## Ekran

`PixelSearch` i `PixelGetColor` czytają bufor przechwytywania i porównują
piksele (`crates/ahk/src/pictures.rs` oraz ekran pulpitu). Wyszukiwanie
w obszarze to porównanie piksel po pikselu z docelowym kolorem z tolerancją —
pętla po buforze, którą wektoryzator poszerza, więc duży obszar z wąską
tolerancją to przypadek SIMD na ekranie. Samo przechwytywanie należy do maszyny
(`grim`, `XGetImage`, `BitBlt`), nie do drzewa, i nie zmienia się od flag.

## Czego SIMD nie poprawia

Szczerze o reszcie:

- **Interpreter.** Rozgałęzianie polecenia, parsowanie i obliczanie wyrażenia to
  rozgałęzione przechodzenia po drzewie, a nie pętle równoległe na danych.
  Budowanie SIMD nie przyspiesza skryptu złożonego z wielu drobnych poleceń.
- **Matematyka skalarna.** `Abs`, `Floor`, `Ceil`, `Round`, `Mod`, `Sqrt`,
  `Sin`, `Cos`, `Log`, `Exp` (`crates/ahk/src/math.rs`) działają na jednej
  liczbie naraz; te transcendentalne to wywołania libm. Nie ma matematyki
  tablicowej do wektoryzacji, więc zysk jest zerowy, chyba że skrypt podaje je
  w ciasnej pętli, którą wektoryzator widzi.
- **Wyszukiwania w `Map`.** `BTreeMap` to drzewo porównań; żadnego hasha,
  żadnego SIMD.
- **Liczba → tekst w `Format`.** Wydobywanie cyfr w `format_integer`/
  `format_float` (`crates/ahk/src/builtins.rs`, `crates/ahk/src/float_text.rs`)
  to krótka pętla skalarna na liczbę; szerokość pojedynczej liczby jest zbyt
  mała, by ją wektoryzować.
- **Wszystko mocno astralne.** Pętla po `char` to pętla po czterobajtowych
  punktach kodowych; bajtowe sztuczki wektoryzatora działają na szybkiej
  ścieżce ASCII, a nie na łańcuchu emoji.

Budowanie SIMD jest więc zyskiem dla skryptów, które przenoszą dużo bajtów —
długi tekst wyszukiwany lub zamieniany, pliki w większości ASCII czytane lub
zapisywane, duże tablice kopiowane lub sortowane, duże obszary pikseli — a niczym
dla skryptów, które są głównie przepływem sterowania i arytmetyką skalarną.
Zadanie `simd` w CI buduje i testuje bazy, aby regresja w którejkolwiek z tych
ścieżek została złapana; nie twierdzi, że daje przyspieszenie, którego pętla
dać nie może.
