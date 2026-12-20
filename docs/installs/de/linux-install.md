# ahk unter Linux installieren

| [English](../linux-install.md) | [Español](../es/linux-install.md) | [Português (Brasil)](../pt-BR/linux-install.md) | [Français](../fr/linux-install.md) | [Italiano](../it/linux-install.md) | [Polski](../pl/linux-install.md) | [Türkçe](../tr/linux-install.md) | [Deutsch](linux-install.md) | [Русский](../ru/linux-install.md) | [日本語](../ja/linux-install.md) | [中文（简体）](../zh/linux-install.md) | [繁體中文](../zh-Hant/linux-install.md) | [한국어](../ko/linux-install.md) |

Language: Deutsch


> **Verwandte Seiten:** [Linux-Plattformleitfaden](../../platforms/linux.md) · [Plattform-Portal](../../platforms.md) · [Desktop-Backend](../../design/de/desktop-backend.md) · Andere Systeme: [Windows](windows-install.md) · [macOS](macos-install.md) · [FreeBSD](freebsd-install.md)

Schritt-für-Schritt-Installationsanleitung für den Befehl `ahk` unter Linux,
geordnet nach Distributionsfamilie. Nichts hier braucht mehr als ein Terminal.

Jeder Befehl dieser Seite wurde auf einem sauberen System jeder genannten
Distribution ausgeführt, gegen die Pakete des Releases 0.9.15. Die Liste steht am
Ende: [wo es gemessen wurde](#wo-es-gemessen-wurde).

- [Was Sie bekommen](#was-sie-bekommen)
- [Schritt 0: herausfinden, was läuft](#schritt-0-herausfinden-was-läuft)
- [Debian und Ubuntu: das Deb-Paket](#debian-und-ubuntu-das-deb-paket)
- [Linux Mint, Schritt für Schritt: das Deb-Paket](#linux-mint-schritt-für-schritt-das-deb-paket)
- [Fedora, Red Hat, Rocky Linux, AlmaLinux, CentOS Stream: das RPM-Paket](#fedora-red-hat-rocky-linux-almalinux-centos-stream-das-rpm-paket)
- [openSUSE Leap und Tumbleweed: das RPM-Paket](#opensuse-leap-und-tumbleweed-das-rpm-paket)
- [Arch Linux, Manjaro und EndeavourOS: der AUR](#arch-linux-manjaro-und-endeavouros-der-aur)
- [Jede andere Distribution: das portable Archiv](#jede-andere-distribution-das-portable-archiv)
- [Prüfen, ob es funktioniert](#prüfen-ob-es-funktioniert)
- [Aktualisieren und entfernen](#aktualisieren-und-entfernen)
- [Wenn etwas schiefgeht](#wenn-etwas-schiefgeht)
- [Wo es gemessen wurde](#wo-es-gemessen-wurde)

---

## Was Sie bekommen

`ahk` ist ein einziger Befehl. Er führt ein Skript von AutoHotkey, der Sprache
des gleichnamigen Programms für Windows, unter Linux aus: ein Skript kann
tippen, klicken, den Bildschirm lesen, die Tastatur auf einen Hotkey hin
beobachten und eigene Fenster öffnen. [language-guide.md](../../language-guide.md)
ist die Sprache, und [runner-and-report.md](../../runner-and-report.md) ist der
Befehl.

Das Paket Ihrer Distribution legt vier Dinge auf die Festplatte:

| Was | Wo, mit dem Deb-Paket | Wo, mit dem RPM-Paket |
|---|---|---|
| der Befehl `ahk` | `/usr/bin/ahk`, ein Link auf das Binary | dasselbe |
| das Binary und die beiden Programme, die die Fenster und das Tray eines Skripts zeichnen | `/usr/lib/ahk/ahk` und `/usr/lib/ahk/helper/` | `/usr/libexec/ahk/ahk` und `/usr/libexec/ahk/helper/` |
| der Eintrag im Anwendungsmenü und das Symbol | `/usr/share/applications/ahk.desktop` und `/usr/share/icons/hicolor/` | dasselbe |
| das README und die Lizenz | `/usr/share/doc/ahk/` | `/usr/share/doc/ahk/` und `/usr/share/licenses/ahk/` |

Das Paket bittet den Paketmanager außerdem, die Bibliotheken zu installieren,
die ein Skript braucht, sobald es den Desktop berührt -- Python und GTK, die die
Fenster zeichnen, und die X11-Bibliotheken für Tastatur und Zeiger --, damit ein
Skript, das ein Fenster öffnet, direkt nach der Installation funktioniert.

## Schritt 0: herausfinden, was läuft

Öffnen Sie ein Terminal und tippen Sie diese beiden Zeilen ein:

```sh
cat /etc/os-release      # the name of your distribution, and its version
uname -m                 # the kind of processor: x86_64, or aarch64
```

Zwei Antworten entscheiden, welche Datei herunterzuladen ist. Die erste ist der
Name der Distribution (`PRETTY_NAME` in der Antwort der ersten Zeile). Die
zweite ist der Prozessor: eine Maschine, die `x86_64` antwortet, nimmt die
Dateien mit `x86_64` im Namen, und eine, die `aarch64` antwortet -- die
Prozessoren von ARM, auf den kleinen Boards und auf einigen Laptops --, nimmt
die Dateien mit `aarch64`.

Öffnen Sie dann die Seite der Releases:

https://github.com/danalec/ahk/releases/latest

und klappen Sie **Assets** auf. Dies ist die Datei, die Ihre Distribution will:

| Ihre Distribution | `x86_64` | `aarch64` (ARM64) |
|---|---|---|
| Debian, Ubuntu, Linux Mint | `ahk-v0.9.15-x86_64-linux-gnu.deb` | `ahk-v0.9.15-aarch64-linux-gnu.deb` |
| Fedora, Red Hat, Rocky Linux, AlmaLinux, CentOS Stream, openSUSE | `ahk-v0.9.15-x86_64-linux-gnu.rpm` | `ahk-v0.9.15-aarch64-linux-gnu.rpm` |
| Arch Linux, Manjaro, EndeavourOS | keine: siehe [den Abschnitt zu Arch](#arch-linux-manjaro-und-endeavouros-der-aur) | keine: siehe [den Abschnitt zu Arch](#arch-linux-manjaro-und-endeavouros-der-aur) |
| jede andere Distribution | `ahk-v0.9.15-x86_64-linux-gnu.tar.gz` | `ahk-v0.9.15-aarch64-linux-gnu.tar.gz` |

Neben jeder Datei liegt eine zweite, deren Name auf `.sha256` endet: die
Prüfsumme der ersten, mit der Sie prüfen, ob ein Download vollständig ist.

`0.9.15` ist die Version des Releases, gegen das diese Seite geschrieben wurde.
Bei einem neueren Release tragen die Namen die neuere Nummer, und die Befehle
unten sind mit ihr dieselben.

## Debian und Ubuntu: das Deb-Paket

Dies ist das Paket für jedes Debian und jedes Ubuntu, das noch unterstützt
wird. Linux Mint hat direkt danach einen eigenen Abschnitt.

1. **Laden Sie das Paket und seine Prüfsumme herunter**, von der Seite des
   Releases oder aus dem Terminal:

   ```sh
   wget https://github.com/danalec/ahk/releases/download/v0.9.15/ahk-v0.9.15-x86_64-linux-gnu.deb
   wget https://github.com/danalec/ahk/releases/download/v0.9.15/ahk-v0.9.15-x86_64-linux-gnu.deb.sha256
   ```

   `wget: command not found` bedeutet, dass die Maschine kein `wget` hat:
   `sudo apt install wget` bringt es. `curl -LO`, gefolgt von derselben Adresse,
   tut dasselbe auf einer Maschine, die ein `curl` hat.

2. **Prüfen Sie den Download.** Im Ordner der beiden Dateien:

   ```sh
   sha256sum -c ahk-v0.9.15-x86_64-linux-gnu.deb.sha256
   ```

   Die Antwort muss `ahk-v0.9.15-x86_64-linux-gnu.deb: OK` sein. Alles andere
   bedeutet, dass die Datei nicht die veröffentlichte ist: laden Sie sie erneut
   herunter.

3. **Installieren Sie es:**

   ```sh
   sudo apt install ./ahk-v0.9.15-x86_64-linux-gnu.deb
   ```

   `sudo` fragt nach Ihrem Passwort. Das `./` vor dem Namen sagt apt, dass die
   Datei auf Ihrer Festplatte liegt und nicht in einem Repository; ohne es sagt
   apt, dass es das Paket nicht finden kann. apt zeigt dann, was es gleich
   installiert -- das Paket und die Bibliotheken, die es empfiehlt --, und fragt,
   ob es fortfahren soll: drücken Sie Enter.

4. **Prüfen Sie es**, wie in [prüfen, ob es funktioniert](#prüfen-ob-es-funktioniert).

## Linux Mint, Schritt für Schritt: das Deb-Paket

Ein Linux Mint ist darunter ein Ubuntu -- Linux Mint 22 besteht aus Ubuntu
24.04, und Linux Mint 21 aus Ubuntu 22.04 --, und Linux Mint Debian Edition ist
ein Debian: alle nehmen dasselbe `.deb`. Das Paket ist das des Abschnitts oben;
was sich ändert, ist der Weg dorthin, denn auf einem Mint ist die Hälfte davon
Klicken.

Linux Mint wird für den Prozessor `x86_64` veröffentlicht, auf einem Mint ist
die Datei also die mit `x86_64` im Namen.

1. **Laden Sie im Browser herunter.** Öffnen Sie Firefox (das erste Symbol der
   Leiste am unteren Bildschirmrand) und gehen Sie zu:

   https://github.com/danalec/ahk/releases/latest

   Klappen Sie **Assets** auf und klicken Sie diese beiden Namen nacheinander
   an:

   ```
   ahk-v0.9.15-x86_64-linux-gnu.deb
   ahk-v0.9.15-x86_64-linux-gnu.deb.sha256
   ```

   Jeder Klick speichert eine Datei. Beide landen in Ihrem Download-Ordner, der
   `/home/<your name>/Downloads` ist, sofern Sie ihn im Browser nicht geändert
   haben.

2. **Öffnen Sie ein Terminal.** Drücken Sie `Ctrl+Alt+T`, oder öffnen Sie das
   Menü, gehen Sie zu **Zubehör** und klicken Sie auf **Terminal**.

3. **Gehen Sie in den Download-Ordner**:

   ```sh
   cd ~/Downloads
   ```

   `~` ist Ihr Benutzerordner, `/home/<your name>`, das ist also dasselbe wie
   `cd /home/<your name>/Downloads`.

4. **Prüfen Sie, ob die beiden Dateien da sind und ob der Download vollständig
   ist**:

   ```sh
   ls ahk-*
   sha256sum -c ahk-v0.9.15-x86_64-linux-gnu.deb.sha256
   ```

   Die erste Zeile listet die beiden Dateien. Die zweite muss
   `ahk-v0.9.15-x86_64-linux-gnu.deb: OK` antworten; alles andere bedeutet, dass
   der Download nicht zu Ende ging, und ein erneuter Klick auf die Datei auf der
   Seite behebt das.

5. **Installieren Sie das Paket**:

   ```sh
   sudo apt install ./ahk-v0.9.15-x86_64-linux-gnu.deb
   ```

   Das Passwort, nach dem `sudo` fragt, ist das, mit dem Sie sich anmelden, und
   während Sie es tippen, zeigt der Bildschirm nichts an: das ist normal, tippen
   Sie es und drücken Sie Enter. apt listet dann auf, was es gleich installiert
   -- das Paket und die Bibliotheken, die es empfiehlt --, und endet mit
   `Do you want to continue? [Y/n]`: drücken Sie Enter.

6. **Probieren Sie es im selben Terminal**:

   ```sh
   ahk --surface | tail -n 1
   echo 'MsgBox "hello"' | ahk
   ```

   Der erste gibt eine Zeile aus, die die Namen zählt, die der Runner trägt. Der
   zweite führt ein Skript aus einer Zeile aus und gibt einen Bericht in JSON
   aus, in dem `"output":["hello"]` der Text der `MsgBox` ist.

7. **Führen Sie ein eigenes Skript aus.** Öffnen Sie Ihren Texteditor, schreiben
   Sie diese eine Zeile und speichern Sie sie als `hello.ahk` in Ihrem
   Dokumente-Ordner (`/home/<your name>/Documents`):

   ```
   MsgBox "hello from a file"
   ```

   Führen Sie es dann aus:

   ```sh
   ahk ~/Documents/hello.ahk
   ```

   Der Bericht auf dem Bildschirm sagt `"output":["hello from a file"]`.

8. **Das Menü.** Das Anwendungsmenü hat jetzt einen Eintrag `ahk` (suchen Sie
   `ahk` im Menü). Er öffnet ein Terminal, in dem der Befehl auf ein
   eingetipptes Skript wartet, und das wollen Sie nicht: schließen Sie es, und
   führen Sie Ihre Skripte wie im Schritt oben aus dem Terminal aus.

Zum Aktualisieren wiederholen Sie die Schritte 1 und 5 mit der Datei des
neueren Releases. Zum Entfernen: `sudo apt remove ahk`.

## Fedora, Red Hat, Rocky Linux, AlmaLinux, CentOS Stream: das RPM-Paket

Dies ist das Paket für Fedora, für Red Hat Enterprise Linux 9 und 10, für Rocky
Linux und AlmaLinux und für CentOS Stream.

1. **Laden Sie das Paket und seine Prüfsumme herunter**:

   ```sh
   wget https://github.com/danalec/ahk/releases/download/v0.9.15/ahk-v0.9.15-x86_64-linux-gnu.rpm
   wget https://github.com/danalec/ahk/releases/download/v0.9.15/ahk-v0.9.15-x86_64-linux-gnu.rpm.sha256
   ```

2. **Prüfen Sie den Download**:

   ```sh
   sha256sum -c ahk-v0.9.15-x86_64-linux-gnu.rpm.sha256
   ```

   Die Antwort muss `ahk-v0.9.15-x86_64-linux-gnu.rpm: OK` sein.

3. **Installieren Sie es**:

   ```sh
   sudo dnf install ./ahk-v0.9.15-x86_64-linux-gnu.rpm
   ```

   `sudo` fragt nach Ihrem Passwort, und `dnf` fragt, ob es fortfahren soll:
   drücken Sie `y` und dann Enter.

4. **Prüfen Sie es**, wie in [prüfen, ob es funktioniert](#prüfen-ob-es-funktioniert).

Das Paket ist nicht mit dem Schlüssel eines Repositorys signiert. `dnf`
installiert ein Paket, das Sie ihm per Pfad übergeben, ohne danach zu fragen;
die Prüfsumme ist das, was sagt, dass die Datei die veröffentlichte ist.

## openSUSE Leap und Tumbleweed: das RPM-Paket

openSUSE installiert dasselbe `.rpm` mit `zypper`. Zwei Optionen des dritten
Schritts sagen etwas für Sie: `--allow-unsigned-rpm`, weil `zypper` ein Paket
verweigert, das nicht signiert ist, sofern Sie es nicht sagen, und
`--recommends`, weil `zypper` so eingestellt sein kann, dass es überspringt, was
ein Paket empfiehlt, und was dieses empfiehlt, ist das, was die Fenster eines
Skripts zeichnet.

1. **Laden Sie das Paket und seine Prüfsumme herunter**:

   ```sh
   wget https://github.com/danalec/ahk/releases/download/v0.9.15/ahk-v0.9.15-x86_64-linux-gnu.rpm
   wget https://github.com/danalec/ahk/releases/download/v0.9.15/ahk-v0.9.15-x86_64-linux-gnu.rpm.sha256
   ```

2. **Prüfen Sie den Download**:

   ```sh
   sha256sum -c ahk-v0.9.15-x86_64-linux-gnu.rpm.sha256
   ```

   Die Antwort muss `ahk-v0.9.15-x86_64-linux-gnu.rpm: OK` sein.

3. **Installieren Sie es**:

   ```sh
   sudo zypper install --recommends --allow-unsigned-rpm ./ahk-v0.9.15-x86_64-linux-gnu.rpm
   ```

   `sudo` fragt nach Ihrem Passwort, und `zypper` zeigt eine Zusammenfassung --
   das Paket und unter anderem Python mit GTK, das die Fenster eines Skripts
   zeichnet --, und fragt, ob es fortfahren soll: drücken Sie `y` und dann
   Enter.

4. **Prüfen Sie es**, wie in [prüfen, ob es funktioniert](#prüfen-ob-es-funktioniert).

Das Paket ist nicht mit dem Schlüssel eines Repositorys signiert, und die
Option sagt, dass Sie das wissen: die Prüfsumme ist das, was sagt, dass die
Datei die veröffentlichte ist. `--recommends` ändert auf einem Desktop nichts,
wo die Empfehlungen ohnehin befolgt werden; es sind die Images der Container von
openSUSE, die sie abschalten, und diese Seite wurde auf einem von ihnen
gemessen.

## Arch Linux, Manjaro und EndeavourOS: der AUR

Hier gibt es nichts von Hand herunterzuladen: das Paket liegt im Arch User
Repository unter dem Namen `ahk`, holt das Archiv des Releases und installiert
es.

Der Weg ohne einen Helfer für den AUR:

```sh
sudo pacman -S --needed git base-devel
git clone https://aur.archlinux.org/ahk.git
cd ahk
makepkg -si
```

`makepkg -si` baut das Paket und installiert es; es fragt nach Ihrem Passwort
und ob es fortfahren soll.

Wenn Sie bereits einen Helfer für den AUR verwenden, installiert dessen eigener
Befehl dasselbe Paket (`yay -S ahk` für `yay`; der Befehl eines anderen Helfers
ist dessen eigener).

Das Paket des AUR installiert den Befehl unter `/usr/bin/ahk`, mit den beiden
Programmen, die die Fenster und das Tray zeichnen, neben dem Binary, und es
empfiehlt Python mit GTK dafür: eine `Gui` eines Skripts braucht die beiden, und
`sudo pacman -S --needed python-gobject gtk3` bringt sie.

Das Paket des AUR kann ein Release hinter dieser Seite liegen. Seine Version
steht auf der Seite des Pakets:
https://aur.archlinux.org/packages/ahk

## Jede andere Distribution: das portable Archiv

Das Archiv enthält das Binary, seinen Ordner `helper/`, das README und die
Lizenz. Es braucht nichts installiert, und nichts installiert es: Sie entpacken
es in Ihren eigenen Ordner und verlinken den Befehl in Ihren Pfad. Die Nutzer
von Nix und von Homebrew unter Linux haben einen eigenen Weg: das README sagt
ihn.

1. **Laden Sie das Archiv und seine Prüfsumme herunter**:

   ```sh
   wget https://github.com/danalec/ahk/releases/download/v0.9.15/ahk-v0.9.15-x86_64-linux-gnu.tar.gz
   wget https://github.com/danalec/ahk/releases/download/v0.9.15/ahk-v0.9.15-x86_64-linux-gnu.tar.gz.sha256
   ```

2. **Prüfen Sie den Download**:

   ```sh
   sha256sum -c ahk-v0.9.15-x86_64-linux-gnu.tar.gz.sha256
   ```

3. **Entpacken Sie es und verlinken Sie den Befehl**:

   ```sh
   mkdir -p ~/.local/opt/ahk ~/.local/bin
   tar -xzf ahk-v0.9.15-x86_64-linux-gnu.tar.gz -C ~/.local/opt/ahk --strip-components=1
   ln -s ../opt/ahk/ahk ~/.local/bin/ahk
   ```

   Die beiden Programme, die die Fenster und das Tray eines Skripts zeichnen,
   liegen in `~/.local/opt/ahk/helper/` neben dem Binary, und der Runner sucht
   sie dort: lassen Sie den Ordner ganz, und verlinken Sie auf das Binary, statt
   es zu verschieben.

4. **Stellen Sie sicher, dass der Befehl in Ihrem Pfad steht.** Die meisten
   Distributionen legen `~/.local/bin` beim nächsten Anmelden in den Pfad. Um
   es im offenen Terminal zu verwenden:

   ```sh
   export PATH="$HOME/.local/bin:$PATH"
   ```

5. **Prüfen Sie es**, wie in [prüfen, ob es funktioniert](#prüfen-ob-es-funktioniert).

## Prüfen, ob es funktioniert

In einem Terminal:

```sh
ahk --surface | tail -n 1
```

Dies gibt eine Zeile aus, die die Namen der Sprache zählt, die der Runner
trägt, und es ist der Beweis, dass das Binary auf Ihrer Maschine läuft.

Führen Sie dann ein Skript aus einer Zeile aus:

```sh
echo 'MsgBox "hello"' | ahk
```

Der Text zwischen den Anführungszeichen geht als Skript hinein, und der Runner
antwortet mit einem Bericht in JSON auf dem Bildschirm. Im Bericht ist
`"output":["hello"]` der Text, den das Skript mit `MsgBox` geschrieben hat: der
Befehl hat ein AutoHotkey-Skript ausgeführt, und der Bericht ist die Art, wie er
Ihnen sagt, was geschehen ist. [runner-and-report.md](../../runner-and-report.md)
sagt, wie man den Rest davon liest.

Um zu wissen, welche Version installiert ist:

```sh
dpkg -l ahk          # Debian, Ubuntu, Linux Mint
rpm -q ahk           # Fedora, RHEL, Rocky, Alma, openSUSE
```

## Aktualisieren und entfernen

Zum Aktualisieren laden Sie das Paket des neueren Releases herunter und
installieren es auf dieselbe Weise: der Paketmanager ersetzt die vorhandene
Version.

Zum Entfernen:

```sh
sudo apt remove ahk          # Debian, Ubuntu, Linux Mint
sudo dnf remove ahk          # Fedora, RHEL, Rocky, Alma
sudo zypper remove ahk       # openSUSE
sudo pacman -R ahk           # Arch, Manjaro, EndeavourOS
```

Mit dem portablen Archiv ist Entfernen das Löschen des Ordners
(`rm -r ~/.local/opt/ahk`) und des Links (`rm ~/.local/bin/ahk`).

## Wenn etwas schiefgeht

**`E: Unable to locate package ./ahk-v0.9.15-...`**, oder apt kann das Paket
nicht finden. Das `./` fehlt vor dem Namen der Datei, oder das Terminal ist
nicht im Ordner des Downloads (`cd ~/Downloads`, wenn die Datei aus dem Browser
kam).

**`package architecture (amd64) does not match system (arm64)`**, oder dasselbe
umgekehrt. Die Datei ist für eine andere Art von Prozessor: sehen Sie nach, was
`uname -m` antwortet, und nehmen Sie die Datei, die dieses Wort im Namen hat.

**`nothing provides glibc >= 2.31 needed by ahk`**, oder `dpkg` sagt, dass das
Paket von `libc6 (>= 2.31)` abhängt und nicht installiert wird. Das System ist
älter als das Binary: jedes Release, das noch unterstützt wird, trägt die
glibc, die es braucht, und ein älteres nicht. Auf einem solchen System sind die
Wege Nix und das Bauen aus den Quellen, wie das README sagt.

**`ahk: command not found`** nach dem portablen Archiv. `~/.local/bin` steht
nicht im Pfad dieses Terminals: die Zeile
`export PATH="$HOME/.local/bin:$PATH"` legt es dorthin, und ein neues Anmelden
erledigt das auf den meisten Distributionen.

**Ein Skript, das ein Fenster öffnet, bleibt mit `the window helper stopped
answering` stehen.** Der Runner hat das Programm gefunden, das das Fenster
zeichnet, und das Programm konnte nicht weitermachen: entweder gibt es keine
grafische Sitzung (ein Terminal über `ssh` oder eine Maschine ohne Desktop),
oder die Bibliotheken, aus denen das Programm besteht, sind nicht installiert.
Das Zweite beheben die Pakete von Python und GTK:

```sh
sudo apt install python3-gi gir1.2-gtk-3.0      # Debian, Ubuntu, Linux Mint
sudo dnf install python3-gobject gtk3           # Fedora, RHEL, Rocky, Alma
sudo zypper install --recommends --allow-unsigned-rpm ./ahk-v0.9.15-x86_64-linux-gnu.rpm   # openSUSE
```

Unter openSUSE ist der Befehl wieder die Installation: mit `--recommends`
bringt sie die Pakete von Python mit GTK, deren Namen sich mit der Version von
Python des Releases ändern (`python313-gobject` auf Leap 16.1 und auf
Tumbleweed, als dies gemessen wurde), und die GTK-Dateien, die Python sucht
(`typelib-1_0-Gtk-3_0`).

**Ein Skript bleibt mit `a window is a Windows window, and this desktop does
not make one` stehen.** Das Binary ist allein: der Ordner `helper/`, der
daneben gehört, ist nicht da, was passiert, wenn das Binary für sich aus dem
Archiv kopiert wurde. Installieren Sie das Paket, oder legen Sie den Ordner
`helper/` wieder neben das Binary.

## Wo es gemessen wurde

Jedes Paket wurde auf einem sauberen Container jedes der folgenden Systeme
installiert, das Binary lief darin, die beiden Helfer wurden neben dem Binary
gefunden, und der Paketmanager installierte, was das Paket empfiehlt (Python mit
GTK, geprüft auf Debian 13, Fedora 43, Rocky Linux 10 und openSUSE). Auf jedem
von ihnen war die Antwort von `ahk --surface` die Zeile, die 843 Namen zählt.

| Das System | Seine glibc | Das Paket |
|---|---|---|
| Debian 12 (bookworm) und 13 (trixie) | 2.36, 2.41 | das Deb-Paket |
| Ubuntu 22.04, 24.04, 25.10 und 26.04 | 2.35, 2.39, 2.42, 2.43 | das Deb-Paket |
| Linux Mint 22.3 (das Image des Mint, darunter ein Ubuntu 24.04) | 2.39 | das Deb-Paket |
| Fedora 43 | 2.42 | das RPM-Paket |
| Rocky Linux 9 und 10, AlmaLinux 10 | 2.34, 2.39, 2.39 | das RPM-Paket |
| openSUSE Leap 16.1 und Tumbleweed | 2.40, 2.44 | das RPM-Paket |
| Arch Linux (ein Container des aktuellen Images) | 2.44 | das Paket des AUR, `ahk` |

Auf Debian 13, auf Fedora 43 und auf Linux Mint 22.3 wurde jeder Befehl dieser
Seite so eingetippt, wie er hier steht: der Download, die Prüfung der Prüfsumme,
die Installation, `dpkg -l ahk` oder `rpm -q ahk`, ein am Befehl eingetipptes
Skript und ein aus einer Datei ausgeführtes Skript sowie das Entfernen. Die
Schritte wurden aus einem Terminal ohne Desktop gemacht, also antwortete
`ahk --surface`, ein Skript aus einer Zeile antwortete, und das Programm, das
ein Fenster zeichnet, startete -- und blieb stehen, wie es dort geschieht, wo es
keine grafische Sitzung gibt
([wenn etwas schiefgeht](#wenn-etwas-schiefgeht)). Ein Fenster selbst wurde auf
keinem dieser Systeme gezeichnet, und die Klicks des Abschnitts von Mint sind
die seines Desktops, den ein Container nicht hat.

Der Weg von Arch wurde auf einem sauberen Container von Arch gemessen, gegen
das im AUR veröffentlichte Paket: `git clone` der Seite des Pakets,
`makepkg -si`, und die Installation antwortete mit `ahk 0.9.15-1`, die beiden
Helfer wurden neben dem Binary unter `/usr/lib/ahk` gefunden, und das Binary
lief. Die Befehle sind die des
[Wikis des AUR](https://wiki.archlinux.org/title/Arch_User_Repository). Der
Helfer des AUR (`yay -S ahk`) wurde hier nicht ausgeführt, und die optionalen
Pakete, die das Paket nennt (`python-gobject`, `gtk3`), wurden auf demselben
Arch belegt: mit ihnen startet das Programm, das ein Fenster zeichnet.
