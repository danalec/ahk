# macOS への ahk のインストール

| [English](../macos-install.md) | [Español](../es/macos-install.md) | [Português (Brasil)](../pt-BR/macos-install.md) | [Français](../fr/macos-install.md) | [Italiano](../it/macos-install.md) | [Polski](../pl/macos-install.md) | [Türkçe](../tr/macos-install.md) | [Deutsch](../de/macos-install.md) | [Русский](../ru/macos-install.md) | [日本語](macos-install.md) | [中文（简体）](../zh/macos-install.md) | [繁體中文](../zh-Hant/macos-install.md) | [한국어](../ko/macos-install.md) |

Language: 日本語


> **関連ページ:** [macOS プラットフォームガイド](../../platforms/macos.md) · [プラットフォームポータル](../../platforms.md) · [macOS と FreeBSD の監査](../../freebsd-macos-audit.md) · 他の OS: [Windows](windows-install.md) · [Linux](linux-install.md) · [FreeBSD](freebsd-install.md)

macOS（Apple Silicon の `aarch64`、Intel の `x86_64`、universal2 バイナリ）向けの手順ごとのインストールガイドです。

- [リリースファイルの選び方](#リリースファイルの選び方)
- [オプション 1: Homebrew](#オプション-1-homebrew)
- [オプション 2: リリースアーカイブ](#オプション-2-リリースアーカイブ)
- [デスクトップ自動化のための権限](#デスクトップ自動化のための権限)
- [任意: GUI ヘルパー (PyObjC)](#任意-gui-ヘルパー-pyobjc)
- [動作確認](#動作確認)
- [更新と削除](#更新と削除)
- [問題が起きたとき](#問題が起きたとき)

---

## リリースファイルの選び方

ターミナルでアーキテクチャを確認します:

```sh
uname -m    # arm64 (Apple Silicon) or x86_64 (Intel)
```

[最新リリース](https://github.com/danalec/ahk/releases/latest) から、一致するアーカイブ（およびその `.sha256` チェックサム）をダウンロードします:

| お使いの Mac | リリースアーカイブ | 最小 macOS |
|---|---|---|
| すべての Mac（Apple Silicon または Intel） | `ahk-v0.9.10-universal2-macos.tar.gz` | 11.0 (Apple Silicon) / 10.13 (Intel) |
| Apple Silicon（`arm64`: M1/M2/M3/M4） | `ahk-v0.9.10-aarch64-macos.tar.gz` | macOS 11.0 (Big Sur) |
| Intel（`x86_64`） | `ahk-v0.9.10-x86_64-macos.tar.gz` | macOS 10.13 (High Sierra) |

`0.9.10` はこのページが対象としたリリースのバージョンです。以降のリリースではより新しいバージョン番号に置き換えてください。

---

## オプション 1: Homebrew

```sh
brew install danalec/ahk/ahk
```

後でアップグレードするには `brew upgrade ahk`、削除するには `brew uninstall ahk` を実行します。

---

## オプション 2: リリースアーカイブ

1. **アーカイブとチェックサムをダウンロードします**（Apple Silicon と Intel Mac の両方でネイティブに動作する `universal2` を使う例）:

   ```sh
   VER=0.9.10
   FILE="ahk-v${VER}-universal2-macos.tar.gz"
   curl -LO "https://github.com/danalec/ahk/releases/download/v${VER}/${FILE}"
   curl -LO "https://github.com/danalec/ahk/releases/download/v${VER}/${FILE}.sha256"
   ```

2. **チェックサムを検証します**:

   ```sh
   shasum -a 256 -c "${FILE}.sha256"
   ```

   出力は `: OK` で終わらなければなりません。

3. **展開して `PATH` にインストールします**:

   ```sh
   mkdir -p ~/.local/opt/ahk ~/.local/bin
   tar -xzf "${FILE}" -C ~/.local/opt/ahk --strip-components=1
   ln -sf ../opt/ahk/ahk ~/.local/bin/ahk
   ```

4. **Gatekeeper の隔離属性を削除します。** リリースバイナリは Apple Developer ID で署名されていないため、拡張属性を消すまで macOS はダウンロードしたファイルを隔離します:

   ```sh
   xattr -dr com.apple.quarantine ~/.local/opt/ahk/ahk
   ```

5. **`~/.local/bin` が `PATH` に入っていることを確認します**（macOS の既定シェルである `zsh` の場合）:

   ```sh
   echo 'export PATH="$HOME/.local/bin:$PATH"' >> ~/.zshrc
   source ~/.zshrc
   ```

---

## デスクトップ自動化のための権限

純粋なスクリプト（ファイル、数学、テキスト、JSON、正規表現）の実行に追加の権限は要りません。キーやクリックを送る、グローバルなホットキーやホットストリングを登録する、`InputHook` を実行する、他のアプリケーションのウィンドウを調べる、または移動するスクリプトは、`ahk` を実行しているターミナルアプリ（Terminal、iTerm2、WezTerm など）に対する macOS のプライバシー許可を必要とします:

1. **システム設定 → プライバシーとセキュリティ → アクセシビリティ**: ターミナルアプリを有効にします（`Send`、`Click`、`WinMove`、`WinActivate`、`ControlGet*`、`AXUIElement` によるウィンドウの検査に必要）。
2. **システム設定 → プライバシーとセキュリティ → 入力監視**: ターミナルアプリを有効にします（`CGEventTap` のホットストリングとライブな `InputHook` に必要）。
3. **システム設定 → プライバシーとセキュリティ → 画面収録とシステムオーディオ録音**: スクリプトが `PixelGetColor`、`PixelSearch`、`ImageSearch` を使う場合はターミナルアプリを有効にします。

権限を付与したらターミナルを再起動してください。

---

## 任意: GUI ヘルパー (PyObjC)

macOS で `Gui` クラスを使うスクリプトは、Python 3 と `pyobjc-framework-Cocoa` で動く Cocoa ヘルパー（`crates/ahk-box/helper/ahk-gui-mac.py`）を使います。ソースからビルドする場合や、ヘルパーをバイナリの隣に置く場合は、仮想環境に PyObjC をインストールします:

```sh
python3 -m venv ~/.local/opt/ahk/venv
~/.local/opt/ahk/venv/bin/pip install pyobjc-framework-Cocoa
```

---

## 動作確認

```sh
ahk --surface | tail -n 1
echo 'MsgBox "hello"' | ahk
```

1 行目はサーフェスの概要件数を出力します。2 行目は 1 行の v2 スクリプトを実行し、`"output":["hello"]` を含む JSON レポートを出力します。

---

## 更新と削除

- **Homebrew:** `brew upgrade ahk` / `brew uninstall ahk`
- **リリースアーカイブ:** より新しいアーカイブをダウンロードして `~/.local/opt/ahk` に展開し、`xattr -dr com.apple.quarantine ~/.local/opt/ahk/ahk` を再実行します。削除するには `rm -rf ~/.local/opt/ahk ~/.local/bin/ahk` を実行します。

---

## 問題が起きたとき

- **「"ahk" は開発元を検証できないため開けません。」** `xattr -dr com.apple.quarantine "$(readlink -f "$(command -v ahk)")"` を実行します。
- **ホットキー、ホットストリング、`Send`、`WinList` が失敗する、またはウィンドウが見えない。** システム設定でターミナルに **アクセシビリティ** と **入力監視** を許可し、ターミナルを再起動します。
- **ウィンドウの常に手前、透明度（`WinSetTransparent`）、ウィンドウ領域（`WinSetRegion`）が拒否される。** macOS のアクセシビリティ（`AXUIElement`）は、他アプリケーションのウィンドウに対してこれらの属性を公開しません。[platforms.md](../../platforms.md) と [freebsd-macos-audit.md](../../freebsd-macos-audit.md) を参照してください。
