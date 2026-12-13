# Mainline-`ahk2exe`, direkt in Rust kompiliert

| [English](../ahk2exe-design.md) | [Español](../es/ahk2exe-design.md) | [Português (Brasil)](../pt-BR/ahk2exe-design.md) | [Français](../fr/ahk2exe-design.md) | [Italiano](../it/ahk2exe-design.md) | [Polski](../pl/ahk2exe-design.md) | [Türkçe](../tr/ahk2exe-design.md) | [Deutsch](ahk2exe-design.md) | [Русский](../ru/ahk2exe-design.md) | [日本語](../ja/ahk2exe-design.md) | [中文（简体）](../zh/ahk2exe-design.md) | [繁體中文](../zh-Hant/ahk2exe-design.md) | [한국어](../ko/ahk2exe-design.md) |

Language: Deutsch


Dieses Dokument spezifiziert den Entwurf eines in Rust geschriebenen Compilers
und Packers `ahk2exe` (`crates/ahk-exe`, aufgerufen über `ahk --compile` oder
ein eigenständiges `ahk2exe`-Binary) für **Mainline-AutoHotkey (v2.0.33 und
v1.1.37.02)**.

Das Hauptziel ist, das alte Skript `Ahk2Exe.ahk` und die externe `.bin`-Stub-
Pipeline durch eine einzige Rust-Toolchain zu ersetzen, die
Mainline-AutoHotkey-Skripte direkt zu eigenständigen nativen ausführbaren
Dateien kompiliert, über Windows, Linux, macOS und FreeBSD hinweg — mit
Unterstützung sowohl der **direkten Rust-AOT-Kompilierung** (tree-shaken native
Binaries, mit `rustc`/`cargo` gebaut) als auch des **sofortigen Packens in
reinem Rust** (Einzeldatei-Binaries ohne Toolchain).

