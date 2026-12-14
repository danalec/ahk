# Das Desktop-Backend

| [English](../desktop-backend.md) | [Español](../es/desktop-backend.md) | [Português (Brasil)](../pt-BR/desktop-backend.md) | [Français](../fr/desktop-backend.md) | [Italiano](../it/desktop-backend.md) | [Polski](../pl/desktop-backend.md) | [Türkçe](../tr/desktop-backend.md) | [Deutsch](desktop-backend.md) | [Русский](../ru/desktop-backend.md) | [日本語](../ja/desktop-backend.md) | [中文（简体）](../zh/desktop-backend.md) | [繁體中文](../zh-Hant/desktop-backend.md) | [한국어](../ko/desktop-backend.md) |

Language: Deutsch


Die Sprache macht kein eigenes I/O. Alles, was ein Skript mit der Maschine
tut -- eine Taste tippen, den Zeiger bewegen, ein Pixel lesen, ein Fenster
ansehen, die Zwischenablage lesen, eine Bibliothek aufrufen --, geht durch einen
Trait, und das Crate, das ihn implementiert, ist `ahk-box`. Diese
Implementierung ist das Thema dieses Dokuments.

Die kurze Fassung, und die, die zuerst zu lesen ist: **das Backend ist ein
Linux-Desktop.** Seine Tastatur ist ein uinput-Gerät, sein Zeiger ist ein
uinput-Gerät, sein Bildschirm wird mit `grim` gelesen, seine Dialoge sind
`zenity`, sein Sound ist `pactl`. Auf einem Host, der nicht Linux ist,
kompiliert das Crate weiterhin, und jede dieser Aktionen antwortet mit einem
Grund -- `NotLinux`, wenn das Primitiv ein Kernel-Gerät ist, oder mit dem Fehler
des Programms, an das das Primitiv auslagert, wenn es das nicht ist
(`grim failed: sh: line 0: grim: not found`). Es antwortet nicht mit einem
falschen Wert und nicht mit `false`. Diese Verweigerung ist ehrlich, und es
lohnt sich, sie zu kennen, aber sie ist die Antwort der Box und nicht eines
Skripts auf einem anderen Host: Windows, macOS und FreeBSD haben native
Backends, die ihre eigenen Maschinen beantworten
([platforms.md](../../platforms.md)).

Die Dateien, das Netzwerk (`curl`) und die nativen Aufrufe (die Bibliothek des
Hosts selbst) gehören dem Programm und nicht dem Desktop; auf den anderen Hosts
beantworten die nativen Backends auch den Rest.

Die Box trägt außerdem die **GUI und die Menüs** (über den GTK-Helfer des
Fensters), das **Objektmodell der Sitzung** (D-Bus, dessen Objekt ein
`DBusObject` ist, und den Gast der Box für die `ProgID`s, die es nur unter
Windows gibt), die **Nachrichten und Ereignisse von X11** und das **Lesen des
Speichers des Prozesses** (`/proc/self/mem`). Diese werden am Ende dieses
Dokuments beschrieben.

## Vertiefende Kapitel

- [Fähigkeiten, Eingabe, Fenster, Hotkeys und GUI](../../backend/capabilities.md) — Tastatur, Zeiger, Bildschirm, Fenster, Zwischenablage, Sound, Dialoge, Dateien, Netzwerk, Geräteprozesse, Hotkeys, X11-Nachrichten/-Ereignisse und GTK-GUI/-Menüs
- [Native Aufrufe, Variablen, COM/D-Bus, Wayland/XKB und Speicher](../../backend/native-and-ipc.md) — `DllCall`, Zuordnung der Win32-Bibliotheken, Maschinen- und Umgebungsvariablen, native COM-Shims und `DBusObject`, universelles XKB/Wayland/AT-SPI2 und `/proc/self/mem`
- [windows-backend.md](../../windows-backend.md) und [desktop-backend-windows.md](desktop-backend-windows.md) — Details des nativen Windows-Backends
- [platforms.md](../../platforms.md) — die Plattformmatrix über Linux, Windows, macOS und FreeBSD

## Die siebzehn Fähigkeiten

`ahk::desktop::Desktop` ist die Summe von siebzehn Traits und hat keine eigene
Methode. Ein Desktop schreibt die, die er hat, und die Methoden, die er nicht
schreibt, fallen auf einen Default zurück; die meisten Defaults verweigern mit
einem Satz wie "this desktop cannot ...", und einige antworten mit dem leeren
Wert einer Maschine, die nichts sagt.

