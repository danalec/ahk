# `RegDeleteKey`

| [English](../../en/index.md) | [Español](../../index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

Español

*AutoHotkey v2.0.33* · function · API del registro

## Descripción

Deletes a registry key (Windows).

## Sintaxis

```ahk
RegDeleteKey KeyName
```

## Parámetros

- **KeyName** — The key.

## Valor de retorno

Nothing.

## Ejemplo

```ahk
RegDeleteKey "HKCU\Software\X"
```

## Relacionados

[`RegCreateKey`](RegCreateKey.md), [`RegDelete`](RegDelete.md)
