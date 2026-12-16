# Windows への ahk のインストール

| [English](../windows-install.md) | [Español](../es/windows-install.md) | [Português (Brasil)](../pt-BR/windows-install.md) | [Français](../fr/windows-install.md) | [Italiano](../it/windows-install.md) | [Polski](../pl/windows-install.md) | [Türkçe](../tr/windows-install.md) | [Deutsch](../de/windows-install.md) | [Русский](../ru/windows-install.md) | [日本語](windows-install.md) | [中文（简体）](../zh/windows-install.md) | [繁體中文](../zh-Hant/windows-install.md) | [한국어](../ko/windows-install.md) |

Language: 日本語


> **関連ページ:** [Windows プラットフォームガイド](../../platforms/windows.md) · [プラットフォームポータル](../../platforms.md) · [Windows レガシー (XP/7)](../../windows-legacy.md) · 他の OS: [Linux](linux-install.md) · [macOS](macos-install.md) · [FreeBSD](freebsd-install.md)

Windows（Windows 10/11 x64、Windows 11 ARM64、32 ビット Windows、レガシーの Windows XP）向けの手順ごとのインストールガイドです。

- [リリースファイルの選び方](#リリースファイルの選び方)
- [オプション 1: Winget](#オプション-1-winget)
- [オプション 2: Scoop](#オプション-2-scoop)
- [オプション 3: ポータブル ZIP アーカイブ](#オプション-3-ポータブル-zip-アーカイブ)
- [動作確認](#動作確認)
- [更新と削除](#更新と削除)
- [問題が起きたとき](#問題が起きたとき)

---

## リリースファイルの選び方

PowerShell でアーキテクチャを確認します:

```powershell
$env:PROCESSOR_ARCHITECTURE
```

[最新リリース](https://github.com/danalec/ahk/releases/latest) から、一致する ZIP（およびその `.sha256` チェックサム）をダウンロードします:

| お使いの Windows | リリースアーカイブ | 備考 |
|---|---|---|
| Windows 10 / 11（64 ビット x86_64） | `ahk-v0.9.10-x86_64-windows.zip` | C ランタイムを静的リンクする。VC++ 再頒布可能パッケージのないクリーンな Windows 10/11 で動作する |
| ARM 上の Windows 11（Snapdragon / ARM64） | `ahk-v0.9.10-aarch64-windows.zip` | 静的 CRT を持つネイティブ ARM64 バイナリ。ARM64 トランポリンが追加されるまで `DllCall` は拒否される |
| 32 ビット Windows（XP SP3 から Windows 10 32 ビットまで） | `ahk-v0.9.10-i686-windows-xp.zip` | XP SP3 のインポート下限向けにビルド。32 ビットでも 64 ビットでも任意の Windows で動作する |
| Windows XP x64 SP2 | `ahk-v0.9.10-x86_64-windows-xp.zip` | XP x64 SP2 のインポート下限向けにビルド（[windows-legacy.md](../../windows-legacy.md) を参照） |

`0.9.10` はこのページが対象としたリリースのバージョンです。以降のリリースではより新しいバージョン番号に置き換えてください。

---

## オプション 1: Winget

PowerShell または Windows Terminal を開いて実行します:

```powershell
winget install danalec.ahk
```

後でアップグレードするには `winget upgrade danalec.ahk`、削除するには `winget uninstall danalec.ahk` を実行します。

---

## オプション 2: Scoop

[Scoop](https://scoop.sh) を使っている場合:

```powershell
scoop bucket add alts https://github.com/danalec/scoop-alts
scoop install alts/ahk
```

後でアップグレードするには `scoop update ahk`、削除するには `scoop uninstall ahk` を実行します。

---

## オプション 3: ポータブル ZIP アーカイブ

1. **[最新リリース](https://github.com/danalec/ahk/releases/latest) から ZIP と `.sha256` ファイルをダウンロードします**。PowerShell 経由でもかまいません（x64 の例）:

   ```powershell
   $ver = "0.9.10"
   $file = "ahk-v$ver-x86_64-windows.zip"
   Invoke-WebRequest "https://github.com/danalec/ahk/releases/download/v$ver/$file" -OutFile $file
   Invoke-WebRequest "https://github.com/danalec/ahk/releases/download/v$ver/$file.sha256" -OutFile "$file.sha256"
   ```

2. **SHA-256 チェックサムを検証します**:

   ```powershell
   $expected = (Get-Content "$file.sha256").Split()[0].ToLower()
   $actual = (Get-FileHash $file -Algorithm SHA256).Hash.ToLower()
   if ($actual -eq $expected) { "OK" } else { throw "Checksum mismatch!" }
   ```

3. **恒久的なフォルダに展開します**（例: `%LOCALAPPDATA%\Programs\ahk`）:

   ```powershell
   $dest = "$env:LOCALAPPDATA\Programs\ahk"
   Expand-Archive -Path $file -DestinationPath $dest -Force
   ```

   実行ファイルは展開されたサブフォルダの中にあります（例: `%LOCALAPPDATA%\Programs\ahk\ahk-v0.9.10-x86_64-windows\ahk.exe`）。`ahk.exe`、`README.md`、`LICENSE` を `$dest` に直接移動してもかまいません。

4. **`$dest` をユーザーの `PATH` に追加します**（その後、新しいターミナルを開いてください）:

   ```powershell
   $userPath = [Environment]::GetEnvironmentVariable("Path", "User")
   if ($userPath -notlike "*$dest*") {
       [Environment]::SetEnvironmentVariable("Path", "$userPath;$dest", "User")
   }
   ```

---

## 動作確認

新しい PowerShell またはコマンドプロンプトのウィンドウで:

```powershell
ahk --surface | Select-Object -Last 1
'MsgBox "hello"' | ahk
```

1 つ目のコマンドはサーフェスの概要件数を出力します。2 つ目は 1 行の v2 スクリプトを実行し、`"output":["hello"]` を含む JSON レポートを出力します。

`.ahk` ファイルを実行するには:

```powershell
ahk path\to\script.ahk
ahk --dialect=v1 path\to\legacy.ahk
```

---

## 更新と削除

- **Winget:** `winget upgrade danalec.ahk` / `winget uninstall danalec.ahk`
- **Scoop:** `scoop update ahk` / `scoop uninstall ahk`
- **ポータブル ZIP:** `ahk.exe` をより新しいリリースのアーカイブで置き換えるか、`%LOCALAPPDATA%\Programs\ahk` を削除して取り除きます。

---

## 問題が起きたとき

- **Windows SmartScreen が「Windows によって PC が保護されました」と表示する。** リリースバイナリは Authenticode 署名されていません。先に `.sha256` チェックサムを検証してから、**詳細情報 → 実行** をクリックします（または PowerShell で `Unblock-File .\ahk.exe` を実行します）。
- **`ahk` が内部コマンドまたは外部コマンドとして認識されない。** 更新されたユーザー `PATH` を反映するためにターミナルを閉じて開き直すか、`ahk.exe` が `PATH` に追加したフォルダの直下にあることを確認してください。
- **Windows 11 ARM64 で `DllCall` が失敗する。** ネイティブ ARM64 の `DllCall` トランポリンはまだ実装されていません。その他の Windows の機能（GUI、ウィンドウ、入力、ホットキー、COM、レジストリ、ファイル）はすべてネイティブに動作します。今すぐ ARM64 で `DllCall` が必要なら、Windows 11 内蔵の x64 エミュレーションで `x86_64-windows` アーカイブを使ってください。
- **Windows XP または Windows 7 で実行する場合。** 実測されたインポート下限とターゲットの詳細は [windows-legacy.md](../../windows-legacy.md) を参照してください。