| Trait | Wofür er da ist | Die Box implementiert ihn |
| --- | --- | --- |
| `Keyboard` | Text tippen, eine Taste drücken, eine Taste halten, lesen, welche Tasten unten sind. | Ja, mit uinput. |
| `Pointer` | Klicken, bewegen, eine Taste halten und loslassen, die Position lesen, die Geschwindigkeit und die Verzögerung setzen. | Ja, mit einem absoluten uinput-Zeiger. |
| `Screen` | Eine Region aufnehmen, ein Pixel lesen, nach einer Farbe suchen, die Größe des Bildschirms lesen. | Ja, mit `grim`. |
| `WindowsRead` | Ob ein Fenster aktiv ist, ob eines existiert, der Titel des aktiven. | Ja, über den Compositor. |
| `WindowsChange` | Die Änderung eines Fensters: es verschieben, seinen Titel schreiben, es aktiv machen, es schließen. | Ja, über den Compositor. |
| `Processes` | Einen Befehl ausführen, ein Programm starten, eine Umgebungsvariable lesen und schreiben. | Ja, über `sh -c`. |
| `Files` | Jede Datei-, Ordner- und ini-Operation und das Arbeitsverzeichnis. | Ja, auf dem Dateisystem. |
| `Clipboard` | Den Text der Zwischenablage lesen, ihn schreiben. | Ja, mit `wl-paste` / `wl-copy` oder `xclip` / `xsel`. |
| `Timers` | Ob der Desktop die Timer übernimmt. | Ja -- und er übernimmt sie nicht. |
| `Hotkeys` | Einen Hotkey registrieren, einen wegnehmen, sie auflisten, fragen, welcher ausgelöst hat. | Ja, indem er die Tastatur beobachtet. |
| `Native` | Eine Funktion einer Bibliothek aufrufen. | Ja, mit einer Trampoline. |
| `Com` | Das Objektmodell der Sitzung: ein Objekt eines anderen Programms und seine Member. | Ja, mit D-Bus, mit den Shims des COM der v1 und mit dem Gast für die `ProgID`s von Windows. |
| `Sound` | Die Lautstärke lesen und setzen, das Stummschalten lesen und setzen, eine Datei abspielen, einen Ton abspielen. | Ja, mit `pactl` und `paplay`. |
| `Machine` | Der Nutzer, der Computer, die Shell, die Ordner, die Version, die Sprache, die Erhöhung, die Leerlaufzeiten. | Ja, aus der Linux-Maschine. |
| `Dialogs` | Ein Eingabefeld, eine Dateiauswahl, eine Ordnerauswahl. | Ja, mit `zenity`. |
| `Network` | Eine Datei herunterladen. | Ja, mit `curl`. |
| `Pictures` | Ein Bild laden, ein Bild auf dem Bildschirm suchen. | Ja, mit dem Crate `png` und `grim`. |

Die Fenster sind zwei Traits und nicht einer: `WindowsRead` fragt die Maschine,
und `WindowsChange` schreibt in sie. Ein Name, der eine Frage stellt, und ein
Name, der einen schreibt, brauchen nicht dieselbe Fähigkeit der Maschine, und
ein Host, der einen von ihnen trägt, muss nicht den anderen tragen. Der Trait
`Windows` ist die Summe der beiden und hat keine eigene Methode: er ist der
Name, den `Desktop` trägt, und der Name, den die Aufrufer kennen.

Die Entwurfsentscheidung hinter der Trennung steckt im Trait selbst: ein
Desktop mit Tastatur und ohne Zeiger sagt das allein über den Zeiger, und dem
Skript, das den Zeiger verlangt, wird gesagt, warum es ihn nicht haben kann. Es
gibt keine Pauschalimplementierung, also schreibt ein neuer Implementierer alle
siebzehn, und der Compiler stellt sicher, dass keiner vergessen wurde.

Die Regel, die daraus folgt: **eine Frage, die die Maschine nicht beantworten
kann, scheitert mit dem Grund.** Sie antwortet nicht `false` und nicht null. Ein
Skript, das nicht sagen kann, ob das richtige Fenster vorne ist, muss anhalten,
denn ein Skript, das in das falsche Fenster tippt, ist schlimmer als ein Skript,
das scheitert.

## Die Plattformen im Vergleich

