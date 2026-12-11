# `RegDeleteKey`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

Türkçe

*AutoHotkey v2.0.33* · function · Kayıt defteri API'leri

## Açıklama

Deletes a registry key (Windows).

## Sözdizimi

```ahk
RegDeleteKey KeyName
```

## Parametreler

- **KeyName** — The key.

## Dönüş değeri

Nothing.

## Örnek

```ahk
RegDeleteKey "HKCU\Software\X"
```

## İlgili

[`RegCreateKey`](RegCreateKey.md), [`RegDelete`](RegDelete.md)
