# `GetKeySC`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

Русский

*AutoHotkey v1.1.37.02* · function · Горячие клавиши, горячие строки и ввод

## Описание

The code of the Linux input event of the key. It is the code the box writes to its own device, and not the scan code of the PC keyboard: the two numberings part company on the extended keys.

## Синтаксис

```ahk
GetKeySC …
```

## Параметры

KeyName

## Возвращаемое значение

the input event code, a number

## Ошибки

a name the tree does not know is the empty text, the way v2 answers a name it does not know.

## Пример

```ahk
sc := GetKeySC("Enter")
```