Die Namen des Dialekts sind auf jeder Plattform dieselben. Der Desktop ist das
eine, was sich unterscheidet, und er unterscheidet sich stark.

| Bereich | Linux + Wayland (die Box) | Linux + X11 | FreeBSD | macOS | Windows (diese Workstation) |
| --- | --- | --- | --- | --- | --- |
| Tastatur | uinput-Gerät, 4 s bis es erscheint | XTEST über Xlib, oder uinput | XTEST über Xlib | CoreGraphics-Ereignisse, mit Bedienungshilfen | `SendInput`, `WH_JOURNALPLAYBACK` (`SendPlay`) und `BlockInput` von user32 |
| Zeiger | Absolutes uinput-Gerät | XTEST, beachtet den Fokus des Servers | XTEST, beachtet den Fokus des Servers | CoreGraphics-Ereignisse, mit Bedienungshilfen | `SendInput` von user32 |
| Bildschirm | `grim` | `XGetImage` über Xlib | `XGetImage` über Xlib | `screencapture`; Größe und Monitore aus CoreGraphics | `BitBlt` und `GetDIBits` |
| Das Lesen eines Fensters | `ext_foreign_toplevel_list_v1` + `zcosmic_toplevel_info_v1` | Xlib-Toplevels | Xlib-Toplevels | `CGWindowListCopyWindowInfo` für die Liste und die pid und die Kinder der Bedienungshilfen für den Text und die Steuerelemente | `EnumWindows` und die Kriterien von user32 |
| Das Fenster des Skripts | der GTK-Helfer des Fensters | der GTK-Helfer des Fensters | der GTK-Helfer des Fensters | der Helfer eines Mac (`helper/ahk-gui-mac.py`), in denselben JSON-Zeilen wie der Helfer der Box | die Fenster von user32 |
| Die Änderung eines Fensters eines anderen Programms | das IPC des Compositors, und der Grund, wenn er keins hat | die Xlib-Toplevel-Liste und die EWMH | die Xlib-Toplevel-Liste und die EWMH | die Bedienungshilfen: `AXPosition`, `AXSize`, `AXTitle`, `AXRaise` und die Tasten des Schließens und des Zooms | `EnumWindows` und die Kriterien von user32 |
| Zwischenablage | `wl-paste` / `wl-copy` | `xclip` oder `xsel`, oder der Grund | `xclip` oder `xsel` | `pbpaste` / `pbcopy` | Die Zwischenablage von user32 |
| Sound | `pactl` / `paplay` | Dieselben Befehle | native Basis `/usr/sbin/mixer` für Master- und Mikrofonlautstärke/-stummschaltung; `paplay`/`pw-play`/`play`/`aplay` für die Wiedergabe | CoreAudio, der AppleScript-Mixer, `afplay` | Die Endpunktlautstärke von WASAPI |
| Dialoge | `zenity` | `zenity` | `zenity` / `notify-send` aus den FreeBSD-Ports | `osascript` für die Auswahldialoge; das Feld einer Nachricht zeichnet der Helfer des Fensters, mit dem Symbol des Skripts | Das `IFileDialog` der Shell |
| Dateien | Das Dateisystem | Das Dateisystem | Das Dateisystem | Das Dateisystem -- funktioniert | Das Dateisystem -- funktioniert |
| Netzwerk | `curl` | `curl` | `curl` | `curl` -- funktioniert | `curl` -- funktioniert |
| Hotkeys | Ein beobachtetes `/dev/input/eventN` (Hotkeys, Hotstrings, selektives `InputHook` über `EVIOCGRAB` + `/dev/uinput`) | Die X11-Tasten des Servers + selektives `InputHook` über `/dev/input/eventN` | `XGrabKey` + XInput2 (`libXi.so.6` `XI_RawKey*`/`XI_RawButton*`) für Hotstrings und Hook-Tastenbindungen und `XGrabKeyboard` für selektives `InputHook` | Carbon `RegisterEventHotKey` + `CGEventTap` für Hotstrings und `InputHook` | `RegisterHotKey` + `WH_KEYBOARD_LL`/`WH_MOUSE_LL` für `InputHook` und Hotstrings |
| Native Aufrufe | `dlopen` / `dlsym` | `dlopen` / `dlsym` | `dlopen` / `dlsym` | `dlopen` / `dlsym` -- funktioniert, mit der Trampoline der Maschine | `LoadLibraryW` / `GetProcAddress` -- funktioniert |
| Bibliotheken von Windows | Der Raven | Der Raven | verweigert: es gibt keinen Loader von Windows | verweigert: es gibt keinen Loader von Windows | Direkt aufgerufen; es gibt keinen Raven |
| Maschine | Die Linux-Maschine | Die Linux-Maschine | Die Umgebung | Die Unix-Maschine | Die Umgebung |
| Bilder | `png` + `grim` | `png` + `XGetImage` | `png` | `png` | `png` für eine Datei, die Aufnahme für den Bildschirm |
| Der Speicher eines Prozesses | `/proc/self/mem` | `/proc/self/mem` | `/proc/self/mem`, wenn das procfs eingehängt ist | `mach_vm_read_overwrite` und `mach_vm_write` | `ReadProcessMemory` |
| Das Objektmodell | die Shims, D-Bus und der Gast | die Shims, D-Bus und der Gast | die Shims und D-Bus | das AppleScript einer Anwendung | COM |

