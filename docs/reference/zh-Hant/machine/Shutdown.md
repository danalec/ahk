# `Shutdown`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../index.md) | [한국어](../../ko/index.md) |

繁體中文

*AutoHotkey v1.1.37.02* · command · 機器、行程與環境

## 描述

Shuts down / logs off / reboots the machine.

## 語法

```ahk
Shutdown Code
```

## 參數

- **Code** — The shutdown flags (0 logoff, 1 shutdown, 2 reboot, 4 force, 8 power-down...).

## 傳回值

Nothing.

## 範例

```ahk
Shutdown 2
```

## 相關

[`ExitApp`](../script/ExitApp.md)
