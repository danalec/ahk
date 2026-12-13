# `RegDeleteKey`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../index.md) | [한국어](../../ko/index.md) |

繁體中文

*AutoHotkey v2.0.33* · function · 登錄檔 API

## 描述

Deletes a registry key (Windows).

## 語法

```ahk
RegDeleteKey KeyName
```

## 參數

- **KeyName** — The key.

## 傳回值

Nothing.

## 範例

```ahk
RegDeleteKey "HKCU\Software\X"
```

## 相關

[`RegCreateKey`](RegCreateKey.md), [`RegDelete`](RegDelete.md)
