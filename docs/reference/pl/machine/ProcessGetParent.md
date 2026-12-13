# `ProcessGetParent`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

Polski

*AutoHotkey v2.0.33* · command · Maszyna, procesy i środowisko

## Opis

The parent PID of a process.

## Składnia

```ahk
N := ProcessGetParent(NameOrPID)
```

## Parametry

- **NameOrPID** — The target.

## Wartość zwracana

The parent PID.

## Przykład

```ahk
pp := ProcessGetParent(pid)
```

## Powiązane

[`ProcessExist`](ProcessExist.md)
