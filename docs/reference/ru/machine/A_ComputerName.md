# `A_ComputerName`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

Русский

*AutoHotkey v1.1.37.02* · variable · Машина, процессы и окружение

## Описание

The name of the computer, as the network sees it: the kernel, and the `HOSTNAME` of the environment when the kernel has no name.

## Синтаксис

```ahk
A_ComputerName 
```

## Параметры

nothing; it is a variable, not a call

## Возвращаемое значение

the name, as a text

## Ошибки

the read fails when neither the kernel nor the session carries the name; the write is refused.

## Пример

```ahk
FileAppend A_ComputerName, "*"
```
