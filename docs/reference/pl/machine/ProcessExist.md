# `ProcessExist`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

Polski

*AutoHotkey v2.0.33* · command · Maszyna, procesy i środowisko

## Opis

Answers whether a process is there, and with which pid; the processes of the machine are read out of /proc.

## Składnia

```ahk
PID := ProcessExist(NameOrPID)
```

## Parametry

- **NameOrPID** — The name or a PID.

## Wartość zwracana

the pid of the process, or 0 when there is none

## Błędy

a machine without /proc answers "the processes of this machine are read out of /proc, and this machine has none"; a process that is not there is zero and not a failure.

## Przykład

```ahk
if ProcessExist("firefox")
```

## Powiązane

[`ProcessClose`](ProcessClose.md), [`ProcessWait`](ProcessWait.md), [`Run`](Run.md)
