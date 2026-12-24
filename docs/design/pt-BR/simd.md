# O que o SIMD melhora, e o que ele não melhora

| [English](../simd.md) | [Español](../es/simd.md) | [Português (Brasil)](simd.md) | [Français](../fr/simd.md) | [Italiano](../it/simd.md) | [Polski](../pl/simd.md) | [Türkçe](../tr/simd.md) | [Deutsch](../de/simd.md) | [Русский](../ru/simd.md) | [日本語](../ja/simd.md) | [中文（简体）](../zh/simd.md) | [繁體中文](../zh-Hant/simd.md) | [한국어](../ko/simd.md) |

Language: Português (Brasil)


A árvore **não tem intrinsics SIMD escritos à mão**. Todo ganho de uma
compilação SIMD vem de dois lugares: o auto-vetorizador do LLVM transformando
um laço apertado em instruções vetoriais, e as primitivas vetorizadas da
própria biblioteca padrão (a busca de bytes por trás de `str::find`,
`memcpy`/`memmove`, as conversões UTF). Uma compilação SIMD liga isso elevando
a linha de base da CPU; ela não adiciona um novo caminho de código.

É isso que as compilações fazem:

| Compilação | As flags | Onde |
|---|---|---|
| job `simd` da CI | `x86-64-v2` / `v3` / `v4`, `neoverse-n1`, `apple-m1` | `.github/workflows/ci.yml` |
| AUR `ahk-git` | `-C target-cpu=native` (compilado na máquina do usuário) | `packaging/aur-git/PKGBUILD` |
| Nix `ahk-simd` | `x86-64-v3` / `neoverse-n1` / `apple-m1` (reproduzível) | `flake.nix` |

O pacote `ahk` comum continua sendo a linha de base portátil (`x86-64`, só
SSE2); as compilações SIMD são opcionais e trocam portabilidade por
velocidade. `v2` adiciona SSE4.2/popcnt, `v3` adiciona AVX2/FMA/BMI2, `v4`
adiciona AVX-512; no ARM a linha de base NEON já está ligada e as CPUs
nomeadas adicionam as extensões mais largas.

As seções abaixo nomeiam as funções cujo caminho quente é um laço que o
vetorizador consegue alargar, com o arquivo que as contém. O ganho é uma
forma, não um benchmark: ele depende dos dados (texto ASCII vetoriza; uma
string de caracteres astrais não, porque um `char` tem quatro bytes e o laço é
sobre pontos de código, não sobre bytes).

