# Mainline `ahk2exe` kompilowany bezpośrednio w Rust

| [English](../ahk2exe-design.md) | [Español](../es/ahk2exe-design.md) | [Português (Brasil)](../pt-BR/ahk2exe-design.md) | [Français](../fr/ahk2exe-design.md) | [Italiano](../it/ahk2exe-design.md) | [Polski](ahk2exe-design.md) | [Türkçe](../tr/ahk2exe-design.md) | [Deutsch](../de/ahk2exe-design.md) | [Русский](../ru/ahk2exe-design.md) | [日本語](../ja/ahk2exe-design.md) | [中文（简体）](../zh/ahk2exe-design.md) | [繁體中文](../zh-Hant/ahk2exe-design.md) | [한국어](../ko/ahk2exe-design.md) |

Language: Polski


Dokument opisuje projekt kompilatora i pakowacza `ahk2exe` natywnego dla Rusta
(`crates/ahk-exe`, wywoływanego przez `ahk --compile` albo samodzielny plik
binarny `ahk2exe`) dla **mainline AutoHotkey (v2.0.33 i v1.1.37.02)**.

Głównym celem jest zastąpienie odziedziczonego skryptu `Ahk2Exe.ahk`
i zewnętrznego potoku stubów `.bin` jednym łańcuchem narzędzi Rust, który
kompiluje skrypty mainline AutoHotkey bezpośrednio do samodzielnych natywnych
plików wykonywalnych na Windows, Linuksie, macOS i FreeBSD — obsługując zarówno
**bezpośrednią kompilację AOT w Rust** (odchudzone natywne pliki binarne
budowane przez `rustc`/`cargo`), jak i **natychmiastowe pakowanie czystym
Rustem** (jednoplikowe pliki binarne bez łańcucha narzędzi).

