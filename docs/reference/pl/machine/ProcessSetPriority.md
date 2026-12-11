# `ProcessSetPriority`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

Polski

*AutoHotkey v2.0.33* · command · Maszyna, procesy i środowisko

## Opis

Sets the priority of a process.

## Składnia

```ahk
ProcessSetPriority Priority, NameOrPID
```

## Parametry

- **Priority** — L/B/N/A/H/R or a number.
- **NameOrPID** — The target.

## Wartość zwracana

Nothing.

## Przykład

```ahk
ProcessSetPriority "H", pid
```

## Powiązane

[`Process`](Process.md)
