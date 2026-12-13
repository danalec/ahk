# `ahk2exe` mainline compilato direttamente in Rust

| [English](../ahk2exe-design.md) | [Español](../es/ahk2exe-design.md) | [Português (Brasil)](../pt-BR/ahk2exe-design.md) | [Français](../fr/ahk2exe-design.md) | [Italiano](ahk2exe-design.md) | [Polski](../pl/ahk2exe-design.md) | [Türkçe](../tr/ahk2exe-design.md) | [Deutsch](../de/ahk2exe-design.md) | [Русский](../ru/ahk2exe-design.md) | [日本語](../ja/ahk2exe-design.md) | [中文（简体）](../zh/ahk2exe-design.md) | [繁體中文](../zh-Hant/ahk2exe-design.md) | [한국어](../ko/ahk2exe-design.md) |

Language: Italiano


Questo documento specifica il progetto di un compilatore e packager `ahk2exe`
nativo in Rust (`crates/ahk-exe`, invocato tramite `ahk --compile` o un binario
`ahk2exe` autonomo) per **AutoHotkey mainline (v2.0.33 e v1.1.37.02)**.

L'obiettivo principale è sostituire lo script legacy `Ahk2Exe.ahk` e la pipeline
esterna di stub `.bin` con un'unica toolchain Rust che compila gli script
AutoHotkey mainline direttamente in eseguibili nativi autonomi su Windows, Linux,
macOS e FreeBSD — supportando sia la **compilazione AOT Rust diretta** (binari
nativi con tree-shaking costruiti con `rustc`/`cargo`) sia
l'**impacchettamento puro Rust istantaneo** (binari a file singolo senza
toolchain).

> **Nota sull'ambito.** Tutto nelle sezioni da 1 a 5 riguarda **AutoHotkey
> mainline v2.0.33 e v1.1.37.02** (`--dialect=v2` e `--dialect=v1`, più `v2.1` e
> `ks`). Le estensioni facoltative di impacchettamento AHK_H (`ResDllCreate`,
> `BinRun`, `DynaRun`, incorporamento di `LIB\*.AHK`) sono trattate brevemente in
> [§6](#6-infrastruttura-pe-condivisa-e-le-estensioni-ahk_h-facoltative) così
> riusano le stesse primitive PE e di processo senza filtrare nei dialetti
> mainline.

---

## 1. Stato attuale e motivazione

L'albero già fornisce un packager minimale in
[`crates/ahk-cli/src/compile.rs`](../../../crates/ahk-cli/src/compile.rs):
`ahk --compile script.ahk` risolve le direttive `#Include`, copia l'eseguibile
`ahk` in esecuzione e aggiunge una coda (`\n;ahk-compiled-script-v1\n` + nome +
sorgente). All'avvio, `ahk` cerca la coda dentro se stesso ed esegue lo script
incorporato.

Quel prototipo dimostra la consegna autonoma, ma manca di quello che gli utenti
di `ahk2exe` mainline si aspettano:

1. **Nessuna compilazione AOT Rust diretta** — ogni binario compilato porta
   l'intero runtime `ahk-cli` (server MCP, Window Spy, tutti i dialetti, backend
   GUI/COM/FFI/suono) anche per un'utility headless di cinque righe.
2. **Nessun incorporamento di `A_IsCompiled` / `FileInstall`** — `FileInstall`
   non può estrarre gli asset inclusi dal binario compilato, e gli eseguibili
   compilati continuano a interpretare i flag CLI del runner invece di inoltrare
   ogni argomento ad `A_Args` / `%1%..%n%`.
3. **Nessuna direttiva di compilazione `;@Ahk2Exe-*`** — icone (`SetMainIcon`),
   informazioni di versione (`SetVersion`, `SetDescription`, `SetCompanyName`,
   `SetCopyright`), risorse personalizzate (`AddResource`), opzioni del manifest
   (`UpdateManifest`), cambio di sottosistema (`ConsoleApp`) e blocchi di
   compilazione condizionale (`IgnoreBegin`/`IgnoreEnd`) vengono ignorati.