Das Backend sind drei Implementierungen derselben siebzehn Traits:

- `LabDesktop`, in `ahk-box::desktop` und seinen Nachbarmodulen, ist der
  uinput/Wayland-Desktop. Er ist der, den der Runner standardmäßig macht, und er
  kompiliert überall und funktioniert unter Linux.
- `X11Desktop`, in `ahk-box::x11`, ist der X11-Desktop. Er ist auf Linux und
  FreeBSD per Compile-Gate beschränkt, und er wird über `AHK_DESKTOP=x11`
  ausgewählt, wenn die Xlib- und XTEST-Symbole auflösen. Er ist additiv: nichts
  in `desktop.rs` ändert sein Verhalten, wenn er gewählt wird.
- `WindowsDesktop`, in `ahk-box::windows`, ist der Windows-Desktop. Er ist auf
  Windows per Compile-Gate beschränkt, und der Runner macht ihn dort allein
  über das Ziel (`crates/ahk-cli/src/main.rs:154-171`): es gibt keinen Schalter,
  um ihn zu wählen, weil der Linux-Desktop nicht da ist, um stattdessen gewählt
  zu werden. Sein Plan steht in
  [`windows-backend.md`](../../windows-backend.md).

Der Desktop eines Mac ist der `LabDesktop` der Box mit den Zweigen von macOS:
die Zwischenablage, der Bildschirm, die Dialoge, das Abspielen eines Tons und
das Öffnen einer Datei gehen über die Werkzeuge des Systems, und die Tastatur,
der Zeiger und die Monitore sind die CoreGraphics der Maschine
(`ahk-box::macos::desktop`). Ein Prozess, dem die Person nicht erlaubt hat,
Ereignisse zu senden, verweigert mit dem Namen der Berechtigung der
Bedienungshilfen, und die Tasten, die er hielt, werden losgelassen, wenn der
Lauf endet. Die Fenster der Sitzung und die Steuerelemente fremder Fenster
kommen aus `ahk-box::macos::windows` und `ahk-box::macos::accessibility`, die
Hotkeys (Carbon `RegisterEventHotKey`), die Hotstrings (`CGEventTap` +
`CGEventKeyboardGetUnicodeString`) und das laufende `InputHook` (`CGEventTap`)
aus `ahk-box::macos::hotkeys`, der Sound aus `ahk-box::macos::sound`, die
Automatisierung von Anwendungen aus `ahk-box::macos::applescript`, der
Prozessspeicher aus `mach_vm_read_overwrite`/`mach_vm_write` und die GUI und die
Popup-Menüs des Skripts aus dem PyObjC-Helfer (`helper/ahk-gui-mac.py`). Ein
Prozess, dem die Person nicht erlaubt hat, Ereignisse zu senden oder den
Bildschirm zu lesen, verweigert mit dem Namen der Berechtigung, und die Tasten,
Maustasten und Hotkeys, die er hielt, werden freigegeben, wenn der Lauf endet.
Die Nachrichten an fremde Fenster, der Ordner-Speichern-/Namensdialog, die
Objektschnittstelle des AppleScript und jede Operation des macOS-GUI-Helfers
(`64/64`, 0 verweigert) werden jetzt getragen; was noch mit dem Grund der
Maschine verweigert, ist Immer-oben/Alpha/Region bei einem fremden Fenster (die
Bedienungshilfen eines Mac haben kein Attribut dieser Art).

