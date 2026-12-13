# `ProcessClose`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

中文（简体）

*AutoHotkey v2.0.33* · command · 机器、进程与环境

## 描述

结束一个进程；盒子发送 SIGTERM，这是请进程自己退出的礼貌信号。

## 语法

```ahk
ProcessClose NameOrPID
```

## 参数

- **NameOrPID** — The name or PID.

## 返回值

被结束的进程的 pid，不存在或无法结束时为 0

## 错误

a process of another user is a process the script cannot open, and the answer is zero and not a failure.

## 示例

```ahk
ProcessClose "firefox"
```

## 相关

[`ProcessExist`](ProcessExist.md), [`WinKill`](../gui/WinKill.md)
