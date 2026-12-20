# Installing ahk on Linux

| [English](linux-install.md) | [Español](es/linux-install.md) | [Português (Brasil)](pt-BR/linux-install.md) | [Français](fr/linux-install.md) | [Italiano](it/linux-install.md) | [Polski](pl/linux-install.md) | [Türkçe](tr/linux-install.md) | [Deutsch](de/linux-install.md) | [Русский](ru/linux-install.md) | [日本語](ja/linux-install.md) | [中文（简体）](zh/linux-install.md) | [繁體中文](zh-Hant/linux-install.md) | [한국어](ko/linux-install.md) |

Language: English


> **Related pages:** [Linux platform guide](../platforms/linux.md) · [Platforms portal](../platforms.md) · [Desktop backend](../design/desktop-backend.md) · Other OSes: [Windows](windows-install.md) · [macOS](macos-install.md) · [FreeBSD](freebsd-install.md)

Welcome! This guide walks you through installing `ahk` on Linux, organized by distribution family. Nothing here requires more than a terminal, and every step is safe to copy and paste.

> **Fastest way to install:**
> - **Debian / Ubuntu / Linux Mint (`x86_64`):** download `ahk-v0.9.15-x86_64-linux-gnu.deb` (and its `.sha256` below) and run:
>   ```sh
>   sudo apt install ./ahk-v0.9.15-x86_64-linux-gnu.deb
>   ```
> - **Arch Linux / Manjaro / EndeavourOS (AUR):**
>   ```sh
>   yay -S ahk
>   ```
> - **Fedora / RHEL / Rocky / AlmaLinux (`x86_64`):** download `ahk-v0.9.15-x86_64-linux-gnu.rpm` (and its `.sha256`) and run `sudo dnf install ./ahk-v0.9.15-x86_64-linux-gnu.rpm`.
>
> Setting up an AI coding assistant? Run `ahk --mcp-config all` right after installing to wire up Claude, Cursor, Antigravity, VS Code, or Codex in one step.