> **Hinweis zum Umfang.** Alles in den Abschnitten 1 bis 5 zielt auf
> **Mainline-AutoHotkey v2.0.33 und v1.1.37.02** (`--dialect=v2` und
> `--dialect=v1`, plus `v2.1` und `ks`). Die optionalen Packerweiterungen von
> AHK_H (`ResDllCreate`, `BinRun`, `DynaRun`, das Einbetten von `LIB\*.AHK`)
> werden kurz in
> [§6](#6-gemeinsame-pe-infrastruktur-und-optionale-ahk_h-erweiterungen)
> behandelt, damit sie dieselben PE- und Prozessprimitive wiederverwenden, ohne
> in die Mainline-Dialekte zu sickern.

---

## 1. Derzeitiger Stand und Motivation

Der Baum liefert bereits einen minimalen Packer in
[`crates/ahk-cli/src/compile.rs`](../../../crates/ahk-cli/src/compile.rs):
`ahk --compile script.ahk` löst `#Include`-Direktiven auf, kopiert die laufende
ausführbare Datei `ahk` und hängt einen Trailer an
(`\n;ahk-compiled-script-v1\n` + Name + Quelltext). Beim Start durchsucht `ahk`
sich selbst nach dem Trailer und führt das eingebettete Skript aus.

Dieser Prototyp beweist die eigenständige Auslieferung, aber ihm fehlt, was
Nutzer des Mainline-`ahk2exe` erwarten:

1. **Keine direkte Rust-AOT-Kompilierung** — jedes kompilierte Binary trägt die
   gesamte Laufzeit von `ahk-cli` (MCP-Server, Window Spy, alle Dialekte,
   GUI-/COM-/FFI-/Sound-Backends) selbst für ein Headless-Werkzeug mit fünf
   Zeilen.
2. **Kein Einbetten von `A_IsCompiled` / `FileInstall`** — `FileInstall` kann
   gebündelte Assets nicht aus dem kompilierten Binary entpacken, und
   kompilierte ausführbare Dateien parsen weiterhin die CLI-Flags des Runners,
   statt jedes Argument an `A_Args` / `%1%..%n%` weiterzugeben.
3. **Keine Compiler-Direktiven `;@Ahk2Exe-*`** — Symbole (`SetMainIcon`),
   Versionsinformationen (`SetVersion`, `SetDescription`, `SetCompanyName`,
   `SetCopyright`), eigene Ressourcen (`AddResource`), Manifest-Optionen
   (`UpdateManifest`), das Umschalten des Subsystems (`ConsoleApp`) und bedingte
   Kompilierblöcke (`IgnoreBegin`/`IgnoreEnd`) werden ignoriert.
4. **Keine native Injektion von Windows-PE-Ressourcen** — Symbole des
   Windows-Explorers, Versionseigenschaften, UAC-Manifeste und
   `>AUTOHOTKEY SCRIPT<` liegen in der PE-Sektion `.rsrc` und nicht in einem
   angehängten Dateischwanz.

---

## 2. Überblick über die Architektur

`crates/ahk-exe` ist in ein **gemeinsames Mainline-Frontend** und **zwei
austauschbare Backends** geteilt (Modus A und Modus B):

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

### Die Wahl des Modus

| Kriterium | Modus A (`--mode=aot`, direktes Rust) | Modus B (`--mode=pack`, Packen in reinem Rust) |
|---|---|---|
| Nötige Build-Toolchain | `rustc` + `cargo` (Ziel-std/Linker) | Keine (funktioniert überall, wo `ahk` läuft) |
| Build-Latenz | Sekunden (gecachte Workspace-Abhängigkeiten) | Millisekunden (< 50 ms) |
| Größe des Binaries | Minimal (nur genutzte Features + LTO + strip) | Größe des Basis-Runner-Stubs + Payload |
| Startlatenz | Am schnellsten (optional vorkompilierte AST/IR, keine ungenutzte Initialisierung) | Schnell (liest den eingebetteten Payload einmal) |
| Cross-Kompilierung | Jedes installierte Rust-Ziel-Triple | Packt eine Windows-PE-`.exe` von Linux/macOS aus kreuzweise, sofern ein Windows-Basis-Stub da ist |
| Am besten für | Auslieferungs-Binaries, kleine CLIs, gehärtete Releases | Sofortige lokale Builds, CI ohne Rust, schnelle Iteration |

Die CLI nimmt `--mode=aot` als Standard, wenn es ausdrücklich verlangt wird
(oder wenn `ahk2exe` mit AOT-Toolchain-Integration gebaut ist), und fällt sauber
auf `--mode=pack` zurück, wenn `--mode=pack` übergeben wird oder keine
Rust-Toolchain vorhanden ist.

---

## 3. Mainline-Frontend (`crates/ahk-exe`)

### 3.1 CLI-Schnittstelle (kompatibel mit dem Mainline-`Ahk2Exe`)

Sowohl die traditionellen Schalter von `Ahk2Exe` als auch die modernen Flags von
`ahk` werden akzeptiert:

- `/in <script.ahk>` (oder positionell `<script.ahk>`) — das Eingabeskript.
- `/out <target.exe>` (oder `-o <path>`) — der Pfad der ausführbaren Ausgabe.
- `/icon <app.ico>` (oder `--icon <path>`) — das Symbol der ausführbaren Datei.
- `/base <base.exe>` (oder `/bin <base.bin>`) — der Basis-Stub für das Packen in
  Modus B.
- `/compress 0|1|2` — die Kompression des Payloads (Bundle-Kompression in Modus B
  / optionaler Hook für einen externen Packer; `0` = keine, `1` = deflate/zlib
  im Bundle).
- `/silent [verbose]` — interaktive Dialoge unterdrücken und Diagnosen nach
  stderr schreiben.
- `--dialect=v2|v1|v2.1|ks` — die automatische Erkennung über `#Requires`
  übergehen.
- `--mode=aot|pack` — direkte Rust-AOT-Kompilierung gegenüber dem Packen in
  reinem Rust wählen.
- `--target=<triple>` — das Ziel-Triple für Modus A (oder die passende
  Stub-Suche für Modus B).
- `--console` — das Konsolen-Subsystem erzwingen (entspricht
  `;@Ahk2Exe-ConsoleApp`).

### 3.2 Unterstützung der `;@Ahk2Exe-*`-Direktiven

Das Frontend durchsucht Kommentare vor dem endgültigen Bündeln und beachtet die
Compiler-Direktiven des Mainline-AutoHotkey:

| Direktive | Mainline-Semantik in `crates/ahk-exe` |
|---|---|
| `;@Ahk2Exe-IgnoreBegin` / `;@Ahk2Exe-IgnoreEnd` | Die eingeschlossenen Zeilen beim Kompilieren entfernen (nur in unkompilierten Läufen vorhanden). |
| `;@Ahk2Exe-Keep` | Die folgende(n) Zeile(n) nur in der kompilierten Ausgabe aus dem Kommentar holen. |
| `;@Ahk2Exe-SetMainIcon [file.ico]` | Das Haupt-`RT_GROUP_ICON` / `RT_ICON` (Windows) oder die Metadaten des Bundles (Unix) setzen. |
| `;@Ahk2Exe-ConsoleApp` | Das Windows-Subsystem von `windows` auf `console` umschalten (in Modus A wird `#![windows_subsystem]` weggelassen; Modus B setzt `OptionalHeader.Subsystem` von `2` auf `3`). |
| `;@Ahk2Exe-AddResource [*type] file [, name]` | Eine zusätzliche Ressource in `.rsrc` (Windows) und in die Tabelle des Bundles einbetten (plattformübergreifend). |
| `;@Ahk2Exe-SetName`, `SetDescription`, `SetVersion` / `SetFileVersion`, `SetProductVersion`, `SetCopyright`, `SetCompanyName`, `SetOrigFilename`, `SetInternalName`, `SetLegalTrademarks`, `SetProp` | Die Ressource `VS_VERSIONINFO` (`RT_VERSION`) von Windows und die Metadaten des Kompilierten füllen. |
| `;@Ahk2Exe-UpdateManifest [requireAdmin] [, name] [, version] [, uiAccess]` | `RT_MANIFEST` erzeugen oder patchen (DPI PerMonitorV2 + Common Controls v6 + Ausführungsebene der UAC). |
| `;@Ahk2Exe-Bin` / `;@Ahk2Exe-Base` | Den Basis-Stub (Modus B) oder den Hinweis auf die Zielarchitektur (Modus A) wählen. |
| `;@Ahk2Exe-Let Name = Value` / `;@Ahk2Exe-Obey` | Variablensubstitution zur Kompilierzeit (`%U_Name%`) für Versions- und Pfaddirektiven. |
| `;@Ahk2Exe-PostExec cmd` | Optionaler Befehl nach dem Build (opt-in / abgeschaltet unter `--no-post-exec` für nicht vertrauenswürdige Skripte). |

### 3.3 `#Include`, das Standard-`Lib\` und das statische `FileInstall`

1. **Bündeln von Includes und Bibliotheken**: erweitert
   [`crates/ahk-cli/src/includes.rs`](../../../crates/ahk-cli/src/includes.rs), um
   `#Include`, `#IncludeAgain` und automatisch eingebundene Funktionen aus den
   drei Bibliotheksordnern des Mainline-AutoHotkey (`A_ScriptDir\Lib\`,
   `My Documents\AutoHotkey\Lib\` und `A_AhkDir\Lib\`) in der offiziellen
   Vorrangreihenfolge inline zu setzen, wobei die Zeilenkarten von `#Include`
   für genaue Zeilennummern der Laufzeitfehler erhalten bleiben.
2. **Statisches Sammeln von `FileInstall`**: durchläuft den geparsten AST
   (`crates/ahk`) nach jedem Aufruf `FileInstall(Source, Dest [, Overwrite])`
   (v2) oder Befehl `FileInstall, Source, Dest [, Overwrite]` (v1). Die Regeln
   des Mainline-AutoHotkey werden beachtet:
   - `Source` muss eine Zeichenkettenkonstante zur Kompilierzeit sein (Variablen
     in `Source` werden als Fehler zur Kompilierzeit gemeldet, wie beim
     offiziellen `Ahk2Exe`).
   - Jeder eindeutige Pfad `Source` wird relativ zum Verzeichnis des
     deklarierenden Skripts aufgelöst, zur Kompilierzeit einmal gelesen und
     unter seinem kanonischen Schlüssel im kompilierten Bundle gespeichert.

---

## 4. Modus A: direkte Rust-AOT-Kompilierung

Modus A verwandelt ein Mainline-AutoHotkey-Skript direkt in ein natives
Rust-Binary — ohne Kopieren eines `.bin`-Stubs und ohne einkompilierte
ungenutzte Subsysteme.

### 4.1 AST-getriebenes Tree-Shaking der Cargo-Features

Vor dem Erzeugen des Rust-Einstiegspunkts führt das Frontend einen schnellen
statischen Durchlauf über die geparste `Vec<Stmt>` aus, um ein `CapabilitySet`
zu berechnen:

| Feature-Flag in `crates/ahk` / `crates/ahk-box` | Aktiviert, wenn das Skript … verwendet |
|---|---|
| `dialect-v1` / `dialect-v2` / `dialect-v21` / `dialect-ks` | Den passenden erkannten Dialekt (Standard: nur der eine Zieldialekt wird einkompiliert). |
| `gui` | `Gui`, `Menu`, `MsgBox`, `InputBox`, `FileSelect`, `DirSelect`, `ToolTip`, `TrayTip`, `Progress`, `SplashTextOn`. |
| `input` | `Send*`, `Click`, `Mouse*`, `HotKey`, `Hotstring`, `InputHook`, `GetKeyState`, Labels für Hotkeys/Hotstrings. |
| `windows` | `Win*`, `Control*`, `Monitor*`, `Pixel*`, `ImageSearch`. |
| `com` | `ComObject`, `ComObj*`, `ComValue`, `ComCall`. |
| `ffi` | `DllCall`, `CallbackCreate`, externe Zeigeraufrufe von `NumGet`/`NumPut`. |
| `network` | `Download`. |
| `sound` | `SoundBeep`, `SoundPlay`, `SoundGet*`, `SoundSet*`. |
| `crypto-zip` | Erweiterungen für Kompression oder Hashing (für schlichte Mainline-Skripte abgeschaltet). |

Wenn das Skript eine dynamische Aufrufsyntax verwendet (`%name%(...)` oder
Reflexion über Builtins), aktiviert der Analysator konservativ die vollständige
Oberfläche des Mainline-Dialekts, damit das Laufzeitverhalten nie bricht.

### 4.2 Aufbau des generierten Rust-Crates

Modus A schreibt ein deterministisches Build-Verzeichnis unter den Cache-Ordner
des Nutzers (wobei es den inkrementellen Artefakt-Cache von Cargo über
Kompilierungen hinweg wiederverwendet, damit Neubauten derselben Feature-Menge in
wenigen Sekunden linken):

```text
<cache>/ahk2exe/<hash>/
├── Cargo.toml            # path dep on workspace crates/ahk + crates/ahk-box with tree-shaken features
├── build.rs              # (Windows target) embeds compiled .res (RT_ICON, RT_VERSION, RT_MANIFEST)
└── src/
    ├── main.rs           # minimal entrypoint: constructs CompiledBundle, starts Desktop, runs Runtime
    └── bundle.rs         # static SCRIPT, DIALECT, FILE_INSTALLS (include_bytes!), RESOURCES (include_bytes!)
```

Wesentliche Eigenschaften der erzeugten `main.rs`:

- **Steuerung des Subsystems**: erzeugt
  `#![cfg_attr(windows, windows_subsystem = "windows")]`, sofern nicht
  `;@Ahk2Exe-ConsoleApp` oder `--console` aktiv ist.
- **Kein CLI-Overhead des Runners**: überspringt `--mcp`, `--spy`, `--surface`,
  `--compile` und `--check`; jedes Kommandozeilenargument des Systems nach
  `argv[0]` geht direkt in `Runtime::with_args(...)` (`A_Args` / `%1%..%n%`).
- **Vorgeparstes oder im Quelltext eingebettetes Skript**:
  - **Stufe 1 (sofort)**: bettet den vorverarbeiteten UTF-8-Quelltext des
    Skripts über `include_str!` ein (oder komprimierte Bytes über
    `include_bytes!`), beim Start einmal von `ahk::parse_with` geparst.
  - **Stufe 2 (serialisierter AST)**: serialisiert die geparste `Vec<Stmt>` zur
    Kompilierzeit zu einem kompakten Binärblob, der über `include_bytes!`
    eingebettet wird, was die Kosten für Lexen/Parsen beim Start beseitigt und
    sicherstellt, dass kein Klartext-Skript im Binary nötig ist.
  - **Stufe 3 (optionales typisiertes Rust-Lowering)**: senkt reine,
    nebenwirkungsfreie Funktionen und enge numerische/Zeichenketten-Schleifen
    direkt zu Rust-`fn`s in `src/lowered.rs`, mit Rückfall auf
    `crates/ahk::Runtime` für dynamische Merkmale (`%var%`, Closures mit
    Laufzeit-Eval, dynamischer COM-Dispatch).
- **Release-Profil**: `opt-level = "z"` (oder `"s"` / `3` über `--opt`),
  `lto = "thin"`, `codegen-units = 1`, `strip = true`, `panic = "abort"`.

### 4.3 Windows-Ressourcen in Modus A ohne Abhängigkeit vom MSVC SDK

Beim Bauen für Windows (nativ unter Windows oder als Cross-Kompilierung von
Linux aus) braucht `build.rs` **kein** `rc.exe` und kein `windres`: es nutzt den
Ressourcencompiler in reinem Rust in `crates/ahk-exe` (der standardmäßige
COFF-`.res`-/`.rsrc`-Sektionen direkt für `RT_ICON`, `RT_GROUP_ICON`,
`RT_VERSION`, `RT_MANIFEST` und `RT_RCDATA` baut) und übergibt das Objekt oder
die Ressource über `cargo:rustc-link-arg` an `rustc`.

---

## 5. Modus B: sofortiges Pure-Rust-Packen und Laufzeitsemantik

Modus B kompiliert ein Skript in Millisekunden, ohne `rustc` oder `cargo` zu
brauchen.

### 5.1 Packen der Windows-PE-Ressourcen (`.rsrc`, reines Rust, plattformübergreifend)

Statt Win32 `BeginUpdateResourceW` / `UpdateResourceW` aufzurufen (was nur auf
Windows-Hosts funktioniert), implementiert `crates/ahk-exe` einen
Ressourcenschreiber für PE32 / PE32+ in reinem Rust, der auf demselben
Clean-Room-PE-Encoder aufsetzt, der in
[`crates/ahk/src/h/pe_write.rs`](../../../crates/ahk/src/h/pe_write.rs)
eingeführt wurde:

1. Die Header der `.exe` des Basis-Runners und den vorhandenen `.rsrc`-Baum
   parsen.
2. Zusammenführen/Ersetzen von:
   - `RT_RCDATA` / `>AUTOHOTKEY SCRIPT<` (das gebündelte Mainline-Skript + der
     Dialekt-Header, passend zum Ressourcennamen des offiziellen AutoHotkey),
   - `RT_RCDATA` / `FILEINSTALL/<key>`-Einträgen für jedes `FileInstall`-Asset,
   - `RT_ICON` + `RT_GROUP_ICON` aus `;@Ahk2Exe-SetMainIcon` oder `/icon`,
   - `RT_VERSION` (`VS_VERSIONINFO`) aus den Direktiven `;@Ahk2Exe-Set*`,
   - `RT_MANIFEST` aus `;@Ahk2Exe-UpdateManifest`,
   - allen eigenen Einträgen von `;@Ahk2Exe-AddResource`.
3. `.rsrc` neu ausgeben, ausgerichtet an `FileAlignment` / `SectionAlignment`,
   `SizeOfImage`, `DataDirectory[IMAGE_DIRECTORY_ENTRY_RESOURCE]` und
   `OptionalHeader.Subsystem` aktualisieren (wenn `;@Ahk2Exe-ConsoleApp` gesetzt
   ist) und die optionale PE-Prüfsumme neu berechnen.

Weil dieser Schreiber reines Rust ist (`no_std` + `alloc` als Kern), **kann ein
Linux- oder macOS-Host eine gültige Windows-`.exe` kompilieren**, direkt aus
einem vorab gebauten Windows-Runner-Stub, mit intakten Symbolen, Manifesten und
Versionsmetadaten.

### 5.2 Der Bundle-v2-Trailer für Unix-ELF / Mach-O

Für ausführbare Dateien unter Linux, macOS und FreeBSD entwickelt Modus B den
aktuellen v1-Trailer von `compile.rs` zu **Bundle v2** weiter:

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

Die letzten 16 Bytes zu lesen (`footer_size` + `footer_magic`) erlaubt einem
kompilierten Unix-Binary, sein Bundle in `O(1)` Suchen zu finden, statt die
gesamte ausführbare Datei Byte für Byte zu durchsuchen (wobei die
Abwärtskompatibilität mit dem v1-Trailer in `compile.rs` erhalten bleibt).

### 5.3 Laufzeitsemantik des kompilierten Mainline (`A_IsCompiled`)

Ob mit Modus A oder Modus B gebaut, erfüllt eine kompilierte
Mainline-ausführbare Datei den Vertrag des offiziellen AutoHotkey:

- **`A_IsCompiled`**: `1`, wenn kompiliert (`""` in v1 und `0` in v2, wenn nicht
  kompiliert).
- **Variablen der Skriptidentität**:
  - `A_ScriptFullPath` = `A_AhkPath` = der vollständige Pfad des laufenden
    kompilierten Binaries.
  - `A_ScriptName` = der Dateiname des kompilierten Binaries.
  - `A_ScriptDir` = das Verzeichnis, das das kompilierte Binary enthält.
- **`FileInstall(Source, Dest [, Overwrite])`**:
  - Wenn `A_IsCompiled` wahr ist, `Source` in der Tabelle `FILE_INSTALLS` des
    kompilierten Bundles nachschlagen (Groß-/Kleinschreibung-unabhängige
    Pfadnormalisierung unter Windows, überall schrägstrichnormalisiert) und
    diese Bytes nach `Dest` schreiben, unter Beachtung der genauen
    `Overwrite`-Regeln, die in
    [`docs/file-family-v2.md`](../../file-family-v2.md) gemessen wurden.
  - Wenn `A_IsCompiled` falsch ist, `Source` wie bisher von der Festplatte
    kopieren.
- **Argumente**: alle Kommandozeilenargumente des Systems werden an `A_Args` (v2)
  und `%1%..%n%` / `%0%` (v1) weitergegeben.
- **`Reload` / `Edit`**: `Reload` führt das kompilierte Binary mit seinen
  Argumenten erneut aus; `Edit` verweigert mit einem klaren Fehler, weil eine
  kompilierte ausführbare Datei keine bearbeitbare Skriptdatei hat.

---

## 6. Gemeinsame PE-Infrastruktur und optionale AHK_H-Erweiterungen

Der Clean-Room-PE-Builder und die Prozessstarter, die für das Mainline-`ahk2exe`
entworfen wurden, werden absichtlich modular gehalten, damit der optionale
AHK_H-Dialekt (`--dialect=h1` / `--dialect=h2`) sie wiederverwenden kann, ohne
die Mainline-Builds zu verkomplizieren:

1. **Minimaler Builder für eine reine PE32+-Ressourcen-DLL
   (`crates/ahk/src/h/pe_write.rs`)**: ein Encoder mit `no_std` und nur `alloc`,
   der eine gültige PE32+-DLL von 1024 Bytes erzeugt, enthaltend einen
   DOS-Header, die PE-Signatur, einen COFF-Header (`IMAGE_FILE_DLL`), einen
   optionalen PE32+-Header (`DataDirectory[2]` zeigt auf `.rsrc`), einen
   `.rsrc`-Sektionsheader und ein leeres `IMAGE_RESOURCE_DIRECTORY`.
   - Befähigt AHK_H `ResDllCreate(Path)` sofort.
   - Bildet den Emitter für PE-Header und -Sektionen auf niedriger Ebene, den
     der vollständige `.rsrc`-Schreiber von Modus B für `RT_ICON`, `RT_VERSION`,
     `RT_MANIFEST` und `>AUTOHOTKEY SCRIPT<` des Mainline erweitert.
2. **Primitive zum Starten von Prozessen (`Processes::launch_with_stdin` und
   `Processes::run_binary`)**:
   - Befähigen AHK_H `DynaRun` (einen untergeordneten Runner mit einem Skript
     auf stdin starten) und `BinRun` (ein Binärabbild im Speicher ausführen).
   - Auch wiederverwendbar für `;@Ahk2Exe-PostExec` von Modus A und für die
     Abläufe des Neuladens eines kompilierten Programms.
3. **Optionale Pack-Schalter von AHK_H** (nur unter `--dialect=h1|h2` aktiv):
   - Das Einbetten von `LIB\*.AHK`-Ressourcen, der Kommandozeilenmodus
     `/Execute` und die optionale passwortgeschützte Kompression der
     Skriptressource. Mainline-Builds für v1 und v2 erzeugen oder laden nie
     AHK_H-Ressourcenbibliotheken.

---

## 7. Fahrplan der Implementierung

| Phase | Ergebnis | Umfang |
|---|---|---|
| **E0** | `docs/design/ahk2exe-design.md` + `crates/ahk/src/h/pe_write.rs` (Clean-Room-Emitter für eine `no_std` PE32+-`.rsrc`-DLL) + `ResDllCreate`, `BinRun`, `DynaRun` | Gemeinsame PE-Grundlage + schließt die verbleibenden ausstehenden Zeilen von H7 |
| **E1** | Frontend von `crates/ahk-exe`: Parser für die Mainline-Direktiven `;@Ahk2Exe-*`, Bundler für `#Include`/`Lib\`, statischer `FileInstall`-Sammler, Laufzeitunterstützung für `A_IsCompiled` | Mainline v2 / v1 |
| **E2** | Packer von Modus B in reinem Rust: vollständiger PE-`.rsrc`-Schreiber (`>AUTOHOTKEY SCRIPT<`, `RT_ICON`, `RT_VERSION`, `RT_MANIFEST`, `ConsoleApp`-Flag) + Bundle-v2-Trailer für Unix | Mainline v2 / v1 (schneller Pfad ohne Toolchain) |
| **E3** | Compiler von Modus A für direktes Rust-AOT: AST-Fähigkeitsanalysator, Tree-Shaking der Cargo-Features, erzeugter Rust-Einstiegspunkt + Einbetten über `include_bytes!`, eingebauter `.res`-Linker | Mainline v2 / v1 (natives Rust-AOT) |
| **E4** | Einbetten eines serialisierten AST + optionales Rust-Lowering der Hot Paths + CI-Matrix über die Ziele (`windows-msvc`, `linux-gnu`, `apple-darwin`, `freebsd`) | Performance und Auslieferung |
