# 在 Linux 上安裝 ahk

| [English](../linux-install.md) | [Español](../es/linux-install.md) | [Português (Brasil)](../pt-BR/linux-install.md) | [Français](../fr/linux-install.md) | [Italiano](../it/linux-install.md) | [Polski](../pl/linux-install.md) | [Türkçe](../tr/linux-install.md) | [Deutsch](../de/linux-install.md) | [Русский](../ru/linux-install.md) | [日本語](../ja/linux-install.md) | [中文（简体）](../zh/linux-install.md) | [繁體中文](linux-install.md) | [한국어](../ko/linux-install.md) |

Language: 繁體中文


> **相關頁面：** [Linux 平台指南](../../platforms/linux.md) · [平台總覽](../../platforms.md) · [桌面後端](../../design/zh-Hant/desktop-backend.md) · 其他作業系統：[Windows](windows-install.md) · [macOS](macos-install.md) · [FreeBSD](freebsd-install.md)

`ahk` 命令的 Linux 逐步安裝指南，依發行版家族編排。這裡的一切都只需要
一個終端機。

本頁的每個命令都在它所提及的每個發行版的乾淨系統上、對 0.9.15 發行的
套件執行過。清單在最後：[量測環境](#量測環境)。

- [你會得到什麼](#你會得到什麼)
- [步驟 0：確認你正在執行什麼](#步驟-0確認你正在執行什麼)
- [Debian 與 Ubuntu 的 .deb](#debian-與-ubuntu-的-deb)
- [Linux Mint 逐步安裝：.deb](#linux-mint-逐步安裝deb)
- [Fedora, Red Hat, Rocky Linux, AlmaLinux, CentOS Stream 的 .rpm](#fedora-red-hat-rocky-linux-almalinux-centos-stream-的-rpm)
- [openSUSE Leap 與 Tumbleweed 的 .rpm](#opensuse-leap-與-tumbleweed-的-rpm)
- [Arch Linux, Manjaro 與 EndeavourOS 的 AUR](#arch-linux-manjaro-與-endeavouros-的-aur)
- [其他任何發行版：可攜式封存檔](#其他任何發行版可攜式封存檔)
- [檢查是否可用](#檢查是否可用)
- [更新與移除](#更新與移除)
- [發生問題時](#發生問題時)
- [量測環境](#量測環境)

---

## 你會得到什麼

`ahk` 就是一個命令。它在 Linux 上執行 AutoHotkey 的腳本——那是 Windows 上
同名程式的語言：腳本可以打字、點擊、讀取螢幕、監看鍵盤以等待熱鍵，並開啟
自己的視窗。[language-guide.md](../../language-guide.md) 講的是語言，
[runner-and-report.md](../../runner-and-report.md) 講的是命令。

你的發行版套件會在磁碟上放置四樣東西：

| 項目 | 使用 .deb 時的位置 | 使用 .rpm 時的位置 |
|---|---|---|
| `ahk` 命令 | `/usr/bin/ahk`，指向二進位檔的連結 | 相同 |
| 二進位檔，以及繪製腳本視窗與托盤的兩個程式 | `/usr/lib/ahk/ahk` 與 `/usr/lib/ahk/helper/` | `/usr/libexec/ahk/ahk` 與 `/usr/libexec/ahk/helper/` |
| 應用程式選單項目與圖示 | `/usr/share/applications/ahk.desktop` 與 `/usr/share/icons/hicolor/` | 相同 |
| README 與授權條款 | `/usr/share/doc/ahk/` | `/usr/share/doc/ahk/` 與 `/usr/share/licenses/ahk/` |

套件也會要求套件管理器安裝腳本在接觸桌面時所需的程式庫——繪製視窗的
Python 與 GTK，以及供鍵盤與指標使用的 X11 程式庫——因此開啟視窗的腳本
在安裝後就能立刻運作。

## 步驟 0：確認你正在執行什麼

開啟終端機並輸入這兩行：

```sh
cat /etc/os-release      # the name of your distribution, and its version
uname -m                 # the kind of processor: x86_64, or aarch64
```

兩個答案決定要下載哪個檔案。第一個是發行版的名稱（第一行答案中的
`PRETTY_NAME`）。第二個是處理器：回答 `x86_64` 的機器採用名稱中含
`x86_64` 的檔案；回答 `aarch64` 的機器——ARM 處理器，見於小型單板電腦
與少數筆記型電腦——則採用含 `aarch64` 的檔案。

然後開啟發行頁面：

https://github.com/danalec/ahk/releases/latest

並展開 **Assets**。這是你的發行版要的檔案：

| 你的發行版 | `x86_64` | `aarch64`（ARM64） |
|---|---|---|
| Debian、Ubuntu、Linux Mint | `ahk-v0.9.15-x86_64-linux-gnu.deb` | `ahk-v0.9.15-aarch64-linux-gnu.deb` |
| Fedora、Red Hat、Rocky Linux、AlmaLinux、CentOS Stream、openSUSE | `ahk-v0.9.15-x86_64-linux-gnu.rpm` | `ahk-v0.9.15-aarch64-linux-gnu.rpm` |
| Arch Linux、Manjaro、EndeavourOS | 無：請見 [Arch 一節](#arch-linux-manjaro-與-endeavouros-的-aur) | 無：請見 [Arch 一節](#arch-linux-manjaro-與-endeavouros-的-aur) |
| 任何其他發行版 | `ahk-v0.9.15-x86_64-linux-gnu.tar.gz` | `ahk-v0.9.15-aarch64-linux-gnu.tar.gz` |

每個檔案旁邊都有一個名稱以 `.sha256` 結尾的第二個檔案：那是前者的
校驗和，用來檢查下載是否完整。

`0.9.15` 是撰寫本頁時所依據的發行版本。在較新的發行中，名稱會帶有較新的
號碼，而下面的命令只要換成該號碼即可。

## Debian 與 Ubuntu 的 .deb

這是所有仍受支援的 Debian 與 Ubuntu 的套件。Linux Mint 在緊接本節之後
有自己的一節。

1. **下載套件與它的校驗和**，可從發行頁面，或從終端機：

   ```sh
   wget https://github.com/danalec/ahk/releases/download/v0.9.15/ahk-v0.9.15-x86_64-linux-gnu.deb
   wget https://github.com/danalec/ahk/releases/download/v0.9.15/ahk-v0.9.15-x86_64-linux-gnu.deb.sha256
   ```

   `wget: command not found` 表示機器上沒有 `wget`：`sudo apt install wget`
   可以把它裝上。在有 `curl` 的機器上，改用 `curl -LO` 接上同一個位址，
   效果相同。

2. **檢查下載。** 在兩個檔案所在的資料夾中：

   ```sh
   sha256sum -c ahk-v0.9.15-x86_64-linux-gnu.deb.sha256
   ```

   答案必須是 `ahk-v0.9.15-x86_64-linux-gnu.deb: OK`。其他任何結果都表示
   這個檔案不是當時發佈的那一個：請重新下載。

3. **安裝它：**

   ```sh
   sudo apt install ./ahk-v0.9.15-x86_64-linux-gnu.deb
   ```

   `sudo` 會要求你的密碼。名稱前面的 `./` 告訴 apt 這個檔案在你的磁碟上，
   而不在軟體庫中；少了它，apt 會說找不到套件。接著 apt 會顯示它即將安裝
   的內容——套件本身，以及它建議的程式庫——並詢問是否繼續：按 Enter。

4. **檢查它**，方式見[檢查是否可用](#檢查是否可用)。

## Linux Mint 逐步安裝：.deb

Linux Mint 底層就是 Ubuntu——Linux Mint 22 由 Ubuntu 24.04 構成，
Linux Mint 21 則由 Ubuntu 22.04 構成——而 Linux Mint Debian Edition 則是
Debian：它們全都採用同一個 `.deb`。套件就是上一節的那一個；改變的是抵達
的路徑，因為在 Mint 上有一半是點擊。

Linux Mint 是為 `x86_64` 處理器發佈的，所以在 Mint 上要選名稱中含
`x86_64` 的檔案。

1. **在瀏覽器中下載。** 開啟 Firefox（面板上的第一個圖示，位於螢幕底部）
   並前往：

   https://github.com/danalec/ahk/releases/latest

   展開 **Assets**，然後依序點擊這兩個名稱：

   ```
   ahk-v0.9.15-x86_64-linux-gnu.deb
   ahk-v0.9.15-x86_64-linux-gnu.deb.sha256
   ```

   每次點擊都會儲存一個檔案。兩者都會存到你的下載資料夾，除非你在瀏覽器中
   改過，否則那是 `/home/<your name>/Downloads`。

2. **開啟終端機。** 按 `Ctrl+Alt+T`，或開啟選單，前往**附屬應用程式**，
   然後點擊**終端機**。

3. **前往下載資料夾**：

   ```sh
   cd ~/Downloads
   ```

   `~` 是你的使用者資料夾 `/home/<your name>`，所以這等同於
   `cd /home/<your name>/Downloads`。

4. **確認兩個檔案都在，且下載完整**：

   ```sh
   ls ahk-*
   sha256sum -c ahk-v0.9.15-x86_64-linux-gnu.deb.sha256
   ```

   第一行會列出這兩個檔案。第二行必須回答
   `ahk-v0.9.15-x86_64-linux-gnu.deb: OK`；其他任何結果都表示下載沒有完成，
   在頁面上再點一次該檔案即可修正。

5. **安裝套件**：

   ```sh
   sudo apt install ./ahk-v0.9.15-x86_64-linux-gnu.deb
   ```

   `sudo` 要求的密碼就是你登入時用的那一個，輸入時螢幕上不會顯示任何
   東西：這是正常的，輸入後按 Enter。接著 apt 會列出它即將安裝的內容——
   套件本身，以及它建議的程式庫——並以 `Do you want to continue? [Y/n]`
   結尾：按 Enter。

6. **在同一個終端機中試一試**：

   ```sh
   ahk --surface | tail -n 1
   echo 'MsgBox "hello"' | ahk
   ```

   第一個會印出一行，計算執行器所帶有的名稱數量。第二個會執行一行腳本，
   並印出 JSON 報告，其中 `"output":["hello"]` 就是 `MsgBox` 的文字。

7. **執行你自己的腳本。** 開啟你的文字編輯器，寫下這一行，並將它存成
   文件資料夾（`/home/<your name>/Documents`）中的 `hello.ahk`：

   ```
   MsgBox "hello from a file"
   ```

   然後執行它：

   ```sh
   ahk ~/Documents/hello.ahk
   ```

   螢幕上的報告會顯示 `"output":["hello from a file"]`。

8. **選單。** 應用程式選單現在有一個 `ahk` 項目（在選單中搜尋 `ahk`）。
   它會開啟一個終端機，命令在其中等待你輸入腳本，而這不是你想要的：
   關掉它，改照上一步的方式從終端機執行你的腳本。

更新時，用較新發行的檔案再做一次步驟 1 與 5。
移除：`sudo apt remove ahk`。

## Fedora, Red Hat, Rocky Linux, AlmaLinux, CentOS Stream 的 .rpm

這是 Fedora、Red Hat Enterprise Linux 9 與 10、Rocky Linux 與 AlmaLinux，
以及 CentOS Stream 的套件。

1. **下載套件與它的校驗和**：

   ```sh
   wget https://github.com/danalec/ahk/releases/download/v0.9.15/ahk-v0.9.15-x86_64-linux-gnu.rpm
   wget https://github.com/danalec/ahk/releases/download/v0.9.15/ahk-v0.9.15-x86_64-linux-gnu.rpm.sha256
   ```

2. **檢查下載**：

   ```sh
   sha256sum -c ahk-v0.9.15-x86_64-linux-gnu.rpm.sha256
   ```

   答案必須是 `ahk-v0.9.15-x86_64-linux-gnu.rpm: OK`。

3. **安裝它**：

   ```sh
   sudo dnf install ./ahk-v0.9.15-x86_64-linux-gnu.rpm
   ```

   `sudo` 會要求你的密碼，`dnf` 則會詢問是否繼續：按 `y` 然後按 Enter。

4. **檢查它**，方式見[檢查是否可用](#檢查是否可用)。

這個套件並未以軟體庫的金鑰簽署。`dnf` 對你以路徑交給它的套件，不會就此
詢問便直接安裝；是校驗和說明這個檔案就是當時發佈的那一個。

## openSUSE Leap 與 Tumbleweed 的 .rpm

openSUSE 以 `zypper` 安裝同一個 `.rpm`。第三步的兩個選項替你表明了立場：
`--allow-unsigned-rpm`，因為除非你明說，`zypper` 會拒絕未簽署的套件；
以及 `--recommends`，因為 `zypper` 可以被設定成跳過套件所建議的內容，
而這個套件建議的正是繪製腳本視窗的東西。

1. **下載套件與它的校驗和**：

   ```sh
   wget https://github.com/danalec/ahk/releases/download/v0.9.15/ahk-v0.9.15-x86_64-linux-gnu.rpm
   wget https://github.com/danalec/ahk/releases/download/v0.9.15/ahk-v0.9.15-x86_64-linux-gnu.rpm.sha256
   ```

2. **檢查下載**：

   ```sh
   sha256sum -c ahk-v0.9.15-x86_64-linux-gnu.rpm.sha256
   ```

   答案必須是 `ahk-v0.9.15-x86_64-linux-gnu.rpm: OK`。

3. **安裝它**：

   ```sh
   sudo zypper install --recommends --allow-unsigned-rpm ./ahk-v0.9.15-x86_64-linux-gnu.rpm
   ```

   `sudo` 會要求你的密碼，`zypper` 會顯示摘要——套件本身，以及其中繪製
   腳本視窗的 Python 與 GTK——並詢問是否繼續：按 `y` 然後按 Enter。

4. **檢查它**，方式見[檢查是否可用](#檢查是否可用)。

這個套件並未以軟體庫的金鑰簽署，而該選項表示你知道這件事：是校驗和說明
這個檔案就是當時發佈的那一個。`--recommends` 在桌面上不會改變什麼，那裡
本來就會遵循建議；是 openSUSE 的容器映像把它們關掉的，而本頁就是在其中
一個上量測的。

## Arch Linux, Manjaro 與 EndeavourOS 的 AUR

沒有需要手動下載的東西：套件就在 Arch User Repository 中，名稱為 `ahk`，
它會取得發行的封存檔並安裝。

不使用 AUR 輔助程式的方式：

```sh
sudo pacman -S --needed git base-devel
git clone https://aur.archlinux.org/ahk.git
cd ahk
makepkg -si
```

`makepkg -si` 會建置套件並安裝；它會要求你的密碼，以及是否繼續。

如果你已經在使用 AUR 輔助程式，它自己的命令會安裝同一個套件
（`yay` 用 `yay -S ahk`；其他輔助程式則有各自的命令）。

AUR 的套件會把命令安裝在 `/usr/bin/ahk`，並把繪製視窗與托盤的兩個程式
放在二進位檔旁邊；它也為它們建議 Python 與 GTK：腳本的 `Gui` 需要這
兩者，`sudo pacman -S --needed python-gobject gtk3` 可以把它們裝上。

AUR 的套件可能落後本頁一個發行。它的版本在套件頁面上：
https://aur.archlinux.org/packages/ahk

## 其他任何發行版：可攜式封存檔

封存檔包含二進位檔、它的 `helper/` 資料夾、README 與授權條款。它不需要
先安裝任何東西，也沒有東西會安裝它：你把它解開到自己的資料夾，並把命令
連結到你的路徑中。Nix 與 Linux 上 Homebrew 的使用者另有自己的方式：
README 有說明。

1. **下載封存檔與它的校驗和**：

   ```sh
   wget https://github.com/danalec/ahk/releases/download/v0.9.15/ahk-v0.9.15-x86_64-linux-gnu.tar.gz
   wget https://github.com/danalec/ahk/releases/download/v0.9.15/ahk-v0.9.15-x86_64-linux-gnu.tar.gz.sha256
   ```

2. **檢查下載**：

   ```sh
   sha256sum -c ahk-v0.9.15-x86_64-linux-gnu.tar.gz.sha256
   ```

3. **解開它，並連結命令**：

   ```sh
   mkdir -p ~/.local/opt/ahk ~/.local/bin
   tar -xzf ahk-v0.9.15-x86_64-linux-gnu.tar.gz -C ~/.local/opt/ahk --strip-components=1
   ln -s ../opt/ahk/ahk ~/.local/bin/ahk
   ```

   繪製腳本視窗與托盤的兩個程式位於二進位檔旁邊的
   `~/.local/opt/ahk/helper/`，執行器會在那裡尋找它們：保持資料夾完整，
   並以連結指向二進位檔，而不要移動它。

4. **確認命令在你的路徑中。** 大多數發行版會在你下次登入時把
   `~/.local/bin` 加入路徑。若要在你目前已開啟的終端機中使用：

   ```sh
   export PATH="$HOME/.local/bin:$PATH"
   ```

5. **檢查它**，方式見[檢查是否可用](#檢查是否可用)。

## 檢查是否可用

在終端機中：

```sh
ahk --surface | tail -n 1
```

這會印出一行，計算執行器所帶有的語言名稱數量，這就是二進位檔能在你的
機器上執行的證明。

接著執行一行腳本：

```sh
echo 'MsgBox "hello"' | ahk
```

引號之間的文字會作為腳本送入，執行器則在螢幕上以 JSON 報告回答。報告中，
`"output":["hello"]` 就是腳本以 `MsgBox` 寫下的文字：命令執行了一段
AutoHotkey 腳本，而報告就是它告訴你發生了什麼的方式。
[runner-and-report.md](../../runner-and-report.md) 說明如何讀其餘的部分。

若要得知安裝的是哪個版本：

```sh
dpkg -l ahk          # Debian, Ubuntu, Linux Mint
rpm -q ahk           # Fedora, RHEL, Rocky, Alma, openSUSE
```

## 更新與移除

更新時，下載較新發行的套件並以同樣方式安裝：套件管理器會取代現有的版本。

移除：

```sh
sudo apt remove ahk          # Debian, Ubuntu, Linux Mint
sudo dnf remove ahk          # Fedora, RHEL, Rocky, Alma
sudo zypper remove ahk       # openSUSE
sudo pacman -R ahk           # Arch, Manjaro, EndeavourOS
```

使用可攜式封存檔時，移除就是刪除資料夾（`rm -r ~/.local/opt/ahk`）與
連結（`rm ~/.local/bin/ahk`）。

## 發生問題時

**`E: Unable to locate package ./ahk-v0.9.15-...`**，或 apt 找不到套件。
檔案名稱前面少了 `./`，或終端機不在下載所在的資料夾（若檔案來自瀏覽器，
`cd ~/Downloads`）。

**`package architecture (amd64) does not match system (arm64)`**，或反過來的
相同情況。這個檔案是給另一種處理器的：看看 `uname -m` 回答什麼，然後選
名稱中含該字樣的檔案。

**`nothing provides glibc >= 2.31 needed by ahk`**，或 `dpkg` 說套件相依於
`libc6 (>= 2.31)` 且不會被安裝。系統比二進位檔舊：每個仍受支援的發行都
帶有它所需的 glibc，較舊的則沒有。在這樣的系統上，可行的方式是 Nix 與
從原始碼建置，如 README 所述。

**`ahk: command not found`** 出現在使用可攜式封存檔之後。`~/.local/bin`
不在這個終端機的路徑中：`export PATH="$HOME/.local/bin:$PATH"` 這一行會
把它加進去，而在大多數發行版上，重新登入也會做到。

**開啟視窗的腳本以 `the window helper stopped answering` 停下。** 執行器
找到了繪製視窗的程式，但該程式無法繼續：可能是沒有圖形工作階段（透過
`ssh` 的終端機，或沒有桌面的機器），或是該程式所需的程式庫沒有安裝。
後者可以用 Python 與 GTK 的套件修正：

```sh
sudo apt install python3-gi gir1.2-gtk-3.0      # Debian, Ubuntu, Linux Mint
sudo dnf install python3-gobject gtk3           # Fedora, RHEL, Rocky, Alma
sudo zypper install --recommends --allow-unsigned-rpm ./ahk-v0.9.15-x86_64-linux-gnu.rpm   # openSUSE
```

在 openSUSE 上，這個命令就是再安裝一次：加上 `--recommends` 會帶來
Python 與 GTK 的套件，其名稱隨該發行的 Python 版本而變
（量測時在 Leap 16.1 與 Tumbleweed 上是 `python313-gobject`），以及
Python 所尋找的 GTK 檔案（`typelib-1_0-Gtk-3_0`）。

**腳本以 `a window is a Windows window, and this desktop does not make one`
停下。** 二進位檔孤身一個：應該放在它旁邊的 `helper/` 資料夾不在那裡，
這發生在二進位檔被單獨複製出封存檔時。請安裝套件，或把 `helper/` 資料夾
放回二進位檔旁邊。

## 量測環境

每個套件都安裝在下列各系統的乾淨容器上，二進位檔在其中執行，兩個輔助
程式在二進位檔旁邊被找到，套件管理器也安裝了套件所建議的內容（Python 與
GTK，在 Debian 13、Fedora 43、Rocky Linux 10 與 openSUSE 上驗證過）。
在每一個系統上，`ahk --surface` 的答案都是計算 843 個名稱的那一行。

| 系統 | 它的 glibc | 套件 |
|---|---|---|
| Debian 12（bookworm）與 13（trixie） | 2.36, 2.41 | .deb |
| Ubuntu 22.04, 24.04, 25.10 與 26.04 | 2.35, 2.39, 2.42, 2.43 | .deb |
| Linux Mint 22.3（Mint 的映像，底層為 Ubuntu 24.04） | 2.39 | .deb |
| Fedora 43 | 2.42 | .rpm |
| Rocky Linux 9 與 10、AlmaLinux 10 | 2.34, 2.39, 2.39 | .rpm |
| openSUSE Leap 16.1 與 Tumbleweed | 2.40, 2.44 | .rpm |
| Arch Linux（目前映像的容器） | 2.44 | AUR 的套件 `ahk` |

在 Debian 13、Fedora 43 與 Linux Mint 22.3 上，本頁的每個命令都照這裡的
樣子輸入：下載、校驗和的檢查、安裝、`dpkg -l ahk` 或 `rpm -q ahk`、在命令
上輸入的腳本與從檔案執行的腳本，以及移除。這些步驟是在沒有桌面的終端機中
完成的，所以 `ahk --surface` 有回答、一行腳本有回答，而繪製視窗的程式
啟動了——然後停了下來，就像在沒有圖形工作階段的地方那樣
（[發生問題時](#發生問題時)）。這些系統上都沒有真正畫出視窗，而 Mint 那一
節的點擊是它桌面的點擊，容器並沒有桌面。

Arch 的方式是在乾淨的 Arch 容器上，對發佈到 AUR 的套件量測的：對套件
頁面 `git clone`、`makepkg -si`，安裝回答 `ahk 0.9.15-1`，兩個輔助程式在
`/usr/lib/ahk` 下的二進位檔旁邊被找到，二進位檔也能執行。命令就是
[AUR 的 wiki](https://wiki.archlinux.org/title/Arch_User_Repository) 中的
那些。AUR 的輔助程式（`yay -S ahk`）沒有在這裡執行，而套件所提及的選用
套件（`python-gobject`、`gtk3`）在同一個 Arch 上驗證過：有了它們，繪製
視窗的程式就會啟動。
