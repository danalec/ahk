# `SoundGetVolume`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

日本語

*AutoHotkey v2.0.33* · function · サウンド

## 説明

Reads the volume of a device (0..100).

## 構文

```ahk
V := SoundGetVolume(Device)
```

## パラメータ

- **Device** — The device; omitted default.

## 戻り値

The volume.

## 例

```ahk
v := SoundGetVolume()
```

## 関連

[`SoundSetVolume`](SoundSetVolume.md), [`SoundGetMute`](SoundGetMute.md)
