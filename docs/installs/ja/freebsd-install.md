# FreeBSD への ahk のインストール

| [English](../freebsd-install.md) | [Español](../es/freebsd-install.md) | [Português (Brasil)](../pt-BR/freebsd-install.md) | [Français](../fr/freebsd-install.md) | [Italiano](../it/freebsd-install.md) | [Polski](../pl/freebsd-install.md) | [Türkçe](../tr/freebsd-install.md) | [Deutsch](../de/freebsd-install.md) | [Русский](../ru/freebsd-install.md) | [日本語](freebsd-install.md) | [中文（简体）](../zh/freebsd-install.md) | [繁體中文](../zh-Hant/freebsd-install.md) | [한국어](../ko/freebsd-install.md) |

Language: 日本語


> **関連ページ:** [FreeBSD プラットフォームガイド](../../platforms/freebsd.md) · [プラットフォームポータル](../../platforms.md) · [macOS と FreeBSD の監査](../../freebsd-macos-audit.md) · 他の OS: [Windows](windows-install.md) · [macOS](macos-install.md) · [Linux](linux-install.md)

FreeBSD（ネイティブ X11 バックエンド）向けのインストールガイドです。FreeBSD は現在 Cargo 経由でソースからインストールし、FreeBSD 向けのビルド済みリリースアーカイブはまだ公開されていません。

- [1. 依存関係のインストール](#1-依存関係のインストール)
- [2. ahk のインストール](#2-ahk-のインストール)
- [3. 任意: プロセスメモリのための procfs のマウント](#3-任意-プロセスメモリのための-procfs-のマウント)
- [4. 動作確認](#4-動作確認)
- [更新と削除](#更新と削除)
- [FreeBSD で動くもの](#freebsd-で動くもの)

---

## 1. 依存関係のインストール

Rust ツールチェーンと、デスクトップバックエンドが実行時に動的ロードする X11 ランタイムライブラリをインストールします:

```sh
sudo pkg install rust libX11 libXtst libXext libXrandr libXi libXfixes libxkbcommon
```

スクリプトが GTK ヘルパー経由で `Gui` ウィンドウやトレイアイコンを開く場合は、Python と GTK 3 のバインディングもインストールします:

```sh
sudo pkg install python3 py311-gobject3 gtk3
```

（FreeBSD のパッケージブランチがより新しい既定の Python バージョンを使っている場合は、`py311-` の接頭辞を調整してください。）

---

## 2. ahk のインストール

### crates.io から

```sh
cargo install ahk-cli
```

`~/.cargo/bin` が `PATH` に入っていることを確認してください。

### git チェックアウトから

```sh
git clone https://github.com/danalec/ahk.git
cd ahk
cargo build --release --locked -p ahk-cli
```

バイナリは `target/release/ahk` にビルドされます。GTK の GUI/トレイヘルパーを使う予定なら、`helper/` ディレクトリ（`crates/ahk-box/helper/`）の隣にコピーします:

```sh
mkdir -p ~/.local/opt/ahk/helper ~/.local/bin
cp target/release/ahk ~/.local/opt/ahk/ahk
cp crates/ahk-box/helper/ahk-gui.py crates/ahk-box/helper/ahk-tray.py ~/.local/opt/ahk/helper/
ln -sf ../opt/ahk/ahk ~/.local/bin/ahk
```

---

## 3. 任意: プロセスメモリのための procfs のマウント

`/proc/self/mem` 経由でプロセスメモリを読むスクリプトは、`procfs` がマウントされている必要があります:

```sh
sudo mount -t procfs proc /proc
```

再起動後も維持するには、`/etc/fstab` に追加します:

```text
proc /proc procfs rw 0 0
```

---

## 4. 動作確認

```sh
ahk --surface | tail -n 1
echo 'MsgBox "hello"' | ahk
```

1 行目はサーフェスの概要件数を出力します。2 行目は 1 行の v2 スクリプトを実行し、`"output":["hello"]` を含む JSON レポートを出力します。

---

## 更新と削除

- **Cargo:** `cargo install ahk-cli --force` / `cargo uninstall ahk-cli`
- **手動インストール:** 再ビルドして `~/.local/opt/ahk/ahk` を置き換えるか、`rm -rf ~/.local/opt/ahk ~/.local/bin/ahk` を実行します。

---

## FreeBSD で動くもの

FreeBSD はネイティブ X11 バックエンドを使います:

- XTEST によるキーボードとポインタの入力
- `XGrabKey` によるルートウィンドウのホットキー
- Xlib によるウィンドウの列挙、アクティブ化、ジオメトリ、スタイル、メッセージング
- RandR 1.4/1.5 によるモニタの列挙と `XGetImage` による画面キャプチャ
- ネイティブな `dlopen`/`dlsym`（`DllCall`）
- `procfs` がマウントされている場合の `/proc/self/mem`

ホストごとの完全な内訳は [platforms.md](../../platforms.md)、[freebsd-macos-audit.md](../../freebsd-macos-audit.md)、[capabilities.md](../../capabilities.md) を参照してください。