4. **Nessuna iniezione nativa di risorse PE di Windows** — le icone di Windows
   Explorer, le proprietà di versione, i manifest UAC e `>AUTOHOTKEY SCRIPT<`
   vivono nella sezione `.rsrc` del PE, non nella coda aggiunta al file.

---

## 2. Panoramica dell'architettura

`crates/ahk-exe` è diviso in un **frontend mainline condiviso** e **due backend
intercambiabili** (modalità A e modalità B):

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

### Scegliere la modalità

| Criterio | Modalità A (`--mode=aot`, Rust diretto) | Modalità B (`--mode=pack`, pack puro Rust) |
|---|---|---|
| Toolchain di build necessaria | `rustc` + `cargo` (std/linker del target) | Nessuna (funziona ovunque giri `ahk`) |
| Latenza di build | Secondi (dipendenze del workspace in cache) | Millisecondi (< 50 ms) |
| Dimensione del binario | Minima (solo le funzionalità usate + LTO + strip) | Dimensione dello stub base del runner + payload |
| Latenza di avvio | La più bassa (AST/IR precompilato facoltativo, zero init inutilizzata) | Bassa (legge il payload incorporato una volta) |
| Compilazione incrociata | Qualsiasi tripla di target Rust installata | Impacchetta un `.exe` PE di Windows da Linux/macOS dato uno stub di base Windows |
| Migliore per | Binari di distribuzione, CLI piccole, release indurite | Build locali istantanee, CI senza Rust, iterazione rapida |

La CLI usa `--mode=aot` per impostazione predefinita quando è richiesto
esplicitamente (o quando `ahk2exe` è compilato con l'integrazione della toolchain
AOT) e ricade in modo pulito su `--mode=pack` quando viene passato
`--mode=pack` o quando non è presente una toolchain Rust.

---

## 3. Il frontend mainline (`crates/ahk-exe`)

### 3.1 Interfaccia CLI (compatibile con `Ahk2Exe` mainline)

Sono accettati sia gli switch tradizionali di `Ahk2Exe` sia i flag moderni di
`ahk`:

- `/in <script.ahk>` (o `<script.ahk>` posizionale) — script di input.
- `/out <target.exe>` (o `-o <path>`) — percorso dell'eseguibile di output.
- `/icon <app.ico>` (o `--icon <path>`) — icona dell'eseguibile principale.
- `/base <base.exe>` (o `/bin <base.bin>`) — stub di base per
  l'impacchettamento in modalità B.
- `/compress 0|1|2` — compressione del payload (compressione del bundle in
  modalità B / hook facoltativo a un packer esterno; `0` = nessuna,
  `1` = deflate/zlib dentro il bundle).
- `/silent [verbose]` — sopprime i dialoghi interattivi e stampa la diagnostica
  su stderr.
- `--dialect=v2|v1|v2.1|ks` — sovrascrive il rilevamento automatico di
  `#Requires`.
- `--mode=aot|pack` — seleziona la compilazione AOT Rust diretta o
  l'impacchettamento puro Rust.
- `--target=<triple>` — tripla di target per la modalità A (o la ricerca dello
  stub corrispondente per la modalità B).
- `--console` — forza il sottosistema console (equivalente a
  `;@Ahk2Exe-ConsoleApp`).

### 3.2 Supporto delle direttive `;@Ahk2Exe-*`

Il frontend scansiona i commenti prima del bundling finale, rispettando le
direttive del compilatore di AutoHotkey mainline:

| Direttiva | Semantica mainline in `crates/ahk-exe` |
|---|---|
| `;@Ahk2Exe-IgnoreBegin` / `;@Ahk2Exe-IgnoreEnd` | Rimuove le righe racchiuse durante la compilazione (presenti solo nelle esecuzioni non compilate). |
| `;@Ahk2Exe-Keep` | Toglie il commento dalle righe seguenti solo nell'output compilato. |
| `;@Ahk2Exe-SetMainIcon [file.ico]` | Imposta il `RT_GROUP_ICON` / `RT_ICON` principale (Windows) o i metadati del bundle (Unix). |
| `;@Ahk2Exe-ConsoleApp` | Cambia il sottosistema di Windows da `windows` a `console` (in modalità A `#![windows_subsystem]` viene omesso; in modalità B capovolge `OptionalHeader.Subsystem` da `2` a `3`). |
| `;@Ahk2Exe-AddResource [*type] file [, name]` | Incorpora una risorsa in più nella `.rsrc` (Windows) e nella tabella del bundle (multipiattaforma). |
| `;@Ahk2Exe-SetName`, `SetDescription`, `SetVersion` / `SetFileVersion`, `SetProductVersion`, `SetCopyright`, `SetCompanyName`, `SetOrigFilename`, `SetInternalName`, `SetLegalTrademarks`, `SetProp` | Popola la risorsa `VS_VERSIONINFO` (`RT_VERSION`) di Windows e i metadati compilati. |
| `;@Ahk2Exe-UpdateManifest [requireAdmin] [, name] [, version] [, uiAccess]` | Genera o modifica `RT_MANIFEST` (DPI PerMonitorV2 + Common Controls v6 + livello di esecuzione UAC). |
| `;@Ahk2Exe-Bin` / `;@Ahk2Exe-Base` | Seleziona lo stub di base (modalità B) o il suggerimento di architettura del target (modalità A). |
| `;@Ahk2Exe-Let Name = Value` / `;@Ahk2Exe-Obey` | Sostituzione di variabili a tempo di compilazione (`%U_Name%`) per le direttive di versione/percorso. |
| `;@Ahk2Exe-PostExec cmd` | Comando di post-build facoltativo (opt-in / disabilitato con `--no-post-exec` per gli script non fidati). |

### 3.3 `#Include`, `Lib\` standard e `FileInstall` statico

1. **Bundling di include e librerie**: estende
   [`crates/ahk-cli/src/includes.rs`](../../../crates/ahk-cli/src/includes.rs)
   per incorporare `#Include`, `#IncludeAgain` e le funzioni incluse
   automaticamente dalle tre cartelle di libreria di AutoHotkey mainline
   (`A_ScriptDir\Lib\`, `My Documents\AutoHotkey\Lib\` e `A_AhkDir\Lib\`)
   nell'ordine di precedenza ufficiale, preservando le mappe di riga di
   `#Include` per numeri di riga accurati negli errori a runtime.
2. **Raccolta statica di `FileInstall`**: percorre l'AST analizzato (`crates/ahk`)
   per ogni chiamata `FileInstall(Source, Dest [, Overwrite])` (v2) o comando
   `FileInstall, Source, Dest [, Overwrite]` (v1). Segue le regole di AutoHotkey
   mainline:
   - `Source` deve essere una stringa costante a tempo di compilazione (le
     variabili in `Source` sono diagnosticate come errore a tempo di
     compilazione, come fa `Ahk2Exe` ufficiale).
   - Ogni percorso `Source` unico è risolto rispetto alla cartella dello script
     che lo dichiara, letto una volta a tempo di compilazione e memorizzato sotto
     la sua chiave canonica nel bundle compilato.

---

## 4. Modalità A: compilazione AOT Rust diretta

La modalità A trasforma uno script AutoHotkey mainline direttamente in un binario
Rust nativo — senza copiare stub `.bin` e senza sottosistemi inutilizzati
collegati.

### 4.1 Tree-shaking delle funzionalità Cargo guidato dall'AST

Prima di generare l'entrypoint Rust, il frontend esegue un passaggio statico
veloce sul `Vec<Stmt>` analizzato per calcolare un `CapabilitySet`:

| Flag di funzionalità in `crates/ahk` / `crates/ahk-box` | Attiva quando lo script usa… |
|---|---|
| `dialect-v1` / `dialect-v2` / `dialect-v21` / `dialect-ks` | Il dialetto rilevato corrispondente (default: solo il singolo dialetto target è compilato dentro). |
| `gui` | `Gui`, `Menu`, `MsgBox`, `InputBox`, `FileSelect`, `DirSelect`, `ToolTip`, `TrayTip`, `Progress`, `SplashTextOn`. |
| `input` | `Send*`, `Click`, `Mouse*`, `HotKey`, `Hotstring`, `InputHook`, `GetKeyState`, etichette di hotkey/hotstring. |
| `windows` | `Win*`, `Control*`, `Monitor*`, `Pixel*`, `ImageSearch`. |
| `com` | `ComObject`, `ComObj*`, `ComValue`, `ComCall`. |
| `ffi` | `DllCall`, `CallbackCreate`, chiamate `NumGet`/`NumPut` su puntatori esterni. |
| `network` | `Download`. |
| `sound` | `SoundBeep`, `SoundPlay`, `SoundGet*`, `SoundSet*`. |
| `crypto-zip` | Estensioni di compressione o hashing (disattivate per gli script mainline puri). |

Se lo script usa la sintassi di chiamata dinamica (`%name%(...)` o riflessione
sui builtin), l'analizzatore abilita per prudenza l'intera superficie del
dialetto mainline, così il comportamento a runtime non si rompe mai.

### 4.2 Struttura del crate Rust generato

La modalità A scrive una cartella di build deterministica sotto la cartella cache
dell'utente (riusando la cache degli artefatti incrementali di Cargo tra
compilazioni, così le ricompilazioni dello stesso insieme di funzionalità linkano
in pochi secondi):

