# `FileGetShortcut`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

Português (Brasil)

*AutoHotkey v1.1.37.02* · command · Operações de arquivos e diretórios

## Descrição

Reads a shortcut's fields.

## Sintaxe

```ahk
FileGetShortcut Path, OutTarget, OutDir, OutArgs, OutDesc, OutIcon, OutIconNum, OutRunState
```

## Parâmetros

1..255.

## Valor de retorno

Nothing; the vars are filled.

## Exemplo

```ahk
FileGetShortcut "a.lnk", &t
```

## Relacionados

[`FileCreateShortcut`](FileCreateShortcut.md)
