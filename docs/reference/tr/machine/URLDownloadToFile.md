# `URLDownloadToFile`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

Türkçe

*AutoHotkey v1.1.37.02* · command · Makine, süreçler ve ortam

## Açıklama

Downloads a URL to a file.

## Sözdizimi

```ahk
URLDownloadToFile URL, Filename
```

## Parametreler

- **URL** — The address.
- **Filename** — The destination.

## Dönüş değeri

Nothing; throws on failure.

## Notlar

On Linux curl; on Windows URLMon.

## Örnek

```ahk
URLDownloadToFile "https://x/a", "a"
```

## İlgili

[`Download`](../files/Download.md), [`FileRead`](../files/FileRead.md)
