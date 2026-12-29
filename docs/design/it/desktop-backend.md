# Il backend del desktop

| [English](../desktop-backend.md) | [Español](../es/desktop-backend.md) | [Português (Brasil)](../pt-BR/desktop-backend.md) | [Français](../fr/desktop-backend.md) | [Italiano](desktop-backend.md) | [Polski](../pl/desktop-backend.md) | [Türkçe](../tr/desktop-backend.md) | [Deutsch](../de/desktop-backend.md) | [Русский](../ru/desktop-backend.md) | [日本語](../ja/desktop-backend.md) | [中文（简体）](../zh/desktop-backend.md) | [繁體中文](../zh-Hant/desktop-backend.md) | [한국어](../ko/desktop-backend.md) |

Language: Italiano


Il linguaggio non fa I/O da solo. Tutto quello che uno script fa alla macchina --
digitare un tasto, muovere il puntatore, leggere un pixel, guardare una finestra,
leggere gli appunti, chiamare una libreria -- passa da un solo trait, e il crate
che lo implementa è `ahk-box`. Quell'implementazione è l'oggetto di questo
documento.

La versione breve, e quella da leggere per prima: **il backend è un desktop
Linux.** La sua tastiera è un dispositivo uinput, il suo puntatore è un
dispositivo uinput, il suo schermo si legge con `grim`, i suoi dialoghi sono
`zenity`, il suo suono è `pactl`. Su un host che non è Linux il crate compila
comunque e ognuna di quelle azioni risponde con un motivo -- `NotLinux` quando la
primitiva è un dispositivo del kernel, oppure il fallimento del programma che la
primitiva invoca (`grim failed: sh: line 0: grim: not found`) quando non lo è.
Non risponde un valore sbagliato e non risponde `false`. Quel rifiuto è onesto e
vale la pena conoscerlo, ma è la risposta del box e non di uno script su un altro
host: Windows, macOS e FreeBSD hanno backend nativi che rispondono alle loro
macchine ([platforms.md](../../platforms.md)).

