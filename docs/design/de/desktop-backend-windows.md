# Der Desktop einer Windows-Maschine

| [English](../desktop-backend-windows.md) | [Español](../es/desktop-backend-windows.md) | [Português (Brasil)](../pt-BR/desktop-backend-windows.md) | [Français](../fr/desktop-backend-windows.md) | [Italiano](../it/desktop-backend-windows.md) | [Polski](../pl/desktop-backend-windows.md) | [Türkçe](../tr/desktop-backend-windows.md) | [Deutsch](desktop-backend-windows.md) | [Русский](../ru/desktop-backend-windows.md) | [日本語](../ja/desktop-backend-windows.md) | [中文（简体）](../zh/desktop-backend-windows.md) | [繁體中文](../zh-Hant/desktop-backend-windows.md) | [한국어](../ko/desktop-backend-windows.md) |

Language: Deutsch


Der Desktop einer Windows-Maschine lebt im Crate `ahk-box`, im Ordner
`crates/ahk-box/src/windows/`. Das Crate `ahk-box` ist die Box des Baums: die
Backends, die eine Maschine beantworten, leben darin, und das von Windows lebt
mit dem des Labors (`x11.rs`).

Der Desktop beantwortet die siebzehn Traits des Crates `ahk`: `Machine`,
`WindowsRead`, `WindowsChange`, `Keyboard`, `Pointer`, `Screen`, `Processes`,
`Files`, `Clipboard`, `Timers`, `Hotkeys`, `Native`, `Com`, `Sound`,
`Dialogs`, `Network` und `Pictures`. Die Summe von ihnen ist der Trait
`Desktop`, und das Skript spricht über ihn mit der Maschine.

Das Maß des Backends ist der Quelltext selbst:

```
python scripts/what-windows-refuses.py
```

Es liest die Traits des Crates `ahk` und den Desktop der Windows-Maschine und
sagt, wie viele der Methoden getragen werden und welche nicht. Die Antwort der
Maschine des Baums: **391 von 397**.

## Was jede Fähigkeit beantwortet

| Fähigkeit | Was sie beantwortet |
| --- | --- |
| `Machine` | der Name des Nutzers, der Name des Computers, der Name der Shell, der Pfad des Programms, die Version des Systems, die Sprache des Nutzers, die Ordner der Maschine, der Ordner der Programme, der Ordner von Windows, die Laufwerke und ihre Bezeichnungen und ihre Seriennummern, die Registry, die Zeiten der Untätigkeit, die Nummer des Threads, das Symbol des Tray |
| `Windows` | die Titel der Fenster, ihre Klassen, ihre Plätze, ihre Größen, der Prozess eines, das Fenster des Fokus, das Fenster an einer Stelle, das Aktiviertsein eines, das Immer-oben eines, die Steuerelemente eines Fensters, die Fenster des Skripts |
| `Keyboard` | das Tippen des Textes, das Drücken einer Taste, der Zustand einer Taste, der Zustand der Sperren, das Licht der Sperren, das Layout der Tastatur |
| `Pointer` | der Klick, die Tasten, die Bewegung, die Position des Zeigers, die Form des Cursors, das Clipping des Zeigers |
| `Screen` | die Aufnahme des Bildschirms, die Farbe eines Pixels, die Größe des Bildschirms, seine Skalierung, die Monitore und ihre Arbeitsbereiche, das Fenster, das sich bewegt, der Tooltip der Maschine |
| `Processes` | die Familie der Prozesse, das Ausführen eines Programms, das Starten eines, das Ausführen mit dem Skript, das hineinschreibt, die Umgebung der Maschine |
| `Files` | das Lesen, das Schreiben, das Kopieren, das Verschieben, das Löschen, die Ordner, die Attribute, die Zeiten, die `.ini`, die Liste der Dateien, der Pfad, der Papierkorb, die Verknüpfungen |
| `Clipboard` | das Lesen und das Schreiben des Textes der Maschine |
| `Timers` | die Timer sind die des Baums: der Desktop übernimmt sie nicht |
| `Hotkeys` | die Registrierung einer Tastenkombination und der ausgelösten |
| `Native` | der Aufruf einer Funktion einer Bibliothek der Maschine |
| `Com` | die Klassen der Registry der Maschine, die Objekte, die sie macht, ihre Schnittstellen, ihre Werte und die Methoden einer von ihnen |
| `Sound` | der Piepton, das Abspielen einer Datei, die Namen der Geräte des Sounds, die Lautstärke eines Geräts und ob es stumm ist; die Geräte sind das COM der Maschine |
| `Dialogs` | das Feld der Eingabe des Skripts; die Auswahldialoge der Dateien sind die Shell der Maschine |
| `Network` | die Adressen der Maschine und der Download einer Datei |
| `Pictures` | das Laden eines Bildes und die Suche eines Bildes im Bildschirm |