Every command on this page was run on a clean system of each distribution it
names, against the packages of the release 0.9.15. The full test matrix is at
the end: [where it was measured](#where-it-was-measured).

- [What you get](#what-you-get)
- [Step 0: find out what you are running](#step-0-find-out-what-you-are-running)
- [Debian and Ubuntu: the .deb](#debian-and-ubuntu-the-deb)
- [Linux Mint, step by step: the .deb](#linux-mint-step-by-step-the-deb)
- [Fedora, Red Hat, Rocky Linux, AlmaLinux, CentOS Stream: the .rpm](#fedora-red-hat-rocky-linux-almalinux-centos-stream-the-rpm)
- [openSUSE Leap and Tumbleweed: the .rpm](#opensuse-leap-and-tumbleweed-the-rpm)
- [Arch Linux, Manjaro and EndeavourOS: the AUR](#arch-linux-manjaro-and-endeavouros-the-aur)
- [Any other distribution: the portable archive](#any-other-distribution-the-portable-archive)
- [Check that it works](#check-that-it-works)
- [Update, and remove](#update-and-remove)
- [When something goes wrong](#when-something-goes-wrong)
- [Where it was measured](#where-it-was-measured)

---

## What you get

`ahk` is one command. It runs a script of AutoHotkey, the language of the
program of the same name for Windows, on Linux: a script can type, click,
read the screen, watch the keyboard for a hotkey, and open its own windows.
[language-guide.md](../language-guide.md) is the language, and
[runner-and-report.md](../runner-and-report.md) is the command.

The package of your distribution puts four things on the disk:

| What | Where, with the .deb | Where, with the .rpm |
|---|---|---|
| the `ahk` command | `/usr/bin/ahk`, a link to the binary | the same |
| the binary, and the two programs that draw the windows and the tray of a script | `/usr/lib/ahk/ahk` and `/usr/lib/ahk/helper/` | `/usr/libexec/ahk/ahk` and `/usr/libexec/ahk/helper/` |
| the entry of the application menu, and the icon | `/usr/share/applications/ahk.desktop` and `/usr/share/icons/hicolor/` | the same |
| the README and the licence | `/usr/share/doc/ahk/` | `/usr/share/doc/ahk/` and `/usr/share/licenses/ahk/` |

The package also asks the package manager to install the libraries a script
needs when it touches the desktop -- Python and GTK, which draw the windows,
and the libraries of X11, for the keyboard and the pointer -- so a script
that opens a window works right after the install.

## Step 0: find out what you are running

Open a terminal and type these two lines:

```sh
cat /etc/os-release      # the name of your distribution, and its version
uname -m                 # the kind of processor: x86_64, or aarch64
```

Two answers decide which file to download. The first is the name of the
distribution (`PRETTY_NAME`, in the answer of the first line). The second is
the processor: a machine that answers `x86_64` takes the files with `x86_64`
in their names, and one that answers `aarch64` -- the processors of ARM, on
the small boards and on a few laptops -- takes the files with `aarch64`.

Then open the page of the releases:

https://github.com/danalec/ahk/releases/latest

and unfold **Assets**. This is the file your distribution wants:

| Your distribution | `x86_64` | `aarch64` (ARM64) |
|---|---|---|
| Debian, Ubuntu, Linux Mint | `ahk-v0.9.15-x86_64-linux-gnu.deb` | `ahk-v0.9.15-aarch64-linux-gnu.deb` |
| Fedora, Red Hat, Rocky Linux, AlmaLinux, CentOS Stream, openSUSE | `ahk-v0.9.15-x86_64-linux-gnu.rpm` | `ahk-v0.9.15-aarch64-linux-gnu.rpm` |
| Arch Linux, Manjaro, EndeavourOS | none: see [the Arch section](#arch-linux-manjaro-and-endeavouros-the-aur) | none: see [the Arch section](#arch-linux-manjaro-and-endeavouros-the-aur) |
| any other distribution | `ahk-v0.9.15-x86_64-linux-gnu.tar.gz` | `ahk-v0.9.15-aarch64-linux-gnu.tar.gz` |

Beside every file there is a second one whose name ends in `.sha256`: the
checksum of the first, which is how you check that a download is whole.

`0.9.15` is the version of the release this page was written against. On a
newer release the names carry the newer number, and the commands below are
the same with it.

## Debian and Ubuntu: the .deb

This is the package of every Debian and every Ubuntu that is still
supported. Linux Mint has a section of its own right after this one.

1. **Download the package and its checksum**, from the page of the release,
   or from the terminal:

   ```sh
   wget https://github.com/danalec/ahk/releases/download/v0.9.15/ahk-v0.9.15-x86_64-linux-gnu.deb
   wget https://github.com/danalec/ahk/releases/download/v0.9.15/ahk-v0.9.15-x86_64-linux-gnu.deb.sha256
   ```

   `wget: command not found` means the machine has no `wget`:
   `sudo apt install wget` brings it. `curl -LO`, followed by the same
   address, does the same on a machine that has a `curl`.

2. **Check the download.** In the folder of the two files:

   ```sh
   sha256sum -c ahk-v0.9.15-x86_64-linux-gnu.deb.sha256
   ```

   The answer must be `ahk-v0.9.15-x86_64-linux-gnu.deb: OK`. Anything else
   means the file is not the one that was published: download it again.

3. **Install it:**

   ```sh
   sudo apt install ./ahk-v0.9.15-x86_64-linux-gnu.deb
   ```

   `sudo` asks for your password. The `./` in front of the name is what
   tells apt that the file is on your disk and not in a repository; without
   it, apt says that it cannot find the package. apt then shows what it is
   about to install -- the package, and the libraries it recommends -- and
   asks whether to continue: press Enter.

4. **Check it**, as in [check that it works](#check-that-it-works).

## Linux Mint, step by step: the .deb

A Linux Mint is an Ubuntu underneath -- Linux Mint 22 is made of Ubuntu
24.04, and Linux Mint 21 of Ubuntu 22.04 -- and Linux Mint Debian Edition is
a Debian: all of them take the same `.deb`. The package is the one of the
section above; what changes is the way there, because on a Mint half of it
is clicking.

Linux Mint is published for the `x86_64` processor, so on a Mint the file is
the one with `x86_64` in its name.

1. **Download in the browser.** Open Firefox (the first icon of the panel,
   at the bottom of the screen) and go to:

   https://github.com/danalec/ahk/releases/latest

   Unfold **Assets**, and click these two names, one after the other:

   ```
   ahk-v0.9.15-x86_64-linux-gnu.deb
   ahk-v0.9.15-x86_64-linux-gnu.deb.sha256
   ```

   Each click saves a file. Both go to your folder of downloads, which is
   `/home/<your name>/Downloads` unless you changed it in the browser.

2. **Open a terminal.** Press `Ctrl+Alt+T`, or open the menu, go to
   **Accessories**, and click **Terminal**.

3. **Go to the folder of the downloads**:

   ```sh
   cd ~/Downloads
   ```

   `~` is your folder of the user, `/home/<your name>`, so this is the same
   as `cd /home/<your name>/Downloads`.

4. **Check that the two files are there, and that the download is whole**:

   ```sh
   ls ahk-*
   sha256sum -c ahk-v0.9.15-x86_64-linux-gnu.deb.sha256
   ```

   The first line lists the two files. The second must answer
   `ahk-v0.9.15-x86_64-linux-gnu.deb: OK`; anything else means the download
   did not finish, and clicking the file again on the page fixes it.

5. **Install the package**:

   ```sh
   sudo apt install ./ahk-v0.9.15-x86_64-linux-gnu.deb
   ```

   The password `sudo` asks for is the one you log in with, and nothing
   shows on the screen while you type it: that is normal, type it and press
   Enter. apt then lists what it is about to install -- the package, and the
   libraries it recommends -- and ends with `Do you want to continue? [Y/n]`:
   press Enter.

6. **Try it, in the same terminal**:

   ```sh
   ahk --surface | tail -n 1
   echo 'MsgBox "hello"' | ahk
   ```

   The first prints one line that counts the names the runner carries. The
   second runs a script of one line, and prints a report in JSON in which
   `"output":["hello"]` is the text of the `MsgBox`.

7. **Run a script of yours.** Open your text editor, write this one line, and
   save it as `hello.ahk` in your folder of documents
   (`/home/<your name>/Documents`):

   ```
   MsgBox "hello from a file"
   ```

   Then run it:

   ```sh
   ahk ~/Documents/hello.ahk
   ```

   The report on the screen says `"output":["hello from a file"]`.

8. **The menu.** The menu of applications has an `ahk` entry now (search
   `ahk` in the menu). It opens a terminal in which the command waits for a
   script typed at it, which is not what you want: close it, and run your
   scripts from the terminal as in the step above.

To update, do the steps 1 and 5 again with the file of the newer release.
To remove: `sudo apt remove ahk`.

## Fedora, Red Hat, Rocky Linux, AlmaLinux, CentOS Stream: the .rpm

This is the package of Fedora, of Red Hat Enterprise Linux 9 and 10, of
Rocky Linux and AlmaLinux, and of CentOS Stream.

1. **Download the package and its checksum**:

   ```sh
   wget https://github.com/danalec/ahk/releases/download/v0.9.15/ahk-v0.9.15-x86_64-linux-gnu.rpm
   wget https://github.com/danalec/ahk/releases/download/v0.9.15/ahk-v0.9.15-x86_64-linux-gnu.rpm.sha256
   ```

2. **Check the download**:

   ```sh
   sha256sum -c ahk-v0.9.15-x86_64-linux-gnu.rpm.sha256
   ```

   The answer must be `ahk-v0.9.15-x86_64-linux-gnu.rpm: OK`.

3. **Install it**:

   ```sh
   sudo dnf install ./ahk-v0.9.15-x86_64-linux-gnu.rpm
   ```

   `sudo` asks for your password, and `dnf` asks whether to continue: press
   `y` and then Enter.

4. **Check it**, as in [check that it works](#check-that-it-works).

The package is not signed with the key of a repository. `dnf` installs a
package that you hand it by its path without asking about that; the checksum
is what says that the file is the one that was published.

## openSUSE Leap and Tumbleweed: the .rpm

openSUSE installs the same `.rpm` with `zypper`. Two options of the third
step say things for you: `--allow-unsigned-rpm`, because `zypper` refuses a
package that is not signed unless you say so, and `--recommends`, because
`zypper` can be set to skip what a package recommends, and what this one recommends is what draws the windows
of a script.

1. **Download the package and its checksum**:

   ```sh
   wget https://github.com/danalec/ahk/releases/download/v0.9.15/ahk-v0.9.15-x86_64-linux-gnu.rpm
   wget https://github.com/danalec/ahk/releases/download/v0.9.15/ahk-v0.9.15-x86_64-linux-gnu.rpm.sha256
   ```

2. **Check the download**:

   ```sh
   sha256sum -c ahk-v0.9.15-x86_64-linux-gnu.rpm.sha256
   ```

   The answer must be `ahk-v0.9.15-x86_64-linux-gnu.rpm: OK`.

3. **Install it**:

   ```sh
   sudo zypper install --recommends --allow-unsigned-rpm ./ahk-v0.9.15-x86_64-linux-gnu.rpm
   ```

   `sudo` asks for your password, and `zypper` shows a summary -- the package,
   and among the rest Python with GTK, which draws the windows of a script --
   and asks whether to continue: press `y` and then Enter.

4. **Check it**, as in [check that it works](#check-that-it-works).

The package is not signed with the key of a repository, and the option says
that you know: the checksum is what says that the file is the one that was
published. `--recommends` changes nothing on a desktop, where the
recommendations are followed anyway; it is the images of the containers of
openSUSE that turn them off, and this page was measured on one of them.

## Arch Linux, Manjaro and EndeavourOS: the AUR

There is nothing to download by hand: the package is in the Arch User
Repository under the name `ahk`, and it fetches the archive of the release
and installs it.

The way without a helper for the AUR:

```sh
sudo pacman -S --needed git base-devel
git clone https://aur.archlinux.org/ahk.git
cd ahk
makepkg -si
```

`makepkg -si` builds the package and installs it; it asks for your password,
and whether to continue.

If you already use a helper for the AUR, its own command installs the same
package (`yay -S ahk`, for the `yay`; the command of another helper is its
own).

The package of the AUR installs the command under `/usr/bin/ahk`, with the
two programs that draw the windows and the tray beside the binary, and it
recommends Python with GTK for them: a `Gui` of a script needs the two, and
`sudo pacman -S --needed python-gobject gtk3` brings them.

The package of the AUR can be one release behind this page. Its version is
on the page of the package:
https://aur.archlinux.org/packages/ahk

## Any other distribution: the portable archive

The archive carries the binary, its `helper/` folder, the README and the
licence. It needs nothing installed, and nothing installs it: you unpack it
in your own folder and you link the command into your path. The users of
Nix, and of Homebrew on Linux, have a way of their own: the README says it.

1. **Download the archive and its checksum**:

   ```sh
   wget https://github.com/danalec/ahk/releases/download/v0.9.15/ahk-v0.9.15-x86_64-linux-gnu.tar.gz
   wget https://github.com/danalec/ahk/releases/download/v0.9.15/ahk-v0.9.15-x86_64-linux-gnu.tar.gz.sha256
   ```

2. **Check the download**:

   ```sh
   sha256sum -c ahk-v0.9.15-x86_64-linux-gnu.tar.gz.sha256
   ```

3. **Unpack it, and link the command**:

   ```sh
   mkdir -p ~/.local/opt/ahk ~/.local/bin
   tar -xzf ahk-v0.9.15-x86_64-linux-gnu.tar.gz -C ~/.local/opt/ahk --strip-components=1
   ln -s ../opt/ahk/ahk ~/.local/bin/ahk
   ```

   The two programs that draw the windows and the tray of a script are in
   `~/.local/opt/ahk/helper/`, beside the binary, and the runner looks for
   them there: keep the folder whole, and link to the binary instead of
   moving it.

4. **Make sure the command is in your path.** Most distributions put
   `~/.local/bin` in the path the next time you log in. To use it in the
   terminal you have open:

   ```sh
   export PATH="$HOME/.local/bin:$PATH"
   ```

5. **Check it**, as in [check that it works](#check-that-it-works).

## Check that it works

In a terminal:

```sh
ahk --surface | tail -n 1
```

This prints one line that counts the names of the language the runner
carries, and it is the proof that the binary runs on your machine.

Then run a script of one line:

```sh
echo 'MsgBox "hello"' | ahk
```

The text between the quotes goes in as the script, and the runner answers
with a report in JSON on the screen. In the report, `"output":["hello"]` is
the text the script wrote with `MsgBox`: the command ran a script of
AutoHotkey, and the report is how it tells you what happened.
[runner-and-report.md](../runner-and-report.md) says how to read the rest of it.

To know which version is installed:

```sh
dpkg -l ahk          # Debian, Ubuntu, Linux Mint
rpm -q ahk           # Fedora, RHEL, Rocky, Alma, openSUSE
```

## Update, and remove

To update, download the package of the newer release and install it the same
way: the package manager replaces the version that is there.

To remove:

```sh
sudo apt remove ahk          # Debian, Ubuntu, Linux Mint
sudo dnf remove ahk          # Fedora, RHEL, Rocky, Alma
sudo zypper remove ahk       # openSUSE
sudo pacman -R ahk           # Arch, Manjaro, EndeavourOS
```

With the portable archive, removing is deleting the folder
(`rm -r ~/.local/opt/ahk`) and the link (`rm ~/.local/bin/ahk`).

## When something goes wrong

**`E: Unable to locate package ./ahk-v0.9.15-...`**, or apt cannot find the
package. The `./` is missing in front of the name of the file, or the
terminal is not in the folder of the download (`cd ~/Downloads`, if the
file came from the browser).

**`package architecture (amd64) does not match system (arm64)`**, or the
same the other way around. The file is for another kind of processor: look
at what `uname -m` answers, and take the file that has that word in its name.

**`nothing provides glibc >= 2.31 needed by ahk`**, or `dpkg` says that the
package depends on `libc6 (>= 2.31)` and that it is not going to be
installed. The system is older than the binary: every release that is still
supported carries the glibc it needs, and an older one does not. On such a
system the ways are Nix and building from the sources, as the README says.

**`ahk: command not found`** after the portable archive. `~/.local/bin` is
not in the path of this terminal: the line
`export PATH="$HOME/.local/bin:$PATH"` puts it there, and a new login does it
on most distributions.

**A script that opens a window stops with `the window helper stopped
answering`.** The runner found the program that draws the window, and the
program could not go on: either there is no graphical session (a terminal
over `ssh`, or a machine with no desktop), or the libraries the program is
made of are not installed. The second one is fixed with the packages of
Python and GTK:

```sh
sudo apt install python3-gi gir1.2-gtk-3.0      # Debian, Ubuntu, Linux Mint
sudo dnf install python3-gobject gtk3           # Fedora, RHEL, Rocky, Alma
sudo zypper install --recommends --allow-unsigned-rpm ./ahk-v0.9.15-x86_64-linux-gnu.rpm   # openSUSE
```

On openSUSE the command is the install again: with `--recommends` it brings
the packages of Python with GTK, whose names change with the version of
Python of the release (`python313-gobject` on Leap 16.1 and on Tumbleweed
when this was measured), and the files of GTK that Python looks for
(`typelib-1_0-Gtk-3_0`).

**A script stops with `a window is a Windows window, and this desktop does
not make one`.** The binary is alone: the `helper/` folder that goes beside
it is not there, which happens when the binary was copied out of the archive
on its own. Install the package, or put the `helper/` folder back beside the
binary.

## Where it was measured

Each package was installed on a clean container of each system below, the
binary ran in it, the two helpers were found beside the binary, and the
package manager installed what the package recommends (Python with GTK,
checked on Debian 13, Fedora 43, Rocky Linux 10 and openSUSE). On every one
of them the answer of `ahk --surface` was the line that counts 843 names.

| The system | Its glibc | The package |
|---|---|---|
| Debian 12 (bookworm) and 13 (trixie) | 2.36, 2.41 | the .deb |
| Ubuntu 22.04, 24.04, 25.10 and 26.04 | 2.35, 2.39, 2.42, 2.43 | the .deb |
| Linux Mint 22.3 (the image of the Mint, an Ubuntu 24.04 underneath) | 2.39 | the .deb |
| Fedora 43 | 2.42 | the .rpm |
| Rocky Linux 9 and 10, AlmaLinux 10 | 2.34, 2.39, 2.39 | the .rpm |
| openSUSE Leap 16.1 and Tumbleweed | 2.40, 2.44 | the .rpm |
| Arch Linux (a container of the current image) | 2.44 | the package of the AUR, `ahk` |

On Debian 13, on Fedora 43 and on Linux Mint 22.3 every command of this page
was typed the way it is here: the download, the check of the checksum, the
install, `dpkg -l ahk` or `rpm -q ahk`, a script typed at the command and a
script run from a file, and the removal. The steps were done from a terminal
without a desktop, so `ahk --surface` answered, a script of one line
answered, and the program that draws a window started -- and stopped, the
way it does where there is no graphical session
([when something goes wrong](#when-something-goes-wrong)). A window itself
was drawn on none of these systems, and the clicks of the section of the
Mint are the ones of its desktop, which a container does not have.

The way of the Arch was measured on a clean container of Arch, against the
package published in the AUR: `git clone` of the page of the package,
`makepkg -si`, and the install answered with `ahk 0.9.15-1`, the two helpers
were found beside the binary under `/usr/lib/ahk`, and the binary ran. The
commands are the ones of the
[wiki of the AUR](https://wiki.archlinux.org/title/Arch_User_Repository).
The helper of the AUR (`yay -S ahk`) was not run here, and the optional
packages the package names (`python-gobject`, `gtk3`) were proven on the
same Arch: with them, the program that draws a window starts.
