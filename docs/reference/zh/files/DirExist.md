# `DirExist`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

中文（简体）

*AutoHotkey v2.0.33* · command · 文件与目录操作

## 描述

回答名称或模式匹配到的第一个目录的属性。

## 语法

```ahk
A := DirExist(Path)
```

## 参数

- **Path** — A path or wildcard.

## 返回值

目录存在时是 `D`，不存在时是空文本；匹配到的是文件时不算目录。

## 错误

nothing fails.

## 示例

```ahk
x := DirExist("out")
```

## 相关

[`FileExist`](FileExist.md)