I file, la rete (`curl`) e le chiamate native (la libreria dell'host stesso) sono
del programma e non del desktop; sugli altri host i backend nativi rispondono
anche al resto.

Il box porta anche la **GUI e i menu** (tramite l'helper GTK della finestra), il
**modello a oggetti della sessione** (D-Bus, il cui oggetto è un `DBusObject`, e
l'ospite del box per i `ProgID` che esistono solo su Windows), la **messaggistica
e gli eventi di X11** e la **lettura della memoria del processo**
(`/proc/self/mem`). Questi sono descritti alla fine di questo documento.

## Capitoli di approfondimento

- [Capacità, input, finestre, hotkey e GUI](../../backend/capabilities.md) — tastiera, puntatore, schermo, finestre, appunti, suono, dialoghi, file, rete, processi di dispositivo, hotkey, messaggistica ed eventi X11, e GUI/menu GTK
- [Chiamate native, variabili, COM/D-Bus, Wayland/XKB e memoria](../../backend/native-and-ipc.md) — `DllCall`, mappatura delle librerie Win32, variabili di macchina e d'ambiente, shim COM nativi e `DBusObject`, XKB/Wayland/AT-SPI2 universale, e `/proc/self/mem`
- [windows-backend.md](../../windows-backend.md) e [desktop-backend-windows.md](desktop-backend-windows.md) — dettagli del backend nativo di Windows
- [platforms.md](../../platforms.md) — matrice delle piattaforme tra Linux, Windows, macOS e FreeBSD

## Le diciassette capacità

`ahk::desktop::Desktop` è la somma di diciassette trait e non ha metodi propri.
Un desktop scrive quelli che ha, e i metodi che non scrive ricadono in un
default; la maggior parte dei default rifiuta con una frase come "this desktop
cannot ...", e alcuni rispondono il valore vuoto di una macchina che non dice.

| Trait | A che cosa serve | Il box lo implementa |
| --- | --- | --- |
| `Keyboard` | Digitare testo, premere un tasto, tenere premuto un tasto, leggere quali tasti sono giù. | Sì, con uinput. |
| `Pointer` | Cliccare, muovere, tenere premuto e rilasciare un pulsante, leggere la posizione, impostare la velocità e il ritardo. | Sì, con un puntatore uinput assoluto. |
| `Screen` | Catturare una regione, leggere un pixel, cercare un colore, leggere la dimensione dello schermo. | Sì, con `grim`. |
| `WindowsRead` | Se una finestra è attiva, se una esiste, il titolo di quella attiva. | Sì, tramite il compositor. |
| `WindowsChange` | La modifica di una finestra: spostarla, scriverne il titolo, renderla attiva, chiuderla. | Sì, tramite il compositor. |
| `Processes` | Eseguire un comando, lanciare un programma, leggere e scrivere una variabile d'ambiente. | Sì, tramite `sh -c`. |
| `Files` | Ogni operazione su file, cartelle e ini, e la directory di lavoro. | Sì, sul filesystem. |
| `Clipboard` | Leggere il testo degli appunti, scriverlo. | Sì, con `wl-paste` / `wl-copy` o `xclip` / `xsel`. |
| `Timers` | Se il desktop prende in carico i timer. | Sì -- e non li prende in carico. |
| `Hotkeys` | Registrare una hotkey, togliersene una, elencarle, chiedere quale è scattata. | Sì, guardando la tastiera. |
| `Native` | Chiamare una funzione di una libreria. | Sì, con un trampolino. |
| `Com` | Il modello a oggetti della sessione: un oggetto di un altro programma, e i suoi membri. | Sì, con D-Bus, con gli shim del COM della v1, e con l'ospite per i `ProgID` di Windows. |
| `Sound` | Leggere e impostare il volume, leggere e impostare il mute, riprodurre un file, riprodurre un tono. | Sì, con `pactl` e `paplay`. |
| `Machine` | L'utente, il computer, la shell, le cartelle, la versione, la lingua, l'elevazione, i tempi di inattività. | Sì, dalla macchina Linux. |
| `Dialogs` | Una casella di input, una selezione di file, una selezione di cartella. | Sì, con `zenity`. |
| `Network` | Scaricare un file. | Sì, con `curl`. |
| `Pictures` | Caricare un'immagine, cercare un'immagine sullo schermo. | Sì, con il crate `png` e `grim`. |

Le finestre sono due trait e non uno: `WindowsRead` interroga la macchina e
`WindowsChange` le scrive. Un nome che fa una domanda e un nome che scrive non
hanno bisogno della stessa capacità della macchina, e un host che porta uno dei
due non deve portare l'altro. Il trait `Windows` è la somma dei due e non ha
metodi propri: è il nome che `Desktop` porta e il nome che i chiamanti
conoscono.

La decisione di progetto dietro la separazione è nel trait stesso: un desktop
con una tastiera e senza puntatore lo dice solo del puntatore, e allo script che
chiede il puntatore viene detto perché non può averlo. Non c'è
un'implementazione generica, quindi un nuovo implementatore scrive tutti e
diciassette e il compilatore assicura che nessuno sia stato dimenticato.

La regola che ne segue: **una domanda a cui la macchina non sa rispondere
fallisce con il motivo.** Non risponde `false`, e non risponde zero. Uno script
che non sa dire se la finestra giusta è davanti deve fermarsi, perché uno script
che digita nella finestra sbagliata è peggio di uno script che fallisce.

## Le piattaforme, una accanto all'altra

I nomi del dialetto sono gli stessi su ogni piattaforma. Il desktop è l'unica
cosa che differisce, e differisce molto.

| Area | Linux + Wayland (il box) | Linux + X11 | FreeBSD | macOS | Windows (questa workstation) |
| --- | --- | --- | --- | --- | --- |
| Tastiera | dispositivo uinput, 4 s per apparire | XTEST tramite Xlib, o uinput | XTEST tramite Xlib | eventi CoreGraphics, con Accessibility | `SendInput`, `WH_JOURNALPLAYBACK` (`SendPlay`) e `BlockInput` di user32 |
| Puntatore | dispositivo uinput assoluto | XTEST, rispetta il focus del server | XTEST, rispetta il focus del server | eventi CoreGraphics, con Accessibility | `SendInput` di user32 |
| Schermo | `grim` | `XGetImage` tramite Xlib | `XGetImage` tramite Xlib | `screencapture`; dimensione e monitor da CoreGraphics | `BitBlt` e `GetDIBits` |
| La lettura di una finestra | `ext_foreign_toplevel_list_v1` + `zcosmic_toplevel_info_v1` | toplevel Xlib | toplevel Xlib | `CGWindowListCopyWindowInfo` per l'elenco e il pid, e i figli dell'Accessibility per il testo e i controlli | `EnumWindows` e i criteri di user32 |
| La finestra dello script | l'helper GTK della finestra | l'helper GTK della finestra | l'helper GTK della finestra | l'helper di un Mac (`helper/ahk-gui-mac.py`), nello stesso JSON-lines dell'helper del box | le finestre di user32 |
| La modifica di una finestra di un altro programma | l'IPC del compositor, e il motivo quando non ne ha | l'elenco dei toplevel Xlib e l'EWMH | l'elenco dei toplevel Xlib e l'EWMH | l'Accessibility: `AXPosition`, `AXSize`, `AXTitle`, `AXRaise` e i pulsanti della chiusura e dello zoom | `EnumWindows` e i criteri di user32 |
| Appunti | `wl-paste` / `wl-copy` | `xclip` o `xsel`, o il motivo | `xclip` o `xsel` | `pbpaste` / `pbcopy` | Gli appunti di user32 |
| Suono | `pactl` / `paplay` | Gli stessi comandi | base nativa `/usr/sbin/mixer` per il volume e il mute di master e microfono; `paplay`/`pw-play`/`play`/`aplay` per la riproduzione | CoreAudio, il mixer AppleScript, `afplay` | Il volume dell'endpoint di WASAPI |
| Dialoghi | `zenity` | `zenity` | `zenity` / `notify-send` dai port di FreeBSD | `osascript` per i selettori; la casella di un messaggio è disegnata dall'helper della finestra, con l'icona dello script | L'`IFileDialog` della shell |
| File | Il filesystem | Il filesystem | Il filesystem | Il filesystem -- funziona | Il filesystem -- funziona |
| Rete | `curl` | `curl` | `curl` | `curl` -- funziona | `curl` -- funziona |
| Hotkey | Un `/dev/input/eventN` osservato (hotkey, hotstring, `InputHook` selettivo via `EVIOCGRAB` + `/dev/uinput`) | I tasti X11 del server + `InputHook` selettivo su `/dev/input/eventN` | `XGrabKey` + XInput2 (`libXi.so.6` `XI_RawKey*`/`XI_RawButton*`) per hotstring e keybinding dell'hook, e `XGrabKeyboard` per `InputHook` selettivo | `RegisterEventHotKey` di Carbon + hotstring con `CGEventTap` e `InputHook` | `RegisterHotKey` + `WH_KEYBOARD_LL`/`WH_MOUSE_LL` per `InputHook` e hotstring |
| Chiamate native | `dlopen` / `dlsym` | `dlopen` / `dlsym` | `dlopen` / `dlsym` | `dlopen` / `dlsym` -- funziona, con il trampolino della macchina | `LoadLibraryW` / `GetProcAddress` -- funziona |
| Le librerie di Windows | Il raven | Il raven | rifiuta: non c'è un loader di Windows | rifiuta: non c'è un loader di Windows | Chiamate direttamente; non c'è un raven |
| Macchina | La macchina Linux | La macchina Linux | L'ambiente | La macchina Unix | L'ambiente |
| Immagini | `png` + `grim` | `png` + `XGetImage` | `png` | `png` | `png` per un file, la cattura per lo schermo |
| La memoria di un processo | `/proc/self/mem` | `/proc/self/mem` | `/proc/self/mem`, quando procfs è montato | `mach_vm_read_overwrite` e `mach_vm_write` | `ReadProcessMemory` |
| Il modello a oggetti | gli shim, D-Bus e l'ospite | gli shim, D-Bus e l'ospite | gli shim e D-Bus | l'AppleScript di un'applicazione | COM |

Il backend è tre implementazioni degli stessi diciassette trait:

- `LabDesktop`, in `ahk-box::desktop` e nei suoi moduli fratelli, è quello
  uinput/Wayland. È quello che il runner crea per impostazione predefinita, e
  compila ovunque e funziona su Linux.
- `X11Desktop`, in `ahk-box::x11`, è quello X11. È compilato solo per Linux e
  FreeBSD, ed è selezionato da `AHK_DESKTOP=x11` quando i simboli di Xlib e
  XTEST si risolvono. È additivo: niente in `desktop.rs` cambia comportamento
  quando viene scelto.
- `WindowsDesktop`, in `ahk-box::windows`, è quello Windows. È compilato solo per
  Windows e il runner lo crea lì per il solo target
  (`crates/ahk-cli/src/main.rs:154-171`): non c'è un interruttore per
  sceglierlo, perché il desktop Linux non c'è per essere scelto al suo posto.
  Il suo piano è in [`windows-backend.md`](../../windows-backend.md).

Il desktop di un Mac è il `LabDesktop` del box con i rami di macOS: gli appunti,
lo schermo, i dialoghi, la riproduzione di un suono e l'apertura di un file
passano dagli strumenti del sistema, e la tastiera, il puntatore e i monitor sono
i CoreGraphics della macchina (`ahk-box::macos::desktop`). Un processo a cui la
persona non ha permesso di inviare eventi rifiuta con il nome del permesso di
Accessibility, e i tasti che teneva vengono rilasciati quando l'esecuzione
finisce. Le finestre della sessione e i controlli delle finestre altrui vengono
da `ahk-box::macos::windows` e `ahk-box::macos::accessibility`, le hotkey
(`RegisterEventHotKey` di Carbon), le hotstring (`CGEventTap` +
`CGEventKeyboardGetUnicodeString`) e l'`InputHook` dal vivo (`CGEventTap`) da
`ahk-box::macos::hotkeys`, il suono da `ahk-box::macos::sound`, l'automazione
delle applicazioni da `ahk-box::macos::applescript`, la memoria dei processi da
`mach_vm_read_overwrite`/`mach_vm_write`, e la GUI e i menu popup dello script
dall'helper PyObjC (`helper/ahk-gui-mac.py`). Un processo a cui la persona non ha
permesso di inviare eventi o di leggere lo schermo rifiuta con il nome del
permesso, e i tasti, i pulsanti e le hotkey che teneva vengono rilasciati quando
l'esecuzione finisce. La messaggistica verso finestre altrui, il selettore di
cartella e di nome per il salvataggio, l'interfaccia a oggetti dell'AppleScript e
ogni operazione dell'helper GUI di macOS (`64/64`, 0 rifiutate) sono portati ora;
quello che ancora rifiuta con il motivo della macchina è
sempre-in-primo-piano/alfa/regione su una finestra altrui (l'Accessibility di un
Mac non ha un attributo di quel tipo).

Il desktop di FreeBSD è lo `X11Desktop` di `ahk-box::x11`, ed è il default lì
(`ahk-box::freebsd`): un FreeBSD non ha un dispositivo uinput, e il runner non
parte su un desktop la cui tastiera rifiuta. I due desktop sono separati: l'unico
codice che condividono è `ahk-box::bsd`, le poche primitive del livello dati che
le due macchine hanno davvero in comune (la tabella dei processi da `ps`, il
layout BSD di un `sockaddr`, il numero di `O_NONBLOCK`). Quel modulo è tutta la
condivisione, e ogni desktop nomina quello che ne prende, così i due si possono
separare di nuovo cancellando un file.

I nomi sono i nomi della v2 su ogni piattaforma; il desktop di questo albero è
quello Linux, e quello Windows risponde alle domande della macchina su cui gira
lo script.

FreeBSD è l'altro host che il crate nomina: non ha `/dev/uinput`, quindi è il
backend X11 e nient'altro.

### Che cosa significa "fallisce", esattamente

Una capacità che l'host non ha non risponde `false` e non risponde zero. Risponde
`Err` con una frase, e il runtime la trasforma nell'`error` del report. Uno
script può catturarla con `try`, e un client la legge da `error`.

L'unica cosa che non è un fallimento su nessun host è una domanda la cui risposta
è davvero "no": una finestra che non c'è è `Absent` e `WinExist` risponde 0, e un
file che non c'è è il testo vuoto. La differenza tra "no" e "non sa dire" è tutto
il punto dell'enum `WindowAnswer`, ed è il motivo per cui il controllo del focus
su una sessione Wayland è un pixel e non un titolo di finestra.

## Guidare un desktop vero

Uno script di questo runtime fa quello che farebbe una persona:

- digita tasti in qualunque cosa abbia il focus;
- muove il puntatore vero e clicca cose vere;
- può lanciare programmi, e restano lanciati dopo che lo script finisce;
- può scrivere gli appunti, e gli appunti sono condivisi con tutto;
- può impostare il volume della macchina;
- può fare una domanda all'utente e aspettare la risposta.

Tre abitudini rendono questo sicuro.

**Leggi lo script prima di eseguirlo.** Non c'è una sandbox e non c'è un prompt
di permesso: `Send "rm -rf"` digitato in un terminale è una persona che lo
digita. Uno script che viene da altrove è uno script da leggere prima.

**Tieni a mente l'arresto di emergenza.** L'esecuzione è arrestabile
dall'esterno tramite il file pid, e il file pid è descritto in
[il runner e il report](../../runner-and-report.md#the-pid-file-and-the-emergency-stop).
Il flag `--timeout` e la ringhiera dei passi sono i limiti dentro il runtime, e
nessuno dei due ferma un'istruzione che è già lenta.

**Controlla il focus, non darlo per scontato.** Uno script che digita nella
finestra sbagliata è peggio di uno script che fallisce. Le tre letture che
funzionano qualunque sia il desktop sono `MouseGetPos`, `PixelGetColor` e
`PixelSearch`, e si leggono dal frame che il compositor disegna. `WinActive` e
`WinExist` sono le domande a livello di finestra, e su un compositor che non
pubblica il focus la risposta è un motivo e non un'ipotesi.

Il primo uso della tastiera e del puntatore costa quattro secondi ciascuno,
perché il compositor deve adottare il dispositivo. Uno script che clicca una
volta e legge un pixel è uno script che impiega nove secondi, e non è una
regressione: è il prezzo del fatto che il dispositivo è un dispositivo vero.

---
