# `ahk2exe` mainline compilado diretamente em Rust

| [English](../ahk2exe-design.md) | [Español](../es/ahk2exe-design.md) | [Português (Brasil)](ahk2exe-design.md) | [Français](../fr/ahk2exe-design.md) | [Italiano](../it/ahk2exe-design.md) | [Polski](../pl/ahk2exe-design.md) | [Türkçe](../tr/ahk2exe-design.md) | [Deutsch](../de/ahk2exe-design.md) | [Русский](../ru/ahk2exe-design.md) | [日本語](../ja/ahk2exe-design.md) | [中文（简体）](../zh/ahk2exe-design.md) | [繁體中文](../zh-Hant/ahk2exe-design.md) | [한국어](../ko/ahk2exe-design.md) |

Language: Português (Brasil)


Este documento especifica o design de um compilador e empacotador `ahk2exe`
nativo em Rust (`crates/ahk-exe`, invocado por `ahk --compile` ou por um
binário `ahk2exe` autônomo) para o **AutoHotkey mainline (v2.0.33 e
v1.1.37.02)**.

O objetivo principal é substituir o script legado `Ahk2Exe.ahk` e o pipeline
de stubs `.bin` externos por uma única toolchain Rust que compila scripts do
AutoHotkey mainline diretamente em executáveis nativos autônomos no Windows,
Linux, macOS e FreeBSD — com suporte tanto à **compilação AOT direta em Rust**
(binários nativos com tree-shaking, construídos com `rustc`/`cargo`) quanto ao
**empacotamento instantâneo em Rust puro** (binários de arquivo único sem
toolchain).

