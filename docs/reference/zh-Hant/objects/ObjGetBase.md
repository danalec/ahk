# `ObjGetBase`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../index.md) | [한국어](../../ko/index.md) |

繁體中文

*AutoHotkey v2.0.33* · function · 語言的物件：Array、Map 與 Func

## 描述

The base of an object: the prototype of its class.

## 語法

```ahk
ObjGetBase …
```

## 參數

the object

## 傳回值

the object of the base

## 錯誤

a value that is not an object is refused with "Expected an object but got ...".

## 範例

```ahk
FileAppend ObjGetBase({a: 1}).__Class, "*"
```
