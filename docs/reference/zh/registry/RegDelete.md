# `RegDelete`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

中文（简体）

*AutoHotkey v1.1.37.02* · command · 注册表 API

## 描述

从运行器自己的注册表存储里删掉一个值；键本身保留。

## 语法

```ahk
RegDelete …
```

## 参数

KeyName, ValueName

## 返回值

空文本

## 错误

"Parameter #1 of RegDelete must not be omitted in this case." when the key is left out; a key without a hive of the ten is an invalid parameter; "(2) The system cannot find the file specified." when the key is not there.

## 示例

```ahk
RegDelete "HKCU\Software\MyApp", "Setting"
```