- [Busca e substituição de texto](#busca-e-substituição-de-texto)
- [Varredura de texto e caixa](#varredura-de-texto-e-caixa)
- [As codificações](#as-codificações)
- [Coleções e movimentações de memória](#coleções-e-movimentações-de-memória)
- [A tela](#a-tela)
- [O que o SIMD não melhora](#o-que-o-simd-não-melhora)

---

## Busca e substituição de texto

`InStr`, `StrReplace`, `StrSplit` (e o `find` das extensões `ks`) passam todos
por `find_in_sense` (`crates/ahk/src/builtins.rs`). No sentido sensível a
maiúsculas e minúsculas é `text.find(needle)` — a busca de subcadeia de duas
vias da biblioteca padrão, cuja comparação interna de bytes é a varredura
vetorizada no estilo `memchr` do `core`. Em uma linha de base SIMD, essa
varredura lê 16/32 bytes por vez em vez de um, então um palheiro longo com uma
agulha rara é onde o ganho aparece.

Os sentidos insensíveis a maiúsculas e minúsculas passam por
`find_ignoring_case`, um laço de dobrar-e-comparar sobre o texto. É um laço que
o vetorizador consegue alargar para trechos ASCII, mas a dobra ramifica na
caixa de cada caractere, então o ganho é menor que o do caminho sensível.

`StrReplace` repete a busca sobre o resto do texto uma vez por substituição,
então herda o ganho da busca multiplicado pelo número de ocorrências.

## Varredura de texto e caixa

`StrLen`, `Trim`, `LTrim`/`RTrim`, `StrLower`/`StrUpper` e a divisão do
`StrSplit` são varreduras sobre os caracteres ou os bytes de uma string
(`crates/ahk/src/builtins.rs`). O teste de espaço em branco do `Trim` e a dobra
de caixa ASCII são predicados de byte que o vetorizador alarga; a contagem do
`StrLen` sobre uma string UTF-8 é um laço de decodificação que alarga em
trechos ASCII (um byte por caractere) e volta ao escalar em sequências
multibyte.

## As codificações

As conversões UTF-8 ↔ UTF-16 (`crates/ahk/src/text16.rs`, e a
codificação/decodificação da camada de arquivos em `crates/ahk/src/files.rs`)
são laços sobre unidades de código. O caminho rápido ASCII — um trecho de
unidades abaixo de 0x80 — é uma cópia com alargamento/estreitamento que o
vetorizador transforma em uma instrução de pack/unpack, então ler e escrever um
arquivo majoritariamente ASCII é onde uma compilação SIMD compensa. O
tratamento de surrogates do `text16.rs` (a área de uso privado que representa
um surrogate solto) é uma ramificação por unidade e continua escalar.

## Coleções e movimentações de memória

`Array.Clone`, a fatia de `Array`, `Join`, e o crescimento das tabelas de
`Array`/`Map` movem vetores de `Value` com `memcpy`/`memmove`, que são SIMD em
toda linha de base que merece o nome. `Sort` (`crates/ahk/src/builtins.rs`) é
uma ordenação por comparação: as comparações em si são escalares, mas as
movimentações dos elementos e a extração da chave de ordenação (um texto ou um
número por item) usam as movimentações vetorizadas e as varreduras de texto
acima. O `Map` é um `BTreeMap`, então as consultas a ele são árvores de
comparação, não um hash SIMD.

## A tela

`PixelSearch` e `PixelGetColor` leem o buffer da captura e comparam pixels
(`crates/ahk/src/pictures.rs` e a tela do desktop). Uma busca sobre uma região
é uma comparação por pixel contra uma cor alvo com uma variação — um laço
sobre o buffer que o vetorizador alarga, então uma região grande com uma
variação apertada é o caso SIMD da tela. A captura em si é da máquina (`grim`,
`XGetImage`, `BitBlt`), não da árvore, e não é mudada pelas flags.

## O que o SIMD não melhora

Honestidade sobre o resto:

- **O interpretador.** O despacho de um comando, o parse e a avaliação de uma
  expressão são caminhadas em árvore cheias de ramificações, não laços
  paralelos em dados. Uma compilação SIMD não torna mais rápido um script de
  muitos comandos pequenos.
- **A matemática escalar.** `Abs`, `Floor`, `Ceil`, `Round`, `Mod`, `Sqrt`,
  `Sin`, `Cos`, `Log`, `Exp` (`crates/ahk/src/math.rs`) atuam sobre um número
  por vez; as transcendentais são chamadas de libm. Não há matemática de
  arrays para vetorizar, então o ganho é nulo a menos que um script as
  alimente em um laço apertado que o vetorizador consiga ver.
- **As consultas ao `Map`.** Um `BTreeMap` é uma árvore de comparação; sem
  hash, sem SIMD.
- **O número → texto do `Format`.** A extração de dígitos de
  `format_integer`/`format_float` (`crates/ahk/src/builtins.rs`,
  `crates/ahk/src/float_text.rs`) é um laço escalar curto por número; a
  largura de um único número é pequena demais para vetorizar.
- **Qualquer coisa com muitos caracteres astrais.** Um laço sobre `char` é um
  laço sobre pontos de código de quatro bytes; os truques de byte do
  vetorizador se aplicam ao caminho rápido ASCII, não a uma string de emoji.

Então a compilação SIMD é um ganho para scripts que movem muitos bytes — texto
longo buscado ou substituído, arquivos majoritariamente ASCII lidos ou
escritos, arrays grandes copiados ou ordenados, regiões grandes de pixels — e
um nada para scripts que são majoritariamente fluxo de controle e aritmética
escalar. O job `simd` da CI compila e testa as linhas de base para que uma
regressão em qualquer um desses caminhos seja apanhada; ele não reivindica um
ganho de velocidade que o laço não consegue dar.
