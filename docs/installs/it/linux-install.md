# Installare ahk su Linux

| [English](../linux-install.md) | [Español](../es/linux-install.md) | [Português (Brasil)](../pt-BR/linux-install.md) | [Français](../fr/linux-install.md) | [Italiano](linux-install.md) | [Polski](../pl/linux-install.md) | [Türkçe](../tr/linux-install.md) | [Deutsch](../de/linux-install.md) | [Русский](../ru/linux-install.md) | [日本語](../ja/linux-install.md) | [中文（简体）](../zh/linux-install.md) | [繁體中文](../zh-Hant/linux-install.md) | [한국어](../ko/linux-install.md) |

Language: Italiano


> **Pagine correlate:** [Guida della piattaforma Linux](../../platforms/linux.md) · [Portale delle piattaforme](../../platforms.md) · [Backend del desktop](../../design/it/desktop-backend.md) · Altri sistemi operativi: [Windows](windows-install.md) · [macOS](macos-install.md) · [FreeBSD](freebsd-install.md)

Guida passo per passo all'installazione su Linux del comando `ahk`, organizzata
per famiglia di distribuzioni. Niente qui richiede più di un terminale.

Ogni comando di questa pagina è stato eseguito su un sistema pulito di ogni
distribuzione che nomina, con i pacchetti della release 0.9.10. L'elenco è alla
fine: [dove è stato misurato](#dove-è-stato-misurato).

- [Che cosa ottieni](#che-cosa-ottieni)
- [Passo 0: scoprire che cosa si sta eseguendo](#passo-0-scoprire-che-cosa-si-sta-eseguendo)
- [Debian e Ubuntu: il pacchetto deb](#debian-e-ubuntu-il-pacchetto-deb)
- [Linux Mint, passo per passo: il pacchetto deb](#linux-mint-passo-per-passo-il-pacchetto-deb)
- [Fedora, Red Hat, Rocky Linux, AlmaLinux, CentOS Stream: il pacchetto rpm](#fedora-red-hat-rocky-linux-almalinux-centos-stream-il-pacchetto-rpm)
- [openSUSE Leap e Tumbleweed: il pacchetto rpm](#opensuse-leap-e-tumbleweed-il-pacchetto-rpm)
- [Arch Linux, Manjaro ed EndeavourOS: l'AUR](#arch-linux-manjaro-ed-endeavouros-laur)
- [Qualsiasi altra distribuzione: l'archivio portatile](#qualsiasi-altra-distribuzione-larchivio-portatile)
- [Verificare che funzioni](#verificare-che-funzioni)
- [Aggiornare e rimuovere](#aggiornare-e-rimuovere)
- [Quando qualcosa va storto](#quando-qualcosa-va-storto)
- [Dove è stato misurato](#dove-è-stato-misurato)

---

## Che cosa ottieni

`ahk` è un solo comando. Esegue uno script di AutoHotkey, il linguaggio del
programma omonimo per Windows, su Linux: uno script può digitare, cliccare,
leggere lo schermo, sorvegliare la tastiera per una hotkey e aprire le proprie
finestre. [language-guide.md](../../language-guide.md) è il linguaggio, e
[runner-and-report.md](../../runner-and-report.md) è il comando.

Il pacchetto della tua distribuzione mette quattro cose sul disco:

| Che cosa | Dove, con il pacchetto deb | Dove, con il pacchetto rpm |
|---|---|---|
| il comando `ahk` | `/usr/bin/ahk`, un link al binario | lo stesso |
| il binario, e i due programmi che disegnano le finestre e la tray di uno script | `/usr/lib/ahk/ahk` e `/usr/lib/ahk/helper/` | `/usr/libexec/ahk/ahk` e `/usr/libexec/ahk/helper/` |
| la voce del menu delle applicazioni, e l'icona | `/usr/share/applications/ahk.desktop` e `/usr/share/icons/hicolor/` | lo stesso |
| il README e la licenza | `/usr/share/doc/ahk/` | `/usr/share/doc/ahk/` e `/usr/share/licenses/ahk/` |

Il pacchetto chiede anche al gestore dei pacchetti di installare le librerie che
servono a uno script quando tocca il desktop -- Python e GTK, che disegnano le
finestre, e le librerie di X11, per la tastiera e il puntatore -- così uno
script che apre una finestra funziona subito dopo l'installazione.

## Passo 0: scoprire che cosa si sta eseguendo

Aprire un terminale e digitare queste due righe:

```sh
cat /etc/os-release      # the name of your distribution, and its version
uname -m                 # the kind of processor: x86_64, or aarch64
```

Due risposte decidono quale file scaricare. La prima è il nome della
distribuzione (`PRETTY_NAME`, nella risposta della prima riga). La seconda è il
processore: una macchina che risponde `x86_64` prende i file con `x86_64` nel
nome, e una che risponde `aarch64` -- i processori ARM, sulle schede piccole e
su qualche portatile -- prende i file con `aarch64`.

Poi aprire la pagina delle release:

https://github.com/danalec/ahk/releases/latest

e aprire **Assets**. Questo è il file che la tua distribuzione vuole:

| La tua distribuzione | `x86_64` | `aarch64` (ARM64) |
|---|---|---|
| Debian, Ubuntu, Linux Mint | `ahk-v0.9.10-x86_64-linux-gnu.deb` | `ahk-v0.9.10-aarch64-linux-gnu.deb` |
| Fedora, Red Hat, Rocky Linux, AlmaLinux, CentOS Stream, openSUSE | `ahk-v0.9.10-x86_64-linux-gnu.rpm` | `ahk-v0.9.10-aarch64-linux-gnu.rpm` |
| Arch Linux, Manjaro, EndeavourOS | nessuno: vedere [la sezione Arch](#arch-linux-manjaro-ed-endeavouros-laur) | nessuno: vedere [la sezione Arch](#arch-linux-manjaro-ed-endeavouros-laur) |
| qualsiasi altra distribuzione | `ahk-v0.9.10-x86_64-linux-gnu.tar.gz` | `ahk-v0.9.10-aarch64-linux-gnu.tar.gz` |

Accanto a ogni file ce n'è un secondo il cui nome finisce in `.sha256`: il
checksum del primo, che è il modo per controllare che un download sia integro.

`0.9.10` è la versione della release contro cui questa pagina è stata scritta.
Su una release più recente i nomi portano il numero più recente, e i comandi qui
sotto sono gli stessi con quel numero.

## Debian e Ubuntu: il pacchetto deb

Questo è il pacchetto di tutte le Debian e di tutte le Ubuntu ancora supportate. Linux
Mint ha una sezione propria subito dopo questa.

1. **Scaricare il pacchetto e il suo checksum**, dalla pagina della release, o
   dal terminale:

   ```sh
   wget https://github.com/danalec/ahk/releases/download/v0.9.10/ahk-v0.9.10-x86_64-linux-gnu.deb
   wget https://github.com/danalec/ahk/releases/download/v0.9.10/ahk-v0.9.10-x86_64-linux-gnu.deb.sha256
   ```

   `wget: command not found` significa che la macchina non ha `wget`:
   `sudo apt install wget` lo porta. `curl -LO`, seguito dallo stesso
   indirizzo, fa lo stesso su una macchina che ha `curl`.

2. **Controllare il download.** Nella cartella dei due file:

   ```sh
   sha256sum -c ahk-v0.9.10-x86_64-linux-gnu.deb.sha256
   ```

   La risposta deve essere `ahk-v0.9.10-x86_64-linux-gnu.deb: OK`. Qualsiasi
   altra cosa significa che il file non è quello che è stato pubblicato:
   scaricarlo di nuovo.

3. **Installarlo:**

   ```sh
   sudo apt install ./ahk-v0.9.10-x86_64-linux-gnu.deb
   ```

   `sudo` chiede la password. Il `./` davanti al nome è quello che dice ad apt
   che il file è sul tuo disco e non in un repository; senza di esso, apt dice
   che non trova il pacchetto. apt poi mostra quello che sta per installare --
   il pacchetto, e le librerie che raccomanda -- e chiede se continuare:
   premere Invio.

4. **Controllarlo**, come in [verificare che funzioni](#verificare-che-funzioni).

## Linux Mint, passo per passo: il pacchetto deb

Un Linux Mint è un Ubuntu sotto la superficie -- Linux Mint 22 è fatto di Ubuntu 24.04, e
Linux Mint 21 di Ubuntu 22.04 -- e Linux Mint Debian Edition è un Debian: tutti
prendono lo stesso `.deb`. Il pacchetto è quello della sezione qui sopra; quello
che cambia è la strada per arrivarci, perché su un Mint metà è cliccare.

Linux Mint è pubblicato per il processore `x86_64`, quindi su un Mint il file è
quello con `x86_64` nel nome.

1. **Scaricare nel browser.** Aprire Firefox (la prima icona del pannello, in
   fondo allo schermo) e andare a:

   https://github.com/danalec/ahk/releases/latest

   Aprire **Assets**, e cliccare questi due nomi, uno dopo l'altro:

   ```
   ahk-v0.9.10-x86_64-linux-gnu.deb
   ahk-v0.9.10-x86_64-linux-gnu.deb.sha256
   ```

   Ogni clic salva un file. Entrambi vanno nella tua cartella dei download, che
   è `/home/<il tuo nome>/Downloads` a meno che tu non l'abbia cambiata nel
   browser.

2. **Aprire un terminale.** Premere `Ctrl+Alt+T`, oppure aprire il menu, andare
   su **Accessori** e cliccare **Terminale**.

3. **Andare nella cartella dei download**:

   ```sh
   cd ~/Downloads
   ```

   `~` è la tua cartella utente, `/home/<il tuo nome>`, quindi questo è lo
   stesso di `cd /home/<il tuo nome>/Downloads`.

4. **Controllare che i due file ci siano, e che il download sia integro**:

   ```sh
   ls ahk-*
   sha256sum -c ahk-v0.9.10-x86_64-linux-gnu.deb.sha256
   ```

   La prima riga elenca i due file. La seconda deve rispondere
   `ahk-v0.9.10-x86_64-linux-gnu.deb: OK`; qualsiasi altra cosa significa che il
   download non è finito, e cliccare di nuovo il file sulla pagina lo sistema.

5. **Installare il pacchetto**:

   ```sh
   sudo apt install ./ahk-v0.9.10-x86_64-linux-gnu.deb
   ```

   La password che `sudo` chiede è quella con cui accedi, e non appare nulla
   sullo schermo mentre la digiti: è normale, digitarla e premere Invio. apt poi
   elenca quello che sta per installare -- il pacchetto, e le librerie che
   raccomanda -- e finisce con `Do you want to continue? [Y/n]`: premere Invio.

6. **Provarlo, nello stesso terminale**:

   ```sh
   ahk --surface | tail -n 1
   echo 'MsgBox "hello"' | ahk
   ```

   Il primo stampa una riga che conta i nomi che il runner porta. Il secondo
   esegue uno script di una riga, e stampa un report in JSON in cui
   `"output":["hello"]` è il testo del `MsgBox`.

7. **Eseguire uno script tuo.** Aprire il tuo editor di testo, scrivere questa
   riga e salvarla come `hello.ahk` nella tua cartella dei documenti
   (`/home/<il tuo nome>/Documents`):

   ```
   MsgBox "hello from a file"
   ```

   Poi eseguirlo:

   ```sh
   ahk ~/Documents/hello.ahk
   ```

   Il report sullo schermo dice `"output":["hello from a file"]`.

8. **Il menu.** Il menu delle applicazioni ora ha una voce `ahk` (cercare
   `ahk` nel menu). Apre un terminale in cui il comando aspetta uno script
   digitato lì, che non è quello che vuoi: chiuderlo, ed eseguire i tuoi script
   dal terminale come al passo qui sopra.

Per aggiornare, fare di nuovo i passi 1 e 5 con il file della release più
recente. Per rimuovere: `sudo apt remove ahk`.

## Fedora, Red Hat, Rocky Linux, AlmaLinux, CentOS Stream: il pacchetto rpm

Questo è il pacchetto di Fedora, di Red Hat Enterprise Linux 9 e 10, di Rocky
Linux e AlmaLinux, e di CentOS Stream.

1. **Scaricare il pacchetto e il suo checksum**:

   ```sh
   wget https://github.com/danalec/ahk/releases/download/v0.9.10/ahk-v0.9.10-x86_64-linux-gnu.rpm
   wget https://github.com/danalec/ahk/releases/download/v0.9.10/ahk-v0.9.10-x86_64-linux-gnu.rpm.sha256
   ```

2. **Controllare il download**:

   ```sh
   sha256sum -c ahk-v0.9.10-x86_64-linux-gnu.rpm.sha256
   ```

   La risposta deve essere `ahk-v0.9.10-x86_64-linux-gnu.rpm: OK`.

3. **Installarlo**:

   ```sh
   sudo dnf install ./ahk-v0.9.10-x86_64-linux-gnu.rpm
   ```

   `sudo` chiede la password, e `dnf` chiede se continuare: premere `y` e poi
   Invio.

4. **Controllarlo**, come in [verificare che funzioni](#verificare-che-funzioni).

Il pacchetto non è firmato con la chiave di un repository. `dnf` installa un
pacchetto che gli passi per percorso senza chiedere di questo; il checksum è
quello che dice che il file è quello che è stato pubblicato.

## openSUSE Leap e Tumbleweed: il pacchetto rpm

openSUSE installa lo stesso `.rpm` con `zypper`. Due opzioni del terzo passo
dicono cose per te: `--allow-unsigned-rpm`, perché `zypper` rifiuta un pacchetto
che non è firmato a meno che tu non lo dica, e `--recommends`, perché `zypper`
può essere impostato per saltare quello che un pacchetto raccomanda, e quello
che questo raccomanda è ciò che disegna le finestre di uno script.

1. **Scaricare il pacchetto e il suo checksum**:

   ```sh
   wget https://github.com/danalec/ahk/releases/download/v0.9.10/ahk-v0.9.10-x86_64-linux-gnu.rpm
   wget https://github.com/danalec/ahk/releases/download/v0.9.10/ahk-v0.9.10-x86_64-linux-gnu.rpm.sha256
   ```

2. **Controllare il download**:

   ```sh
   sha256sum -c ahk-v0.9.10-x86_64-linux-gnu.rpm.sha256
   ```

   La risposta deve essere `ahk-v0.9.10-x86_64-linux-gnu.rpm: OK`.

3. **Installarlo**:

   ```sh
   sudo zypper install --recommends --allow-unsigned-rpm ./ahk-v0.9.10-x86_64-linux-gnu.rpm
   ```

   `sudo` chiede la password, e `zypper` mostra un riepilogo -- il pacchetto, e
   tra il resto Python con GTK, che disegna le finestre di uno script -- e chiede
   se continuare: premere `y` e poi Invio.

4. **Controllarlo**, come in [verificare che funzioni](#verificare-che-funzioni).

Il pacchetto non è firmato con la chiave di un repository, e l'opzione dice che
lo sai: il checksum è quello che dice che il file è quello che è stato
pubblicato. `--recommends` non cambia nulla su un desktop, dove le
raccomandazioni vengono seguite comunque; sono le immagini dei container di
openSUSE che le disattivano, e questa pagina è stata misurata su una di esse.

## Arch Linux, Manjaro ed EndeavourOS: l'AUR

Non c'è niente da scaricare a mano: il pacchetto è nell'Arch User Repository
sotto il nome `ahk`, e scarica l'archivio della release e lo installa.

La via senza un helper per l'AUR:

```sh
sudo pacman -S --needed git base-devel
git clone https://aur.archlinux.org/ahk.git
cd ahk
makepkg -si
```

`makepkg -si` costruisce il pacchetto e lo installa; chiede la password, e se
continuare.

Se già usi un helper per l'AUR, il suo comando installa lo stesso pacchetto
(`yay -S ahk`, per `yay`; il comando di un altro helper è il suo).

Il pacchetto dell'AUR installa il comando sotto `/usr/bin/ahk`, con i due
programmi che disegnano le finestre e la tray accanto al binario, e raccomanda
Python con GTK per essi: una `Gui` di uno script ha bisogno dei due, e
`sudo pacman -S --needed python-gobject gtk3` li porta.

Il pacchetto dell'AUR può essere una release indietro rispetto a questa pagina.
La sua versione è sulla pagina del pacchetto:
https://aur.archlinux.org/packages/ahk

## Qualsiasi altra distribuzione: l'archivio portatile

L'archivio porta il binario, la sua cartella `helper/`, il README e la licenza.
Non ha bisogno di niente installato, e niente lo installa: lo scompatti nella
tua cartella e colleghi il comando al tuo path. Gli utenti di Nix, e di Homebrew
su Linux, hanno una via propria: il README la dice.

1. **Scaricare l'archivio e il suo checksum**:

   ```sh
   wget https://github.com/danalec/ahk/releases/download/v0.9.10/ahk-v0.9.10-x86_64-linux-gnu.tar.gz
   wget https://github.com/danalec/ahk/releases/download/v0.9.10/ahk-v0.9.10-x86_64-linux-gnu.tar.gz.sha256
   ```

2. **Controllare il download**:

   ```sh
   sha256sum -c ahk-v0.9.10-x86_64-linux-gnu.tar.gz.sha256
   ```

3. **Scompattarlo, e collegare il comando**:

   ```sh
   mkdir -p ~/.local/opt/ahk ~/.local/bin
   tar -xzf ahk-v0.9.10-x86_64-linux-gnu.tar.gz -C ~/.local/opt/ahk --strip-components=1
   ln -s ../opt/ahk/ahk ~/.local/bin/ahk
   ```

   I due programmi che disegnano le finestre e la tray di uno script sono in
   `~/.local/opt/ahk/helper/`, accanto al binario, e il runner li cerca lì:
   tenere la cartella intera, e collegare il binario invece di spostarlo.

4. **Assicurarsi che il comando sia nel tuo path.** La maggior parte delle
   distribuzioni mette `~/.local/bin` nel path la volta successiva che accedi.
   Per usarlo nel terminale che hai aperto:

   ```sh
   export PATH="$HOME/.local/bin:$PATH"
   ```

5. **Controllarlo**, come in [verificare che funzioni](#verificare-che-funzioni).

## Verificare che funzioni

In un terminale:

```sh
ahk --surface | tail -n 1
```

Questo stampa una riga che conta i nomi del linguaggio che il runner porta, ed è
la prova che il binario gira sulla tua macchina.

Poi eseguire uno script di una riga:

```sh
echo 'MsgBox "hello"' | ahk
```

Il testo tra le virgolette entra come script, e il runner risponde con un report
in JSON sullo schermo. Nel report, `"output":["hello"]` è il testo che lo script
ha scritto con `MsgBox`: il comando ha eseguito uno script di AutoHotkey, e il
report è come ti dice che cosa è successo. [runner-and-report.md](../../runner-and-report.md)
dice come leggere il resto.

Per sapere quale versione è installata:

```sh
dpkg -l ahk          # Debian, Ubuntu, Linux Mint
rpm -q ahk           # Fedora, RHEL, Rocky, Alma, openSUSE
```

## Aggiornare e rimuovere

Per aggiornare, scaricare il pacchetto della release più recente e installarlo
allo stesso modo: il gestore dei pacchetti sostituisce la versione che c'è.

Per rimuovere:

```sh
sudo apt remove ahk          # Debian, Ubuntu, Linux Mint
sudo dnf remove ahk          # Fedora, RHEL, Rocky, Alma
sudo zypper remove ahk       # openSUSE
sudo pacman -R ahk           # Arch, Manjaro, EndeavourOS
```

Con l'archivio portatile, rimuovere è cancellare la cartella
(`rm -r ~/.local/opt/ahk`) e il link (`rm ~/.local/bin/ahk`).

## Quando qualcosa va storto

**`E: Unable to locate package ./ahk-v0.9.10-...`**, o apt non trova il
pacchetto. Manca il `./` davanti al nome del file, oppure il terminale non è
nella cartella del download (`cd ~/Downloads`, se il file è venuto dal browser).

**`package architecture (amd64) does not match system (arm64)`**, o lo stesso al
contrario. Il file è per un altro tipo di processore: guardare che cosa risponde
`uname -m`, e prendere il file che ha quella parola nel nome.

**`nothing provides glibc >= 2.31 needed by ahk`**, o `dpkg` dice che il
pacchetto dipende da `libc6 (>= 2.31)` e che non verrà installato. Il sistema è
più vecchio del binario: ogni release ancora supportata porta la glibc che le
serve, e una più vecchia no. Su un sistema così le vie sono Nix e la
compilazione dai sorgenti, come dice il README.

**`ahk: command not found`** dopo l'archivio portatile. `~/.local/bin` non è nel
path di questo terminale: la riga
`export PATH="$HOME/.local/bin:$PATH"` ce lo mette, e un nuovo login lo fa sulla
maggior parte delle distribuzioni.

**Uno script che apre una finestra si ferma con `the window helper stopped
answering`.** Il runner ha trovato il programma che disegna la finestra, e il
programma non è potuto andare avanti: o non c'è una sessione grafica (un
terminale su `ssh`, o una macchina senza desktop), oppure le librerie di cui il
programma è fatto non sono installate. Il secondo caso si sistema con i pacchetti
di Python e GTK:

```sh
sudo apt install python3-gi gir1.2-gtk-3.0      # Debian, Ubuntu, Linux Mint
sudo dnf install python3-gobject gtk3           # Fedora, RHEL, Rocky, Alma
sudo zypper install --recommends --allow-unsigned-rpm ./ahk-v0.9.10-x86_64-linux-gnu.rpm   # openSUSE
```

Su openSUSE il comando è l'installazione di nuovo: con `--recommends` porta i
pacchetti di Python con GTK, i cui nomi cambiano con la versione di Python della
release (`python313-gobject` su Leap 16.1 e su Tumbleweed quando questo è stato
misurato), e i file di GTK che Python cerca (`typelib-1_0-Gtk-3_0`).

**Uno script si ferma con `a window is a Windows window, and this desktop does
not make one`.** Il binario è solo: la cartella `helper/` che va accanto ad esso
non c'è, cosa che succede quando il binario è stato copiato fuori dall'archivio
da solo. Installare il pacchetto, o rimettere la cartella `helper/` accanto al
binario.

## Dove è stato misurato

Ogni pacchetto è stato installato su un container pulito di ogni sistema qui
sotto, il binario ha girato in esso, i due helper sono stati trovati accanto al
binario, e il gestore dei pacchetti ha installato quello che il pacchetto
raccomanda (Python con GTK, controllato su Debian 13, Fedora 43, Rocky Linux 10
e openSUSE). Su ognuno di essi la risposta di `ahk --surface` è stata la riga che
conta 843 nomi.

| Il sistema | La sua glibc | Il pacchetto |
|---|---|---|
| Debian 12 (bookworm) e 13 (trixie) | 2.36, 2.41 | il pacchetto deb |
| Ubuntu 22.04, 24.04, 25.10 e 26.04 | 2.35, 2.39, 2.42, 2.43 | il pacchetto deb |
| Linux Mint 22.3 (l'immagine del Mint, un Ubuntu 24.04 sotto) | 2.39 | il pacchetto deb |
| Fedora 43 | 2.42 | il pacchetto rpm |
| Rocky Linux 9 e 10, AlmaLinux 10 | 2.34, 2.39, 2.39 | il pacchetto rpm |
| openSUSE Leap 16.1 e Tumbleweed | 2.40, 2.44 | il pacchetto rpm |
| Arch Linux (un container dell'immagine corrente) | 2.44 | il pacchetto dell'AUR, `ahk` |

Su Debian 13, su Fedora 43 e su Linux Mint 22.3 ogni comando di questa pagina è
stato digitato come è qui: il download, il controllo del checksum,
l'installazione, `dpkg -l ahk` o `rpm -q ahk`, uno script digitato al comando e
uno script eseguito da un file, e la rimozione. I passi sono stati fatti da un
terminale senza desktop, quindi `ahk --surface` ha risposto, uno script di una
riga ha risposto, e il programma che disegna una finestra si è avviato -- e si è
fermato, come fa dove non c'è una sessione grafica
([quando qualcosa va storto](#quando-qualcosa-va-storto)). Una finestra vera non
è stata disegnata su nessuno di questi sistemi, e i clic della sezione del Mint
sono quelli del suo desktop, che un container non ha.

La via di Arch è stata misurata su un container pulito di Arch, contro il
pacchetto pubblicato nell'AUR: `git clone` della pagina del pacchetto,
`makepkg -si`, e l'installazione ha risposto `ahk 0.9.10-1`, i due helper sono
stati trovati accanto al binario sotto `/usr/lib/ahk`, e il binario ha girato. I
comandi sono quelli della
[wiki dell'AUR](https://wiki.archlinux.org/title/Arch_User_Repository).
L'helper dell'AUR (`yay -S ahk`) non è stato eseguito qui, e i pacchetti
facoltativi che il pacchetto nomina (`python-gobject`, `gtk3`) sono stati provati
sullo stesso Arch: con essi, il programma che disegna una finestra si avvia.