> **Nota de escopo.** Tudo nas seções 1 a 5 tem como alvo o **AutoHotkey
> mainline v2.0.33 e v1.1.37.02** (`--dialect=v2` e `--dialect=v1`, mais
> `v2.1` e `ks`). As extensões opcionais de empacotamento do AHK_H
> (`ResDllCreate`, `BinRun`, `DynaRun`, a incorporação de `LIB\*.AHK`) são
> cobertas brevemente na
> [§6](#6-infraestrutura-de-pe-compartilhada-e-extensões-opcionais-do-ahk_h)
> para que reutilizem as mesmas primitivas de PE e de processo sem vazar para
> os dialetos mainline.

---

## 1: Estado atual e motivação

A árvore já entrega um empacotador mínimo em
[`crates/ahk-cli/src/compile.rs`](../../../crates/ahk-cli/src/compile.rs):
`ahk --compile script.ahk` resolve as diretivas `#Include`, copia o executável
`ahk` em execução e anexa uma cauda (`\n;ahk-compiled-script-v1\n` + nome +
fonte). Na inicialização, `ahk` varre a si mesmo em busca da cauda e executa o
script embutido.

Esse protótipo prova a entrega autônoma, mas falta o que os usuários do
`ahk2exe` mainline esperam:

1. **Sem compilação AOT direta em Rust** — todo binário compilado carrega o
   runtime `ahk-cli` inteiro (servidor MCP, Window Spy, todos os dialetos,
   backends de GUI/COM/FFI/som), mesmo para um utilitário headless de cinco
   linhas.
2. **Sem incorporação de `A_IsCompiled` / `FileInstall`** — o `FileInstall`
   não consegue extrair recursos empacotados do binário compilado, e os
   executáveis compilados ainda interpretam flags de CLI do runner em vez de
   repassar cada argumento para `A_Args` / `%1%..%n%`.
3. **Sem diretivas de compilador `;@Ahk2Exe-*`** — ícones (`SetMainIcon`),
   informações de versão (`SetVersion`, `SetDescription`, `SetCompanyName`,
   `SetCopyright`), recursos personalizados (`AddResource`), opções de
   manifesto (`UpdateManifest`), troca de subsistema (`ConsoleApp`) e blocos
   de compilação condicional (`IgnoreBegin`/`IgnoreEnd`) são ignorados.
4. **Sem injeção nativa de recursos PE do Windows** — os ícones do Explorador
   do Windows, as propriedades de versão, os manifestos de UAC e o
   `>AUTOHOTKEY SCRIPT<` vivem na seção `.rsrc` do PE, não em uma cauda
   anexada ao arquivo.

---

## 2: Visão geral da arquitetura

`crates/ahk-exe` é dividido em um **frontend mainline compartilhado** e **dois
backends intercambiáveis** (Modo A e Modo B):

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

### Escolhendo o modo

| Critério | Modo A (`--mode=aot`, Rust direto) | Modo B (`--mode=pack`, empacotamento em Rust puro) |
|---|---|---|
| Toolchain de build necessária | `rustc` + `cargo` (std/linker do alvo) | Nenhuma (funciona onde o `ahk` roda) |
| Latência de build | Segundos (deps do workspace em cache) | Milissegundos (< 50 ms) |
| Tamanho do binário | Mínimo (só os recursos usados + LTO + strip) | Tamanho do stub de runner base + payload |
| Latência de inicialização | A mais rápida (AST/IR pré-compilado opcional, zero inicialização não usada) | Rápida (lê o payload embutido uma vez) |
| Compilação cruzada | Qualquer tripla de alvo Rust instalada | Empacota um `.exe` PE do Windows a partir de Linux/macOS, dado um stub base do Windows |
| Melhor para | Binários de distribuição, CLIs pequenas, versões endurecidas | Builds locais instantâneos, CI sem Rust, iteração rápida |

A CLI usa `--mode=aot` por padrão quando ele é pedido explicitamente (ou
quando o `ahk2exe` é compilado com a integração da toolchain AOT) e recai
limpidamente em `--mode=pack` quando `--mode=pack` é passado ou não há
toolchain Rust presente.

---

## 3: Frontend mainline (`crates/ahk-exe`)

### 3.1 Interface de CLI (compatível com o `Ahk2Exe` mainline)

Tanto as opções tradicionais do `Ahk2Exe` quanto as flags modernas do `ahk` são
aceitas:

- `/in <script.ahk>` (ou posicional `<script.ahk>`) — script de entrada.
- `/out <target.exe>` (ou `-o <path>`) — caminho do executável de saída.
- `/icon <app.ico>` (ou `--icon <path>`) — ícone do executável principal.
- `/base <base.exe>` (ou `/bin <base.bin>`) — stub base para o empacotamento
  do Modo B.
- `/compress 0|1|2` — compressão do payload (compressão do bundle do Modo B /
  hook opcional de empacotador externo; `0` = nenhuma, `1` = deflate/zlib
  dentro do bundle).
- `/silent [verbose]` — suprime diálogos interativos e imprime diagnósticos no
  stderr.
- `--dialect=v2|v1|v2.1|ks` — sobrepõe a autodetecção do `#Requires`.
- `--mode=aot|pack` — seleciona a compilação AOT direta em Rust ou o
  empacotamento em Rust puro.
- `--target=<triple>` — tripla de alvo para o Modo A (ou a busca do stub
  correspondente para o Modo B).
- `--console` — força o subsistema de console (equivalente a
  `;@Ahk2Exe-ConsoleApp`).

### 3.2 Suporte a diretivas `;@Ahk2Exe-*`

O frontend varre os comentários antes do empacotamento final, honrando as
diretivas do compilador do AutoHotkey mainline:

| Diretiva | Semântica mainline em `crates/ahk-exe` |
|---|---|
| `;@Ahk2Exe-IgnoreBegin` / `;@Ahk2Exe-IgnoreEnd` | Remove as linhas envolvidas ao compilar (presentes só em execuções não compiladas). |
| `;@Ahk2Exe-Keep` | Descomenta a(s) linha(s) seguinte(s) só na saída compilada. |
| `;@Ahk2Exe-SetMainIcon [file.ico]` | Define o `RT_GROUP_ICON` / `RT_ICON` principal (Windows) ou os metadados do bundle (Unix). |
| `;@Ahk2Exe-ConsoleApp` | Troca o subsistema do Windows de `windows` para `console` (o `#![windows_subsystem]` do Modo A é omitido; o Modo B troca `OptionalHeader.Subsystem` de `2` para `3`). |
| `;@Ahk2Exe-AddResource [*type] file [, name]` | Embute um recurso extra no `.rsrc` (Windows) e na tabela do bundle (multiplataforma). |
| `;@Ahk2Exe-SetName`, `SetDescription`, `SetVersion` / `SetFileVersion`, `SetProductVersion`, `SetCopyright`, `SetCompanyName`, `SetOrigFilename`, `SetInternalName`, `SetLegalTrademarks`, `SetProp` | Preenche o recurso `VS_VERSIONINFO` (`RT_VERSION`) do Windows e os metadados compilados. |
| `;@Ahk2Exe-UpdateManifest [requireAdmin] [, name] [, version] [, uiAccess]` | Gera ou corrige o `RT_MANIFEST` (DPI PerMonitorV2 + Common Controls v6 + nível de execução de UAC). |
| `;@Ahk2Exe-Bin` / `;@Ahk2Exe-Base` | Seleciona o stub base (Modo B) ou a dica de arquitetura de alvo (Modo A). |
| `;@Ahk2Exe-Let Name = Value` / `;@Ahk2Exe-Obey` | Substituição de variável em tempo de compilação (`%U_Name%`) para diretivas de versão/caminho. |
| `;@Ahk2Exe-PostExec cmd` | Comando pós-build opcional (opt-in / desabilitado sob `--no-post-exec` para scripts não confiáveis). |

### 3.3 `#Include`, `Lib\` padrão e `FileInstall` estático

1. **Empacotamento de includes e bibliotecas**: estende
   [`crates/ahk-cli/src/includes.rs`](../../../crates/ahk-cli/src/includes.rs)
   para embutir `#Include`, `#IncludeAgain` e funções auto-incluídas das três
   pastas de bibliotecas do AutoHotkey mainline (`A_ScriptDir\Lib\`,
   `My Documents\AutoHotkey\Lib\` e `A_AhkDir\Lib\`) na ordem oficial de
   precedência, preservando os mapas de linhas do `#Include` para números de
   linha precisos nos erros de runtime.
2. **Coleta estática de `FileInstall`**: percorre a AST analisada
   (`crates/ahk`) em busca de cada chamada
   `FileInstall(Source, Dest [, Overwrite])` (v2) ou comando
   `FileInstall, Source, Dest [, Overwrite]` (v1). Seguindo as regras do
   AutoHotkey mainline:
   - `Source` precisa ser uma string constante em tempo de compilação
     (variáveis em `Source` são diagnosticadas como erro de compilação, como
     no `Ahk2Exe` oficial).
   - Cada caminho `Source` único é resolvido em relação ao diretório do script
     que o declara, lido uma vez em tempo de compilação e armazenado sob a
     chave canônica dele no bundle compilado.

---

## 4: Modo A: compilação AOT direta em Rust

O Modo A transforma um script do AutoHotkey mainline diretamente em um binário
Rust nativo — sem cópia de stub `.bin` e sem subsistemas não usados linkados.

### 4.1 Tree-shaking de recursos do Cargo guiado pela AST

Antes de gerar o ponto de entrada Rust, o frontend faz uma passagem estática
rápida sobre o `Vec<Stmt>` analisado para calcular um `CapabilitySet`:

| Flag de recurso em `crates/ahk` / `crates/ahk-box` | Habilitada quando o script usa… |
|---|---|
| `dialect-v1` / `dialect-v2` / `dialect-v21` / `dialect-ks` | O dialeto detectado correspondente (padrão: só o único dialeto alvo é compilado). |
| `gui` | `Gui`, `Menu`, `MsgBox`, `InputBox`, `FileSelect`, `DirSelect`, `ToolTip`, `TrayTip`, `Progress`, `SplashTextOn`. |
| `input` | `Send*`, `Click`, `Mouse*`, `HotKey`, `Hotstring`, `InputHook`, `GetKeyState`, rótulos de hotkey/hotstring. |
| `windows` | `Win*`, `Control*`, `Monitor*`, `Pixel*`, `ImageSearch`. |
| `com` | `ComObject`, `ComObj*`, `ComValue`, `ComCall`. |
| `ffi` | `DllCall`, `CallbackCreate`, chamadas de ponteiro externo de `NumGet`/`NumPut`. |
| `network` | `Download`. |
| `sound` | `SoundBeep`, `SoundPlay`, `SoundGet*`, `SoundSet*`. |
| `crypto-zip` | Extensões de compressão ou hashing (desabilitadas para scripts mainline simples). |

Se o script usa sintaxe de chamada dinâmica (`%name%(...)` ou reflexão sobre
builtins), o analisador habilita de forma conservadora toda a superfície do
dialeto mainline, para que o comportamento em runtime nunca quebre.

### 4.2 Layout do crate Rust gerado

O Modo A escreve um diretório de build determinístico sob a pasta de cache do
usuário (reutilizando o cache incremental de artefatos do Cargo entre
compilações, para que rebuilds do mesmo conjunto de recursos linkem em poucos
segundos):

```text
<cache>/ahk2exe/<hash>/
├── Cargo.toml            # path dep on workspace crates/ahk + crates/ahk-box with tree-shaken features
├── build.rs              # (Windows target) embeds compiled .res (RT_ICON, RT_VERSION, RT_MANIFEST)
└── src/
    ├── main.rs           # minimal entrypoint: constructs CompiledBundle, starts Desktop, runs Runtime
    └── bundle.rs         # static SCRIPT, DIALECT, FILE_INSTALLS (include_bytes!), RESOURCES (include_bytes!)
```

Propriedades principais do `main.rs` gerado:

- **Controle de subsistema**: emite
  `#![cfg_attr(windows, windows_subsystem = "windows")]` a menos que
  `;@Ahk2Exe-ConsoleApp` ou `--console` esteja ativo.
- **Zero sobrecarga de CLI do runner**: pula `--mcp`, `--spy`, `--surface`,
  `--compile` e `--check`; todo argumento de linha de comando do SO depois de
  `argv[0]` vai direto para `Runtime::with_args(...)` (`A_Args` / `%1%..%n%`).
- **Script pré-analisado ou embutido como fonte**:
  - **Estágio 1 (imediato)**: embute a fonte UTF-8 pré-processada do script via
    `include_str!` (ou bytes comprimidos via `include_bytes!`), analisada uma
    vez por `ahk::parse_with` na inicialização.
  - **Estágio 2 (AST serializada)**: serializa o `Vec<Stmt>` analisado em
    tempo de compilação em um blob binário compacto embutido via
    `include_bytes!`, eliminando o custo de lexing/parsing no lançamento e
    garantindo que nenhum script em texto claro seja necessário no binário.
  - **Estágio 3 (rebaixamento tipado opcional para Rust)**: rebaixa funções
    puras e sem efeitos colaterais e laços numéricos/de string apertados
    diretamente para `fn`s Rust em `src/lowered.rs`, recaindo em
    `crates/ahk::Runtime` para recursos dinâmicos (`%var%`, closures com eval
    em runtime, despacho COM dinâmico).
- **Perfil de release**: `opt-level = "z"` (ou `"s"` / `3` via `--opt`),
  `lto = "thin"`, `codegen-units = 1`, `strip = true`, `panic = "abort"`.

### 4.3 Recursos do Windows no Modo A sem dependência do SDK do MSVC

Ao compilar para Windows (nativamente no Windows ou em compilação cruzada a
partir do Linux), o `build.rs` **não** exige `rc.exe` nem `windres`: ele usa o
compilador de recursos em Rust puro de `crates/ahk-exe` (construindo seções
COFF `.res` / `.rsrc` padrão diretamente para `RT_ICON`, `RT_GROUP_ICON`,
`RT_VERSION`, `RT_MANIFEST` e `RT_RCDATA`) e passa o objeto/recurso ao `rustc`
via `cargo:rustc-link-arg`.

---

## 5: Modo B: empacotamento instantâneo em Rust puro e semântica de runtime

O Modo B compila um script em milissegundos sem exigir `rustc` ou `cargo`.

### 5.1 Empacotamento `.rsrc` de PE do Windows (Rust puro, multiplataforma)

Em vez de chamar `BeginUpdateResourceW` / `UpdateResourceW` do Win32 (que só
funcionam em hosts Windows), `crates/ahk-exe` implementa um escritor de
recursos PE32 / PE32+ em Rust puro, construído sobre o mesmo codificador PE
clean-room introduzido em
[`crates/ahk/src/h/pe_write.rs`](../../../crates/ahk/src/h/pe_write.rs):

1. Analisa os cabeçalhos do `.exe` do runner base e a árvore `.rsrc` existente.
2. Mescla/substitui:
   - `RT_RCDATA` / `>AUTOHOTKEY SCRIPT<` (o script mainline empacotado + o
     cabeçalho de dialeto, igual ao nome de recurso do AutoHotkey oficial),
   - entradas `RT_RCDATA` / `FILEINSTALL/<key>` para cada recurso de
     `FileInstall`,
   - `RT_ICON` + `RT_GROUP_ICON` de `;@Ahk2Exe-SetMainIcon` ou `/icon`,
   - `RT_VERSION` (`VS_VERSIONINFO`) das diretivas `;@Ahk2Exe-Set*`,
   - `RT_MANIFEST` de `;@Ahk2Exe-UpdateManifest`,
   - Quaisquer entradas personalizadas de `;@Ahk2Exe-AddResource`.
3. Reemite o `.rsrc` alinhado a `FileAlignment` / `SectionAlignment`, atualiza
   `SizeOfImage`, `DataDirectory[IMAGE_DIRECTORY_ENTRY_RESOURCE]` e
   `OptionalHeader.Subsystem` (quando `;@Ahk2Exe-ConsoleApp` está definido), e
   recalcula o checksum opcional do PE.

Como este escritor é Rust puro (núcleo `no_std` + `alloc`), **um host Linux ou
macOS consegue compilar um `.exe` do Windows válido** diretamente de um stub
de runner pré-compilado do Windows, com ícones, manifestos e metadados de
versão intactos.

### 5.2 Cauda Bundle v2 para ELF / Mach-O do Unix

Para executáveis de Linux, macOS e FreeBSD, o Modo B evolui a cauda v1 atual do
`compile.rs` para o **Bundle v2**:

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

Ler os últimos 16 bytes (`footer_size` + `footer_magic`) permite que um binário
Unix compilado localize o bundle dele em `O(1)` buscas em vez de varrer o
executável inteiro byte a byte (preservando a compatibilidade retroativa com a
cauda v1 em `compile.rs`).

### 5.3 Semântica de runtime compilado mainline (`A_IsCompiled`)

Compilado com o Modo A ou com o Modo B, um executável mainline compilado
satisfaz o contrato oficial do AutoHotkey:

- **`A_IsCompiled`**: `1` quando compilado (`""` no v1 e `0` no v2 quando não
  compilado).
- **Variáveis de identidade do script**:
  - `A_ScriptFullPath` = `A_AhkPath` = caminho completo do binário compilado
    em execução.
  - `A_ScriptName` = nome de arquivo do binário compilado.
  - `A_ScriptDir` = diretório que contém o binário compilado.
- **`FileInstall(Source, Dest [, Overwrite])`**:
  - Quando `A_IsCompiled` é verdadeiro, procura `Source` na tabela
    `FILE_INSTALLS` do bundle compilado (normalização de caminho insensível a
    caixa no Windows, normalizada com barras em todo lugar) e escreve esses
    bytes em `Dest`, honrando as regras exatas de `Overwrite` medidas em
    [`docs/file-family-v2.md`](../../file-family-v2.md).
  - Quando `A_IsCompiled` é falso, copia `Source` do disco como antes.
- **Argumentos**: todos os argumentos de linha de comando do SO são repassados
  para `A_Args` (v2) e `%1%..%n%` / `%0%` (v1).
- **`Reload` / `Edit`**: `Reload` reexecuta o binário compilado com os
  argumentos dele; `Edit` recusa com um erro claro, porque um executável
  compilado não tem arquivo de script editável.

---

## 6: Infraestrutura de PE compartilhada e extensões opcionais do AHK_H

O construtor de PE clean-room e os lançadores de processo projetados para o
`ahk2exe` mainline são mantidos modulares de propósito, para que o dialeto
AHK_H opcional (`--dialect=h1` / `--dialect=h2`) possa reutilizá-los sem
complicar os builds mainline:

1. **Construtor mínimo de DLL PE32+ somente de recursos
   (`crates/ahk/src/h/pe_write.rs`)**: um codificador `no_std`, só com
   `alloc`, que emite uma DLL PE32+ válida de 1024 bytes contendo um cabeçalho
   DOS, assinatura PE, cabeçalho COFF (`IMAGE_FILE_DLL`), cabeçalho opcional
   PE32+ (`DataDirectory[2]` apontando para `.rsrc`), um cabeçalho de seção
   `.rsrc` e um `IMAGE_RESOURCE_DIRECTORY` vazio.
   - Alimenta o `ResDllCreate(Path)` do AHK_H imediatamente.
   - Forma o emissor de baixo nível de cabeçalhos/seções de PE que o escritor
     `.rsrc` completo do Modo B estende para `RT_ICON`, `RT_VERSION`,
     `RT_MANIFEST` e `>AUTOHOTKEY SCRIPT<` do mainline.
2. **Primitivas de lançamento de processo (`Processes::launch_with_stdin` e
   `Processes::run_binary`)**:
   - Alimentam o `DynaRun` do AHK_H (iniciando um runner filho com um script
     na entrada padrão) e o `BinRun` (executando uma imagem de binário em
     memória).
   - Também reutilizáveis pelo `;@Ahk2Exe-PostExec` do Modo A e pelos fluxos de
     autorrecarga do compilado.
3. **Opções opcionais de empacotamento do AHK_H** (ativas só sob
   `--dialect=h1|h2`):
   - Incorporação de recursos `LIB\*.AHK`, modo de linha de comando `/Execute`
     e compressão opcional protegida por senha do recurso do script. As builds
     mainline v1 e v2 nunca emitem nem carregam bibliotecas de recursos do
     AHK_H.

---

## 7: Roteiro de implementação

| Fase | Entregável | Escopo |
|---|---|---|
| **E0** | `docs/design/ahk2exe-design.md` + `crates/ahk/src/h/pe_write.rs` (emissor de DLL `.rsrc` PE32+ `no_std` clean-room) + `ResDllCreate`, `BinRun`, `DynaRun` | Fundação de PE compartilhada + fecha as linhas pendentes restantes do H7 |
| **E1** | frontend `crates/ahk-exe`: parser de diretivas `;@Ahk2Exe-*` mainline, empacotador de `#Include`/`Lib\`, coletor estático de `FileInstall`, suporte de runtime a `A_IsCompiled` | Mainline v2 / v1 |
| **E2** | empacotador em Rust puro do Modo B: escritor `.rsrc` de PE completo (`>AUTOHOTKEY SCRIPT<`, `RT_ICON`, `RT_VERSION`, `RT_MANIFEST`, flag `ConsoleApp`) + cauda Bundle v2 do Unix | Mainline v2 / v1 (caminho rápido sem toolchain) |
| **E3** | compilador AOT direto em Rust do Modo A: analisador de capacidades da AST, tree-shaking de recursos do Cargo, ponto de entrada Rust gerado + incorporação com `include_bytes!`, linker `.res` embutido | Mainline v2 / v1 (AOT Rust nativo) |
| **E4** | incorporação de AST serializada + rebaixamento opcional de caminhos quentes para Rust + matriz de CI entre alvos (`windows-msvc`, `linux-gnu`, `apple-darwin`, `freebsd`) | Desempenho e distribuição |
