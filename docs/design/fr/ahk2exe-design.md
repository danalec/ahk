# L'`ahk2exe` mainline compilé directement en Rust

| [English](../ahk2exe-design.md) | [Español](../es/ahk2exe-design.md) | [Português (Brasil)](../pt-BR/ahk2exe-design.md) | [Français](ahk2exe-design.md) | [Italiano](../it/ahk2exe-design.md) | [Polski](../pl/ahk2exe-design.md) | [Türkçe](../tr/ahk2exe-design.md) | [Deutsch](../de/ahk2exe-design.md) | [Русский](../ru/ahk2exe-design.md) | [日本語](../ja/ahk2exe-design.md) | [中文（简体）](../zh/ahk2exe-design.md) | [繁體中文](../zh-Hant/ahk2exe-design.md) | [한국어](../ko/ahk2exe-design.md) |

Language: Français


Ce document spécifie la conception d'un compilateur et empaqueteur `ahk2exe`
natif en Rust (`crates/ahk-exe`, invoqué par `ahk --compile` ou par un binaire
`ahk2exe` autonome) pour **l'AutoHotkey mainline (v2.0.33 et v1.1.37.02)**.

L'objectif principal est de remplacer l'ancien script `Ahk2Exe.ahk` et le
pipeline de stubs `.bin` externes par une seule chaîne d'outils Rust qui
compile les scripts AutoHotkey mainline directement en exécutables natifs
autonomes sur Windows, Linux, macOS et FreeBSD — en prenant en charge à la fois
la **compilation AOT Rust directe** (binaires natifs élagués construits avec
`rustc`/`cargo`) et l'**empaquetage pur Rust instantané** (binaires
monofichiers sans chaîne d'outils).

> **Note de périmètre.** Tout ce qui est dans les sections 1 à 5 vise
> **l'AutoHotkey mainline v2.0.33 et v1.1.37.02** (`--dialect=v2` et
> `--dialect=v1`, plus `v2.1` et `ks`). Les extensions d'empaquetage AHK_H
> facultatives (`ResDllCreate`, `BinRun`, `DynaRun`, incorporation de
> `LIB\*.AHK`) sont couvertes brièvement en
> [§6](#6-infrastructure-pe-partagée-et-extensions-ahk_h-facultatives) pour
> qu'elles réutilisent les mêmes primitives PE et de processus sans déborder
> sur les dialectes mainline.

---

## 1. État actuel et motivation

L'arbre livre déjà un empaqueteur minimal dans
[`crates/ahk-cli/src/compile.rs`](../../../crates/ahk-cli/src/compile.rs) :
`ahk --compile script.ahk` résout les directives `#Include`, copie l'exécutable
`ahk` en cours d'exécution, et ajoute une queue (`\n;ahk-compiled-script-v1\n`
+ nom + source). Au démarrage, `ahk` se scanne lui-même à la recherche de la
queue et exécute le script embarqué.

Ce prototype prouve la livraison autonome, mais il manque ce que les
utilisateurs de l'`ahk2exe` mainline attendent :

1. **Aucune compilation AOT Rust directe** — chaque binaire compilé porte tout
   le runtime `ahk-cli` (serveur MCP, Window Spy, tous les dialectes, backends
   GUI/COM/FFI/son) même pour un utilitaire headless de cinq lignes.
2. **Aucune incorporation de `A_IsCompiled` / `FileInstall`** — `FileInstall`
   ne peut pas extraire des ressources embarquées du binaire compilé, et les
   exécutables compilés analysent encore les drapeaux CLI du runner au lieu de
   transmettre chaque argument à `A_Args` / `%1%..%n%`.
3. **Aucune directive de compilation `;@Ahk2Exe-*`** — les icônes
   (`SetMainIcon`), les informations de version (`SetVersion`, `SetDescription`,
   `SetCompanyName`, `SetCopyright`), les ressources personnalisées
   (`AddResource`), les options de manifeste (`UpdateManifest`), le changement
   de sous-système (`ConsoleApp`), et les blocs de compilation conditionnelle
   (`IgnoreBegin`/`IgnoreEnd`) sont ignorés.
