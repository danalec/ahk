# Mainline `ahk2exe`, компилируемый напрямую на Rust

| [English](../ahk2exe-design.md) | [Español](../es/ahk2exe-design.md) | [Português (Brasil)](../pt-BR/ahk2exe-design.md) | [Français](../fr/ahk2exe-design.md) | [Italiano](../it/ahk2exe-design.md) | [Polski](../pl/ahk2exe-design.md) | [Türkçe](../tr/ahk2exe-design.md) | [Deutsch](../de/ahk2exe-design.md) | [Русский](ahk2exe-design.md) | [日本語](../ja/ahk2exe-design.md) | [中文（简体）](../zh/ahk2exe-design.md) | [繁體中文](../zh-Hant/ahk2exe-design.md) | [한국어](../ko/ahk2exe-design.md) |

Language: Русский


Этот документ описывает проектирование нативного для Rust компилятора и
упаковщика `ahk2exe` (`crates/ahk-exe`, вызываемого через `ahk --compile` или
отдельным двоичным файлом `ahk2exe`) для **mainline AutoHotkey (v2.0.33 и
v1.1.37.02)**.

Главная цель — заменить устаревший скрипт `Ahk2Exe.ahk` и конвейер с внешними
заглушками `.bin` единым инструментарием Rust, который компилирует скрипты
mainline AutoHotkey напрямую в самостоятельные нативные исполняемые файлы для
Windows, Linux, macOS и FreeBSD — поддерживая как **прямую AOT-компиляцию на
Rust** (нативные двоичные файлы с отсечёнными неиспользуемыми возможностями,
собранные через `rustc`/`cargo`), так и **мгновенную упаковку на чистом Rust**
(однофайловые двоичные файлы без инструментария).

