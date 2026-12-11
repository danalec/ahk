# `ahk2exe` de la línea principal compilado directamente en Rust

| [English](../ahk2exe-design.md) | [Español](ahk2exe-design.md) | [Português (Brasil)](../pt-BR/ahk2exe-design.md) | [Français](../fr/ahk2exe-design.md) | [Italiano](../it/ahk2exe-design.md) | [Polski](../pl/ahk2exe-design.md) | [Türkçe](../tr/ahk2exe-design.md) | [Deutsch](../de/ahk2exe-design.md) | [Русский](../ru/ahk2exe-design.md) | [日本語](../ja/ahk2exe-design.md) | [中文（简体）](../zh/ahk2exe-design.md) | [繁體中文](../zh-Hant/ahk2exe-design.md) | [한국어](../ko/ahk2exe-design.md) |

Language: Español


Este documento especifica el diseño de un compilador y empaquetador `ahk2exe`
nativo en Rust (`crates/ahk-exe`, invocado mediante `ahk --compile` o un binario
`ahk2exe` independiente) para **AutoHotkey de la línea principal (v2.0.33 y
v1.1.37.02)**.

El objetivo principal es reemplazar el script heredado `Ahk2Exe.ahk` y la cadena
de stubs `.bin` externos por una sola cadena de herramientas Rust que compile
scripts de AutoHotkey de la línea principal directamente en ejecutables nativos
independientes en Windows, Linux, macOS y FreeBSD —con soporte tanto de la
**compilación AOT directa en Rust** (binarios nativos con poda de árbol
compilados con `rustc`/`cargo`) como del **empaquetado puro en Rust instantáneo**
(binarios de un solo archivo sin cadena de herramientas)—.

