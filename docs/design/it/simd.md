# Che cosa migliora SIMD, e che cosa no

| [English](../simd.md) | [Español](../es/simd.md) | [Português (Brasil)](../pt-BR/simd.md) | [Français](../fr/simd.md) | [Italiano](simd.md) | [Polski](../pl/simd.md) | [Türkçe](../tr/simd.md) | [Deutsch](../de/simd.md) | [Русский](../ru/simd.md) | [日本語](../ja/simd.md) | [中文（简体）](../zh/simd.md) | [繁體中文](../zh-Hant/simd.md) | [한국어](../ko/simd.md) |

Language: Italiano


L'albero **non ha intrinsic SIMD scritti a mano**. Ogni guadagno di una build
SIMD viene da due posti: l'auto-vectorizer di LLVM che trasforma un ciclo stretto
in istruzioni vettoriali, e le primitive vettoriali della libreria standard (la
ricerca di byte dietro `str::find`, `memcpy`/`memmove`, le conversioni UTF). Una
build SIMD le accende alzando la baseline della CPU; non aggiunge un nuovo
percorso di codice.

Questo è quello che fanno le build:

| Build | I flag | Dove |
|---|---|---|
| Job `simd` della CI | `x86-64-v2` / `v3` / `v4`, `neoverse-n1`, `apple-m1` | `.github/workflows/ci.yml` |
| `ahk-git` dell'AUR | `-C target-cpu=native` (costruito sulla macchina dell'utente) | `packaging/aur-git/PKGBUILD` |
| `ahk-simd` di Nix | `x86-64-v3` / `neoverse-n1` / `apple-m1` (riproducibile) | `flake.nix` |

Il pacchetto `ahk` normale resta la baseline portatile (`x86-64`, solo SSE2); le
build SIMD sono opt-in e rinunciano alla portabilità in cambio di velocità. `v2` aggiunge
SSE4.2/popcnt, `v3` aggiunge AVX2/FMA/BMI2, `v4` aggiunge AVX-512; su ARM la
baseline NEON è già attiva e le CPU nominate aggiungono le estensioni più ampie.

Le sezioni qui sotto nominano le funzioni il cui percorso caldo è un ciclo che il
vectorizer può allargare, con il file che lo contiene. Il guadagno è una forma,
non un benchmark: dipende dai dati (il testo ASCII si vettorizza; una stringa di
caratteri astrali no, perché un `char` è quattro byte e il ciclo è sui code
point, non sui byte).

