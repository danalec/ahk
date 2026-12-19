# Linux への ahk のインストール

| [English](../linux-install.md) | [Español](../es/linux-install.md) | [Português (Brasil)](../pt-BR/linux-install.md) | [Français](../fr/linux-install.md) | [Italiano](../it/linux-install.md) | [Polski](../pl/linux-install.md) | [Türkçe](../tr/linux-install.md) | [Deutsch](../de/linux-install.md) | [Русский](../ru/linux-install.md) | [日本語](linux-install.md) | [中文（简体）](../zh/linux-install.md) | [繁體中文](../zh-Hant/linux-install.md) | [한국어](../ko/linux-install.md) |

Language: 日本語


> **関連ページ:** [Linux プラットフォームガイド](../../platforms/linux.md) · [プラットフォームポータル](../../platforms.md) · [デスクトップバックエンド](../../design/ja/desktop-backend.md) · 他の OS: [Windows](windows-install.md) · [macOS](macos-install.md) · [FreeBSD](freebsd-install.md)

ディストリビューションの系統ごとに整理した、`ahk` コマンドの Linux への手順ごとのインストールガイドです。ここにあることに必要なのはターミナルだけです。

このページのすべてのコマンドは、挙げている各ディストリビューションのクリーンなシステム上で、リリース 0.9.13 のパッケージに対して実行しました。一覧は最後にあります: [測定環境](#測定環境)。

- [入手できるもの](#入手できるもの)
- [ステップ 0: 実行環境の確認](#ステップ-0-実行環境の確認)
- [Debian と Ubuntu: deb パッケージ](#debian-と-ubuntu-deb-パッケージ)
- [Linux Mint の手順: deb パッケージ](#linux-mint-の手順-deb-パッケージ)
- [Fedora, Red Hat, Rocky Linux, AlmaLinux, CentOS Stream: rpm パッケージ](#fedora-red-hat-rocky-linux-almalinux-centos-stream-rpm-パッケージ)
- [openSUSE Leap と Tumbleweed: rpm パッケージ](#opensuse-leap-と-tumbleweed-rpm-パッケージ)
- [Arch Linux, Manjaro, EndeavourOS: AUR](#arch-linux-manjaro-endeavouros-aur)
- [その他のディストリビューション: ポータブルアーカイブ](#その他のディストリビューション-ポータブルアーカイブ)
- [動作確認](#動作確認)
- [更新と削除](#更新と削除)
- [問題が起きたとき](#問題が起きたとき)
- [測定環境](#測定環境)

---

## 入手できるもの

`ahk` は 1 つのコマンドです。Windows 向けの同名プログラムの言語である AutoHotkey のスクリプトを、Linux 上で実行します。スクリプトは文字を入力し、クリックし、画面を読み、ホットキーのためにキーボードを監視し、独自のウィンドウを開けます。[language-guide.md](../../language-guide.md) が言語で、[runner-and-report.md](../../runner-and-report.md) がコマンドです。

ディストリビューションのパッケージは、4 つのものをディスクに置きます:

| 何を | .deb の場合の場所 | .rpm の場合の場所 |
|---|---|---|
| `ahk` コマンド | バイナリへのリンクである `/usr/bin/ahk` | 同じ |
| バイナリ、およびスクリプトのウィンドウとトレイを描く 2 つのプログラム | `/usr/lib/ahk/ahk` と `/usr/lib/ahk/helper/` | `/usr/libexec/ahk/ahk` と `/usr/libexec/ahk/helper/` |
| アプリケーションメニューの項目、およびアイコン | `/usr/share/applications/ahk.desktop` と `/usr/share/icons/hicolor/` | 同じ |
| README とライセンス | `/usr/share/doc/ahk/` | `/usr/share/doc/ahk/` と `/usr/share/licenses/ahk/` |

パッケージはさらに、スクリプトがデスクトップに触れるときに必要になるライブラリ — ウィンドウを描く Python と GTK、キーボードとポインタのための X11 のライブラリ — をインストールするようパッケージマネージャに要求します。そのため、ウィンドウを開くスクリプトはインストールの直後から動作します。

## ステップ 0: 実行環境の確認

ターミナルを開いて、次の 2 行を入力します:

```sh
cat /etc/os-release      # the name of your distribution, and its version
uname -m                 # the kind of processor: x86_64, or aarch64
```

2 つの答えが、どのファイルをダウンロードするかを決めます。1 つ目はディストリビューションの名前です（1 行目の答えの `PRETTY_NAME`）。2 つ目はプロセッサです。`x86_64` と答えるマシンは、名前に `x86_64` を持つファイルを取り、`aarch64` と答えるマシン — 小型ボードや一部のノート PC にある ARM のプロセッサ — は `aarch64` を持つファイルを取ります。

次にリリースのページを開きます:

https://github.com/danalec/ahk/releases/latest

そして **Assets** を展開します。お使いのディストリビューションが求めるファイルはこれです:

| お使いのディストリビューション | `x86_64` | `aarch64` (ARM64) |
|---|---|---|
| Debian, Ubuntu, Linux Mint | `ahk-v0.9.13-x86_64-linux-gnu.deb` | `ahk-v0.9.13-aarch64-linux-gnu.deb` |
| Fedora, Red Hat, Rocky Linux, AlmaLinux, CentOS Stream, openSUSE | `ahk-v0.9.13-x86_64-linux-gnu.rpm` | `ahk-v0.9.13-aarch64-linux-gnu.rpm` |
| Arch Linux, Manjaro, EndeavourOS | なし: [Arch の節](#arch-linux-manjaro-endeavouros-aur) を参照 | なし: [Arch の節](#arch-linux-manjaro-endeavouros-aur) を参照 |
| その他のディストリビューション | `ahk-v0.9.13-x86_64-linux-gnu.tar.gz` | `ahk-v0.9.13-aarch64-linux-gnu.tar.gz` |

各ファイルの隣には、名前が `.sha256` で終わる 2 つ目のファイルがあります。1 つ目のチェックサムで、ダウンロードが完全かどうかを確認する方法です。

`0.9.13` はこのページが対象としたリリースのバージョンです。より新しいリリースでは名前がより新しい番号を持ち、下のコマンドもその番号で同じです。

## Debian と Ubuntu: deb パッケージ

これは、まだサポートされているすべての Debian と Ubuntu のパッケージです。Linux Mint には、このすぐ後に専用の節があります。

1. **パッケージとそのチェックサムをダウンロードします**。リリースのページから、またはターミナルから:

   ```sh
   wget https://github.com/danalec/ahk/releases/download/v0.9.13/ahk-v0.9.13-x86_64-linux-gnu.deb
   wget https://github.com/danalec/ahk/releases/download/v0.9.13/ahk-v0.9.13-x86_64-linux-gnu.deb.sha256
   ```

   `wget: command not found` はマシンに `wget` がないことを意味します。`sudo apt install wget` で入ります。`curl -LO` に同じアドレスを続ければ、`curl` があるマシンで同じことができます。

2. **ダウンロードを確認します。** 2 つのファイルがあるフォルダで:

   ```sh
   sha256sum -c ahk-v0.9.13-x86_64-linux-gnu.deb.sha256
   ```

   答えは `ahk-v0.9.13-x86_64-linux-gnu.deb: OK` でなければなりません。それ以外は、公開されたものとは別のファイルであることを意味します。もう一度ダウンロードしてください。

3. **インストールします:**

   ```sh
   sudo apt install ./ahk-v0.9.13-x86_64-linux-gnu.deb
   ```

   `sudo` がパスワードを尋ねます。名前の前の `./` が、ファイルがリポジトリではなくディスク上にあることを apt に伝えます。これがないと、apt はパッケージが見つからないと言います。次に apt は、インストールしようとしているもの — パッケージと、推奨するライブラリ — を示し、続行するか尋ねます。Enter を押してください。

4. **[動作確認](#動作確認) のとおりに確認します。**

## Linux Mint の手順: deb パッケージ

Linux Mint は中身が Ubuntu です — Linux Mint 22 は Ubuntu 24.04 でできており、Linux Mint 21 は Ubuntu 22.04 です — そして Linux Mint Debian Edition は Debian です。どれも同じ `.deb` を使います。パッケージは前の節のものです。変わるのはそこに至る手順で、Mint ではその半分がクリックです。

Linux Mint は `x86_64` プロセッサ向けに公開されているので、Mint では名前に `x86_64` を持つファイルです。

1. **ブラウザでダウンロードします。** Firefox（画面下部のパネルの最初のアイコン）を開き、次に進みます:

   https://github.com/danalec/ahk/releases/latest

   **Assets** を展開し、次の 2 つの名前を順にクリックします:

   ```
   ahk-v0.9.13-x86_64-linux-gnu.deb
   ahk-v0.9.13-x86_64-linux-gnu.deb.sha256
   ```

   各クリックがファイルを保存します。どちらもダウンロードのフォルダに入ります。ブラウザで変更していなければ `/home/<your name>/Downloads` です。

2. **ターミナルを開きます。** `Ctrl+Alt+T` を押すか、メニューを開いて **Accessories** に進み、**Terminal** をクリックします。

3. **ダウンロードのフォルダに移動します:**

   ```sh
   cd ~/Downloads
   ```

   `~` はユーザーのフォルダ `/home/<your name>` なので、これは `cd /home/<your name>/Downloads` と同じです。

4. **2 つのファイルがあり、ダウンロードが完全であることを確認します:**

   ```sh
   ls ahk-*
   sha256sum -c ahk-v0.9.13-x86_64-linux-gnu.deb.sha256
   ```

   1 行目が 2 つのファイルを一覧します。2 行目は `ahk-v0.9.13-x86_64-linux-gnu.deb: OK` と答えるはずです。それ以外はダウンロードが完了していないことを意味し、ページでもう一度ファイルをクリックすれば直ります。

5. **パッケージをインストールします:**

   ```sh
   sudo apt install ./ahk-v0.9.13-x86_64-linux-gnu.deb
   ```

   `sudo` が尋ねるパスワードはログインに使うもので、入力中は画面に何も表示されません。これは正常です。入力して Enter を押してください。次に apt は、インストールしようとしているもの — パッケージと、推奨するライブラリ — を一覧し、`Do you want to continue? [Y/n]` で終わります。Enter を押してください。

6. **同じターミナルで試します:**

   ```sh
   ahk --surface | tail -n 1
   echo 'MsgBox "hello"' | ahk
   ```

   1 つ目は、ランナーが持つ名前を数えた 1 行を出力します。2 つ目は 1 行のスクリプトを実行し、`"output":["hello"]` が `MsgBox` のテキストである JSON のレポートを出力します。

7. **自分のスクリプトを実行します。** テキストエディタを開き、この 1 行を書いて、ドキュメントのフォルダ（`/home/<your name>/Documents`）に `hello.ahk` として保存します:

   ```
   MsgBox "hello from a file"
   ```

   そして実行します:

   ```sh
   ahk ~/Documents/hello.ahk
   ```

   画面のレポートは `"output":["hello from a file"]` と言います。

8. **メニュー。** アプリケーションのメニューに `ahk` の項目ができました（メニューで `ahk` を検索します）。これはコマンドが入力されるスクリプトを待つターミナルを開くもので、望むものではありません。閉じて、前のステップのようにターミナルからスクリプトを実行してください。

更新するには、より新しいリリースのファイルでステップ 1 と 5 をやり直します。削除するには `sudo apt remove ahk` を実行します。

## Fedora, Red Hat, Rocky Linux, AlmaLinux, CentOS Stream: rpm パッケージ

これは Fedora、Red Hat Enterprise Linux 9 と 10、Rocky Linux と AlmaLinux、CentOS Stream のパッケージです。

1. **パッケージとそのチェックサムをダウンロードします:**

   ```sh
   wget https://github.com/danalec/ahk/releases/download/v0.9.13/ahk-v0.9.13-x86_64-linux-gnu.rpm
   wget https://github.com/danalec/ahk/releases/download/v0.9.13/ahk-v0.9.13-x86_64-linux-gnu.rpm.sha256
   ```

2. **ダウンロードを確認します:**

   ```sh
   sha256sum -c ahk-v0.9.13-x86_64-linux-gnu.rpm.sha256
   ```

   答えは `ahk-v0.9.13-x86_64-linux-gnu.rpm: OK` でなければなりません。

3. **インストールします:**

   ```sh
   sudo dnf install ./ahk-v0.9.13-x86_64-linux-gnu.rpm
   ```

   `sudo` がパスワードを尋ね、`dnf` が続行するか尋ねます。`y` を押してから Enter を押してください。

4. **[動作確認](#動作確認) のとおりに確認します。**

パッケージはリポジトリの鍵で署名されていません。`dnf` はパスで渡されたパッケージを、そのことについて尋ねずにインストールします。ファイルが公開されたものであることを言うのはチェックサムです。

## openSUSE Leap と Tumbleweed: rpm パッケージ

openSUSE は同じ `.rpm` を `zypper` でインストールします。3 番目のステップの 2 つのオプションが、あなたの代わりにことを言います。`--allow-unsigned-rpm` は、署名されていないパッケージを `zypper` が（そう言わない限り）拒否するため。`--recommends` は、`zypper` がパッケージの推奨を飛ばすように設定できるためで、このパッケージが推奨するものはスクリプトのウィンドウを描くものです。

1. **パッケージとそのチェックサムをダウンロードします:**

   ```sh
   wget https://github.com/danalec/ahk/releases/download/v0.9.13/ahk-v0.9.13-x86_64-linux-gnu.rpm
   wget https://github.com/danalec/ahk/releases/download/v0.9.13/ahk-v0.9.13-x86_64-linux-gnu.rpm.sha256
   ```

2. **ダウンロードを確認します:**

   ```sh
   sha256sum -c ahk-v0.9.13-x86_64-linux-gnu.rpm.sha256
   ```

   答えは `ahk-v0.9.13-x86_64-linux-gnu.rpm: OK` でなければなりません。

3. **インストールします:**

   ```sh
   sudo zypper install --recommends --allow-unsigned-rpm ./ahk-v0.9.13-x86_64-linux-gnu.rpm
   ```

   `sudo` がパスワードを尋ね、`zypper` が要約 — パッケージと、その中でもスクリプトのウィンドウを描く Python と GTK — を示して続行するか尋ねます。`y` を押してから Enter を押してください。

4. **[動作確認](#動作確認) のとおりに確認します。**

パッケージはリポジトリの鍵で署名されておらず、オプションがそれを承知していると述べます。ファイルが公開されたものであることを言うのはチェックサムです。`--recommends` は、推奨がもともと守られるデスクトップでは何も変えません。推奨を切っているのは openSUSE のコンテナイメージで、このページはその 1 つで測定しました。

## Arch Linux, Manjaro, EndeavourOS: AUR

手でダウンロードするものはありません。パッケージは Arch User Repository に `ahk` という名前で入っており、リリースのアーカイブを取得してインストールします。

AUR のヘルパーを使わない方法:

```sh
sudo pacman -S --needed git base-devel
git clone https://aur.archlinux.org/ahk.git
cd ahk
makepkg -si
```

`makepkg -si` がパッケージをビルドしてインストールします。パスワードと、続行するかどうかを尋ねます。

AUR のヘルパーをすでに使っているなら、そのヘルパー自身のコマンドが同じパッケージをインストールします（`yay` なら `yay -S ahk`。他のヘルパーのコマンドはそのヘルパーのものです）。

AUR のパッケージはコマンドを `/usr/bin/ahk` にインストールし、ウィンドウとトレイを描く 2 つのプログラムをバイナリの隣に置きます。そしてそれらのために Python と GTK を推奨します。スクリプトの `Gui` はその 2 つを必要とし、`sudo pacman -S --needed python-gobject gtk3` で入ります。

AUR のパッケージはこのページより 1 リリース遅れることがあります。そのバージョンはパッケージのページにあります:
https://aur.archlinux.org/packages/ahk

## その他のディストリビューション: ポータブルアーカイブ

アーカイブはバイナリ、その `helper/` フォルダ、README とライセンスを持っています。インストールされているものは要らず、何もそれをインストールしません。自分のフォルダに展開し、コマンドを自分のパスにリンクします。Nix と、Linux 上の Homebrew の利用者には独自の方法があります。README がそれを述べています。

1. **アーカイブとそのチェックサムをダウンロードします:**

   ```sh
   wget https://github.com/danalec/ahk/releases/download/v0.9.13/ahk-v0.9.13-x86_64-linux-gnu.tar.gz
   wget https://github.com/danalec/ahk/releases/download/v0.9.13/ahk-v0.9.13-x86_64-linux-gnu.tar.gz.sha256
   ```

2. **ダウンロードを確認します:**

   ```sh
   sha256sum -c ahk-v0.9.13-x86_64-linux-gnu.tar.gz.sha256
   ```

3. **展開し、コマンドをリンクします:**

   ```sh
   mkdir -p ~/.local/opt/ahk ~/.local/bin
   tar -xzf ahk-v0.9.13-x86_64-linux-gnu.tar.gz -C ~/.local/opt/ahk --strip-components=1
   ln -s ../opt/ahk/ahk ~/.local/bin/ahk
   ```

   スクリプトのウィンドウとトレイを描く 2 つのプログラムは、バイナリの隣の `~/.local/opt/ahk/helper/` にあり、ランナーはそこを探します。フォルダはそのままにし、バイナリを移動するのではなくリンクしてください。

4. **コマンドがパスに入っていることを確認します。** ほとんどのディストリビューションは、次にログインしたときに `~/.local/bin` をパスに入れます。開いているターミナルで使うには:

   ```sh
   export PATH="$HOME/.local/bin:$PATH"
   ```

5. **[動作確認](#動作確認) のとおりに確認します。**

## 動作確認

ターミナルで:

```sh
ahk --surface | tail -n 1
```

これは、ランナーが持つ言語の名前を数えた 1 行を出力し、バイナリがあなたのマシンで動く証拠です。

次に 1 行のスクリプトを実行します:

```sh
echo 'MsgBox "hello"' | ahk
```

引用符の間のテキストがスクリプトとして入り、ランナーは画面に JSON のレポートで答えます。レポートの中で、`"output":["hello"]` はスクリプトが `MsgBox` で書いたテキストです。コマンドは AutoHotkey のスクリプトを実行し、レポートは何が起きたかを伝える方法です。[runner-and-report.md](../../runner-and-report.md) が残りの読み方を述べています。

インストールされているバージョンを知るには:

```sh
dpkg -l ahk          # Debian, Ubuntu, Linux Mint
rpm -q ahk           # Fedora, RHEL, Rocky, Alma, openSUSE
```

## 更新と削除

更新するには、より新しいリリースのパッケージをダウンロードし、同じ方法でインストールします。パッケージマネージャがそこにあるバージョンを置き換えます。

削除するには:

```sh
sudo apt remove ahk          # Debian, Ubuntu, Linux Mint
sudo dnf remove ahk          # Fedora, RHEL, Rocky, Alma
sudo zypper remove ahk       # openSUSE
sudo pacman -R ahk           # Arch, Manjaro, EndeavourOS
```

ポータブルアーカイブの場合、削除はフォルダ（`rm -r ~/.local/opt/ahk`）とリンク（`rm ~/.local/bin/ahk`）を消すことです。

## 問題が起きたとき

**`E: Unable to locate package ./ahk-v0.9.13-...`**、または apt がパッケージを見つけられない。ファイル名の前に `./` がないか、ターミナルがダウンロードのフォルダにいません（ファイルがブラウザから来たなら `cd ~/Downloads`）。

**`package architecture (amd64) does not match system (arm64)`**、またはその逆。ファイルが別の種類のプロセッサ向けです。`uname -m` が何と答えるかを見て、その語を名前に持つファイルを取ってください。

**`nothing provides glibc >= 2.31 needed by ahk`**、または `dpkg` がパッケージは `libc6 (>= 2.31)` に依存しておりインストールされないと言う。システムがバイナリより古いのです。まだサポートされているリリースはどれも必要な glibc を伴っており、より古いものは伴いません。そのようなシステムでは、README が述べるように Nix とソースからのビルドが方法です。

**`ahk: command not found`**、ポータブルアーカイブの後。`~/.local/bin` がこのターミナルのパスに入っていません。`export PATH="$HOME/.local/bin:$PATH"` の行がそれを入れ、ほとんどのディストリビューションでは新しいログインがそうします。

**ウィンドウを開くスクリプトが `the window helper stopped answering` で止まる。** ランナーはウィンドウを描くプログラムを見つけましたが、そのプログラムが続けられませんでした。グラフィカルセッションがない（`ssh` 越しのターミナル、またはデスクトップのないマシン）か、プログラムを構成するライブラリがインストールされていません。2 つ目は Python と GTK のパッケージで直ります:

```sh
sudo apt install python3-gi gir1.2-gtk-3.0      # Debian, Ubuntu, Linux Mint
sudo dnf install python3-gobject gtk3           # Fedora, RHEL, Rocky, Alma
sudo zypper install --recommends --allow-unsigned-rpm ./ahk-v0.9.13-x86_64-linux-gnu.rpm   # openSUSE
```

openSUSE ではコマンドは再度のインストールです。`--recommends` を付けると、リリースの Python のバージョンで名前が変わる Python と GTK のパッケージ（これを測定したときは Leap 16.1 と Tumbleweed で `python313-gobject`）と、Python が探す GTK のファイル（`typelib-1_0-Gtk-3_0`）を持ってきます。

**スクリプトが `a window is a Windows window, and this desktop does not make one` で止まる。** バイナリが 1 つだけです。隣にあるべき `helper/` フォルダがなく、これはバイナリをアーカイブから単独でコピーしたときに起きます。パッケージをインストールするか、`helper/` フォルダをバイナリの隣に戻してください。

## 測定環境

各パッケージは以下の各システムのクリーンなコンテナにインストールし、その中でバイナリを実行し、2 つのヘルパーがバイナリの隣にあることを確認し、パッケージマネージャがパッケージの推奨するもの（Python と GTK。Debian 13、Fedora 43、Rocky Linux 10、openSUSE で確認）をインストールしました。どれでも `ahk --surface` の答えは 843 の名前を数える行でした。

| システム | その glibc | パッケージ |
|---|---|---|
| Debian 12 (bookworm) と 13 (trixie) | 2.36, 2.41 | deb パッケージ |
| Ubuntu 22.04, 24.04, 25.10, 26.04 | 2.35, 2.39, 2.42, 2.43 | deb パッケージ |
| Linux Mint 22.3（Mint のイメージ、中身は Ubuntu 24.04） | 2.39 | deb パッケージ |
| Fedora 43 | 2.42 | rpm パッケージ |
| Rocky Linux 9 と 10, AlmaLinux 10 | 2.34, 2.39, 2.39 | rpm パッケージ |
| openSUSE Leap 16.1 と Tumbleweed | 2.40, 2.44 | rpm パッケージ |
| Arch Linux（現在のイメージのコンテナ） | 2.44 | AUR のパッケージ `ahk` |

Debian 13、Fedora 43、Linux Mint 22.3 では、このページのすべてのコマンドをここにあるとおりに入力しました。ダウンロード、チェックサムの確認、インストール、`dpkg -l ahk` または `rpm -q ahk`、コマンドに入力したスクリプトとファイルから実行したスクリプト、そして削除です。手順はデスクトップのないターミナルから行ったので、`ahk --surface` は答え、1 行のスクリプトは答え、ウィンドウを描くプログラムは起動しました — そしてグラフィカルセッションがないところでそうなるように、止まりました（[問題が起きたとき](#問題が起きたとき)）。どのシステムでもウィンドウ自体は描かれず、Mint の節のクリックはそのデスクトップのもので、コンテナにはありません。

Arch の方法は、AUR に公開されているパッケージに対して、Arch のクリーンなコンテナで測定しました。パッケージのページの `git clone`、`makepkg -si`、そしてインストールは `ahk 0.9.13-1` と答え、2 つのヘルパーは `/usr/lib/ahk` の下のバイナリの隣にあり、バイナリは動きました。コマンドは [AUR の wiki](https://wiki.archlinux.org/title/Arch_User_Repository) のものです。AUR のヘルパー（`yay -S ahk`）はここでは実行せず、パッケージが挙げる任意のパッケージ（`python-gobject`、`gtk3`）は同じ Arch で証明しました。それらがあれば、ウィンドウを描くプログラムが起動します。