> **Nota de alcance.** Todo lo de las secciones 1 a 5 apunta a **AutoHotkey de la
> línea principal v2.0.33 y v1.1.37.02** (`--dialect=v2` y `--dialect=v1`, más
> `v2.1` y `ks`). Las extensiones opcionales de empaquetado de AHK_H
> (`ResDllCreate`, `BinRun`, `DynaRun`, la inclusión de `LIB\*.AHK`) se cubren
> brevemente en [§6](#6-infraestructura-pe-compartida-y-extensiones-ahk_h-opcionales)
> para que reutilicen las mismas primitivas de PE y de proceso sin filtrarse en
> los dialectos de la línea principal.

---

## 1: Estado actual y motivación

El árbol ya incluye un empaquetador mínimo en
[`crates/ahk-cli/src/compile.rs`](../../../crates/ahk-cli/src/compile.rs):
`ahk --compile script.ahk` resuelve las directivas `#Include`, copia el
ejecutable `ahk` en ejecución, y añade un remate (`\n;ahk-compiled-script-v1\n`
+ nombre + fuente). Al arrancar, `ahk` se escanea a sí mismo en busca del remate
y ejecuta el script incrustado.

Ese prototipo demuestra la entrega independiente, pero le falta lo que los
usuarios del `ahk2exe` de la línea principal esperan:

1. **Sin compilación AOT directa en Rust**: cada binario compilado lleva todo el
   runtime de `ahk-cli` (servidor MCP, Window Spy, todos los dialectos, backends
   de GUI/COM/FFI/sonido) incluso para una utilidad headless de cinco líneas.
2. **Sin incrustación de `A_IsCompiled` / `FileInstall`**: `FileInstall` no puede
   extraer los activos empaquetados del binario compilado, y los ejecutables
   compilados todavía analizan los flags de línea de comandos del runner en lugar
   de reenviar cada argumento a `A_Args` / `%1%..%n%`.
3. **Sin directivas de compilador `;@Ahk2Exe-*`**: los iconos (`SetMainIcon`), la
   información de versión (`SetVersion`, `SetDescription`, `SetCompanyName`,
   `SetCopyright`), los recursos personalizados (`AddResource`), las opciones del
   manifiesto (`UpdateManifest`), el cambio de subsistema (`ConsoleApp`) y los
   bloques de compilación condicional (`IgnoreBegin`/`IgnoreEnd`) se ignoran.
4. **Sin inyección nativa de recursos PE de Windows**: los iconos del Explorador
   de Windows, las propiedades de versión, los manifiestos UAC y
   `>AUTOHOTKEY SCRIPT<` viven en la sección `.rsrc` del PE, no en una cola de
   archivo añadida.

---

## 2: Visión general de la arquitectura

`crates/ahk-exe` se divide en un **frontend compartido de la línea principal** y
**dos backends intercambiables** (modo A y modo B):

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

### Elegir el modo

| Criterio | Modo A (`--mode=aot`, Rust directo) | Modo B (`--mode=pack`, empaquetado puro en Rust) |
|---|---|---|
| Cadena de compilación necesaria | `rustc` + `cargo` (std/enlazador del objetivo) | Ninguna (funciona donde funcione `ahk`) |
| Latencia de compilación | Segundos (dependencias del workspace en caché) | Milisegundos (< 50 ms) |
| Tamaño del binario | Mínimo (solo las características usadas + LTO + strip) | Tamaño del stub del runner base + la carga útil |
| Latencia de arranque | La más rápida (AST/IR precompilado opcional, cero inicialización no usada) | Rápida (lee la carga útil incrustada una vez) |
| Compilación cruzada | Cualquier triple de objetivo de Rust instalado | Empaqueta un `.exe` PE de Windows desde Linux/macOS dado un stub base de Windows |
| Mejor para | Binarios de distribución, CLI pequeñas, versiones endurecidas | Compilaciones locales instantáneas, CI sin Rust, iteración rápida |

La CLI usa `--mode=aot` por defecto cuando se pide explícitamente (o cuando
`ahk2exe` se compila con la integración de la cadena de herramientas AOT) y cae
limpiamente a `--mode=pack` cuando se pasa `--mode=pack` o no hay ninguna cadena
de herramientas Rust presente.

---

## 3: Frontend de la línea principal (`crates/ahk-exe`)

### 3.1 Interfaz de línea de comandos (compatible con el `Ahk2Exe` de la línea principal)

Se aceptan tanto los interruptores tradicionales de `Ahk2Exe` como los flags
modernos de `ahk`:

- `/in <script.ahk>` (o `<script.ahk>` posicional) — script de entrada.
- `/out <target.exe>` (o `-o <path>`) — ruta del ejecutable de salida.
- `/icon <app.ico>` (o `--icon <path>`) — icono del ejecutable principal.
- `/base <base.exe>` (o `/bin <base.bin>`) — stub base para el empaquetado del
  modo B.
- `/compress 0|1|2` — compresión de la carga útil (compresión del bundle del modo
  B / hook opcional de un empaquetador externo; `0` = ninguna, `1` =
  deflate/zlib dentro del bundle).
- `/silent [verbose]` — suprime los diálogos interactivos e imprime diagnósticos
  en stderr.
- `--dialect=v2|v1|v2.1|ks` — anula la detección automática de `#Requires`.
- `--mode=aot|pack` — elige la compilación AOT directa en Rust frente al
  empaquetado puro en Rust.
- `--target=<triple>` — triple de objetivo para el modo A (o la búsqueda del stub
  correspondiente para el modo B).
- `--console` — fuerza el subsistema de consola (equivalente a
  `;@Ahk2Exe-ConsoleApp`).

### 3.2 Soporte de las directivas `;@Ahk2Exe-*`

El frontend escanea los comentarios antes del empaquetado final, respetando las
directivas del compilador de AutoHotkey de la línea principal:

| Directiva | Semántica de la línea principal en `crates/ahk-exe` |
|---|---|
| `;@Ahk2Exe-IgnoreBegin` / `;@Ahk2Exe-IgnoreEnd` | Elimina las líneas encerradas al compilar (presentes solo en las ejecuciones sin compilar). |
| `;@Ahk2Exe-Keep` | Descomenta la o las líneas siguientes solo en la salida compilada. |
| `;@Ahk2Exe-SetMainIcon [file.ico]` | Fija el `RT_GROUP_ICON` / `RT_ICON` principal (Windows) o los metadatos del bundle (Unix). |
| `;@Ahk2Exe-ConsoleApp` | Cambia el subsistema de Windows de `windows` a `console` (en el modo A se omite `#![windows_subsystem]`; el modo B cambia `OptionalHeader.Subsystem` de `2` a `3`). |
| `;@Ahk2Exe-AddResource [*type] file [, name]` | Incrusta un recurso adicional en el `.rsrc` (Windows) y en la tabla del bundle (multiplataforma). |
| `;@Ahk2Exe-SetName`, `SetDescription`, `SetVersion` / `SetFileVersion`, `SetProductVersion`, `SetCopyright`, `SetCompanyName`, `SetOrigFilename`, `SetInternalName`, `SetLegalTrademarks`, `SetProp` | Rellenan el recurso `VS_VERSIONINFO` (`RT_VERSION`) de Windows y los metadatos compilados. |
| `;@Ahk2Exe-UpdateManifest [requireAdmin] [, name] [, version] [, uiAccess]` | Genera o parchea el `RT_MANIFEST` (DPI PerMonitorV2 + Common Controls v6 + nivel de ejecución UAC). |
| `;@Ahk2Exe-Bin` / `;@Ahk2Exe-Base` | Selecciona el stub base (modo B) o la pista de arquitectura del objetivo (modo A). |
| `;@Ahk2Exe-Let Name = Value` / `;@Ahk2Exe-Obey` | Sustitución de variables en tiempo de compilación (`%U_Name%`) para las directivas de versión y de ruta. |
| `;@Ahk2Exe-PostExec cmd` | Comando posterior a la compilación, opcional (opt-in / deshabilitado bajo `--no-post-exec` para scripts no confiables). |

### 3.3 `#Include`, `Lib\` estándar y `FileInstall` estático

1. **Empaquetado de inclusiones y bibliotecas**: extiende
   [`crates/ahk-cli/src/includes.rs`](../../../crates/ahk-cli/src/includes.rs)
   para incorporar en línea `#Include`, `#IncludeAgain` y las funciones
   autoincluidas de las tres carpetas de bibliotecas de AutoHotkey de la línea
   principal (`A_ScriptDir\Lib\`, `My Documents\AutoHotkey\Lib\` y
   `A_AhkDir\Lib\`) en el orden de precedencia oficial, conservando los mapas de
   líneas de `#Include` para que los números de línea de los errores en tiempo de
   ejecución sean exactos.
2. **Recolección estática de `FileInstall`**: recorre el AST analizado
   (`crates/ahk`) en busca de cada llamada `FileInstall(Source, Dest [,
   Overwrite])` (v2) o comando `FileInstall, Source, Dest [, Overwrite]` (v1).
   Con las reglas de AutoHotkey de la línea principal:
   - `Source` debe ser una cadena constante en tiempo de compilación (las
     variables en `Source` se diagnostican como error de compilación, igual que
     el `Ahk2Exe` oficial).
   - Cada ruta `Source` única se resuelve en relación con el directorio del
     script que la declara, se lee una vez en tiempo de compilación y se guarda
     bajo su clave canónica en el bundle compilado.

---

## 4: Modo A: compilación AOT directa en Rust

El modo A convierte un script de AutoHotkey de la línea principal en un binario
Rust nativo directamente: sin copiar stubs `.bin` y sin subsistemas no usados
enlazados.

### 4.1 Poda del árbol de características de Cargo impulsada por el AST

Antes de generar el punto de entrada de Rust, el frontend ejecuta una pasada
estática rápida sobre el `Vec<Stmt>` analizado para calcular un `CapabilitySet`:

| Flag de característica en `crates/ahk` / `crates/ahk-box` | Se activa cuando el script usa… |
|---|---|
| `dialect-v1` / `dialect-v2` / `dialect-v21` / `dialect-ks` | El dialecto detectado correspondiente (por defecto: solo el dialecto objetivo único se compila dentro). |
| `gui` | `Gui`, `Menu`, `MsgBox`, `InputBox`, `FileSelect`, `DirSelect`, `ToolTip`, `TrayTip`, `Progress`, `SplashTextOn`. |
| `input` | `Send*`, `Click`, `Mouse*`, `HotKey`, `Hotstring`, `InputHook`, `GetKeyState`, etiquetas de hotkey y de hotstring. |
| `windows` | `Win*`, `Control*`, `Monitor*`, `Pixel*`, `ImageSearch`. |
| `com` | `ComObject`, `ComObj*`, `ComValue`, `ComCall`. |
| `ffi` | `DllCall`, `CallbackCreate`, `NumGet`/`NumPut` en llamadas a punteros externos. |
| `network` | `Download`. |
| `sound` | `SoundBeep`, `SoundPlay`, `SoundGet*`, `SoundSet*`. |
| `crypto-zip` | Extensiones de compresión o de hash (deshabilitadas para los scripts normales de la línea principal). |

Si el script usa sintaxis de llamada dinámica (`%name%(...)` o reflexión sobre
las funciones integradas), el analizador habilita de forma conservadora toda la
superficie del dialecto de la línea principal, para que el comportamiento en
tiempo de ejecución nunca se rompa.

### 4.2 Diseño del crate Rust generado

El modo A escribe un directorio de compilación determinista bajo la carpeta de
caché del usuario (reutilizando la caché de artefactos incrementales de Cargo
entre compilaciones, para que las reconstrucciones del mismo conjunto de
características enlacen en unos segundos):

```text
<cache>/ahk2exe/<hash>/
├── Cargo.toml            # path dep on workspace crates/ahk + crates/ahk-box with tree-shaken features
├── build.rs              # (Windows target) embeds compiled .res (RT_ICON, RT_VERSION, RT_MANIFEST)
└── src/
    ├── main.rs           # minimal entrypoint: constructs CompiledBundle, starts Desktop, runs Runtime
    └── bundle.rs         # static SCRIPT, DIALECT, FILE_INSTALLS (include_bytes!), RESOURCES (include_bytes!)
```

Propiedades clave del `main.rs` generado:

- **Control del subsistema**: emite `#![cfg_attr(windows, windows_subsystem =
  "windows")]` a menos que `;@Ahk2Exe-ConsoleApp` o `--console` estén activos.
- **Cero sobrecarga de la CLI del runner**: omite `--mcp`, `--spy`, `--surface`,
  `--compile` y `--check`; cada argumento de la línea de comandos del sistema
  después de `argv[0]` va directo a `Runtime::with_args(...)` (`A_Args` /
  `%1%..%n%`).
- **Script preanalizado o incrustado como fuente**:
  - **Etapa 1 (inmediata)**: incrusta la fuente del script UTF-8 preprocesada con
    `include_str!` (o los bytes comprimidos con `include_bytes!`), analizada una
    vez por `ahk::parse_with` al arrancar.
  - **Etapa 2 (AST serializado)**: serializa el `Vec<Stmt>` analizado en tiempo
    de compilación en un blob binario compacto incrustado con `include_bytes!`,
    eliminando el coste de lexing y análisis en el arranque y asegurando que no
    se necesita ningún script en texto plano en el binario.
  - **Etapa 3 (bajada opcional a Rust tipado)**: baja las funciones puras sin
    efectos secundarios y los bucles numéricos y de cadena apretados directamente
    a `fn` de Rust en `src/lowered.rs`, cayendo a `crates/ahk::Runtime` para las
    características dinámicas (`%var%`, cierres con eval en tiempo de ejecución,
    despacho COM dinámico).
- **Perfil de release**: `opt-level = "z"` (o `"s"` / `3` con `--opt`),
  `lto = "thin"`, `codegen-units = 1`, `strip = true`, `panic = "abort"`.

### 4.3 Recursos de Windows en el modo A sin dependencia del SDK de MSVC

Al compilar para Windows (de forma nativa en Windows o en compilación cruzada
desde Linux), `build.rs` **no** necesita `rc.exe` ni `windres`: usa el compilador
de recursos puro en Rust de `crates/ahk-exe` (construyendo secciones COFF `.res` /
`.rsrc` estándar directamente para `RT_ICON`, `RT_GROUP_ICON`, `RT_VERSION`,
`RT_MANIFEST` y `RT_RCDATA`) y pasa el objeto o el recurso a `rustc` mediante
`cargo:rustc-link-arg`.

---

## 5: Modo B: empaquetado puro en Rust instantáneo y semántica del runtime

El modo B compila un script en milisegundos sin necesitar `rustc` ni `cargo`.

### 5.1 Empaquetado del `.rsrc` PE de Windows (puro en Rust, multiplataforma)

En lugar de llamar a `BeginUpdateResourceW` / `UpdateResourceW` de Win32 (que
solo funciona en hosts Windows), `crates/ahk-exe` implementa un escritor de
recursos PE32 / PE32+ puro en Rust construido sobre el mismo codificador PE de
sala limpia presentado en
[`crates/ahk/src/h/pe_write.rs`](../../../crates/ahk/src/h/pe_write.rs):

1. Analiza las cabeceras del `.exe` del runner base y el árbol `.rsrc` existente.
2. Fusiona o reemplaza:
   - `RT_RCDATA` / `>AUTOHOTKEY SCRIPT<` (el script de la línea principal
     empaquetado + la cabecera de dialecto, igual que el nombre del recurso del
     AutoHotkey oficial),
   - entradas `RT_RCDATA` / `FILEINSTALL/<key>` para cada activo de `FileInstall`,
   - `RT_ICON` + `RT_GROUP_ICON` de `;@Ahk2Exe-SetMainIcon` o `/icon`,
   - `RT_VERSION` (`VS_VERSIONINFO`) de las directivas `;@Ahk2Exe-Set*`,
   - `RT_MANIFEST` de `;@Ahk2Exe-UpdateManifest`,
   - cualquier entrada personalizada de `;@Ahk2Exe-AddResource`.
3. Reemite el `.rsrc` alineado a `FileAlignment` / `SectionAlignment`, actualiza
   `SizeOfImage`, `DataDirectory[IMAGE_DIRECTORY_ENTRY_RESOURCE]` y
   `OptionalHeader.Subsystem` (cuando `;@Ahk2Exe-ConsoleApp` está fijado), y
   recalcula la suma de comprobación opcional del PE.

Como este escritor es puro en Rust (núcleo `no_std` + `alloc`), **un host Linux o
macOS puede compilar un `.exe` de Windows válido** directamente desde un stub de
runner de Windows precompilado, con iconos, manifiestos y metadatos de versión
intactos.

### 5.2 Remate Bundle v2 de ELF / Mach-O de Unix

Para los ejecutables de Linux, macOS y FreeBSD, el modo B hace evolucionar el
remate v1 actual de `compile.rs` a **Bundle v2**:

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

Leer los últimos 16 bytes (`footer_size` + `footer_magic`) permite a un binario
Unix compilado localizar su bundle en búsquedas `O(1)` en lugar de escanear todo
el ejecutable byte a byte (conservando la compatibilidad hacia atrás con el
remate v1 de `compile.rs`).

### 5.3 Semántica del runtime compilado de la línea principal (`A_IsCompiled`)

Tanto si se compila con el modo A como con el modo B, un ejecutable de la línea
principal compilado cumple el contrato del AutoHotkey oficial:

- **`A_IsCompiled`**: `1` cuando está compilado (`""` en v1 y `0` en v2 cuando no
  lo está).
- **Variables de identidad del script**:
  - `A_ScriptFullPath` = `A_AhkPath` = ruta completa del binario compilado en
    ejecución.
  - `A_ScriptName` = nombre de archivo del binario compilado.
  - `A_ScriptDir` = directorio que contiene el binario compilado.
- **`FileInstall(Source, Dest [, Overwrite])`**:
  - Cuando `A_IsCompiled` es verdadero, busca `Source` en la tabla
    `FILE_INSTALLS` del bundle compilado (normalización de rutas sin distinción
    de mayúsculas en Windows, normalización de barras en todas partes) y escribe
    esos bytes en `Dest`, respetando las reglas exactas de `Overwrite` medidas en
    [`docs/file-family-v2.md`](../../file-family-v2.md).
  - Cuando `A_IsCompiled` es falso, copia `Source` del disco como antes.
- **Argumentos**: todos los argumentos de la línea de comandos del sistema se
  reenvían a `A_Args` (v2) y a `%1%..%n%` / `%0%` (v1).
- **`Reload` / `Edit`**: `Reload` vuelve a ejecutar el binario compilado con sus
  argumentos; `Edit` rechaza con un error claro porque un ejecutable compilado no
  tiene un archivo de script editable.

---

## 6: Infraestructura PE compartida y extensiones AHK_H opcionales

El constructor PE de sala limpia y los lanzadores de procesos diseñados para el
`ahk2exe` de la línea principal se mantienen modulares a propósito, para que el
dialecto opcional AHK_H (`--dialect=h1` / `--dialect=h2`) pueda reutilizarlos sin
complicar las compilaciones de la línea principal:

1. **Constructor mínimo de DLL solo de recursos PE32+
   (`crates/ahk/src/h/pe_write.rs`)**: un codificador `no_std`, solo con `alloc`,
   que emite una DLL PE32+ válida de 1024 bytes con cabecera DOS, firma PE,
   cabecera COFF (`IMAGE_FILE_DLL`), cabecera opcional PE32+ (`DataDirectory[2]`
   apuntando a `.rsrc`), una cabecera de sección `.rsrc`, y un
   `IMAGE_RESOURCE_DIRECTORY` vacío.
   - Alimenta el `ResDllCreate(Path)` de AHK_H de inmediato.
   - Forma el emisor de bajo nivel de cabeceras y secciones PE que el escritor
     completo de `.rsrc` del modo B extiende para `RT_ICON`, `RT_VERSION`,
     `RT_MANIFEST` y `>AUTOHOTKEY SCRIPT<` de la línea principal.
2. **Primitivas de lanzamiento de procesos (`Processes::launch_with_stdin` y
   `Processes::run_binary`)**:
   - Alimentan el `DynaRun` de AHK_H (lanzar un runner hijo con un script por
     stdin) y el `BinRun` (ejecutar una imagen binaria en memoria).
   - También son reutilizables por el `;@Ahk2Exe-PostExec` del modo A y por los
     flujos de autorrecarga de los compilados.
3. **Interruptores opcionales de empaquetado de AHK_H** (solo activos bajo
   `--dialect=h1|h2`):
   - La inclusión de recursos `LIB\*.AHK`, el modo de línea de comandos
     `/Execute`, y la compresión opcional protegida por contraseña del recurso
     del script. Las compilaciones de la línea principal v1 y v2 nunca emiten ni
     cargan bibliotecas de recursos de AHK_H.

---

## 7: Hoja de ruta de la implementación

| Fase | Entregable | Alcance |
|---|---|---|
| **E0** | `docs/design/ahk2exe-design.md` + `crates/ahk/src/h/pe_write.rs` (emisor de DLL `.rsrc` PE32+ `no_std` de sala limpia) + `ResDllCreate`, `BinRun`, `DynaRun` | Cimiento PE compartido + cierra las filas pendientes que quedaban de H7 |
| **E1** | frontend de `crates/ahk-exe`: analizador de directivas `;@Ahk2Exe-*` de la línea principal, empaquetador de `#Include`/`Lib\`, recolector estático de `FileInstall`, soporte del runtime de `A_IsCompiled` | Línea principal v2 / v1 |
| **E2** | empaquetador puro en Rust del modo B: escritor completo del `.rsrc` PE (`>AUTOHOTKEY SCRIPT<`, `RT_ICON`, `RT_VERSION`, `RT_MANIFEST`, flag `ConsoleApp`) + remate Bundle v2 de Unix | Línea principal v2 / v1 (camino rápido sin cadena de herramientas) |
| **E3** | compilador AOT directo en Rust del modo A: analizador de capacidades del AST, poda del árbol de características de Cargo, punto de entrada Rust generado + incrustación con `include_bytes!`, enlazador `.res` incorporado | Línea principal v2 / v1 (AOT nativo en Rust) |
| **E4** | incrustación del AST serializado + bajada opcional a Rust de los caminos calientes + matriz de CI de objetivos cruzados (`windows-msvc`, `linux-gnu`, `apple-darwin`, `freebsd`) | Rendimiento y distribución |
