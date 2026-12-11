# `SendEvent`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

中文（简体）

*AutoHotkey v1.1.37.02* · command · 热键、热字符串与输入

## 描述

按后端的方式发送按键。v2 的事件方式是 Windows 的方式，而本运行时只有一个键盘，因此按键走的就是 `Send` 走的键盘。

## 语法

```ahk
SendEvent …
```

## 参数

Keys

## 返回值

无返回值

## 错误

the keyboard of the backend is a Linux uinput device, and it fails on a host that is not Linux.

## 示例

```ahk
SendEvent "^a"
```
