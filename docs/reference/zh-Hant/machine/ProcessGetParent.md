# `ProcessGetParent`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../index.md) | [한국어](../../ko/index.md) |

繁體中文

*AutoHotkey v2.0.33* · command · 機器、行程與環境

## 描述

The parent PID of a process.

## 語法

```ahk
N := ProcessGetParent(NameOrPID)
```

## 參數

- **NameOrPID** — The target.

## 傳回值

The parent PID.

## 範例

```ahk
pp := ProcessGetParent(pid)
```

## 相關

[`ProcessExist`](ProcessExist.md)
