# Il desktop di una macchina Windows

| [English](../desktop-backend-windows.md) | [Español](../es/desktop-backend-windows.md) | [Português (Brasil)](../pt-BR/desktop-backend-windows.md) | [Français](../fr/desktop-backend-windows.md) | [Italiano](desktop-backend-windows.md) | [Polski](../pl/desktop-backend-windows.md) | [Türkçe](../tr/desktop-backend-windows.md) | [Deutsch](../de/desktop-backend-windows.md) | [Русский](../ru/desktop-backend-windows.md) | [日本語](../ja/desktop-backend-windows.md) | [中文（简体）](../zh/desktop-backend-windows.md) | [繁體中文](../zh-Hant/desktop-backend-windows.md) | [한국어](../ko/desktop-backend-windows.md) |

Language: Italiano


Il desktop di una macchina Windows vive dentro il crate `ahk-box`, nella cartella
`crates/ahk-box/src/windows/`. Il crate `ahk-box` è il box dell'albero: i
backend che rispondono a una macchina vivono in esso, e quello di Windows vive
con quello del laboratorio (`x11.rs`).

Il desktop risponde ai diciassette trait del crate `ahk`: `Machine`,
`WindowsRead`, `WindowsChange`, `Keyboard`, `Pointer`, `Screen`, `Processes`,
`Files`, `Clipboard`, `Timers`, `Hotkeys`, `Native`, `Com`, `Sound`, `Dialogs`,
`Network` e `Pictures`. La loro somma è il trait `Desktop`, e lo script parla
alla macchina tramite esso.

La misura del backend è il sorgente stesso:

```
python scripts/what-windows-refuses.py
```

Legge i trait del crate `ahk` e il desktop della macchina Windows, e dice quanti
dei metodi sono portati e quali no. La risposta della macchina dell'albero:
**391 di 397**.

## Che cosa risponde ogni capacità

| Capacità | Che cosa risponde |
| --- | --- |
| `Machine` | il nome dell'utente, il nome del computer, il nome della shell, il percorso del programma, la versione del sistema, la lingua dell'utente, le cartelle della macchina, la cartella dei programmi, la cartella di Windows, le unità e le loro etichette e i loro seriali, il registro, i tempi di inattività, il numero del thread, l'icona della tray |
| `Windows` | i titoli delle finestre, le loro classi, i loro posti, le loro dimensioni, il processo di una, la finestra del focus, la finestra a un posto, l'abilitazione di una, il sempre-in-primo-piano di una, i controlli di una finestra, le finestre dello script |
| `Keyboard` | la digitazione del testo, la pressione di un tasto, lo stato di un tasto, lo stato dei blocchi, la luce dei blocchi, il layout della tastiera |
| `Pointer` | il clic, i pulsanti, il movimento, il posto del puntatore, la forma del cursore, il ritaglio del puntatore |
| `Screen` | la cattura dello schermo, il colore di un pixel, la dimensione dello schermo, la sua scala, i monitor e le loro aree di lavoro, la finestra che si muove, il suggerimento della macchina |
| `Processes` | la famiglia dei processi, l'esecuzione di un programma, l'avvio di uno, l'esecuzione con lo script che vi scrive, l'ambiente della macchina |
| `Files` | la lettura, la scrittura, la copia, lo spostamento, la cancellazione, le cartelle, gli attributi, i tempi, gli `.ini`, l'elenco dei file, il percorso, il cestino, i collegamenti |
| `Clipboard` | la lettura e la scrittura del testo della macchina |
| `Timers` | i timer sono quelli dell'albero: il desktop non li prende in carico |
| `Hotkeys` | la registrazione di una combinazione di tasti e quelle che sono scattate |
| `Native` | la chiamata di una funzione di una libreria della macchina |
| `Com` | le classi del registro della macchina, gli oggetti che crea, le loro interfacce, i loro valori e i metodi di uno di essi |
| `Sound` | il beep, la riproduzione di un file, i nomi dei dispositivi del suono, il volume di un dispositivo e se è muto; i dispositivi sono il COM della macchina |
| `Dialogs` | la casella di input dello script; i selettori dei file sono la shell della macchina |
| `Network` | gli indirizzi della macchina e il download di un file |
| `Pictures` | il caricamento di un'immagine e la ricerca di un'immagine nello schermo |

## Le misurazioni

Una regola senza la sua misurazione è un'opinione. Queste sono le misurazioni
della macchina dell'albero, e le risposte del backend le portano:

