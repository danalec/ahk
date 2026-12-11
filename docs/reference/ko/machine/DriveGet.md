# `DriveGet`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../index.md) |

한국어

*AutoHotkey v1.1.37.02* · command · 머신, 프로세스, 환경

## 설명

Reads a property of a drive (List/Capacity/SpaceFree/... ).

## 구문

```ahk
S := DriveGet(Cmd, Value)
```

## 매개변수

0..255.

## 반환 값

The property.

## 예제

```ahk
DriveGet("List")
```

## 관련

[`DriveGetList`](../files/DriveGetList.md), [`DriveGetCapacity`](../files/DriveGetCapacity.md)
