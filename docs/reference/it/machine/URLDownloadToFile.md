# `URLDownloadToFile`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

Italiano

*AutoHotkey v1.1.37.02* · command · La macchina, i processi e l'ambiente

## Descrizione

Downloads a URL to a file.

## Sintassi

```ahk
URLDownloadToFile URL, Filename
```

## Parametri

- **URL** — The address.
- **Filename** — The destination.

## Valore di ritorno

Nothing; throws on failure.

## Osservazioni

On Linux curl; on Windows URLMon.

## Esempio

```ahk
URLDownloadToFile "https://x/a", "a"
```

## Correlati

[`Download`](../files/Download.md), [`FileRead`](../files/FileRead.md)
