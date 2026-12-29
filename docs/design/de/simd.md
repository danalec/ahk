# Was SIMD verbessert und was nicht

| [English](../simd.md) | [Español](../es/simd.md) | [Português (Brasil)](../pt-BR/simd.md) | [Français](../fr/simd.md) | [Italiano](../it/simd.md) | [Polski](../pl/simd.md) | [Türkçe](../tr/simd.md) | [Deutsch](simd.md) | [Русский](../ru/simd.md) | [日本語](../ja/simd.md) | [中文（简体）](../zh/simd.md) | [繁體中文](../zh-Hant/simd.md) | [한국어](../ko/simd.md) |

Language: Deutsch


Der Baum hat **keine von Hand geschriebenen SIMD-Intrinsics**. Jeder Gewinn
eines SIMD-Builds kommt von zwei Stellen: dem Auto-Vektorisierer von LLVM, der
eine enge Schleife in Vektorbefehle verwandelt, und den eigenen vektorisierten
Primitiven der Standardbibliothek (die Bytesuche hinter `str::find`,
`memcpy`/`memmove`, die UTF-Konvertierungen). Ein SIMD-Build schaltet diese ein,
indem er die CPU-Baseline hebt; er fügt keinen neuen Codepfad hinzu.

Das ist, was die Builds tun:

| Build | Die Flags | Wo |
|---|---|---|
| CI-Job `simd` | `x86-64-v2` / `v3` / `v4`, `neoverse-n1`, `apple-m1` | `.github/workflows/ci.yml` |
| AUR `ahk-git` | `-C target-cpu=native` (auf der Maschine des Nutzers gebaut) | `packaging/aur-git/PKGBUILD` |
| Nix `ahk-simd` | `x86-64-v3` / `neoverse-n1` / `apple-m1` (reproduzierbar) | `flake.nix` |

Das schlichte Paket `ahk` bleibt die portable Baseline (`x86-64`, nur SSE2);
die SIMD-Builds sind opt-in und tauschen Portabilität gegen Geschwindigkeit.
`v2` fügt SSE4.2/popcnt hinzu, `v3` fügt AVX2/FMA/BMI2 hinzu, `v4` fügt AVX-512
hinzu; auf ARM ist die NEON-Baseline bereits an, und die genannten CPUs fügen
die breiteren Erweiterungen hinzu.

Die Abschnitte unten nennen die Funktionen, deren Hot Path eine Schleife ist,
die der Vektoriserer verbreitern kann, mit der Datei, die sie enthält. Der
Gewinn ist eine Form, kein Benchmark: er hängt von den Daten ab (ASCII-Text
vektorisiert; eine Zeichenkette aus astralen Zeichen nicht, weil ein `char` vier
Bytes groß ist und die Schleife über Codepunkte läuft, nicht über Bytes).

