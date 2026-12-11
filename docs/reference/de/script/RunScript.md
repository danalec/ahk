# `RunScript`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

Deutsch

*KeySharp* · function · Der Parser und die Ausführung des Skripts

## Beschreibung

Starts a script in a new process and answers a ScriptProcess (ks).

## Syntax

```ahk
P := RunScript(Path, Args)
```

## Parameter

- **Path** — The script.
- **Args** — The arguments.

## Rückgabewert

A ScriptProcess.

## Beispiel

```ahk
p := RunScript("child.ahk")
```

## Verwandt

[`ScriptProcess`](../machine/ScriptProcess.md), [`Run`](../machine/Run.md)
