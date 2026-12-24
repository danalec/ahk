# `ScriptProcess`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

中文（简体）

*KeySharp* · class · 机器、进程与环境

## 描述

The class of a running script process (ks): HasExited/ExitCode/ExitTime/Kill/StdOut/StdErr/StdIn.

## 语法

```ahk
P := RunScript(...)
```

## 参数

?.

## 返回值

A ScriptProcess object.

## 示例

```ahk
p := RunScript("c.ahk")
```

## 相关

[`RunScript`](../script/RunScript.md), [`HasExited`](HasExited.md), [`Kill`](Kill.md)