## Die Messungen

Eine Regel ohne ihre Messung ist eine Meinung. Dies sind die Messungen der
Maschine des Baums, und die Antworten des Backends tragen sie:

- **Die Common Controls der Maschine antworten nicht.** Die Klasse der
  Tree-Ansicht ist die der Maschine -- `SysTreeView32` --, und ihre Nachrichten
  antworten nicht: der Fehler der Maschine ist die Nummer 6. Dasselbe gilt für
  die Listenansicht (`SysListView32`) und für den Tab (`SysTabControl32`). Die
  Steuerelemente, die die Bibliothek des Systems hat -- die Schaltfläche, das
  Edit, die Listenbox und die Combobox --, antworten, und der Baum des Skripts
  ist mit ihnen gebaut.

- **Die Maschine macht die Klassen des COM.** Die Klasse des
  Dateiauswahldialogs steht in der Registry der Maschine --
  `HKEY_CLASSES_ROOT\CLSID\{DC1C5A9C-E88A-4DDE-A5A1-60F82A20AEF7}` --, und die
  Maschine macht sie, und den Dialog zum Speichern ebenso
  (`{C0B4E2F3-BA21-4773-8DBA-335EC946EB8B}`). Der Baum verweigerte beide lange
  Zeit mit der Nummer `0x80040154` (REGDB_E_CLASSNOTREG), und die Verweigerung
  war die des Baums: das zehnte Byte der Nummer der Klasse war `0x1A`, wo die
  Maschine `0xA1` hat. Die Bytes wurden in der Tabelle der Klassen von
  `comdlg32.dll` selbst gemessen, wo die Klasse des Dateiauswahldialogs die
  erste der vier ist.

- **Das Apartment des COM gehört dem Thread.** Der Baum verweigerte mit der
  Nummer `0x800401F0` (CO_E_NOTINITIALIZED), weil er das Apartment einmal für
  das ganze Programm nahm, in einem Thread, der nicht der war, der das Objekt
  machte. Das Apartment wird von dem Thread genommen, der es verlangt, und die
  Verweigerung von `0x800401F0` ist verschwunden (gemessen auf der Maschine des
  Baums).

- **Die Architektur des Programms ist nicht die Ursache einer Verweigerung des
  COM.** Das Programm mit zweiunddreißig Bit und das Programm mit vierundsechzig
  Bit verweigern dieselben Klassen mit denselben Nummern, und die Maschine
  verweigert sie auf dieselbe Weise in einem Programm in C, in einem Programm in
  Rust und in einem Programm in C#: was entscheidet, ist die Nummer der Klasse
  und nicht die Architektur (gemessen auf der Maschine des Baums).

- **Die Maschine macht die Klasse der Shell der Maschine.** Die Klasse
  `CLSID_Shell` (`{13709620-C279-11CE-A49E-4445-5354-0000}`, der *Shell
  Automation Service*) steht in der Registry der Maschine, und ein gewöhnliches
  Programm macht sie. Der Baum trug zwei Bytes dieser Nummer falsch -- das fünfte
  und das sechste der letzten vier waren `0x35, 0x40`, wo die Maschine `0x53,
  0x54` hat --, und die Maschine verweigerte sie mit der Nummer `0x80040154`.
  Die Bytes des Baums wurden über den *Namen* des Schlüssels der Registry gelesen
  (`{13709620-C279-11CE-A49E-444553540000}`), und ein Name ist ein Text: seine
  Abschrift ist eine Sache des Baums, und die Maschine bewahrt die Wahrheit in
  ihrer Tabelle.

