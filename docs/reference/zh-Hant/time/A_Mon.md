# `A_Mon`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../index.md) | [한국어](../../ko/index.md) |

繁體中文

*AutoHotkey v1.1.37.02* · variable · 日期與時間

## 描述

The month of the local time of the machine. This tree answers the same two digits as `A_MM`, and not the short name of the month.

## 語法

```ahk
A_Mon 
```

## 參數

nothing; it is a variable, not a call

## 傳回值

the month, as a text of two digits

## 錯誤

the read fails when the clock of the runtime does not know the date of the machine; the write is refused.

## 範例

```ahk
FileAppend A_Mon, "*"
```
