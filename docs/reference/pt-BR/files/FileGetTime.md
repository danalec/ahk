# `FileGetTime`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

Português (Brasil)

*AutoHotkey v1.1.37.02* · command · Operações de arquivos e diretórios

## Descrição

Devolve quando um arquivo foi criado, quando foi alterado, ou quando foi lido.

## Sintaxe

```ahk
FileGetTime …
```

## Parâmetros

FileName, [Which]

## Valor de retorno

o carimbo do v2, os catorze dígitos de `YYYYMMDDHH24MISS`, no horário local da máquina.

## Erros

ValueError when `Which` is not `M`, `C`, `A` or `CUT`; OSError when the file cannot be read.

## Exemplo

```ahk
t := FileGetTime("out.txt", "M")
```