```text
<cache>/ahk2exe/<hash>/
├── Cargo.toml            # path dep on workspace crates/ahk + crates/ahk-box with tree-shaken features
├── build.rs              # (Windows target) embeds compiled .res (RT_ICON, RT_VERSION, RT_MANIFEST)
└── src/
    ├── main.rs           # minimal entrypoint: constructs CompiledBundle, starts Desktop, runs Runtime
    └── bundle.rs         # static SCRIPT, DIALECT, FILE_INSTALLS (include_bytes!), RESOURCES (include_bytes!)
```

Proprietà chiave del `main.rs` generato:

- **Controllo del sottosistema**: emette
  `#![cfg_attr(windows, windows_subsystem = "windows")]` a meno che
  `;@Ahk2Exe-ConsoleApp` o `--console` sia attivo.
- **Zero overhead della CLI del runner**: salta `--mcp`, `--spy`, `--surface`,
  `--compile` e `--check`; ogni argomento della riga di comando del sistema
  operativo dopo `argv[0]` va dritto in `Runtime::with_args(...)` (`A_Args` /
  `%1%..%n%`).
- **Script pre-analizzato o incorporato come sorgente**:
  - **Fase 1 (immediata)**: incorpora il sorgente UTF-8 preprocessato dello
    script tramite `include_str!` (o i byte compressi tramite `include_bytes!`),
    analizzato una volta da `ahk::parse_with` all'avvio.
  - **Fase 2 (AST serializzato)**: serializza il `Vec<Stmt>` analizzato a tempo
    di compilazione in un blob binario compatto incorporato tramite
    `include_bytes!`, eliminando il costo di lexing/parsing all'avvio e
    garantendo che nessuno script in chiaro sia richiesto nel binario.
  - **Fase 3 (lowering Rust tipizzato facoltativo)**: abbassa le funzioni pure e
    senza effetti collaterali e i cicli numerici/stringa stretti direttamente a
    `fn` Rust in `src/lowered.rs`, ricadendo su `crates/ahk::Runtime` per le
    funzionalità dinamiche (`%var%`, closure con eval a runtime, dispatch COM
    dinamico).
- **Profilo di release**: `opt-level = "z"` (o `"s"` / `3` tramite `--opt`),
  `lto = "thin"`, `codegen-units = 1`, `strip = true`, `panic = "abort"`.

### 4.3 Risorse di Windows in modalità A senza dipendenza dall'SDK MSVC

Quando si compila per Windows (nativamente su Windows o in cross-compilazione da
Linux), `build.rs` **non** richiede `rc.exe` né `windres`: usa il compilatore di
risorse puro Rust in `crates/ahk-exe` (costruendo direttamente sezioni COFF
`.res` / `.rsrc` standard per `RT_ICON`, `RT_GROUP_ICON`, `RT_VERSION`,
`RT_MANIFEST` e `RT_RCDATA`) e passa l'oggetto/risorsa a `rustc` tramite
`cargo:rustc-link-arg`.