- [Suche und Ersetzung von Text](#suche-und-ersetzung-von-text)
- [Textdurchlauf und Groß-Klein-Schreibung](#textdurchlauf-und-groß-klein-schreibung)
- [Die Kodierungen](#die-kodierungen)
- [Sammlungen und Speicherverschiebungen](#sammlungen-und-speicherverschiebungen)
- [Der Bildschirm](#der-bildschirm)
- [Was SIMD nicht verbessert](#was-simd-nicht-verbessert)

---

## Suche und Ersetzung von Text

`InStr`, `StrReplace`, `StrSplit` (und das `find` der `ks`-Erweiterungen)
gehen alle durch `find_in_sense` (`crates/ahk/src/builtins.rs`). Im
Groß-/Kleinschreibung-unterscheidenden Sinn ist es `text.find(needle)` — die
Zwei-Wege-Teilzeichensuche der Standardbibliothek, deren innerer Bytevergleich
der vektorisierte Scan im Stil von `memchr` aus `core` ist. Auf einer
SIMD-Baseline liest dieser Scan 16/32 Bytes auf einmal statt eines, der Gewinn
zeigt sich also bei einem langen Heuhaufen mit einer seltenen Nadel.

Die Sinne ohne Unterscheidung der Groß-/Kleinschreibung gehen durch
`find_ignoring_case`, eine Schleife aus Falten und Vergleichen über den Text.
Es ist eine Schleife, die der Vektoriserer für ASCII-Abschnitte verbreitern
kann, aber das Falten verzweigt nach der Schreibung jedes Zeichens, der Gewinn
ist also kleiner als auf dem unterscheidenden Pfad.

`StrReplace` wiederholt die Suche über den Rest des Textes einmal pro
Ersetzung, es erbt also den Gewinn der Suche multipliziert mit der Anzahl der
Treffer.

## Textdurchlauf und Groß-Klein-Schreibung

`StrLen`, `Trim`, `LTrim`/`RTrim`, `StrLower`/`StrUpper` und die Aufteilung von
`StrSplit` sind Durchläufe über die Zeichen oder die Bytes einer Zeichenkette
(`crates/ahk/src/builtins.rs`). Die Leerraumprüfung von `Trim` und das
ASCII-Falten der Schreibung sind Byte-Prädikate, die der Vektoriserer
verbreitert; das Zählen von `StrLen` über eine UTF-8-Zeichenkette ist eine
Dekodierschleife, die über ASCII-Abschnitte verbreitert wird (ein Byte pro
Zeichen) und bei Mehrbyte-Sequenzen auf skalar zurückfällt.

## Die Kodierungen

Die Konvertierungen UTF-8 ↔ UTF-16 (`crates/ahk/src/text16.rs` und das
Kodieren/Dekodieren der Dateischicht in `crates/ahk/src/files.rs`) sind
Schleifen über Codeeinheiten. Der ASCII-Schnellpfad — ein Abschnitt von
Einheiten unter 0x80 — ist ein Kopieren mit Verbreitern/Verengen, das der
Vektoriserer in einen Pack-/Unpack-Befehl verwandelt, das Lesen und Schreiben
einer überwiegend aus ASCII bestehenden Datei ist also der Ort, an dem sich ein
SIMD-Build bezahlt. Die Surrogatbehandlung von `text16.rs` (der Private-Use-
Bereich, der für ein einzelnes Surrogat steht) ist eine Verzweigung pro Einheit
und bleibt skalar.

## Sammlungen und Speicherverschiebungen

`Array.Clone`, der Slice von `Array`, `Join` und das Wachstum der Tabellen von
`Array`/`Map` verschieben `Value`-Vektoren mit `memcpy`/`memmove`, die auf jeder
Baseline, die den Namen verdient, SIMD sind. `Sort`
(`crates/ahk/src/builtins.rs`) ist ein Vergleichssortierverfahren: die
Vergleiche selbst sind skalar, aber die Verschiebungen der Elemente und das
Herausziehen des Sortierschlüssels (ein Text oder eine Zahl pro Element) nutzen
die vektorisierten Verschiebungen und die Textdurchläufe oben. Die `Map` ist
eine `BTreeMap`, ihre Zugriffe sind also Vergleichsbäume und kein SIMD-Hash.

## Der Bildschirm

`PixelSearch` und `PixelGetColor` lesen den Aufnahmepuffer und vergleichen Pixel
(`crates/ahk/src/pictures.rs` und der Bildschirm des Desktops). Eine Suche über
eine Region ist ein Vergleich pro Pixel gegen eine Zielfarbe mit einer
Abweichung — eine Schleife über den Puffer, die der Vektoriserer verbreitert,
eine große Region mit enger Abweichung ist also der SIMD-Fall des Bildschirms.
Die Aufnahme selbst gehört der Maschine (`grim`, `XGetImage`, `BitBlt`) und
nicht dem Baum, und sie ändert sich nicht mit den Flags.

## Was SIMD nicht verbessert

Ehrlichkeit über den Rest:

- **Der Interpreter.** Der Dispatch einer Anweisung, das Parsen und das
  Auswerten eines Ausdrucks sind verzweigungsreiche Baumdurchläufe, keine
  datenparallelen Schleifen. Ein SIMD-Build macht ein Skript aus vielen kleinen
  Anweisungen nicht schneller.
- **Die skalare Mathematik.** `Abs`, `Floor`, `Ceil`, `Round`, `Mod`, `Sqrt`,
  `Sin`, `Cos`, `Log`, `Exp` (`crates/ahk/src/math.rs`) wirken auf eine Zahl
  auf einmal; die transzendenten sind Aufrufe von libm. Es gibt keine
  Array-Mathematik zu vektorisieren, der Gewinn ist also null, sofern ein Skript
  sie nicht in einer engen Schleife füttert, die der Vektoriserer sieht.
- **Die Zugriffe auf die `Map`.** Eine `BTreeMap` ist ein Vergleichsbaum; kein
  Hash, kein SIMD.
- **Der Weg von der Zahl zum Text in `Format`.** Das Herausziehen der Ziffern
  von `format_integer`/`format_float` (`crates/ahk/src/builtins.rs`,
  `crates/ahk/src/float_text.rs`) ist eine kurze skalare Schleife pro Zahl; die
  Breite einer einzelnen Zahl ist zu klein zum Vektorisieren.
- **Alles, was stark astral ist.** Eine Schleife über `char` ist eine Schleife
  über vier Byte große Codepunkte; die Bytetricks des Vektoriserers gelten für
  den ASCII-Schnellpfad, nicht für eine Zeichenkette aus Emoji.

Der SIMD-Build ist also ein Gewinn für Skripte, die viele Bytes bewegen --
langer Text, der gesucht oder ersetzt wird, überwiegend aus ASCII bestehende
Dateien, die gelesen oder geschrieben werden, große Arrays, die kopiert oder
sortiert werden, große Pixelregionen --, und ein No-op für Skripte, die
überwiegend Kontrollfluss und skalare Arithmetik sind. Der CI-Job `simd` baut
und testet die Baselines, damit eine Regression in einem dieser Pfade auffällt;
er behauptet keine Beschleunigung, die die Schleife nicht geben kann.