Der Desktop von FreeBSD ist der `X11Desktop` von `ahk-box::x11`, und er ist
dort der Standard (`ahk-box::freebsd`): ein FreeBSD hat kein uinput-Gerät, und
der Runner startet nicht auf einem Desktop, dessen Tastatur verweigert. Die
beiden Desktops sind getrennt: der einzige Code, den sie teilen, ist
`ahk-box::bsd`, die wenigen Primitive der Datenschicht, die die beiden Maschinen
wirklich gemeinsam haben (die Tabelle der Prozesse aus `ps`, das BSD-Layout
eines `sockaddr`, die Nummer von `O_NONBLOCK`). Dieses Modul ist die ganze
Teilung, und jeder Desktop nennt, was er daraus nimmt, damit die beiden durch
das Löschen einer Datei wieder getrennt werden können.

Die Namen sind auf jeder Plattform die Namen von v2; der Desktop dieses Baums
ist der Linux-Desktop, und der Windows-Desktop beantwortet die Fragen der
Maschine, auf der das Skript läuft.

FreeBSD ist der andere Host, den das Crate nennt: es hat kein `/dev/uinput`, es
ist also das X11-Backend und nichts anderes.

### Was „scheitern“ genau bedeutet

Eine Fähigkeit, die der Host nicht hat, antwortet nicht `false` und nicht null.
Sie antwortet `Err` mit einem Satz, und die Laufzeit macht daraus das `error`
des Berichts. Ein Skript kann es mit `try` fangen, und ein Client liest es aus
`error`.

Das eine, was auf keinem Host ein Fehler ist, ist eine Frage, deren Antwort
wirklich "nein" ist: ein Fenster, das nicht da ist, ist `Absent` und `WinExist`
antwortet 0, und eine Datei, die nicht da ist, ist der leere Text. Der
Unterschied zwischen "nein" und "kann nicht sagen" ist der ganze Sinn des Enums
`WindowAnswer`, und er ist der Grund, warum die Fokusprüfung in einer
Wayland-Sitzung ein Pixel ist und kein Fenstertitel.

## Einen echten Desktop steuern

Ein Skript dieser Laufzeit tut, was eine Person tun würde:

- es tippt Tasten in das, was den Fokus hat;
- es bewegt den echten Zeiger und klickt echte Dinge an;
- es kann Programme starten, und sie bleiben gestartet, nachdem das Skript
  endet;
- es kann die Zwischenablage schreiben, und die Zwischenablage ist mit allem
  geteilt;
- es kann die Lautstärke der Maschine setzen;
- es kann dem Nutzer eine Frage stellen und auf die Antwort warten.

Drei Gewohnheiten machen das sicher.

**Lesen Sie das Skript, bevor Sie es ausführen.** Es gibt keine Sandbox und
keine Berechtigungsabfrage: ein `Send "rm -rf"`, in ein Terminal getippt, ist
eine Person, die es tippt. Ein Skript, das von woanders kam, ist ein Skript, das
zuerst zu lesen ist.

**Denken Sie an den Notaus.** Der Lauf ist von außen über die pid-Datei
stoppbar, und die pid-Datei ist in
[der Runner und der Bericht](../../runner-and-report.md#the-pid-file-and-the-emergency-stop)
beschrieben. Das Flag `--timeout` und die Schritt-Schiene sind die Grenzen
innerhalb der Laufzeit, und keines von beiden stoppt eine Anweisung, die schon
langsam ist.

**Prüfen Sie den Fokus, setzen Sie ihn nicht voraus.** Ein Skript, das in das
falsche Fenster tippt, ist schlimmer als ein Skript, das scheitert. Die drei
Lesungen, die funktionieren, welcher Desktop auch immer da ist, sind
`MouseGetPos`, `PixelGetColor` und `PixelSearch`, und sie werden aus dem Frame
gelesen, den der Compositor zeichnet. `WinActive` und `WinExist` sind die Fragen
auf Fensterebene, und auf einem Compositor, der den Fokus nicht veröffentlicht,
ist die Antwort ein Grund und keine Vermutung.

Die erste Nutzung der Tastatur und des Zeigers kostet je vier Sekunden, weil der
Compositor das Gerät übernehmen muss. Ein Skript, das einmal klickt und ein
Pixel liest, ist ein Skript, das neun Sekunden braucht, und das ist keine
Regression: es ist der Preis dafür, dass das Gerät ein echtes Gerät ist.

---
