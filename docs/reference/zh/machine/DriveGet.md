# `DriveGet`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

中文（简体）

*AutoHotkey v1.1.37.02* · command · 机器、进程与环境

## 描述

Reads a property of a drive (List/Capacity/SpaceFree/... ).

## 语法

```ahk
S := DriveGet(Cmd, Value)
```

## 参数

0..255.

## 返回值

The property.

## 示例

```ahk
DriveGet("List")
```

## 相关

[`DriveGetList`](../files/DriveGetList.md), [`DriveGetCapacity`](../files/DriveGetCapacity.md)