---

## 5. Modalità B: impacchettamento puro Rust istantaneo e semantica a runtime

La modalità B compila uno script in millisecondi senza richiedere `rustc` o
`cargo`.

### 5.1 Impacchettamento della `.rsrc` del PE di Windows (puro Rust, multipiattaforma)

Invece di chiamare `BeginUpdateResourceW` / `UpdateResourceW` di Win32 (che
funzionano solo su host Windows), `crates/ahk-exe` implementa uno scrittore di
risorse PE32 / PE32+ puro Rust costruito sullo stesso encoder PE clean-room
introdotto in [`crates/ahk/src/h/pe_write.rs`](../../../crates/ahk/src/h/pe_write.rs):

1. Analizza gli header del runner `.exe` di base e l'albero `.rsrc` esistente.
2. Unisce/sostituisce:
   - `RT_RCDATA` / `>AUTOHOTKEY SCRIPT<` (lo script mainline raggruppato più
     l'header del dialetto, corrispondente al nome di risorsa di AutoHotkey
     ufficiale),
   - le voci `RT_RCDATA` / `FILEINSTALL/<key>` per ogni asset di `FileInstall`,
   - `RT_ICON` + `RT_GROUP_ICON` da `;@Ahk2Exe-SetMainIcon` o `/icon`,
   - `RT_VERSION` (`VS_VERSIONINFO`) dalle direttive `;@Ahk2Exe-Set*`,
   - `RT_MANIFEST` da `;@Ahk2Exe-UpdateManifest`,
   - qualsiasi voce personalizzata di `;@Ahk2Exe-AddResource`.
3. Ri-emette la `.rsrc` allineata a `FileAlignment` / `SectionAlignment`,
   aggiorna `SizeOfImage`, `DataDirectory[IMAGE_DIRECTORY_ENTRY_RESOURCE]` e
   `OptionalHeader.Subsystem` (quando `;@Ahk2Exe-ConsoleApp` è impostato), e
   ricalcola il checksum facoltativo del PE.

Poiché questo scrittore è puro Rust (nucleo `no_std` + `alloc`), **un host Linux o
macOS può compilare un `.exe` di Windows valido** direttamente da uno stub del
runner Windows precompilato, con icone, manifest e metadati di versione intatti.

### 5.2 La coda Bundle v2 per ELF / Mach-O di Unix

Per gli eseguibili di Linux, macOS e FreeBSD, la modalità B fa evolvere la coda
v1 attuale di `compile.rs` in **Bundle v2**:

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

Leggere gli ultimi 16 byte (`footer_size` + `footer_magic`) permette a un binario
Unix compilato di localizzare il suo bundle in `O(1)` seek invece di scansionare
l'intero eseguibile byte per byte (preservando la compatibilità all'indietro con
la coda v1 di `compile.rs`).

### 5.3 Semantica a runtime del mainline compilato (`A_IsCompiled`)

Che sia costruito con la modalità A o con la modalità B, un eseguibile mainline
compilato soddisfa il contratto di AutoHotkey ufficiale:

- **`A_IsCompiled`**: `1` quando è compilato (`""` in v1 e `0` in v2 quando non
  lo è).
- **Variabili di identità dello script**:
  - `A_ScriptFullPath` = `A_AhkPath` = percorso completo del binario compilato in
    esecuzione.
  - `A_ScriptName` = nome file del binario compilato.
  - `A_ScriptDir` = cartella che contiene il binario compilato.
- **`FileInstall(Source, Dest [, Overwrite])`**:
  - Quando `A_IsCompiled` è vero, cerca `Source` nella tabella `FILE_INSTALLS`
    del bundle compilato (normalizzazione del percorso senza distinzione di
    maiuscole su Windows, con barre normalizzate ovunque) e scrive quei byte in
    `Dest`, rispettando le regole esatte di `Overwrite` misurate in
    [`docs/file-family-v2.md`](../../file-family-v2.md).
  - Quando `A_IsCompiled` è falso, copia `Source` dal disco come prima.
