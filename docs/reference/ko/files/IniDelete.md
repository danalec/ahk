# `IniDelete`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../index.md) |

한국어

*AutoHotkey v1.1.37.02* · command · 파일과 디렉터리 작업

## 설명

Takes a key of an ini file away. A key that is not given takes the whole section with it.

## 구문

```ahk
IniDelete …
```

## 매개변수

FileName, Section, [Key]

## 반환 값

nothing

## 오류

Error when the file cannot be written.

## 예제

```ahk
IniDelete "app.ini", "Main", "Name"
```
