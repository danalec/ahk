# `SoundGetName`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../index.md) |

한국어

*AutoHotkey v2.0.33* · function · 소리

## 설명

Reads the name of a sound device.

## 구문

```ahk
S := SoundGetName(Device)
```

## 매개변수

- **Device** — The device index.

## 반환 값

The name.

## 예제

```ahk
n := SoundGetName()
```

## 관련

[`SoundGetInterface`](SoundGetInterface.md), [`SoundGetVolume`](SoundGetVolume.md)
