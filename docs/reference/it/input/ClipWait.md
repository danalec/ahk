# `ClipWait`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

Italiano

*AutoHotkey v1.1.37.02* · command · Tasti rapidi, stringhe di attivazione e input

## Descrizione

Waits for the clipboard to hold data.

## Sintassi

```ahk
ClipWait Timeout, WaitForAny
```

## Parametri

0..255.

## Valore di ritorno

Nothing; throws TimeoutError.

## Esempio

```ahk
ClipWait 2
```

## Correlati

[`ClipboardAll`](../clipboard/ClipboardAll.md), [`A_Clipboard`](../clipboard/A_Clipboard.md)