- **Die Tabelle der Klassen der Shell ist der Ort der Wahrheit.** Die
  `shell32.dll` der Maschine hat eine Tabelle der Klassen, die sie bedient, und
  die Klasse der Shell ist die vierunddreißigste von ihnen. Die Dekompilierung
  des `DllGetClassObject` der Maschine (mit der kuna) sagt, wie diese Tabelle
  gelesen wird: jeder Eintrag hat den Zeiger seiner Nummer bei `+0x10`, und der
  Vergleich erfolgt Byte für Byte. Der vierunddreißigste Eintrag hat
  `20 96 70 13 79 C2 CE 11 A4 9E 44 45 53 54 00 00` -- und das ist die Antwort
  der Maschine, wenn das Programm die Nummer der Tabelle statt seiner eigenen
  übergibt.

- **Die Verknüpfungen der Maschine macht die Shell der Maschine.** Die Klasse
  der Verknüpfung wird von der `shell32.dll` der Maschine einem gewöhnlichen
  Programm serviert, und die Datei, die die Shell macht, wird von der Maschine
  mit den Feldern zurückgelesen, die ihr gegeben wurden (gemessen auf der
  Maschine des Baums).

- **Die Geräte des Sounds sind das COM der Maschine, und die Maschine hat
  sechs, die abspielen, und sechs, die aufnehmen** (gemessen auf der Maschine
  des Baums). Ihre Klasse ist die *MMDeviceEnumerator class* --
  `HKEY_CLASSES_ROOT\CLSID\{BCDE0395-E52F-467C-8E3D-C4579291692E}` --, und die
  Maschine macht sie. Der Name eines Geräts ist seine Eigenschaft
  `PKEY_Device_FriendlyName` ("Speakers", "Microphone", "Realtek Digital
  Output"), und seine Lautstärke und sein Stummschalten sind der Master von
  `IAudioEndpointVolume`.

- **Die Anzahl der Geräte kommt von einer Stelle, die der Aufrufer angibt.**
  `IMMDeviceCollection::GetCount` antwortet mit einer Nummer der Maschine und
  schreibt die Anzahl an die Stelle des Aufrufers; der Baum rief es als eine
  Methode auf, die mit der Anzahl selbst antwortet, und die Maschine schrieb die
  Anzahl an eine Stelle im Nirgendwo -- der Baum las eine Nummer aus dem Nichts
  und nannte die Kette gebrochen (gemessen auf der Maschine des Baums).

- **Die Form des Geräts ist die der v2.0.33.** Das Gerät des leeren Namens ist
  das Gerät des Systems, eine Zahl ist die Stelle des Geräts in der Liste aller
  Geräte der Maschine, und ein Name ist das erste Gerät, dessen Name damit
  beginnt -- der Vergleich der v2 ist ein Präfix und kümmert sich nicht um die
  Schreibung. Die Form ist im Quelltext der v2.0.33 gelesen
  (`source/lib/sound.cpp` des Referenzbaums), und der Baum folgt ihr.

- **Die Lautstärke vieler Geräte auf einmal zu öffnen bringt den Sound der
  Maschine zum Stocken.** Die Lautstärke eines Geräts ist Arbeit des
  Sound-Dienstes, und zwölf von ihnen zusammen stocken (gemessen auf der
  Maschine des Baums).
  Das Gerät ist lazy: der Name wird gelesen, wenn gefragt, die Lautstärke
  geöffnet, wenn gefragt.

- **Der Durchlauf der Klassen der Registry kostet 130 ms, und der Baum machte
  ihn einmal pro Klasse.** Der Baum der Klassen hat 8016 Schlüssel. Die Tests
  fragten ihn viele Male auf einmal ab, in mehreren Threads, und die Maschine
  stockte. Der Durchlauf wird jetzt einmal gemacht, hinter einem Lock: der erste
  Zugriff kostet 214 ms und die übrigen kosten Nanosekunden (gemessen auf der
  Maschine des Baums).

- **Die Maschine macht die Objekte des COM, und die Klassen sind die ihrer
  Registry.** Eine Klasse ist eine `ProgID` oder der Text einer `CLSID`, eine
  Schnittstelle ist der Text einer `IID` -- der `IDispatch`, wenn das Skript
  nichts sagt. Die Nummern werden von der Maschine gelesen und nie von Hand
  geschrieben (gemessen auf der Maschine des Baums).

- **Das Wort des Fehlers ist das von `FormatMessage`.** Die v2 schreibt die
  Nummer und das Wort der Maschine, und der Baum schreibt dasselbe:
  `0x80070057` ist "The parameter is incorrect" und `0x80040154` ist "Class not
  registered" (gemessen auf der Maschine des Baums).

- **Eine Methode des Objekts wird über ihren Platz in der Tabelle aufgerufen.**
  Die Methode mit nur dem Objekt ist der `AddRef` -- der zweite der Tabelle --,
  und er antwortet mit der Anzahl der Referenzen (gemessen auf der Maschine des
  Baums).

- **Die Schnittstelle eines Geräts des Sounds ist ein Zeiger, und null, wenn
  die Maschine keine hat.** `SoundGetInterface` fragt das `QueryInterface` des
  Geräts und, wenn die Maschine verweigert, dessen `Activate`; die Antwort ist
  der Zeiger, und null für eine Schnittstelle, die nicht da ist (gemessen auf
  der Maschine des Baums).

- **Die Klasse und die Schnittstelle eines Objekts kommen von der Maschine.**
  `ComObjType` fragt die Typinformation des `IDispatch` nach dem `Name` und der
  `IID` und die Information der Klasse -- die die Typbibliothek der Maschine
  gibt -- nach der `Class` und der `CLSID` (gemessen auf der Maschine des
  Baums). Das Objekt des `Scripting.FileSystemObject` trägt die Schnittstelle
  `{2A0B9D10-4B87-11D3-A97A-00104B365C9F}` und die Klasse
  `{0D43FE01-F093-11CF-8940-00A0C9054228}`, beide Nummern der Registry dieser
  Maschine.

- **Ein Member eines Objekts ist der `IDispatch` der Maschine.** Der Name geht
  an `GetIDsOfNames` und die Nummer an `Invoke`; die Argumente kommen
  umgekehrt -- das letzte zuerst --, und ein Schreiben benennt seinen Wert mit
  dem `DISPID_PROPERTYPUT` von minus drei. Die Antwort ist die `VARIANT`, die
  die Maschine hinterlassen hat, und die Maschine besitzt ihren Speicher
  (gemessen auf der Maschine des Baums: `o.readyState` gibt vier,
  `o.async := true` gibt eins zurück, `o.loadXML` gibt eins). Die null
  `DISPPARAMS` lassen das `MSXML2.DOMDocument` fallen: auch ohne Argumente will
  die Maschine eine echte.

- **Die Ereignisse eines Objekts tragen das Skript zum Aufruf der Maschine.**
  `ComObjConnect` durchläuft die Klasse des Objekts in der Typbibliothek der
  Maschine, nimmt die Implementierung, deren Flags der Default und die Quelle
  sind -- eins und zwei, drei --, findet den Verbindungspunkt der Nummer dieser
  Schnittstelle und gibt den `sink` an dessen `Advise`. Der `sink` ist ein
  `IDispatch`, der auf dem Heap gemacht wird; sein `Invoke` nimmt den Namen des
  Members aus der Typinformation der Schnittstelle der Ereignisse und legt das
  Ereignis in die Warteschlange, die der Desktop zwischen den Anweisungen des
  Skripts und innerhalb des `Sleep` liest. Ende zu Ende gemessen auf der
  Maschine des Baums: das Objekt des `MSXML2.DOMDocument` feuert
  `onreadystatechange` in den `sink`, und die Funktion `Eonreadystatechange`
  des Skripts läuft -- das Präfix der Verbindung und der Name des Members --, mit
  dem Quellobjekt des Ereignisses als Parameter. Die Maschine will, dass der
  `sink` die Schnittstelle der Ereignisse beantwortet, die Anzahl der Typen eins
  und die Information des Typs von ihnen: mit diesen verweigert ruft das Objekt
  nichts. Der Baum las eine Methode der Tabelle eine Dereferenz zu kurz -- er
  nahm das Feld des Objekts als die Adresse der Methode --, und das Ereignis der
  Maschine ging in Stille verloren.

- **Die Nummern der Schnittstellen der Verbindung sind die dieser Maschine,
  nicht die der Header.** Die Registry der Maschine nennt `{B196B283-...}`
  `IProvideClassInfo`, `{B196B284-...}` `IConnectionPointContainer` und
  `{B196B286-...}` `IConnectionPoint`, und die Objekte der Maschine beantworten
  das `QueryInterface` für diese Nummern (gemessen auf der Maschine des Baums).
  Der Baum liest sie von der Maschine; die Nummern, die er von Hand aus dem
  Gedächtnis geschrieben hatte, waren eine andere Familie, und die Maschine
  verweigerte sie alle.
- **Die Version des Systems** ist `10.0.26300`, und der Name des Computers ist
  `RAPHAEL`: der Runner beantwortet die Maschine wirklich.

- **Die Geschwindigkeit und die Verzögerung des Zeigers sind Einstellungen des
  Skripts.** `SetDefaultMouseSpeed` und `SetMouseDelay` tragen
  `g->DefaultMouseSpeed` und `g->MouseDelay` des Quelltexts der v2.0.33, und der
  Baum hält es genauso: die Maschine des Baums sendet mit `SendInput`, und der
  Quelltext sagt, dass `SendInput` beide Einstellungen ignoriert -- "Mouse speed
  (aSpeed) is ignored for SendInput/Play mode: the mouse always moves
  instantaneously" und `DoMouseDelay()` "Inserts delay for all modes except
  SendInput, for which it does nothing" (`source/keyboard_mouse.cpp`). Gemessen
  auf der Maschine des Baums antwortet `SetDefaultMouseSpeed(5)` mit `2` und
  `SetMouseDelay(20)` mit `10` -- die Defaults der v2 --, und ein `MouseMove`
  der Geschwindigkeit 3 bewegt sich sofort.

- **Die Bezeichnung eines Laufwerks schreibt die Maschine.** `DriveSetLabel` ist
  `SetVolumeLabelW` der Wurzel des Laufwerks, und die leere Bezeichnung ist der
  Nullzeiger des Textes -- die Art, wie die Maschine eine Bezeichnung wegnimmt.
  Gemessen auf der Maschine des Baums: ein Laufwerk, das nicht da ist, antwortet
  mit seinem Wort, "(3) The system cannot find the path specified."

## Die Verweigerungen, die einen Grund tragen

Die Regeln des Baums: eine Verweigerung trägt einen Grund, nie `false`.

Die Verweigerungen, die übrig sind, sind fünf, und jede sagt, was fehlt:

- `control_get_items` und `control_get_choice` von `WindowsRead` und
  `control_choose_index` von `WindowsChange` -- ein listenförmiges
  Steuerelement eines Fensters eines anderen Programms antwortet mit dem leeren
  statt mit seinen Elementen;
- `menu_add_rtl` und `menu_show_wait` von `WindowsChange` -- diese beiden
  Operationen eines Menüs von rechts nach links sind noch nicht geschrieben.

Der Joystick wird getragen: sein Zustand kommt aus `winmm.dll`
(`joyGetPosEx`), und der Controller, den `winmm` nicht kennt -- der Fehler 165
der modernen --, wird über `XInputGetState` gelesen (`xinput1_4.dll`,
`xinput1_3.dll`, `xinput9_1_0.dll`). Der, der keines von beiden ist, antwortet
mit dem leeren Text.

Der Tooltip der Maschine, die Mail und die Laufwerke werden getragen:
`tooltip_show` macht ein eigenes Fenster, `send_mail` spricht SMTP über
`TcpStream`, und `drive_eject`/`lock`/`unlock`/`retract` gehen durch
`DeviceIoControl`.

## Die Untergrenze

- Die Maschine des Baums ist Windows 11 (die Version `10.0.26300`).
- Das Gate der CI baut den gesamten Workspace für das Windows mit
  zweiunddreißig Bit (`i686-pc-windows-msvc`), und das Gate der Linux-Box
  führt die Tests, das Clippy und das Format des Baums aus.
- Der Runner und die Tests des Desktops tragen das Manifest der Common
  Controls der Version sechs: die Tree-Ansicht der alten spricht nur die alte
  Sprache, und die Texte eines Skripts sind weit. Das Manifest liegt in
  `ahk.manifest`, und die Build-Skripte des Runners und des Desktops geben es
  dem Linker von Microsoft.