4. **Aucune injection native de ressources PE Windows** — les icônes de
   l'Explorateur Windows, les propriétés de version, les manifestes UAC et
   `>AUTOHOTKEY SCRIPT<` vivent dans la section `.rsrc` du PE, pas dans une
   queue de fichier ajoutée.

---

## 2. Aperçu de l'architecture

`crates/ahk-exe` est séparé en un **frontend mainline partagé** et **deux
backends interchangeables** (Mode A et Mode B) :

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

### Choisir le mode

| Critère | Mode A (`--mode=aot`, Rust direct) | Mode B (`--mode=pack`, empaquetage pur Rust) |
|---|---|---|
| Chaîne de construction nécessaire | `rustc` + `cargo` (cible std et éditeur de liens) | Aucune (fonctionne partout où `ahk` tourne) |
| Latence de construction | Secondes (dépendances de l'espace de travail en cache) | Millisecondes (< 50 ms) |
| Taille du binaire | Minimale (seulement les fonctionnalités utilisées + LTO + strip) | Taille du stub de runner de base + charge utile |
| Latence de démarrage | La plus rapide (AST/IR précompilé facultatif, zéro initialisation inutile) | Rapide (lit la charge utile embarquée une fois) |
| Compilation croisée | N'importe quelle triple cible Rust installée | Empaquette un `.exe` PE Windows depuis Linux/macOS avec un stub de base Windows |
| Le meilleur pour | Binaires de distribution, petites CLI, versions durcies | Constructions locales instantanées, CI sans Rust, itération rapide |

La CLI prend `--mode=aot` par défaut quand il est demandé explicitement (ou
quand `ahk2exe` est construit avec l'intégration de la chaîne AOT) et retombe
proprement sur `--mode=pack` quand `--mode=pack` est passé ou qu'aucune chaîne
d'outils Rust n'est présente.

---

## 3. Frontend mainline (`crates/ahk-exe`)

### 3.1 Interface CLI (compatible avec l'`Ahk2Exe` mainline)

Les commutateurs traditionnels d'`Ahk2Exe` et les drapeaux modernes d'`ahk` sont
tous deux acceptés :

- `/in <script.ahk>` (ou positionnel `<script.ahk>`) — script d'entrée.
- `/out <target.exe>` (ou `-o <path>`) — chemin de l'exécutable de sortie.
- `/icon <app.ico>` (ou `--icon <path>`) — icône de l'exécutable principal.
- `/base <base.exe>` (ou `/bin <base.bin>`) — stub de base pour l'empaquetage
  du Mode B.
- `/compress 0|1|2` — compression de la charge utile (compression du bundle du
  Mode B / point d'accroche facultatif d'un empaqueteur externe ; `0` = aucune,
  `1` = deflate/zlib dans le bundle).
- `/silent [verbose]` — supprime les dialogues interactifs et imprime les
  diagnostics sur stderr.
- `--dialect=v2|v1|v2.1|ks` — remplace la détection automatique de `#Requires`.
- `--mode=aot|pack` — choisit la compilation AOT Rust directe ou l'empaquetage
  pur Rust.
- `--target=<triple>` — triple cible pour le Mode A (ou recherche du stub
  correspondant pour le Mode B).
- `--console` — force le sous-système console (équivalent à
  `;@Ahk2Exe-ConsoleApp`).

### 3.2 Prise en charge des directives `;@Ahk2Exe-*`

Le frontend scanne les commentaires avant l'empaquetage final, en honorant les
directives de compilation de l'AutoHotkey mainline :

| Directive | Sémantique mainline dans `crates/ahk-exe` |
|---|---|
| `;@Ahk2Exe-IgnoreBegin` / `;@Ahk2Exe-IgnoreEnd` | Retire les lignes enfermées lors de la compilation (présentes seulement dans les exécutions non compilées). |
| `;@Ahk2Exe-Keep` | Décommente la ou les lignes suivantes seulement dans la sortie compilée. |
| `;@Ahk2Exe-SetMainIcon [file.ico]` | Règle le `RT_GROUP_ICON` / `RT_ICON` principal (Windows) ou les métadonnées du bundle (Unix). |
| `;@Ahk2Exe-ConsoleApp` | Fait passer le sous-système Windows de `windows` à `console` (`#![windows_subsystem]` omis en Mode A ; le Mode B bascule `OptionalHeader.Subsystem` de `2` à `3`). |
| `;@Ahk2Exe-AddResource [*type] file [, name]` | Embarque une ressource supplémentaire dans `.rsrc` (Windows) et dans la table du bundle (multiplateforme). |
| `;@Ahk2Exe-SetName`, `SetDescription`, `SetVersion` / `SetFileVersion`, `SetProductVersion`, `SetCopyright`, `SetCompanyName`, `SetOrigFilename`, `SetInternalName`, `SetLegalTrademarks`, `SetProp` | Remplissent la ressource `VS_VERSIONINFO` (`RT_VERSION`) de Windows et les métadonnées compilées. |
| `;@Ahk2Exe-UpdateManifest [requireAdmin] [, name] [, version] [, uiAccess]` | Génère ou corrige `RT_MANIFEST` (DPI PerMonitorV2 + Common Controls v6 + niveau d'exécution UAC). |
| `;@Ahk2Exe-Bin` / `;@Ahk2Exe-Base` | Choisit le stub de base (Mode B) ou une indication d'architecture cible (Mode A). |
| `;@Ahk2Exe-Let Name = Value` / `;@Ahk2Exe-Obey` | Substitution de variable à la compilation (`%U_Name%`) pour les directives de version et de chemin. |
| `;@Ahk2Exe-PostExec cmd` | Commande post-construction facultative (opt-in / désactivée sous `--no-post-exec` pour les scripts non fiables). |

### 3.3 `#Include`, `Lib\` standard, et `FileInstall` statique

1. **Empaquetage des includes et des bibliothèques** : étend
   [`crates/ahk-cli/src/includes.rs`](../../../crates/ahk-cli/src/includes.rs)
   pour incorporer `#Include`, `#IncludeAgain`, et les fonctions auto-incluses
   des trois dossiers de bibliothèque de l'AutoHotkey mainline
   (`A_ScriptDir\Lib\`, `My Documents\AutoHotkey\Lib\`, et `A_AhkDir\Lib\`)
   dans l'ordre de priorité officiel, tout en préservant les cartes de lignes
   de `#Include` pour des numéros de ligne d'erreur exacts à l'exécution.
2. **Collecte statique de `FileInstall`** : parcourt l'AST analysé
   (`crates/ahk`) pour chaque appel `FileInstall(Source, Dest [, Overwrite])`
   (v2) ou commande `FileInstall, Source, Dest [, Overwrite]` (v1). Selon les
   règles de l'AutoHotkey mainline :
   - `Source` doit être une chaîne constante à la compilation (les variables
     dans `Source` sont diagnostiquées comme une erreur de compilation, comme
     le fait l'`Ahk2Exe` officiel).
   - Chaque chemin `Source` unique est résolu relativement au dossier du script
     qui le déclare, lu une fois à la compilation, et stocké sous sa clé
     canonique dans le bundle compilé.

---

## 4. Mode A : compilation AOT Rust directe

Le Mode A transforme un script AutoHotkey mainline en binaire Rust natif
directement — pas de copie de stub `.bin` et aucun sous-système inutilisé lié.

### 4.1 Élagage de l'arbre de fonctionnalités Cargo piloté par l'AST

Avant de générer le point d'entrée Rust, le frontend fait une passe statique
rapide sur le `Vec<Stmt>` analysé pour calculer un `CapabilitySet` :

| Drapeau de fonctionnalité dans `crates/ahk` / `crates/ahk-box` | Activé quand le script utilise… |
|---|---|
| `dialect-v1` / `dialect-v2` / `dialect-v21` / `dialect-ks` | Le dialecte détecté correspondant (par défaut : seul le dialecte cible est compilé dedans). |
| `gui` | `Gui`, `Menu`, `MsgBox`, `InputBox`, `FileSelect`, `DirSelect`, `ToolTip`, `TrayTip`, `Progress`, `SplashTextOn`. |
| `input` | `Send*`, `Click`, `Mouse*`, `HotKey`, `Hotstring`, `InputHook`, `GetKeyState`, les étiquettes de raccourci et de hotstring. |
| `windows` | `Win*`, `Control*`, `Monitor*`, `Pixel*`, `ImageSearch`. |
| `com` | `ComObject`, `ComObj*`, `ComValue`, `ComCall`. |
| `ffi` | `DllCall`, `CallbackCreate`, les appels de pointeur externe `NumGet`/`NumPut`. |
| `network` | `Download`. |
| `sound` | `SoundBeep`, `SoundPlay`, `SoundGet*`, `SoundSet*`. |
| `crypto-zip` | Les extensions de compression ou de hachage (désactivées pour les scripts mainline ordinaires). |

Si le script utilise une syntaxe d'appel dynamique (`%name%(...)` ou de la
réflexion sur les fonctions natives), l'analyseur active par prudence toute la
surface du dialecte mainline pour que le comportement à l'exécution ne casse
jamais.

### 4.2 Disposition de la crate Rust générée

Le Mode A écrit un dossier de construction déterministe sous le dossier de
cache de l'utilisateur (en réutilisant le cache d'artefacts incrémental de
Cargo entre les compilations, pour que les reconstructions du même ensemble de
fonctionnalités se lient en quelques secondes) :

```text
<cache>/ahk2exe/<hash>/
├── Cargo.toml            # path dep on workspace crates/ahk + crates/ahk-box with tree-shaken features
├── build.rs              # (Windows target) embeds compiled .res (RT_ICON, RT_VERSION, RT_MANIFEST)
└── src/
    ├── main.rs           # minimal entrypoint: constructs CompiledBundle, starts Desktop, runs Runtime
    └── bundle.rs         # static SCRIPT, DIALECT, FILE_INSTALLS (include_bytes!), RESOURCES (include_bytes!)
```

Propriétés clés du `main.rs` généré :

- **Contrôle du sous-système** : émet
  `#![cfg_attr(windows, windows_subsystem = "windows")]` sauf si
  `;@Ahk2Exe-ConsoleApp` ou `--console` est actif.
- **Zéro surcoût de la CLI du runner** : saute `--mcp`, `--spy`, `--surface`,
  `--compile` et `--check` ; chaque argument de la ligne de commande après
  `argv[0]` va directement dans `Runtime::with_args(...)` (`A_Args` /
  `%1%..%n%`).
- **Script pré-analysé ou embarqué en source** :
  - **Étape 1 (immédiate)** : embarque la source UTF-8 prétraitée du script via
    `include_str!` (ou des octets compressés via `include_bytes!`), analysée
    une fois par `ahk::parse_with` au démarrage.
  - **Étape 2 (AST sérialisé)** : sérialise le `Vec<Stmt>` analysé à la
    compilation en un blob binaire compact embarqué via `include_bytes!`,
    éliminant le coût de lexing et d'analyse au lancement et garantissant
    qu'aucun script en clair n'est nécessaire dans le binaire.
  - **Étape 3 (abaissement Rust typé facultatif)** : abaisse les fonctions
    pures sans effet de bord et les boucles numériques ou de chaînes serrées
    directement en `fn` Rust dans `src/lowered.rs`, en retombant sur
    `crates/ahk::Runtime` pour les fonctionnalités dynamiques (`%var%`, les
    fermetures avec évaluation à l'exécution, la répartition COM dynamique).
- **Profil de version** : `opt-level = "z"` (ou `"s"` / `3` via `--opt`),
  `lto = "thin"`, `codegen-units = 1`, `strip = true`, `panic = "abort"`.

### 4.3 Ressources Windows en Mode A sans dépendance au SDK MSVC

Lors d'une construction pour Windows (nativement sous Windows ou en compilation
croisée depuis Linux), `build.rs` n'exige **pas** `rc.exe` ni `windres` : il
utilise le compilateur de ressources pur Rust de `crates/ahk-exe` (construisant
directement des sections COFF `.res` / `.rsrc` standard pour `RT_ICON`,
`RT_GROUP_ICON`, `RT_VERSION`, `RT_MANIFEST` et `RT_RCDATA`) et passe l'objet
ou la ressource à `rustc` via `cargo:rustc-link-arg`.

---

## 5. Mode B : empaquetage pur Rust instantané et sémantique d'exécution

Le Mode B compile un script en millisecondes sans exiger `rustc` ni `cargo`.

### 5.1 Empaquetage `.rsrc` du PE Windows (pur Rust, multiplateforme)

Au lieu d'appeler `BeginUpdateResourceW` / `UpdateResourceW` de Win32 (qui ne
fonctionne que sur les hôtes Windows), `crates/ahk-exe` implémente un écrivain
de ressources PE32 / PE32+ pur Rust construit sur le même encodeur PE en
clean-room introduit dans
[`crates/ahk/src/h/pe_write.rs`](../../../crates/ahk/src/h/pe_write.rs) :

1. Analyse les en-têtes du `.exe` du runner de base et l'arbre `.rsrc` existant.
2. Fusionne ou remplace :
   - `RT_RCDATA` / `>AUTOHOTKEY SCRIPT<` (le script mainline empaqueté +
     l'en-tête du dialecte, selon le nom de ressource de l'AutoHotkey officiel),
   - les entrées `RT_RCDATA` / `FILEINSTALL/<key>` pour chaque ressource
     `FileInstall`,
   - `RT_ICON` + `RT_GROUP_ICON` depuis `;@Ahk2Exe-SetMainIcon` ou `/icon`,
   - `RT_VERSION` (`VS_VERSIONINFO`) depuis les directives `;@Ahk2Exe-Set*`,
   - `RT_MANIFEST` depuis `;@Ahk2Exe-UpdateManifest`,
   - toute entrée personnalisée `;@Ahk2Exe-AddResource`.
3. Réémet `.rsrc` aligné sur `FileAlignment` / `SectionAlignment`, met à jour
   `SizeOfImage`, `DataDirectory[IMAGE_DIRECTORY_ENTRY_RESOURCE]` et
   `OptionalHeader.Subsystem` (quand `;@Ahk2Exe-ConsoleApp` est réglé), et
   recalcule la somme de contrôle facultative du PE.

Comme cet écrivain est du pur Rust (cœur `no_std` + `alloc`), **un hôte Linux
ou macOS peut compiler un `.exe` Windows valide** directement depuis un stub de
runner Windows préconstruit, avec les icônes, les manifestes et les métadonnées
de version intacts.

### 5.2 Queue Bundle v2 pour ELF / Mach-O Unix

Pour les exécutables Linux, macOS et FreeBSD, le Mode B fait évoluer la queue
v1 actuelle de `compile.rs` en **Bundle v2** :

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

Lire les 16 derniers octets (`footer_size` + `footer_magic`) permet à un
binaire Unix compilé de localiser son bundle en `O(1)` recherches au lieu de
scanner tout l'exécutable octet par octet (tout en préservant la compatibilité
avec la queue v1 de `compile.rs`).

### 5.3 Sémantique d'exécution mainline compilée (`A_IsCompiled`)

Qu'il soit construit avec le Mode A ou le Mode B, un exécutable mainline
compilé satisfait le contrat de l'AutoHotkey officiel :

- **`A_IsCompiled`** : `1` quand il est compilé (`""` en v1 et `0` en v2 quand
  il ne l'est pas).
- **Variables d'identité du script** :
  - `A_ScriptFullPath` = `A_AhkPath` = chemin complet du binaire compilé en
    cours d'exécution.
  - `A_ScriptName` = nom de fichier du binaire compilé.
  - `A_ScriptDir` = dossier qui contient le binaire compilé.
- **`FileInstall(Source, Dest [, Overwrite])`** :
  - Quand `A_IsCompiled` est vrai, cherche `Source` dans la table
    `FILE_INSTALLS` du bundle compilé (normalisation de chemin insensible à la
    casse sur Windows, normalisation des barres obliques partout) et écrit ces
    octets dans `Dest`, en respectant les règles exactes d'`Overwrite` mesurées
    dans [`docs/file-family-v2.md`](../../file-family-v2.md).
  - Quand `A_IsCompiled` est faux, copie `Source` depuis le disque comme avant.
- **Arguments** : tous les arguments de la ligne de commande sont transmis à
  `A_Args` (v2) et à `%1%..%n%` / `%0%` (v1).
- **`Reload` / `Edit`** : `Reload` réexécute le binaire compilé avec ses
  arguments ; `Edit` refuse avec une erreur claire parce qu'un exécutable
  compilé n'a pas de fichier de script modifiable.

---

## 6. Infrastructure PE partagée et extensions AHK_H facultatives

Le constructeur PE en clean-room et les lanceurs de processus conçus pour
l'`ahk2exe` mainline sont volontairement gardés modulaires pour que le dialecte
AHK_H facultatif (`--dialect=h1` / `--dialect=h2`) puisse les réutiliser sans
compliquer les constructions mainline :

1. **Constructeur minimal de DLL de ressources PE32+ (`crates/ahk/src/h/pe_write.rs`)** :
   un encodeur `no_std`, seulement `alloc`, qui émet une DLL PE32+ valide de
   1024 octets contenant un en-tête DOS, une signature PE, un en-tête COFF
   (`IMAGE_FILE_DLL`), un en-tête optionnel PE32+ (`DataDirectory[2]` pointant
   vers `.rsrc`), un en-tête de section `.rsrc`, et un
   `IMAGE_RESOURCE_DIRECTORY` vide.
   - Alimente immédiatement `ResDllCreate(Path)` d'AHK_H.
   - Forme l'émetteur bas niveau d'en-têtes et de sections PE que l'écrivain
     `.rsrc` complet du Mode B étend pour `RT_ICON`, `RT_VERSION`,
     `RT_MANIFEST` et `>AUTOHOTKEY SCRIPT<` du mainline.
2. **Primitives de lancement de processus (`Processes::launch_with_stdin` et
   `Processes::run_binary`)** :
   - Alimentent `DynaRun` d'AHK_H (lancer un runner enfant avec un script sur
     l'entrée standard) et `BinRun` (exécuter une image binaire en mémoire).
   - Réutilisables aussi par le `;@Ahk2Exe-PostExec` du Mode A et par les flux
     de rechargement automatique compilés.
3. **Commutateurs d'empaquetage AHK_H facultatifs** (actifs seulement sous
   `--dialect=h1|h2`) :
   - L'incorporation des ressources `LIB\*.AHK`, le mode de ligne de commande
     `/Execute`, et la compression facultative protégée par mot de passe de la
     ressource du script. Les constructions mainline v1 et v2 n'émettent ni ne
     chargent jamais de bibliothèques de ressources AHK_H.

---

## 7. Feuille de route d'implémentation

| Phase | Livrable | Périmètre |
|---|---|---|
| **E0** | `docs/design/ahk2exe-design.md` + `crates/ahk/src/h/pe_write.rs` (émetteur de DLL `.rsrc` PE32+ `no_std` en clean-room) + `ResDllCreate`, `BinRun`, `DynaRun` | Fondation PE partagée + fermeture des lignes H7 encore en attente |
| **E1** | Frontend `crates/ahk-exe` : analyseur de directives `;@Ahk2Exe-*` mainline, bundleur `#Include`/`Lib\`, collecteur statique `FileInstall`, prise en charge d'exécution de `A_IsCompiled` | Mainline v2 / v1 |
| **E2** | Empaqueteur pur Rust du Mode B : écrivain PE `.rsrc` complet (`>AUTOHOTKEY SCRIPT<`, `RT_ICON`, `RT_VERSION`, `RT_MANIFEST`, drapeau `ConsoleApp`) + queue Bundle v2 Unix | Mainline v2 / v1 (chemin rapide sans chaîne d'outils) |
| **E3** | Compilateur AOT Rust direct du Mode A : analyseur de capacités de l'AST, élagage des fonctionnalités Cargo, point d'entrée Rust généré + incorporation `include_bytes!`, éditeur de liens `.res` intégré | Mainline v2 / v1 (AOT Rust natif) |
| **E4** | Incorporation de l'AST sérialisé + abaissement Rust facultatif des chemins chauds + matrice de CI inter-cibles (`windows-msvc`, `linux-gnu`, `apple-darwin`, `freebsd`) | Performance et distribution |