> **Замечание об области.** Всё в разделах с 1 по 5 касается **mainline
> AutoHotkey v2.0.33 и v1.1.37.02** (`--dialect=v2` и `--dialect=v1`, а также
> `v2.1` и `ks`). Необязательные расширения упаковки AHK_H (`ResDllCreate`,
> `BinRun`, `DynaRun`, встраивание `LIB\*.AHK`) кратко рассмотрены в
> [§6](#6-общая-инфраструктура-pe-и-необязательные-расширения-ahk_h), чтобы они
> использовали те же примитивы PE и процессов, не протекая в диалекты mainline.

---

## 1. Текущее состояние и мотивация

В дереве уже есть минимальный упаковщик в
[`crates/ahk-cli/src/compile.rs`](../../../crates/ahk-cli/src/compile.rs):
`ahk --compile script.ahk` разрешает директивы `#Include`, копирует работающий
исполняемый файл `ahk` и дописывает хвост (`\n;ahk-compiled-script-v1\n` + имя +
исходный код). При запуске `ahk` сканирует себя в поисках этого хвоста и выполняет
встроенный скрипт.

Этот прототип доказывает самостоятельную поставку, но ему не хватает того, что
ожидают пользователи mainline `ahk2exe`:

1. **Нет прямой AOT-компиляции на Rust** — каждый скомпилированный двоичный файл
   несёт всю среду выполнения `ahk-cli` (сервер MCP, Window Spy, все диалекты,
   бэкенды GUI/COM/FFI/звука) даже ради утилиты из пяти строк без окон.
2. **Нет встраивания `A_IsCompiled` / `FileInstall`** — `FileInstall` не может
   извлечь упакованные ресурсы из скомпилированного двоичного файла, а
   скомпилированные исполняемые файлы всё ещё разбирают флаги командной строки
   раннера вместо передачи каждого аргумента в `A_Args` / `%1%..%n%`.
3. **Нет директив компилятора `;@Ahk2Exe-*`** — значки (`SetMainIcon`), сведения о
   версии (`SetVersion`, `SetDescription`, `SetCompanyName`, `SetCopyright`),
   пользовательские ресурсы (`AddResource`), параметры манифеста
   (`UpdateManifest`), переключение подсистемы (`ConsoleApp`) и блоки условной
   компиляции (`IgnoreBegin`/`IgnoreEnd`) игнорируются.
4. **Нет внедрения ресурсов PE Windows** — значки в Проводнике Windows, свойства
   версии, манифесты UAC и `>AUTOHOTKEY SCRIPT<` живут в секции PE `.rsrc`, а не в
   дописанном хвосте файла.

---

## 2. Обзор архитектуры

`crates/ahk-exe` разделён на **общий фронтенд mainline** и **два
взаимозаменяемых бэкенда** (режим A и режим B):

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

### Выбор режима

| Критерий | Режим A (`--mode=aot`, прямой Rust) | Режим B (`--mode=pack`, упаковка на чистом Rust) |
|---|---|---|
| Нужный инструментарий сборки | `rustc` + `cargo` (stdlib/линкер цели) | Ничего (работает везде, где работает `ahk`) |
| Задержка сборки | Секунды (кэшированные зависимости рабочей области) | Миллисекунды (< 50 мс) |
| Размер двоичного файла | Минимальный (только используемые возможности + LTO + strip) | Размер базовой заглушки раннера + полезная нагрузка |
| Задержка запуска | Наименьшая (необязательные предкомпилированные AST/IR, ноль неиспользуемой инициализации) | Быстрая (читает встроенную полезную нагрузку один раз) |
| Кросс-компиляция | Любая установленная тройка цели Rust | Кросс-упаковка PE `.exe` для Windows из Linux/macOS при наличии базовой заглушки Windows |
| Лучше всего для | Двоичных файлов для распространения, небольших CLI, укреплённых релизов | Мгновенных локальных сборок, CI без Rust, быстрых итераций |

CLI по умолчанию использует `--mode=aot`, когда это запрошено явно (или когда
`ahk2exe` собран с интеграцией инструментария AOT), и чисто откатывается к
`--mode=pack`, когда передан `--mode=pack` или когда инструментария Rust нет.

---

## 3. Фронтенд mainline (`crates/ahk-exe`)

### 3.1 Интерфейс командной строки (совместим с mainline `Ahk2Exe`)

Принимаются как традиционные ключи `Ahk2Exe`, так и современные флаги `ahk`:

- `/in <script.ahk>` (или позиционный `<script.ahk>`) — входной скрипт.
- `/out <target.exe>` (или `-o <path>`) — путь выходного исполняемого файла.
- `/icon <app.ico>` (или `--icon <path>`) — значок главного исполняемого файла.
- `/base <base.exe>` (или `/bin <base.bin>`) — базовая заглушка для упаковки
  режима B.
- `/compress 0|1|2` — сжатие полезной нагрузки (сжатие пакета режима B /
  необязательный хук внешнего упаковщика; `0` = нет, `1` = deflate/zlib внутри
  пакета).
- `/silent [verbose]` — подавить интерактивные диалоги и печатать диагностику в
  stderr.
- `--dialect=v2|v1|v2.1|ks` — переопределить автоопределение `#Requires`.
- `--mode=aot|pack` — выбрать прямую AOT-компиляцию на Rust или упаковку на
  чистом Rust.
- `--target=<triple>` — тройка цели для режима A (или поиск подходящей заглушки
  для режима B).
- `--console` — принудительно включить консольную подсистему (эквивалент
  `;@Ahk2Exe-ConsoleApp`).

### 3.2 Поддержка директив `;@Ahk2Exe-*`

Фронтенд сканирует комментарии перед окончательной упаковкой, соблюдая директивы
компилятора mainline AutoHotkey:

| Директива | Семантика mainline в `crates/ahk-exe` |
|---|---|
| `;@Ahk2Exe-IgnoreBegin` / `;@Ahk2Exe-IgnoreEnd` | Удалять заключённые строки при компиляции (присутствуют только в нескомпилированных запусках). |
| `;@Ahk2Exe-Keep` | Раскомментировать следующие строки только в скомпилированном выводе. |
| `;@Ahk2Exe-SetMainIcon [file.ico]` | Задать основной `RT_GROUP_ICON` / `RT_ICON` (Windows) или метаданные пакета (Unix). |
| `;@Ahk2Exe-ConsoleApp` | Переключить подсистему Windows с `windows` на `console` (в режиме A `#![windows_subsystem]` опускается; в режиме B `OptionalHeader.Subsystem` переключается с `2` на `3`). |
| `;@Ahk2Exe-AddResource [*type] file [, name]` | Встроить дополнительный ресурс в `.rsrc` (Windows) и в таблицу пакета (кросс-платформенно). |
| `;@Ahk2Exe-SetName`, `SetDescription`, `SetVersion` / `SetFileVersion`, `SetProductVersion`, `SetCopyright`, `SetCompanyName`, `SetOrigFilename`, `SetInternalName`, `SetLegalTrademarks`, `SetProp` | Заполнить ресурс `VS_VERSIONINFO` (`RT_VERSION`) Windows и метаданные скомпилированного файла. |
| `;@Ahk2Exe-UpdateManifest [requireAdmin] [, name] [, version] [, uiAccess]` | Сгенерировать или исправить `RT_MANIFEST` (DPI PerMonitorV2 + Common Controls v6 + уровень выполнения UAC). |
| `;@Ahk2Exe-Bin` / `;@Ahk2Exe-Base` | Выбрать базовую заглушку (режим B) или подсказку целевой архитектуры (режим A). |
| `;@Ahk2Exe-Let Name = Value` / `;@Ahk2Exe-Obey` | Подстановка переменных во время компиляции (`%U_Name%`) для директив версии и пути. |
| `;@Ahk2Exe-PostExec cmd` | Необязательная команда после сборки (включается по желанию / отключается при `--no-post-exec` для недоверенных скриптов). |

### 3.3 `#Include`, стандартный `Lib\` и статический `FileInstall`

1. **Упаковка include и библиотек**: расширяет
   [`crates/ahk-cli/src/includes.rs`](../../../crates/ahk-cli/src/includes.rs),
   чтобы встраивать `#Include`, `#IncludeAgain` и автоматически включаемые
   функции из трёх папок библиотек mainline AutoHotkey (`A_ScriptDir\Lib\`,
   `My Documents\AutoHotkey\Lib\` и `A_AhkDir\Lib\`) в официальном порядке
   приоритета, сохраняя карты строк `#Include` для точных номеров строк в ошибках
   времени выполнения.
2. **Статический сбор `FileInstall`**: обходит разобранное AST (`crates/ahk`) в
   поисках каждого вызова `FileInstall(Source, Dest [, Overwrite])` (v2) или
   команды `FileInstall, Source, Dest [, Overwrite]` (v1). По правилам mainline
   AutoHotkey:
   - `Source` должен быть строковой константой времени компиляции (переменные в
     `Source` диагностируются как ошибка времени компиляции, как в официальном
     `Ahk2Exe`).
   - Каждый уникальный путь `Source` разрешается относительно каталога
     объявляющего скрипта, читается один раз во время компиляции и сохраняется
     под своим каноническим ключом в скомпилированном пакете.

---

## 4. Режим A: прямая AOT-компиляция на Rust

Режим A превращает скрипт mainline AutoHotkey напрямую в нативный двоичный файл
Rust — без копирования заглушки `.bin` и без линковки неиспользуемых подсистем.

### 4.1 Отсечение возможностей Cargo по дереву AST

Перед генерацией точки входа Rust фронтенд выполняет быстрый статический проход
по разобранному `Vec<Stmt>`, чтобы вычислить `CapabilitySet`:

| Флаг возможности в `crates/ahk` / `crates/ahk-box` | Включается, когда скрипт использует… |
|---|---|
| `dialect-v1` / `dialect-v2` / `dialect-v21` / `dialect-ks` | Соответствующий определённый диалект (по умолчанию компилируется только единственный целевой диалект). |
| `gui` | `Gui`, `Menu`, `MsgBox`, `InputBox`, `FileSelect`, `DirSelect`, `ToolTip`, `TrayTip`, `Progress`, `SplashTextOn`. |
| `input` | `Send*`, `Click`, `Mouse*`, `HotKey`, `Hotstring`, `InputHook`, `GetKeyState`, метки горячих клавиш и hotstring'ов. |
| `windows` | `Win*`, `Control*`, `Monitor*`, `Pixel*`, `ImageSearch`. |
| `com` | `ComObject`, `ComObj*`, `ComValue`, `ComCall`. |
| `ffi` | `DllCall`, `CallbackCreate`, вызовы внешних указателей `NumGet`/`NumPut`. |
| `network` | `Download`. |
| `sound` | `SoundBeep`, `SoundPlay`, `SoundGet*`, `SoundSet*`. |
| `crypto-zip` | Расширения сжатия или хэширования (отключены для обычных скриптов mainline). |

Если скрипт использует синтаксис динамического вызова (`%name%(...)` или
рефлексию над встроенными функциями), анализатор консервативно включает всю
поверхность диалекта mainline, чтобы поведение во время выполнения никогда не
ломалась.

### 4.2 Структура сгенерированного крейта Rust

Режим A записывает детерминированный каталог сборки в папку кэша пользователя
(переиспользуя инкрементальный кэш артефактов Cargo между компиляциями, чтобы
пересборки того же набора возможностей линковались за несколько секунд):

```text
<cache>/ahk2exe/<hash>/
├── Cargo.toml            # path dep on workspace crates/ahk + crates/ahk-box with tree-shaken features
├── build.rs              # (Windows target) embeds compiled .res (RT_ICON, RT_VERSION, RT_MANIFEST)
└── src/
    ├── main.rs           # minimal entrypoint: constructs CompiledBundle, starts Desktop, runs Runtime
    └── bundle.rs         # static SCRIPT, DIALECT, FILE_INSTALLS (include_bytes!), RESOURCES (include_bytes!)
```

Ключевые свойства сгенерированного `main.rs`:

- **Управление подсистемой**: генерирует
  `#![cfg_attr(windows, windows_subsystem = "windows")]`, если не активны
  `;@Ahk2Exe-ConsoleApp` или `--console`.
- **Ноль накладных расходов CLI раннера**: пропускает `--mcp`, `--spy`,
  `--surface`, `--compile` и `--check`; каждый аргумент командной строки ОС после
  `argv[0]` идёт прямо в `Runtime::with_args(...)` (`A_Args` / `%1%..%n%`).
- **Предразобранный или встроенный исходный код скрипта**:
  - **Этап 1 (немедленный)**: встраивает предобработанный исходный код скрипта в
    UTF-8 через `include_str!` (или сжатые байты через `include_bytes!`),
    разбираемый один раз при запуске через `ahk::parse_with`.
  - **Этап 2 (сериализованное AST)**: сериализует разобранный `Vec<Stmt>` во
    время компиляции в компактный двоичный блок, встраиваемый через
    `include_bytes!`, устраняя затраты на лексический разбор и синтаксический
    анализ при запуске и гарантируя, что в двоичном файле не требуется скрипт в
    виде открытого текста.
  - **Этап 3 (необязательное понижение в типизированный Rust)**: понижает чистые
    функции без побочных эффектов и плотные числовые и строковые циклы напрямую в
    `fn` на Rust в `src/lowered.rs`, откатываясь к `crates/ahk::Runtime` для
    динамических возможностей (`%var%`, замыкания с вычислением во время
    выполнения, динамическая диспетчеризация COM).
- **Профиль релиза**: `opt-level = "z"` (или `"s"` / `3` через `--opt`),
  `lto = "thin"`, `codegen-units = 1`, `strip = true`, `panic = "abort"`.

### 4.3 Ресурсы Windows в режиме A без зависимости от MSVC SDK

При сборке для Windows (нативно на Windows или кросс-компиляцией из Linux)
`build.rs` **не** требует `rc.exe` или `windres`: он использует компилятор
ресурсов на чистом Rust в `crates/ahk-exe` (строя стандартные секции COFF
`.res` / `.rsrc` напрямую для `RT_ICON`, `RT_GROUP_ICON`, `RT_VERSION`,
`RT_MANIFEST` и `RT_RCDATA`) и передаёт объект или ресурс в `rustc` через
`cargo:rustc-link-arg`.

---

## 5. Режим B: мгновенная упаковка на чистом Rust и семантика среды выполнения

Режим B компилирует скрипт за миллисекунды, не требуя `rustc` или `cargo`.

### 5.1 Упаковка `.rsrc` в PE Windows (чистый Rust, кросс-платформенно)

Вместо вызова Win32 `BeginUpdateResourceW` / `UpdateResourceW` (которые работают
только на хостах Windows) `crates/ahk-exe` реализует писатель ресурсов PE32 /
PE32+ на чистом Rust, построенный на том же кодере PE, разработанном с нуля,
который введён в
[`crates/ahk/src/h/pe_write.rs`](../../../crates/ahk/src/h/pe_write.rs):

1. Разбирает заголовки базового раннера `.exe` и существующее дерево `.rsrc`.
2. Объединяет или заменяет:
   - `RT_RCDATA` / `>AUTOHOTKEY SCRIPT<` (упакованный скрипт mainline + заголовок
     диалекта, совпадающий с именем ресурса официального AutoHotkey),
   - `RT_RCDATA` / `FILEINSTALL/<key>` для каждого ресурса `FileInstall`,
   - `RT_ICON` + `RT_GROUP_ICON` из `;@Ahk2Exe-SetMainIcon` или `/icon`,
   - `RT_VERSION` (`VS_VERSIONINFO`) из директив `;@Ahk2Exe-Set*`,
   - `RT_MANIFEST` из `;@Ahk2Exe-UpdateManifest`,
   - любые пользовательские ресурсы `;@Ahk2Exe-AddResource`.
3. Повторно создаёт `.rsrc` с выравниванием по `FileAlignment` /
   `SectionAlignment`, обновляет `SizeOfImage`,
   `DataDirectory[IMAGE_DIRECTORY_ENTRY_RESOURCE]` и `OptionalHeader.Subsystem`
   (когда задан `;@Ahk2Exe-ConsoleApp`), и пересчитывает необязательную
   контрольную сумму PE.

Поскольку этот писатель написан на чистом Rust (`no_std` + ядро `alloc`), **хост
Linux или macOS может скомпилировать корректный `.exe` для Windows** напрямую из
предварительно собранной заглушки раннера Windows с нетронутыми значками,
манифестами и метаданными версии.

### 5.2 Хвост Bundle v2 для Unix ELF / Mach-O

Для исполняемых файлов Linux, macOS и FreeBSD режим B развивает нынешний хвост v1
из `compile.rs` в **Bundle v2**:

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

Чтение последних 16 байт (`footer_size` + `footer_magic`) позволяет
скомпилированному двоичному файлу Unix находить свой пакет за `O(1)` обращений
вместо сканирования всего исполняемого файла байт за байтом (сохраняя при этом
обратную совместимость с хвостом v1 в `compile.rs`).

### 5.3 Семантика среды выполнения скомпилированного mainline (`A_IsCompiled`)

Независимо от того, собран файл в режиме A или в режиме B, скомпилированный
исполняемый файл mainline соблюдает официальный контракт AutoHotkey:

- **`A_IsCompiled`**: `1`, когда скомпилирован (`""` в v1 и `0` в v2, когда не
  скомпилирован).
- **Переменные идентичности скрипта**:
  - `A_ScriptFullPath` = `A_AhkPath` = полный путь работающего скомпилированного
    двоичного файла.
  - `A_ScriptName` = имя файла скомпилированного двоичного файла.
  - `A_ScriptDir` = каталог, содержащий скомпилированный двоичный файл.
- **`FileInstall(Source, Dest [, Overwrite])`**:
  - Когда `A_IsCompiled` истинно, ищет `Source` в таблице `FILE_INSTALLS`
    скомпилированного пакета (нормализация пути без учёта регистра на Windows,
    нормализация слэшей везде) и записывает эти байты в `Dest`, соблюдая точные
    правила `Overwrite`, измеренные в
    [`docs/file-family-v2.md`](../../file-family-v2.md).
  - Когда `A_IsCompiled` ложно, копирует `Source` с диска, как раньше.
- **Аргументы**: все аргументы командной строки ОС передаются в `A_Args` (v2) и
  `%1%..%n%` / `%0%` (v1).
- **`Reload` / `Edit`**: `Reload` повторно запускает скомпилированный двоичный
  файл со своими аргументами; `Edit` отказывает с понятной ошибкой, потому что у
  скомпилированного исполняемого файла нет редактируемого файла скрипта.

---

## 6. Общая инфраструктура PE и необязательные расширения AHK_H

Сборщик PE, разработанный с нуля, и средства запуска процессов,
спроектированные для mainline `ahk2exe`, намеренно оставлены модульными, чтобы
необязательный диалект AHK_H (`--dialect=h1` / `--dialect=h2`) мог
переиспользовать их, не усложняя сборки mainline:

1. **Минимальный сборщик DLL PE32+ только с ресурсами
   (`crates/ahk/src/h/pe_write.rs`)**: кодер на `no_std` только с `alloc`,
   который выдаёт корректную DLL PE32+ размером 1024 байта, содержащую заголовок
   DOS, подпись PE, заголовок COFF (`IMAGE_FILE_DLL`), необязательный заголовок
   PE32+ (`DataDirectory[2]`, указывающий на `.rsrc`), заголовок секции `.rsrc` и
   пустой `IMAGE_RESOURCE_DIRECTORY`.
   - Сразу обеспечивает работу AHK_H `ResDllCreate(Path)`.
   - Образует низкоуровневый эмиттер заголовков и секций PE, который полный
     писатель `.rsrc` режима B расширяет для mainline `RT_ICON`, `RT_VERSION`,
     `RT_MANIFEST` и `>AUTOHOTKEY SCRIPT<`.
2. **Примитивы запуска процессов (`Processes::launch_with_stdin` и
   `Processes::run_binary`)**:
   - Обеспечивают работу AHK_H `DynaRun` (запуск дочернего раннера со скриптом
     через stdin) и `BinRun` (выполнение двоичного образа в памяти).
   - Также переиспользуются `;@Ahk2Exe-PostExec` режима A и потоками
     самоперезапуска скомпилированного файла.
3. **Необязательные переключатели упаковки AHK_H** (активны только при
   `--dialect=h1|h2`):
   - Встраивание ресурсов `LIB\*.AHK`, режим командной строки `/Execute` и
     необязательное сжатие ресурса скрипта с паролем. Сборки mainline v1 и v2
     никогда не создают и не загружают библиотеки ресурсов AHK_H.

---

## 7. План реализации

| Этап | Результат | Область |
|---|---|---|
| **E0** | `docs/design/ahk2exe-design.md` + `crates/ahk/src/h/pe_write.rs` (эмиттер DLL PE32+ `.rsrc` на `no_std`, разработанный с нуля) + `ResDllCreate`, `BinRun`, `DynaRun` | Общая основа PE + закрывает оставшиеся ожидающие строки H7 |
| **E1** | Фронтенд `crates/ahk-exe`: разбор директив mainline `;@Ahk2Exe-*`, сборщик `#Include`/`Lib\`, статический сборщик `FileInstall`, поддержка `A_IsCompiled` во время выполнения | Mainline v2 / v1 |
| **E2** | Упаковщик режима B на чистом Rust: полный писатель PE `.rsrc` (`>AUTOHOTKEY SCRIPT<`, `RT_ICON`, `RT_VERSION`, `RT_MANIFEST`, флаг `ConsoleApp`) + хвост Bundle v2 для Unix | Mainline v2 / v1 (быстрый путь без инструментария) |
| **E3** | Прямой AOT-компилятор режима A на Rust: анализатор возможностей по AST, отсечение возможностей Cargo, сгенерированная точка входа Rust + встраивание через `include_bytes!`, встроенный линкер `.res` | Mainline v2 / v1 (нативная AOT на Rust) |
| **E4** | Встраивание сериализованного AST + необязательное понижение горячих путей в Rust + кросс-целевая матрица CI (`windows-msvc`, `linux-gnu`, `apple-darwin`, `freebsd`) | Производительность и распространение |