- **I controlli comuni della macchina non rispondono.** La classe della tree
  view è quella della macchina -- `SysTreeView32` -- e i suoi messaggi non
  rispondono: il fallimento della macchina è il numero 6. Lo stesso vale per la
  list view (`SysListView32`) e per la tab (`SysTabControl32`). I controlli che
  la libreria del sistema ha -- il pulsante, l'edit, la list box e la combo box --
  rispondono, e l'albero dello script è costruito con essi.

- **La macchina crea le classi del COM.** La classe del selettore dei file è nel
  registro della macchina --
  `HKEY_CLASSES_ROOT\CLSID\{DC1C5A9C-E88A-4DDE-A5A1-60F82A20AEF7}` -- e la
  macchina la crea, e anche il selettore del salva con nome
  (`{C0B4E2F3-BA21-4773-8DBA-335EC946EB8B}`). L'albero rifiutava entrambi con il
  numero `0x80040154` (REGDB_E_CLASSNOTREG) per molto tempo, e il rifiuto era
  dell'albero: il decimo byte del numero della classe era `0x1A` dove la macchina
  ha `0xA1`. I byte sono stati misurati nella tabella delle classi di
  `comdlg32.dll` stesso, dove la classe del selettore dei file è la prima delle
  quattro.

- **L'apartment del COM appartiene al thread.** L'albero rifiutava con il numero
  `0x800401F0` (CO_E_NOTINITIALIZED) perché prendeva l'apartment una volta per
  tutto il programma, in un thread che non era quello che creava l'oggetto.
  L'apartment è preso dal thread che lo chiede, e il rifiuto di `0x800401F0` è
  sparito (misurato sulla macchina dell'albero).

- **L'architettura del programma non è la causa di un rifiuto del COM.** Il
  programma a trentadue bit e il programma a sessantaquattro bit rifiutano le
  stesse classi con gli stessi numeri, e la macchina le rifiuta allo stesso modo
  in un programma C, in un programma Rust e in un programma C#: quello che decide
  è il numero della classe e non l'architettura (misurato sulla macchina
  dell'albero).

- **La macchina crea la classe della shell della macchina.** La classe
  `CLSID_Shell` (`{13709620-C279-11CE-A49E-4445-5354-0000}`, il *Shell
  Automation Service*) è nel registro della macchina e un programma semplice la
  crea. L'albero portava due byte di quel numero sbagliati -- il quinto e il
  sesto degli ultimi quattro erano `0x35, 0x40` dove la macchina ha `0x53, 0x54`
  -- e la macchina lo rifiutava con il numero `0x80040154`. I byte dell'albero
  erano letti dal *nome* della chiave del registro
  (`{13709620-C279-11CE-A49E-444553540000}`), e un nome è un testo: la sua
  trascrizione è una cosa dell'albero, e la macchina tiene la verità nella sua
  tabella.

- **La tabella delle classi della shell è dove sta la verità.** La `shell32.dll`
  della macchina ha una tabella delle classi che serve, e la classe della shell è
  la trentaquattresima. La decompilazione della `DllGetClassObject` della
  macchina (con kuna) dice come si legge quella tabella: ogni voce ha il
  puntatore del suo numero a `+0x10`, e il confronto è byte per byte. La voce
  trentaquattro ha `20 96 70 13 79 C2 CE 11 A4 9E 44 45 53 54 00 00` --
  e quella è la risposta della macchina quando il programma passa il numero della
  tabella invece del proprio.

- **I collegamenti della macchina sono creati dalla shell della macchina.** La
  classe del link è servita dalla `shell32.dll` della macchina a un programma
  semplice, e il file che la shell crea viene riletto dalla macchina con i campi
  che gli sono stati dati (misurato sulla macchina dell'albero).

- **I dispositivi del suono sono il COM della macchina, e la macchina ne ha sei
  che riproducono e sei che registrano** (misurato sulla macchina dell'albero).
  La loro classe è la *MMDeviceEnumerator class* --
  `HKEY_CLASSES_ROOT\CLSID\{BCDE0395-E52F-467C-8E3D-C4579291692E}` -- e la
  macchina la crea. Il nome di un dispositivo è la proprietà
  `PKEY_Device_FriendlyName` di esso ("Speakers", "Microphone", "Realtek Digital
  Output"), e il volume e il mute di esso sono il master di
  `IAudioEndpointVolume`.

- **Il conteggio dei dispositivi viene da un posto che il chiamante dà.**
  `IMMDeviceCollection::GetCount` risponde con un numero della macchina e scrive
  il conteggio nel posto del chiamante; l'albero la chiamava come un metodo che
  risponde con il conteggio stesso, e la macchina scriveva il conteggio in un
  posto del nulla -- l'albero leggeva un numero di niente e chiamava rotta la
  catena (misurato sulla macchina dell'albero).

- **La forma del dispositivo è quella della v2.0.33.** Il dispositivo dal nome
  vuoto è il dispositivo di sistema, un numero è il posto del dispositivo
  nell'elenco di ogni dispositivo della macchina, e un nome è il primo
  dispositivo il cui nome inizia con esso -- il confronto della v2 è un prefisso
  e non bada al caso. La forma è letta nel sorgente della v2.0.33
  (`source/lib/sound.cpp` dell'albero di riferimento), e l'albero la segue.

- **Aprire il volume di molti dispositivi insieme fa balbettare il suono della
  macchina.** Il volume di un dispositivo è lavoro del servizio del suono, e
  dodici insieme balbettano (misurato sulla macchina dell'albero).
  Il dispositivo è pigro: il nome si legge quando è chiesto, il volume si apre
  quando è chiesto.

- **Il cammino delle classi del registro costa 130 ms, e l'albero lo faceva una
  volta per classe.** L'albero delle classi ha 8016 chiavi. I test lo chiedevano
  molte volte insieme, in più thread, e la macchina balbettava. Il cammino ora si
  fa una volta, dietro un lock: la prima ricerca costa 214 ms e le altre costano
  nanosecondi (misurato sulla macchina dell'albero).

- **La macchina crea gli oggetti del COM, e le classi sono quelle del suo
  registro.** Una classe è un `ProgID` o il testo di un `CLSID`, un'interfaccia è
  il testo di un `IID` -- l'`IDispatch` quando lo script non lo dice. I numeri si
  leggono dalla macchina e non si scrivono mai a mano (misurato sulla macchina
  dell'albero).

- **La parola del fallimento è quella di `FormatMessage`.** La v2 scrive il
  numero e la parola della macchina, e l'albero scrive lo stesso: `0x80070057` è
  "The parameter is incorrect." e `0x80040154` è "Class not registered" (misurato
  sulla macchina dell'albero).

- **Un metodo dell'oggetto si chiama per il suo posto nella tabella.** Il metodo
  con solo l'oggetto è l'`AddRef` -- il secondo della tabella -- e risponde con
  il conteggio dei riferimenti (misurato sulla macchina dell'albero).

- **L'interfaccia di un dispositivo del suono è un puntatore, e zero quando la
  macchina non ne ha.** `SoundGetInterface` chiede la `QueryInterface` del
  dispositivo e, quando la macchina rifiuta, la sua `Activate`; la risposta è il
  puntatore, e zero per un'interfaccia che non c'è (misurato sulla macchina
  dell'albero).

- **La classe e l'interfaccia di un oggetto vengono dalla macchina.**
  `ComObjType` chiede le informazioni di tipo dell'`IDispatch` per il `Name` e
  l'`IID`, e le informazioni della classe -- che la type library della macchina
  dà -- per il `Class` e il `CLSID` (misurato sulla macchina dell'albero).
  L'oggetto di `Scripting.FileSystemObject` porta l'interfaccia
  `{2A0B9D10-4B87-11D3-A97A-00104B365C9F}` e la classe
  `{0D43FE01-F093-11CF-8940-00A0C9054228}`, entrambi numeri del registro di
  questa macchina.

- **Un membro di un oggetto è l'`IDispatch` della macchina.** Il nome va a
  `GetIDsOfNames` e il numero a `Invoke`; gli argomenti arrivano invertiti --
  l'ultimo per primo -- e una scrittura nomina il suo valore con il
  `DISPID_PROPERTYPUT` di meno tre. La risposta è la `VARIANT` che la macchina ha
  lasciato, e la macchina possiede la sua memoria (misurato sulla macchina
  dell'albero: `o.readyState` dà quattro, `o.async := true` ne dà uno indietro,
  `o.loadXML` dà uno). Il `DISPPARAMS` nullo fa cadere il
  `MSXML2.DOMDocument`: anche senza argomenti la macchina ne vuole uno vero.

- **Gli eventi di un oggetto portano lo script alla chiamata della macchina.**
  `ComObjConnect` percorre la classe dell'oggetto nella type library della
  macchina, prende l'implementazione i cui flag sono il default e la source --
  uno e due, tre --, trova il connection point del numero di quell'interfaccia e
  dà il `sink` alla sua `Advise`. Il `sink` è un `IDispatch` fatto sull'heap; il
  suo `Invoke` prende il nome del membro dalle informazioni di tipo
  dell'interfaccia degli eventi e mette l'evento nella coda che il desktop legge
  tra le istruzioni dello script e dentro `Sleep`. Misurato sull'intera catena sulla
  macchina dell'albero: l'oggetto di `MSXML2.DOMDocument` fa scattare
  `onreadystatechange` nel `sink` e la funzione `Eonreadystatechange` dello
  script gira -- il prefisso della connessione e il nome del membro -- con
  l'oggetto source dell'evento come parametro. La macchina vuole che il `sink`
  risponda all'interfaccia degli eventi, al conteggio dei tipi, uno, e alle
  informazioni del tipo di essi: con quelli rifiutati, l'oggetto non chiama
  niente. L'albero aveva la lettura di un metodo della tabella corta di una
  dereferenza -- prendeva il campo dell'oggetto come indirizzo del metodo -- e
  l'evento della macchina andava perso in silenzio.

- **I numeri delle interfacce della connessione sono quelli di questa macchina,
  non quelli degli header.** Il registro della macchina nomina
  `{B196B283-...}` `IProvideClassInfo`, `{B196B284-...}`
  `IConnectionPointContainer` e `{B196B286-...}` `IConnectionPoint`, e gli
  oggetti della macchina rispondono alla `QueryInterface` per questi numeri
  (misurato sulla macchina dell'albero). L'albero li legge dalla macchina;
  i numeri che aveva scritto a mano a memoria erano un'altra famiglia, e la
  macchina li rifiutava tutti.
- **La versione del sistema** è `10.0.26300`, e il nome del computer è
  `RAPHAEL`: il runner risponde la macchina per davvero.

- **La velocità e il ritardo del puntatore sono impostazioni dello script.**
  `SetDefaultMouseSpeed` e `SetMouseDelay` portano `g->DefaultMouseSpeed` e
  `g->MouseDelay` del sorgente della v2.0.33, e l'albero tiene lo stesso: la
  macchina dell'albero invia con `SendInput`, e il sorgente dice che `SendInput`
  ignora entrambe le impostazioni -- "Mouse speed (aSpeed) is ignored for
  SendInput/Play mode: the mouse always moves instantaneously" e `DoMouseDelay()`
  "Inserts delay for all modes except SendInput, for which it does nothing"
  (`source/keyboard_mouse.cpp`). Misurato sulla macchina dell'albero
  `SetDefaultMouseSpeed(5)` risponde `2` e
  `SetMouseDelay(20)` risponde `10` -- i default della v2 -- e un
  `MouseMove` di velocità 3 muove subito.

- **L'etichetta di un'unità è scritta dalla macchina.** `DriveSetLabel` è
  `SetVolumeLabelW` della radice dell'unità, e l'etichetta vuota è il puntatore
  nullo del testo -- il modo in cui la macchina toglie un'etichetta. Misurato
  sulla macchina dell'albero: un'unità che non c'è risponde con la sua parola,
  "(3) The system cannot find the path specified."

## I rifiuti che portano un motivo

Le regole dell'albero: un rifiuto porta un motivo, mai `false`.

I rifiuti che restano sono cinque, e ognuno dice che cosa manca:

- `control_get_items` e `control_get_choice` di `WindowsRead`, e
  `control_choose_index` di `WindowsChange` -- un controllo a forma di lista di
  una finestra di un altro programma risponde quello vuoto invece dei suoi
  elementi;
- `menu_add_rtl` e `menu_show_wait` di `WindowsChange` -- quelle due operazioni
  di un menu da destra a sinistra non sono ancora scritte.

Il joystick è portato: il suo stato viene da `winmm.dll` (`joyGetPosEx`), e il
controller che `winmm` non conosce -- l'errore 165 di quelli moderni -- si legge
tramite `XInputGetState` (`xinput1_4.dll`, `xinput1_3.dll`,
`xinput9_1_0.dll`). Quello che non è né l'uno né l'altro risponde il testo vuoto.

Il tooltip della macchina, la posta e le unità sono portati: `tooltip_show` fa
una finestra propria, `send_mail` parla SMTP su `TcpStream`, e
`drive_eject`/`lock`/`unlock`/`retract` passano da `DeviceIoControl`.

## La base minima

- La macchina dell'albero è Windows 11 (la versione `10.0.26300`).
- Il gate della CI compila l'intero workspace per il Windows a trentadue bit
  (`i686-pc-windows-msvc`), e il gate del box Linux esegue i test, il clippy e il
  format dell'albero.
- Il runner e i test del desktop portano il manifest dei controlli comuni della
  versione sei: la tree view di quelli vecchi parla solo la vecchia lingua, e i
  testi di uno script sono in caratteri larghi. Il manifest è in `ahk.manifest`,
  e gli script di build del runner e del desktop lo danno al linker di Microsoft.