> **Uwaga o zakresie.** Wszystko w sekcjach od 1 do 5 dotyczy **mainline
> AutoHotkey v2.0.33 i v1.1.37.02** (`--dialect=v2` i `--dialect=v1`, plus
> `v2.1` i `ks`). Opcjonalne rozszerzenia pakowania AHK_H (`ResDllCreate`,
> `BinRun`, `DynaRun`, osadzanie `LIB\*.AHK`) są omówione krótko
> w [§6](#6-wspólna-infrastruktura-pe-i-opcjonalne-rozszerzenia-ahk_h), aby
> używały tych samych prymitywów PE i procesów bez przeciekania do dialektów
> mainline.

---

## 1. Stan obecny i motywacja

Drzewo dostarcza już minimalny pakowacz w
[`crates/ahk-cli/src/compile.rs`](../../../crates/ahk-cli/src/compile.rs):
`ahk --compile script.ahk` rozwiązuje dyrektywy `#Include`, kopiuje działający
plik wykonywalny `ahk` i dokleja ogon (`\n;ahk-compiled-script-v1\n` + nazwa +
źródło). Przy starcie `ahk` skanuje sam siebie w poszukiwaniu ogona i wykonuje
osadzony skrypt.

Ten prototyp dowodzi samodzielnego dostarczania, ale brakuje mu tego, czego
oczekują użytkownicy mainline `ahk2exe`:

1. **Brak bezpośredniej kompilacji AOT w Rust** — każdy skompilowany plik
   binarny niesie cały runtime `ahk-cli` (serwer MCP, Window Spy, wszystkie
   dialekty, backendy GUI/COM/FFI/dźwięku) nawet dla pięciolinijkowego narzędzia
   bez interfejsu.
2. **Brak osadzania `A_IsCompiled` / `FileInstall`** — `FileInstall` nie umie
   wydobyć dołączonych zasobów ze skompilowanego pliku binarnego, a skompilowane
   pliki wykonywalne nadal parsują flagi CLI runnera, zamiast przekazywać każdy
   argument do `A_Args` / `%1%..%n%`.
3. **Brak dyrektyw kompilatora `;@Ahk2Exe-*`** — ikony (`SetMainIcon`),
   informacje o wersji (`SetVersion`, `SetDescription`, `SetCompanyName`,
   `SetCopyright`), własne zasoby (`AddResource`), opcje manifestu
   (`UpdateManifest`), przełączanie podsystemu (`ConsoleApp`) i bloki kompilacji
   warunkowej (`IgnoreBegin`/`IgnoreEnd`) są ignorowane.
4. **Brak natywnego wstrzykiwania zasobów PE Windows** — ikony Eksploratora
   Windows, właściwości wersji, manifesty UAC i `>AUTOHOTKEY SCRIPT<` żyją
   w sekcji `.rsrc` PE, a nie w doklejonym ogonie pliku.

---

## 2. Przegląd architektury

`crates/ahk-exe` dzieli się na **współdzielony frontend mainline** i **dwa
wymienne backendy** (tryb A i tryb B):

```text
  script.ahk (+ #Include / Lib\ / FileInstall assets / ;@Ahk2Exe-* directives)
                                     │
                                     ▼
  ┌──────────────────────────────────────────────────────────────────────┐
  │                 crates/ahk-exe :: Mainline Frontend                  │
  │  1. Dialect detection (#Requires / --dialect=v2|v1|v2.1|ks)          │
  │  2. Directive scanner (mainline ;@Ahk2Exe-* comments & Ignore blocks)│
  │  3. Static #Include / #IncludeAgain / Lib\ resolver                  │
  │  4. AST parse (crates/ahk::parse_with) & capability analysis         │
  │  5. Static FileInstall & AddResource asset collector                 │
  └───────────────────┬──────────────────────────────┬───────────────────┘
                      │                              │
        --mode=aot    ▼                --mode=pack   ▼
  ┌───────────────────────────────────┐ ┌────────────────────────────────┐
  │  Mode A: Direct Rust AOT Backend  │ │  Mode B: Pure-Rust Packer      │
  │  • Generates tiny Rust main crate │ │  • Zero rustc/cargo required   │
  │  • Tree-shakes Cargo features     │ │  • Copies prebuilt runner stub │
  │    from AST capability graph      │ │  • Windows PE: rewrites .rsrc  │
  │  • Embeds script, FileInstall &   │ │    (>AUTOHOTKEY SCRIPT<, icon, │
  │    resources via include_bytes!   │ │    version info, manifest)     │
  │  • Emits Windows .rc/res + LTO    │ │  • Unix ELF/Mach-O: appends    │
  │  • Invokes cargo/rustc directly   │ │    checksummed Bundle v2 tail  │
  └───────────────────────────────────┘ └────────────────────────────────┘
```

### Wybór trybu

| Kryterium | Tryb A (`--mode=aot`, bezpośredni Rust) | Tryb B (`--mode=pack`, pakowanie czystym Rustem) |
|---|---|---|
| Potrzebny łańcuch narzędzi | `rustc` + `cargo` (cel std/linker) | żaden (działa wszędzie, gdzie działa `ahk`) |
| Czas budowania | sekundy (zbuforowane zależności workspace) | milisekundy (< 50 ms) |
| Rozmiar pliku binarnego | minimalny (tylko użyte cechy + LTO + strip) | rozmiar bazowego stubu runnera + ładunek |
| Czas startu | najszybszy (opcjonalne prekompilowane AST/IR, zero nieużywanej inicjalizacji) | szybki (czyta osadzony ładunek raz) |
| Kompilacja skrośna | dowolny zainstalowany triple celu Rusta | pakuje skrośnie `.exe` PE Windows z Linuksa/macOS, mając bazowy stub Windows |
| Najlepszy dla | plików binarnych do dystrybucji, małych CLI, utwardzonych wydań | natychmiastowych lokalnych budowań, CI bez Rusta, szybkiej iteracji |

CLI domyślnie używa `--mode=aot`, gdy zostanie o to wyraźnie poproszone (albo
gdy `ahk2exe` jest zbudowane z integracją łańcucha narzędzi AOT), i czysto
przechodzi na `--mode=pack`, gdy podano `--mode=pack` albo nie ma łańcucha
narzędzi Rust.

---

## 3. Frontend mainline (`crates/ahk-exe`)

### 3.1 Interfejs CLI (zgodny z mainline `Ahk2Exe`)

Przyjmowane są zarówno tradycyjne przełączniki `Ahk2Exe`, jak i nowoczesne flagi
`ahk`:

- `/in <script.ahk>` (albo pozycyjne `<script.ahk>`) — skrypt wejściowy.
- `/out <target.exe>` (albo `-o <path>`) — ścieżka wyjściowego pliku wykonywalnego.
- `/icon <app.ico>` (albo `--icon <path>`) — ikona głównego pliku wykonywalnego.
- `/base <base.exe>` (albo `/bin <base.bin>`) — bazowy stub do pakowania w trybie B.
- `/compress 0|1|2` — kompresja ładunku (kompresja bundle'a w trybie B /
  opcjonalny hook zewnętrznego pakowacza; `0` = brak, `1` = deflate/zlib
  wewnątrz bundle'a).
- `/silent [verbose]` — wycisza interaktywne okna i wypisuje diagnostykę na
  stderr.
- `--dialect=v2|v1|v2.1|ks` — nadpisuje autodetekcję `#Requires`.
- `--mode=aot|pack` — wybiera bezpośrednią kompilację AOT w Rust albo pakowanie
  czystym Rustem.
- `--target=<triple>` — triple celu dla trybu A (albo wyszukanie pasującego
  stubu dla trybu B).
- `--console` — wymusza podsystem konsoli (równoważne `;@Ahk2Exe-ConsoleApp`).

### 3.2 Obsługa dyrektyw `;@Ahk2Exe-*`

Frontend skanuje komentarze przed ostatecznym bundlingiem, respektując dyrektywy
kompilatora mainline AutoHotkey:

| Dyrektywa | Semantyka mainline w `crates/ahk-exe` |
|---|---|
| `;@Ahk2Exe-IgnoreBegin` / `;@Ahk2Exe-IgnoreEnd` | Usuwa objęte wiersze przy kompilacji (obecne tylko w przebiegach nieskompilowanych). |
| `;@Ahk2Exe-Keep` | Odkomentowuje kolejne wiersze tylko w skompilowanym wyniku. |
| `;@Ahk2Exe-SetMainIcon [file.ico]` | Ustawia główną `RT_GROUP_ICON` / `RT_ICON` (Windows) albo metadane bundle'a (Unix). |
| `;@Ahk2Exe-ConsoleApp` | Przełącza podsystem Windows z `windows` na `console` (w trybie A `#![windows_subsystem]` jest pomijane; tryb B zmienia `OptionalHeader.Subsystem` z `2` na `3`). |
| `;@Ahk2Exe-AddResource [*type] file [, name]` | Osadza dodatkowy zasób w `.rsrc` (Windows) i w tabeli bundle'a (wieloplatformowo). |
| `;@Ahk2Exe-SetName`, `SetDescription`, `SetVersion` / `SetFileVersion`, `SetProductVersion`, `SetCopyright`, `SetCompanyName`, `SetOrigFilename`, `SetInternalName`, `SetLegalTrademarks`, `SetProp` | Wypełnia zasób `VS_VERSIONINFO` (`RT_VERSION`) Windows i metadane skompilowanego pliku. |
| `;@Ahk2Exe-UpdateManifest [requireAdmin] [, name] [, version] [, uiAccess]` | Generuje albo łata `RT_MANIFEST` (DPI PerMonitorV2 + Common Controls v6 + poziom wykonania UAC). |
| `;@Ahk2Exe-Bin` / `;@Ahk2Exe-Base` | Wybiera bazowy stub (tryb B) albo podpowiedź architektury celu (tryb A). |
| `;@Ahk2Exe-Let Name = Value` / `;@Ahk2Exe-Obey` | Podstawianie zmiennych w czasie kompilacji (`%U_Name%`) dla dyrektyw wersji i ścieżek. |
| `;@Ahk2Exe-PostExec cmd` | Opcjonalne polecenie po budowaniu (włączane świadomie / wyłączone przez `--no-post-exec` dla niezaufanych skryptów). |

### 3.3 `#Include`, standardowy `Lib\` i statyczny `FileInstall`

1. **Bundling dołączeń i bibliotek**: rozszerza
   [`crates/ahk-cli/src/includes.rs`](../../../crates/ahk-cli/src/includes.rs),
   aby wstawiać w miejscu `#Include`, `#IncludeAgain` i funkcje dołączane
   automatycznie z trzech folderów bibliotek mainline AutoHotkey
   (`A_ScriptDir\Lib\`, `My Documents\AutoHotkey\Lib\` i `A_AhkDir\Lib\`)
   w oficjalnej kolejności pierwszeństwa, zachowując mapy wierszy `#Include`
   dla dokładnych numerów wierszy błędów runtime.
2. **Statyczne zbieranie `FileInstall`**: przechodzi sparsowane AST
   (`crates/ahk`) w poszukiwaniu każdego wywołania
   `FileInstall(Source, Dest [, Overwrite])` (v2) albo polecenia
   `FileInstall, Source, Dest [, Overwrite]` (v1). Zgodnie z regułami mainline
   AutoHotkey:
   - `Source` musi być łańcuchem stałym w czasie kompilacji (zmienne w `Source`
     są diagnozowane jako błąd czasu kompilacji, zgodnie z oficjalnym
     `Ahk2Exe`).
   - Każda unikalna ścieżka `Source` jest rozwiązywana względem katalogu
     skryptu, który ją deklaruje, czytana raz w czasie kompilacji i zapisywana
     pod swoim kluczem kanonicznym w skompilowanym bundle'u.

---

## 4. Tryb A: bezpośrednia kompilacja AOT w Rust

Tryb A zamienia skrypt mainline AutoHotkey bezpośrednio w natywny plik binarny
Rust — bez kopiowania stubu `.bin` i bez dolinkowanych nieużywanych
podsystemów.

### 4.1 Odchudzanie cech Cargo na podstawie AST

Przed wygenerowaniem punktu wejścia Rust frontend wykonuje szybkie statyczne
przejście po sparsowanym `Vec<Stmt>`, aby obliczyć `CapabilitySet`:

| Flaga cechy w `crates/ahk` / `crates/ahk-box` | Włączana, gdy skrypt używa… |
|---|---|
| `dialect-v1` / `dialect-v2` / `dialect-v21` / `dialect-ks` | Zgodnego wykrytego dialektu (domyślnie: kompilowany jest tylko jeden docelowy dialekt). |
| `gui` | `Gui`, `Menu`, `MsgBox`, `InputBox`, `FileSelect`, `DirSelect`, `ToolTip`, `TrayTip`, `Progress`, `SplashTextOn`. |
| `input` | `Send*`, `Click`, `Mouse*`, `HotKey`, `Hotstring`, `InputHook`, `GetKeyState`, etykiet skrótów klawiszowych i hotstringów. |
| `windows` | `Win*`, `Control*`, `Monitor*`, `Pixel*`, `ImageSearch`. |
| `com` | `ComObject`, `ComObj*`, `ComValue`, `ComCall`. |
| `ffi` | `DllCall`, `CallbackCreate`, wywołań wskaźników zewnętrznych `NumGet`/`NumPut`. |
| `network` | `Download`. |
| `sound` | `SoundBeep`, `SoundPlay`, `SoundGet*`, `SoundSet*`. |
| `crypto-zip` | Rozszerzeń kompresji lub hashowania (wyłączone dla zwykłych skryptów mainline). |

Jeśli skrypt używa dynamicznej składni wywołań (`%name%(...)` albo refleksji po
wbudowanych funkcjach), analizator zachowawczo włącza całą powierzchnię dialektu
mainline, aby zachowanie runtime nigdy się nie zepsuło.

### 4.2 Układ generowanego crate'a Rust

Tryb A zapisuje deterministyczny katalog budowania w folderze cache użytkownika
(wykorzystując przyrostowy cache artefaktów Cargo między kompilacjami, dzięki
czemu przebudowania tego samego zestawu cech linkują się w kilka sekund):

```text
<cache>/ahk2exe/<hash>/
├── Cargo.toml            # path dep on workspace crates/ahk + crates/ahk-box with tree-shaken features
├── build.rs              # (Windows target) embeds compiled .res (RT_ICON, RT_VERSION, RT_MANIFEST)
└── src/
    ├── main.rs           # minimal entrypoint: constructs CompiledBundle, starts Desktop, runs Runtime
    └── bundle.rs         # static SCRIPT, DIALECT, FILE_INSTALLS (include_bytes!), RESOURCES (include_bytes!)
```

Kluczowe właściwości generowanego `main.rs`:

- **Kontrola podsystemu**: emituje
  `#![cfg_attr(windows, windows_subsystem = "windows")]`, chyba że aktywna jest
  `;@Ahk2Exe-ConsoleApp` albo `--console`.
- **Zero narzutu CLI runnera**: pomija `--mcp`, `--spy`, `--surface`,
  `--compile` i `--check`; każdy argument wiersza poleceń systemu po `argv[0]`
  idzie prosto do `Runtime::with_args(...)` (`A_Args` / `%1%..%n%`).
- **Skrypt pre-parsowany albo osadzony jako źródło**:
  - **Etap 1 (natychmiastowy)**: osadza przetworzone źródło skryptu UTF-8 przez
    `include_str!` (albo skompresowane bajty przez `include_bytes!`), parsowane
    raz przez `ahk::parse_with` przy starcie.
  - **Etap 2 (zserializowane AST)**: serializuje sparsowany `Vec<Stmt>` w czasie
    kompilacji do zwartego bloba binarnego osadzanego przez `include_bytes!`,
    eliminując koszt leksowania i parsowania przy starcie i zapewniając, że
    w pliku binarnym nie jest potrzebny żaden jawny tekst skryptu.
  - **Etap 3 (opcjonalne obniżanie do typowanego Rusta)**: obniża czyste
    funkcje bez efektów ubocznych oraz ciasne pętle numeryczne i tekstowe
    bezpośrednio do funkcji `fn` Rusta w `src/lowered.rs`, wracając do
    `crates/ahk::Runtime` dla cech dynamicznych (`%var%`, domknięcia
    z ewaluacją w runtime, dynamiczna dyspozycja COM).
- **Profil wydania**: `opt-level = "z"` (albo `"s"` / `3` przez `--opt`),
  `lto = "thin"`, `codegen-units = 1`, `strip = true`, `panic = "abort"`.

### 4.3 Zasoby Windows w trybie A bez zależności od MSVC SDK

Przy budowaniu dla Windows (natywnie na Windows albo skrośnie z Linuksa)
`build.rs` **nie** wymaga `rc.exe` ani `windres`: używa kompilatora zasobów
w czystym Rustcie z `crates/ahk-exe` (budującego standardowe sekcje COFF
`.res` / `.rsrc` bezpośrednio dla `RT_ICON`, `RT_GROUP_ICON`, `RT_VERSION`,
`RT_MANIFEST` i `RT_RCDATA`) i przekazuje obiekt lub zasób do `rustc` przez
`cargo:rustc-link-arg`.

---

## 5. Tryb B: natychmiastowe pakowanie czystym Rustem i semantyka runtime

Tryb B kompiluje skrypt w milisekundach, nie wymagając `rustc` ani `cargo`.

### 5.1 Pakowanie `.rsrc` w PE Windows (czysty Rust, wieloplatformowo)

Zamiast wywoływać Win32 `BeginUpdateResourceW` / `UpdateResourceW` (które
działają tylko na hostach Windows), `crates/ahk-exe` implementuje pisarz
zasobów PE32 / PE32+ w czystym Rustcie, zbudowany na tym samym clean-roomowym
enkoderze PE wprowadzonym w
[`crates/ahk/src/h/pe_write.rs`](../../../crates/ahk/src/h/pe_write.rs):

1. Parsuje nagłówki bazowego runnera `.exe` i istniejące drzewo `.rsrc`.
2. Scala lub zastępuje:
   - `RT_RCDATA` / `>AUTOHOTKEY SCRIPT<` (zabundlowany skrypt mainline +
     nagłówek dialektu, zgodnie z nazwą zasobu oficjalnego AutoHotkey),
   - wpisy `RT_RCDATA` / `FILEINSTALL/<key>` dla każdego zasobu `FileInstall`,
   - `RT_ICON` + `RT_GROUP_ICON` z `;@Ahk2Exe-SetMainIcon` albo `/icon`,
   - `RT_VERSION` (`VS_VERSIONINFO`) z dyrektyw `;@Ahk2Exe-Set*`,
   - `RT_MANIFEST` z `;@Ahk2Exe-UpdateManifest`,
   - dowolne własne wpisy `;@Ahk2Exe-AddResource`.
3. Ponownie emituje `.rsrc` wyrównaną do `FileAlignment` / `SectionAlignment`,
   aktualizuje `SizeOfImage`, `DataDirectory[IMAGE_DIRECTORY_ENTRY_RESOURCE]`
   i `OptionalHeader.Subsystem` (gdy ustawiono `;@Ahk2Exe-ConsoleApp`) oraz
   przelicza opcjonalną sumę kontrolną PE.

Ponieważ ten pisarz jest czystym Rustem (rdzeń `no_std` + `alloc`), **host
z Linuksem albo macOS może skompilować poprawny `.exe` Windows** bezpośrednio
z gotowego stubu runnera Windows, z nietkniętymi ikonami, manifestami
i metadanymi wersji.

### 5.2 Ogon Bundle v2 dla ELF / Mach-O Uniksa

Dla plików wykonywalnych Linuksa, macOS i FreeBSD tryb B rozwija obecny ogon v1
z `compile.rs` w **Bundle v2**:

```text
[ prebuilt runner binary ]
[ Bundle v2 payload:
    magic:        b"\n;ahk-compiled-bundle-v2\n"
    version:      u16 (2)
    flags:        u16 (bit 0 = deflate compressed, bit 1 = console)
    dialect:      length-prefixed UTF-8 ("v2" | "v1" | "v2.1" | "ks" | ...)
    script_name:  length-prefixed UTF-8
    script_bytes: length-prefixed UTF-8 (or deflate stream)
    file_installs: u32 count, each (key: String, bytes: Vec<u8>)
    resources:    u32 count, each (kind: u16/String, name: u16/String, lang: u16, bytes: Vec<u8>)
    crc32:        u32 (over payload body)
    footer_size:  u64 (byte length from magic to end of footer_size)
    footer_magic: b"AHK2EXE2"
]
```

Odczyt ostatnich 16 bajtów (`footer_size` + `footer_magic`) pozwala
skompilowanemu plikowi binarnemu Uniksa zlokalizować swój bundle
w `O(1)` skokach, zamiast skanować cały plik wykonywalny bajt po bajcie
(zachowując zgodność wstecz z ogonem v1 w `compile.rs`).

### 5.3 Semantyka runtime skompilowanego mainline (`A_IsCompiled`)

Bez względu na to, czy zbudowany trybem A, czy trybem B, skompilowany plik
wykonywalny mainline spełnia oficjalny kontrakt AutoHotkey:

- **`A_IsCompiled`**: `1` po skompilowaniu (`""` w v1 i `0` w v2, gdy
  nieskompilowany).
- **Zmienne tożsamości skryptu**:
  - `A_ScriptFullPath` = `A_AhkPath` = pełna ścieżka działającego skompilowanego
    pliku binarnego.
  - `A_ScriptName` = nazwa pliku skompilowanego pliku binarnego.
  - `A_ScriptDir` = katalog zawierający skompilowany plik binarny.
- **`FileInstall(Source, Dest [, Overwrite])`**:
  - Gdy `A_IsCompiled` jest prawdziwe, szuka `Source` w tabeli `FILE_INSTALLS`
    skompilowanego bundle'a (normalizacja ścieżek bez rozróżniania wielkości
    liter na Windows, normalizacja separatorów wszędzie) i zapisuje te bajty do
    `Dest`, przestrzegając dokładnych reguł `Overwrite` zmierzonych w
    [`docs/file-family-v2.md`](../../file-family-v2.md).
  - Gdy `A_IsCompiled` jest fałszywe, kopiuje `Source` z dysku jak dotąd.
- **Argumenty**: wszystkie argumenty wiersza poleceń systemu są przekazywane do
  `A_Args` (v2) oraz `%1%..%n%` / `%0%` (v1).
- **`Reload` / `Edit`**: `Reload` ponownie uruchamia skompilowany plik binarny
  z jego argumentami; `Edit` odmawia z jasnym błędem, bo skompilowany plik
  wykonywalny nie ma edytowalnego pliku skryptu.

---

## 6. Wspólna infrastruktura PE i opcjonalne rozszerzenia AHK_H

Clean-roomowy budowniczy PE i launchey procesów zaprojektowane dla mainline
`ahk2exe` są celowo trzymane modularnie, aby opcjonalny dialekt AHK_H
(`--dialect=h1` / `--dialect=h2`) mógł ich używać bez komplikowania budowań
mainline:

1. **Minimalny budowniczy DLL PE32+ zawierających wyłącznie zasoby
   (`crates/ahk/src/h/pe_write.rs`)**: enkoder `no_std` używający tylko `alloc`,
   który emituje poprawny 1024-bajtowy DLL PE32+ zawierający nagłówek DOS,
   sygnaturę PE, nagłówek COFF (`IMAGE_FILE_DLL`), opcjonalny nagłówek PE32+
   (`DataDirectory[2]` wskazujący `.rsrc`), nagłówek sekcji `.rsrc` i pusty
   `IMAGE_RESOURCE_DIRECTORY`.
   - Zasila od razu AHK_H `ResDllCreate(Path)`.
   - Tworzy niskopoziomowy emitter nagłówków i sekcji PE, który pełny pisarz
     `.rsrc` trybu B rozszerza o mainline `RT_ICON`, `RT_VERSION`,
     `RT_MANIFEST` i `>AUTOHOTKEY SCRIPT<`.
2. **Prymitywy uruchamiania procesów (`Processes::launch_with_stdin` i
   `Processes::run_binary`)**:
   - Zasilają AHK_H `DynaRun` (uruchomienie podrzędnego runnera ze skryptem na
     stdin) i `BinRun` (wykonanie obrazu binarnego z pamięci).
   - Możliwe do użycia także przez `;@Ahk2Exe-PostExec` trybu A i przez
     skompilowane przepływy samoprzeładowania.
3. **Opcjonalne przełączniki pakowania AHK_H** (aktywne tylko przy
   `--dialect=h1|h2`):
   - Osadzanie zasobów `LIB\*.AHK`, tryb wiersza poleceń `/Execute`
     i opcjonalna kompresja zasobu skryptu chroniona hasłem. Budowania mainline
     v1 i v2 nigdy nie emitują ani nie ładują bibliotek zasobów AHK_H.

---

## 7. Plan wdrożenia

| Faza | Dostarczane | Zakres |
|---|---|---|
| **E0** | `docs/design/ahk2exe-design.md` + `crates/ahk/src/h/pe_write.rs` (clean-roomowy emitter DLL PE32+ `.rsrc` w `no_std`) + `ResDllCreate`, `BinRun`, `DynaRun` | wspólny fundament PE + zamyka pozostałe oczekujące wiersze H7 |
| **E1** | frontend `crates/ahk-exe`: parser dyrektyw mainline `;@Ahk2Exe-*`, bundler `#Include`/`Lib\`, statyczny kolektor `FileInstall`, obsługa runtime `A_IsCompiled` | mainline v2 / v1 |
| **E2** | pakowacz czystym Rustem w trybie B: pełny pisarz `.rsrc` PE (`>AUTOHOTKEY SCRIPT<`, `RT_ICON`, `RT_VERSION`, `RT_MANIFEST`, flaga `ConsoleApp`) + ogon Bundle v2 dla Uniksa | mainline v2 / v1 (szybka ścieżka bez łańcucha narzędzi) |
| **E3** | bezpośredni kompilator AOT w Rust w trybie A: analizator zdolności AST, odchudzanie cech Cargo, generowany punkt wejścia Rust + osadzanie `include_bytes!`, wbudowany linker `.res` | mainline v2 / v1 (natywne AOT w Rust) |
| **E4** | osadzanie zserializowanego AST + opcjonalne obniżanie gorących ścieżek do Rusta + macierz CI celów skrośnych (`windows-msvc`, `linux-gnu`, `apple-darwin`, `freebsd`) | wydajność i dystrybucja |
