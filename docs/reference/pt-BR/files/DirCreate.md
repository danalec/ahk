# `DirCreate`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

Português (Brasil)

*AutoHotkey v2.0.33* · command · Operações de arquivos e diretórios

## Descrição

Cria um diretório, com as pastas que faltam no caminho.

## Sintaxe

```ahk
DirCreate Path
```

## Parâmetros

- **Path** — The directory.

## Valor de retorno

nada

## Erros

OSError when the directory cannot be made.

## Exemplo

```ahk
DirCreate "out"
```

## Relacionados

[`DirDelete`](DirDelete.md), [`DirCopy`](DirCopy.md)