- [Ricerca e sostituzione nel testo](#ricerca-e-sostituzione-nel-testo)
- [Scansione del testo e conversione di maiuscole e minuscole](#scansione-del-testo-e-conversione-di-maiuscole-e-minuscole)
- [Le codifiche](#le-codifiche)
- [Collezioni e spostamenti di memoria](#collezioni-e-spostamenti-di-memoria)
- [Lo schermo](#lo-schermo)
- [Che cosa SIMD non migliora](#che-cosa-simd-non-migliora)

---

## Ricerca e sostituzione nel testo

`InStr`, `StrReplace`, `StrSplit` (e il `find` delle estensioni `ks`) passano
tutti da `find_in_sense` (`crates/ahk/src/builtins.rs`). Nel senso sensibile alle
maiuscole è `text.find(needle)` — la ricerca di sottostringa a due vie della
libreria standard, la cui comparazione interna dei byte è la scansione
vettoriale in stile `memchr` di `core`. Su una baseline SIMD quella scansione
legge 16/32 byte alla volta invece di uno, quindi un haystack lungo con un needle
raro è dove il guadagno si vede.

I sensi non sensibili alle maiuscole passano da `find_ignoring_case`, un ciclo di
piegatura e confronto sul testo. È un ciclo che il vectorizer può allargare per
le sequenze ASCII, ma la piegatura ramifica sul caso di ogni carattere, quindi il
guadagno è più piccolo di quello del percorso sensibile.

`StrReplace` ripete la ricerca sul resto del testo una volta per sostituzione,
quindi eredita il guadagno della ricerca moltiplicato per il numero di
occorrenze.

## Scansione del testo e conversione di maiuscole e minuscole

`StrLen`, `Trim`, `LTrim`/`RTrim`, `StrLower`/`StrUpper` e la divisione di
`StrSplit` sono scansioni sui caratteri o sui byte di una stringa
(`crates/ahk/src/builtins.rs`). Il test degli spazi bianchi di `Trim` e la
piegatura ASCII del caso sono predicati sui byte che il vectorizer allarga; il
conteggio di `StrLen` su una stringa UTF-8 è un ciclo di decodifica che si
allarga sulle sequenze ASCII (un byte per carattere) e ricade nel scalare sulle
sequenze multi-byte.

## Le codifiche

Le conversioni UTF-8 ↔ UTF-16 (`crates/ahk/src/text16.rs`, e la
codifica/decodifica del livello dei file in `crates/ahk/src/files.rs`) sono cicli
sulle unità di codice. Il percorso veloce ASCII — una sequenza di unità sotto
0x80 — è una copia con allargamento/restringimento che il vectorizer trasforma
in un'istruzione di pack/unpack, quindi leggere e scrivere un file
prevalentemente ASCII è dove una build SIMD paga. La gestione dei surrogati di
`text16.rs` (l'area di uso privato che rappresenta un surrogato isolato) è un
ramo per unità e resta scalare.

## Collezioni e spostamenti di memoria

`Array.Clone`, la slice di `Array`, `Join` e la crescita delle tabelle di
`Array`/`Map` spostano vettori di `Value` con `memcpy`/`memmove`, che sono SIMD
su ogni baseline che valga la pena nominare. `Sort`
(`crates/ahk/src/builtins.rs`) è un ordinamento per confronti: i confronti stessi
sono scalari, ma gli spostamenti degli elementi e l'estrazione della chiave di
ordinamento (un testo o un numero per elemento) usano gli spostamenti vettoriali
e le scansioni di testo qui sopra. La `Map` è una `BTreeMap`, quindi le sue
ricerche sono alberi di confronto, non un hash SIMD.

## Lo schermo

`PixelSearch` e `PixelGetColor` leggono il buffer di cattura e confrontano i
pixel (`crates/ahk/src/pictures.rs` e lo schermo del desktop). Una ricerca su una
regione è un confronto per pixel contro un colore target con una variazione — un
ciclo sul buffer che il vectorizer allarga, quindi una regione grande con una
variazione stretta è il caso SIMD dello schermo. La cattura stessa è della
macchina (`grim`, `XGetImage`, `BitBlt`), non dell'albero, e non cambia con i
flag.

## Che cosa SIMD non migliora

Onestà sul resto:

- **L'interprete.** Il dispatch di un'istruzione, il parse, la valutazione di
  un'espressione sono camminamenti dell'albero ramificati, non cicli paralleli
  sui dati. Una build SIMD non rende più veloce uno script di molte piccole
  istruzioni.
- **La matematica scalare.** `Abs`, `Floor`, `Ceil`, `Round`, `Mod`, `Sqrt`,
  `Sin`, `Cos`, `Log`, `Exp` (`crates/ahk/src/math.rs`) agiscono su un numero
  alla volta; quelle trascendenti sono chiamate a libm. Non c'è matematica di
  array da vettorizzare, quindi il guadagno è nullo a meno che uno script le
  alimenti in un ciclo stretto che il vectorizer riesca a vedere.
- **Le ricerche nella `Map`.** Una `BTreeMap` è un albero di confronto; niente
  hash, niente SIMD.
- **Il numero → testo di `Format`.** L'estrazione delle cifre di
  `format_integer`/`format_float` (`crates/ahk/src/builtins.rs`,
  `crates/ahk/src/float_text.rs`) è un ciclo scalare breve per numero; la
  larghezza di un singolo numero è troppo piccola per vettorizzare.
- **Qualsiasi cosa piena di caratteri astrali.** Un ciclo su `char` è un ciclo
  su code point di quattro byte; i trucchi sui byte del vectorizer valgono per il
  percorso veloce ASCII, non per una stringa di emoji.

Quindi la build SIMD è un guadagno per gli script che spostano molti byte —
testo lungo cercato o sostituito, file prevalentemente ASCII letti o scritti,
array grandi copiati o ordinati, regioni di pixel grandi — e un no-op per gli
script che sono soprattutto flusso di controllo e aritmetica scalare. Il job
`simd` della CI compila e testa le baseline, così una regressione in uno di
questi percorsi viene colta; non rivendica uno speedup che il ciclo non può dare.