- **Argomenti**: tutti gli argomenti della riga di comando del sistema operativo
  sono inoltrati ad `A_Args` (v2) e a `%1%..%n%` / `%0%` (v1).
- **`Reload` / `Edit`**: `Reload` riesegue il binario compilato con i suoi
  argomenti; `Edit` rifiuta con un errore chiaro perché un eseguibile compilato
  non ha un file di script modificabile.

---

## 6. Infrastruttura PE condivisa e le estensioni AHK_H facoltative

Il costruttore PE clean-room e i lanciatori di processi progettati per `ahk2exe`
mainline sono tenuti modulari di proposito, così il dialetto AHK_H facoltativo
(`--dialect=h1` / `--dialect=h2`) può riusarli senza complicare le build
mainline:

1. **Costruttore minimale di DLL PE32+ di sole risorse
   (`crates/ahk/src/h/pe_write.rs`)**: un encoder `no_std`, solo `alloc`, che
   emette una DLL PE32+ valida di 1024 byte contenente un header DOS, la firma
   PE, l'header COFF (`IMAGE_FILE_DLL`), l'header opzionale PE32+
   (`DataDirectory[2]` che punta a `.rsrc`), un header di sezione `.rsrc` e un
   `IMAGE_RESOURCE_DIRECTORY` vuoto.
   - Alimenta subito `ResDllCreate(Path)` di AHK_H.
   - Costituisce l'emettitore di basso livello di header/sezioni PE che lo
     scrittore completo di `.rsrc` della modalità B estende per `RT_ICON`,
     `RT_VERSION`, `RT_MANIFEST` e `>AUTOHOTKEY SCRIPT<` di mainline.
2. **Primitive di lancio dei processi (`Processes::launch_with_stdin` e
   `Processes::run_binary`)**:
   - Alimentano `DynaRun` di AHK_H (che lancia un runner figlio con uno script
     su stdin) e `BinRun` (che esegue un'immagine binaria in memoria).
   - Riutilizzabili anche da `;@Ahk2Exe-PostExec` della modalità A e dai flussi
     di auto-ricarica dei compilati.
3. **Interruttori facoltativi di impacchettamento AHK_H** (attivi solo con
   `--dialect=h1|h2`):
   - Incorporamento delle risorse `LIB\*.AHK`, modalità della riga di comando
     `/Execute` e compressione facoltativa protetta da password della risorsa
     dello script. Le build mainline v1 e v2 non emettono né caricano mai
     librerie di risorse AHK_H.

---

## 7. Roadmap di implementazione

| Fase | Consegna | Ambito |
|---|---|---|
| **E0** | `docs/design/ahk2exe-design.md` + `crates/ahk/src/h/pe_write.rs` (emettitore DLL `.rsrc` PE32+ `no_std` clean-room) + `ResDllCreate`, `BinRun`, `DynaRun` | Fondamenta PE condivise + chiude le righe H7 ancora in sospeso |
| **E1** | frontend `crates/ahk-exe`: parser delle direttive `;@Ahk2Exe-*` mainline, bundler `#Include`/`Lib\`, raccoglitore statico di `FileInstall`, supporto a runtime di `A_IsCompiled` | Mainline v2 / v1 |
| **E2** | packer puro Rust della modalità B: scrittore completo della `.rsrc` PE (`>AUTOHOTKEY SCRIPT<`, `RT_ICON`, `RT_VERSION`, `RT_MANIFEST`, flag `ConsoleApp`) + coda Bundle v2 per Unix | Mainline v2 / v1 (percorso veloce senza toolchain) |
| **E3** | compilatore AOT Rust diretto della modalità A: analizzatore di capacità dell'AST, tree-shaking delle funzionalità Cargo, entrypoint Rust generato + incorporamento con `include_bytes!`, linker `.res` integrato | Mainline v2 / v1 (AOT Rust nativo) |
| **E4** | incorporamento dell'AST serializzato + lowering Rust facoltativo dei percorsi caldi + matrice CI di target incrociati (`windows-msvc`, `linux-gnu`, `apple-darwin`, `freebsd`) | Prestazioni e distribuzione |
