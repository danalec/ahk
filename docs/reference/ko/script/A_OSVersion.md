# `A_OSVersion`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../index.md) |

한국어

*AutoHotkey v1.1.37.02* · variable · 파서와 스크립트 실행

## 설명

The version of the operating system of the machine: the release of the kernel, read from `/proc/sys/kernel/osrelease`.

## 구문

```ahk
A_OSVersion 
```

## 매개변수

nothing; it is a variable, not a call

## 반환 값

the version, as a text

## 오류

the read fails when the release of the kernel cannot be read; the write is refused.

## 예제

```ahk
FileAppend A_OSVersion, "*"
```
