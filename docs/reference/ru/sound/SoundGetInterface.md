# `SoundGetInterface`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

Русский

*AutoHotkey v2.0.33* · function · Звук

## Описание

Reads an interface pointer of a sound device (Windows WASAPI).

## Синтаксис

```ahk
P := SoundGetInterface(Device, IID)
```

## Параметры

- **Device** — The device.
- **IID** — The interface id.

## Возвращаемое значение

A pointer; refuses where there is no WASAPI.

## Пример

```ahk
p := SoundGetInterface(1, "IAudioEndpointVolume")
```

## См. также

[`SoundGetName`](SoundGetName.md), [`ComObject`](../com/ComObject.md)
