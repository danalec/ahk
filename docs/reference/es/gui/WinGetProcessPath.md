# `WinGetProcessPath`

| [English](../../en/index.md) | [Español](../../index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

Español

*AutoHotkey v2.0.33* · command · Ventanas de la GUI y automatización de ventanas

## Descripción

The executable path of a window's process.

## Sintaxis

```ahk
S := WinGetProcessPath(WinTitle)
```

## Parámetros

0..4.

## Valor de retorno

The path.

## Ejemplo

```ahk
WinGetProcessPath("A")
```

## Relacionados

[`WinActivate`](WinActivate.md), [`WinExist`](WinExist.md)
