# `ProcessGetParent`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

中文（简体）

*AutoHotkey v2.0.33* · command · 机器、进程与环境

## 描述

The parent PID of a process.

## 语法

```ahk
N := ProcessGetParent(NameOrPID)
```

## 参数

- **NameOrPID** — The target.

## 返回值

The parent PID.

## 示例

```ahk
pp := ProcessGetParent(pid)
```

## 相关

[`ProcessExist`](ProcessExist.md)
