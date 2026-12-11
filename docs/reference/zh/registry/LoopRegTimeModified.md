# `LoopRegTimeModified`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

中文（简体）

*AutoHotkey v2.0.33* · variable · 注册表 API

## 描述

The last-write time of the current registry key.

## 语法

```ahk
S := LoopRegTimeModified
```

## 参数

?.

## 返回值

A YYYYMMDDHH24MISS timestamp.

## 示例

```ahk
t := LoopRegTimeModified
```

## 相关

[`LoopRegKey`](LoopRegKey.md), [`FormatTime`](../time/FormatTime.md)
