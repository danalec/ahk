# El backend del escritorio

| [English](../desktop-backend.md) | [Español](desktop-backend.md) | [Português (Brasil)](../pt-BR/desktop-backend.md) | [Français](../fr/desktop-backend.md) | [Italiano](../it/desktop-backend.md) | [Polski](../pl/desktop-backend.md) | [Türkçe](../tr/desktop-backend.md) | [Deutsch](../de/desktop-backend.md) | [Русский](../ru/desktop-backend.md) | [日本語](../ja/desktop-backend.md) | [中文（简体）](../zh/desktop-backend.md) | [繁體中文](../zh-Hant/desktop-backend.md) | [한국어](../ko/desktop-backend.md) |

Language: Español


El lenguaje no hace E/S por su cuenta. Todo lo que un script hace a la máquina
—escribir una tecla, mover el puntero, leer un píxel, mirar una ventana, leer el
portapapeles, llamar a una biblioteca— pasa por un trait, y el crate que lo
implementa es `ahk-box`. Esa implementación es de lo que trata este documento.

La versión corta, y la que hay que leer primero: **el backend es un escritorio
Linux.** Su teclado es un dispositivo uinput, su puntero es un dispositivo
uinput, su pantalla se lee con `grim`, sus diálogos son `zenity`, su sonido es
`pactl`. En un host que no es Linux el crate sigue compilando y cada una de esas
acciones responde una razón —`NotLinux` cuando la primitiva es un dispositivo del
núcleo, o el fallo del programa al que la primitiva llama (`grim failed: sh:
line 0: grim: not found`) cuando no lo es—. No responde un valor equivocado y no
responde `false`. Ese rechazo es honesto y vale la pena conocerlo, pero es la
respuesta de la caja y no la de un script en otro host: Windows, macOS y FreeBSD
tienen backends nativos que responden sus propias máquinas
([platforms.md](../../platforms.md)).

Los archivos, la red (`curl`) y las llamadas nativas (la biblioteca del host
mismo) son del programa y no del escritorio; en los otros hosts los backends
nativos responden el resto también.

La caja también lleva la **GUI y los menús** (mediante el ayudante de GTK de la
ventana), el **modelo de objetos de la sesión** (D-Bus, cuyo objeto es un
`DBusObject`, y el invitado de la caja para los `ProgID` que solo existen en
Windows), la **mensajería y los eventos de X11**, y la **lectura de la memoria
del proceso** (`/proc/self/mem`). Esto se describe al final de este documento.

## Capítulos de profundización

- [Capacidades, entrada, ventanas, atajos y GUI](../../backend/capabilities.md) — teclado, puntero, pantalla, ventanas, portapapeles, sonido, diálogos, archivos, red, procesos de dispositivo, atajos, mensajería y eventos de X11, y GUI y menús de GTK
- [Llamadas nativas, variables, COM/D-Bus, Wayland/XKB y memoria](../../backend/native-and-ipc.md) — `DllCall`, mapeo de bibliotecas de Win32, variables de máquina y de entorno, shims COM nativos y `DBusObject`, XKB/Wayland/AT-SPI2 universales, y `/proc/self/mem`
- [windows-backend.md](../../windows-backend.md) y [desktop-backend-windows.md](desktop-backend-windows.md) — detalles del backend nativo de Windows
- [platforms.md](../../platforms.md) — matriz de plataformas entre Linux, Windows, macOS y FreeBSD

## Las diecisiete capacidades

`ahk::desktop::Desktop` es la suma de diecisiete traits y no tiene método
propio. Un escritorio escribe los que tiene, y los métodos que no escribe caen a
un valor por defecto; la mayoría de los valores por defecto rechazan con una
frase como «este escritorio no puede ...», y unos pocos responden el valor vacío
de una máquina que no dice.

| Trait | Para qué sirve | La caja lo implementa |
| --- | --- | --- |
| `Keyboard` | Escribir texto, pulsar una tecla, mantener una tecla, leer qué teclas están pulsadas. | Sí, con uinput. |
| `Pointer` | Hacer clic, mover, mantener y soltar un botón, leer la posición, fijar la velocidad y el retardo. | Sí, con un puntero uinput absoluto. |
| `Screen` | Capturar una región, leer un píxel, buscar un color, leer el tamaño de la pantalla. | Sí, con `grim`. |
| `WindowsRead` | Si una ventana está activa, si existe una, el título de la activa. | Sí, mediante el compositor. |
| `WindowsChange` | El cambio de una ventana: moverla, escribir su título, activarla, cerrarla. | Sí, mediante el compositor. |
| `Processes` | Ejecutar un comando, lanzar un programa, leer y escribir una variable de entorno. | Sí, mediante `sh -c`. |
| `Files` | Cada operación de archivo, carpeta e ini, y el directorio de trabajo. | Sí, sobre el sistema de archivos. |
| `Clipboard` | Leer el texto del portapapeles, escribirlo. | Sí, con `wl-paste` / `wl-copy` o `xclip` / `xsel`. |
| `Timers` | Si el escritorio se hace cargo de los temporizadores. | Sí — y no se hace cargo de ellos. |
| `Hotkeys` | Registrar un atajo, quitar uno, listarlos, preguntar cuál se disparó. | Sí, vigilando el teclado. |
| `Native` | Llamar a una función de una biblioteca. | Sí, con un trampolín. |
| `Com` | El modelo de objetos de la sesión: un objeto de otro programa, y los miembros de él. | Sí, con D-Bus, con los shims del COM de la v1, y con el invitado para los `ProgID` de Windows. |
| `Sound` | Leer y fijar el volumen, leer y fijar el silencio, reproducir un archivo, reproducir un tono. | Sí, con `pactl` y `paplay`. |
| `Machine` | El usuario, el ordenador, el shell, las carpetas, la versión, el idioma, la elevación, los tiempos de inactividad. | Sí, desde la máquina Linux. |
| `Dialogs` | Un cuadro de entrada, una selección de archivo, una selección de carpeta. | Sí, con `zenity`. |
| `Network` | Descargar un archivo. | Sí, con `curl`. |
| `Pictures` | Cargar una imagen, buscar una imagen en la pantalla. | Sí, con el crate `png` y `grim`. |

Las ventanas son dos traits y no uno: `WindowsRead` pregunta a la máquina y
`WindowsChange` le escribe. Un nombre que hace una pregunta y un nombre que
escribe uno no necesitan la misma capacidad de la máquina, y un host que lleva
uno de ellos no tiene que llevar el otro. El trait `Windows` es la suma de los
dos y no tiene método propio: es el nombre que lleva `Desktop` y el nombre que
conocen los llamadores.

La decisión de diseño detrás de la división está en el propio trait: un
escritorio con teclado y sin puntero lo dice sobre el puntero solo, y al script
que pide el puntero se le dice por qué no puede tenerlo. No hay implementación
en bloque, así que un nuevo implementador escribe los diecisiete y el compilador
se asegura de que no se olvidó ninguno.

La regla que se sigue de eso: **una pregunta que la máquina no puede responder
falla con la razón.** No responde `false`, y no responde cero. Un script que no
puede decir si la ventana correcta está delante tiene que parar, porque un script
que escribe en la ventana equivocada es peor que un script que falla.

## Las plataformas, lado a lado

Los nombres del dialecto son los mismos en cada plataforma. El escritorio es la
única cosa que difiere, y difiere mucho.

| Área | Linux + Wayland (la caja) | Linux + X11 | FreeBSD | macOS | Windows (esta estación de trabajo) |
| --- | --- | --- | --- | --- | --- |
| Teclado | dispositivo uinput, 4 s en aparecer | XTEST mediante Xlib, o uinput | XTEST mediante Xlib | eventos de CoreGraphics, con Accesibilidad | `SendInput`, `WH_JOURNALPLAYBACK` (`SendPlay`) y `BlockInput` de user32 |
| Puntero | dispositivo uinput absoluto | XTEST, respeta el foco del servidor | XTEST, respeta el foco del servidor | eventos de CoreGraphics, con Accesibilidad | `SendInput` de user32 |
| Pantalla | `grim` | `XGetImage` mediante Xlib | `XGetImage` mediante Xlib | `screencapture`; el tamaño y los monitores de CoreGraphics | `BitBlt` y `GetDIBits` |
| La lectura de una ventana | `ext_foreign_toplevel_list_v1` + `zcosmic_toplevel_info_v1` | toplevels de Xlib | toplevels de Xlib | `CGWindowListCopyWindowInfo` para el listado y el pid, y los hijos de la Accesibilidad para el texto y los controles | `EnumWindows` y los criterios de user32 |
| La ventana del script | el ayudante de GTK de la ventana | el ayudante de GTK de la ventana | el ayudante de GTK de la ventana | el ayudante de un Mac (`helper/ahk-gui-mac.py`), en las mismas líneas JSON del ayudante de la caja | las ventanas de user32 |
| El cambio de una ventana de otro programa | el IPC del compositor, y la razón cuando no tiene | la lista de toplevels de Xlib y el EWMH | la lista de toplevels de Xlib y el EWMH | la Accesibilidad: `AXPosition`, `AXSize`, `AXTitle`, `AXRaise` y los botones del cierre y del zoom | `EnumWindows` y los criterios de user32 |
| Portapapeles | `wl-paste` / `wl-copy` | `xclip` o `xsel`, o la razón | `xclip` o `xsel` | `pbpaste` / `pbcopy` | El portapapeles de user32 |
| Sonido | `pactl` / `paplay` | Los mismos comandos | el `/usr/sbin/mixer` de la base del sistema para el volumen y el silencio del maestro y del micrófono; `paplay`/`pw-play`/`play`/`aplay` para la reproducción | CoreAudio, el mezclador de AppleScript, `afplay` | El volumen del endpoint de WASAPI |
| Diálogos | `zenity` | `zenity` | `zenity` / `notify-send` de los ports de FreeBSD | `osascript` para los selectores; el cuadro de un mensaje lo dibuja el ayudante de la ventana, con el icono del script | El `IFileDialog` del shell |
| Archivos | El sistema de archivos | El sistema de archivos | El sistema de archivos | El sistema de archivos: funciona | El sistema de archivos: funciona |
| Red | `curl` | `curl` | `curl` | `curl`: funciona | `curl`: funciona |
| Atajos | un `/dev/input/eventN` vigilado (atajos, hotstrings, `InputHook` selectivo mediante `EVIOCGRAB` + `/dev/uinput`) | las teclas X11 del servidor + `InputHook` selectivo por `/dev/input/eventN` | `XGrabKey` + XInput2 (`libXi.so.6` `XI_RawKey*`/`XI_RawButton*`) para hotstrings y keybindings del hook, y `XGrabKeyboard` para el `InputHook` selectivo | `RegisterEventHotKey` de Carbon + `CGEventTap` para hotstrings y `InputHook` | `RegisterHotKey` + `WH_KEYBOARD_LL`/`WH_MOUSE_LL` para `InputHook` y hotstrings |
| Llamadas nativas | `dlopen` / `dlsym` | `dlopen` / `dlsym` | `dlopen` / `dlsym` | `dlopen` / `dlsym`: funciona, con el trampolín de la máquina | `LoadLibraryW` / `GetProcAddress`: funciona |
| Bibliotecas de Windows | El raven | El raven | rechaza: no hay cargador de Windows | rechaza: no hay cargador de Windows | Se llaman directamente; no hay raven |
| Máquina | La máquina Linux | La máquina Linux | El entorno | La máquina Unix | El entorno |
| Imágenes | `png` + `grim` | `png` + `XGetImage` | `png` | `png` | `png` para un archivo, la captura para la pantalla |
| La memoria de un proceso | `/proc/self/mem` | `/proc/self/mem` | `/proc/self/mem`, cuando el procfs está montado | `mach_vm_read_overwrite` y `mach_vm_write` | `ReadProcessMemory` |
| El modelo de objetos | los shims, D-Bus y el invitado | los shims, D-Bus y el invitado | los shims y D-Bus | el AppleScript de una aplicación | COM |

El backend son tres implementaciones de los mismos diecisiete traits:

- `LabDesktop`, en `ahk-box::desktop` y sus módulos hermanos, es el de
  uinput/Wayland. Es el que el runner hace por defecto, y compila en todas
  partes y funciona en Linux.
- `X11Desktop`, en `ahk-box::x11`, es el de X11. Está limitado por compilación a
  Linux y FreeBSD, y se selecciona con `AHK_DESKTOP=x11` cuando los símbolos de
  Xlib y XTEST resuelven. Es aditivo: nada en `desktop.rs` cambia su
  comportamiento cuando se elige.
- `WindowsDesktop`, en `ahk-box::windows`, es el de Windows. Está limitado por
  compilación a Windows y el runner lo hace allí por el objetivo solo
  (`crates/ahk-cli/src/main.rs:154-171`): no hay un interruptor para elegirlo,
  porque el escritorio de Linux no está allí para ser elegido en su lugar. El
  plan de él está en [`windows-backend.md`](../../windows-backend.md).

El escritorio de un Mac es el `LabDesktop` de la caja con las ramas de macOS: el
portapapeles, la pantalla, los diálogos, la reproducción de un sonido y la
apertura de un archivo pasan por las herramientas del sistema, y el teclado, el
puntero y los monitores son el CoreGraphics de la máquina
(`ahk-box::macos::desktop`). Un proceso al que la persona no permitió publicar
eventos se rechaza con el nombre del permiso de Accesibilidad, y las teclas que
tenía pulsadas se sueltan cuando la ejecución termina. Las ventanas de la sesión
y los controles de ventanas ajenas vienen de `ahk-box::macos::windows` y
`ahk-box::macos::accessibility`, los atajos (Carbon `RegisterEventHotKey`),
los hotstrings (`CGEventTap` + `CGEventKeyboardGetUnicodeString`), y el
`InputHook` en vivo (`CGEventTap`) de `ahk-box::macos::hotkeys`, el sonido de
`ahk-box::macos::sound`, la automatización de aplicaciones de
`ahk-box::macos::applescript`, la memoria de procesos de
`mach_vm_read_overwrite`/`mach_vm_write`, y la GUI y los menús emergentes del
script del ayudante de PyObjC (`helper/ahk-gui-mac.py`). Un proceso al que la
persona no permitió publicar eventos o leer la pantalla se rechaza con el nombre
del permiso, y las teclas, botones y atajos que tenía se liberan cuando la
ejecución termina. La mensajería a ventanas ajenas, el selector de carpeta para
guardar y de nombre, la interfaz de objetos del AppleScript y cada operación del
ayudante de GUI de macOS (`64/64`, 0 rechazadas) están implementados ahora; lo
que todavía se rechaza con la razón de la máquina es siempre
visible/alfa/región sobre una ventana ajena (la Accesibilidad de un Mac no tiene
un atributo de ese tipo).

El escritorio de FreeBSD es el `X11Desktop` de `ahk-box::x11`, y es el
predeterminado allí (`ahk-box::freebsd`): un FreeBSD no tiene dispositivo uinput,
y el runner no arranca en un escritorio cuyo teclado rechaza. Los dos
escritorios son separados: el único código que comparten es `ahk-box::bsd`, las
pocas primitivas de la capa de datos que las dos máquinas realmente tienen en
común (la tabla de procesos de `ps`, el diseño BSD de un `sockaddr`, el número de
`O_NONBLOCK`). Ese módulo es todo el uso compartido, y cada escritorio nombra lo
que toma de él, para que los dos se puedan separar otra vez borrando un archivo.

Los nombres son los nombres de v2 en cada plataforma; el escritorio de este
árbol es el de Linux, y el de Windows responde las preguntas de la máquina en la
que se ejecuta el script.

FreeBSD es el otro host que el crate nombra: no tiene `/dev/uinput`, así que es
el backend de X11 y nada más.

### Qué significa «falla», con precisión

Una capacidad que el host no tiene no responde `false` y no responde cero.
Responde `Err` con una frase, y el runtime convierte eso en el `error` del
informe. Un script puede atraparlo con `try`, y un cliente lo lee de `error`.

Lo único que no es un fallo en ningún host es una pregunta cuya respuesta es
genuinamente «no»: una ventana que no está es `Absent` y `WinExist` responde 0, y
un archivo que no está es el texto vacío. La diferencia entre «no» y «no se puede
decir» es todo el punto de la enumeración `WindowAnswer`, y es la razón por la
que la comprobación de foco en una sesión Wayland es un píxel y no un título de
ventana.

## Conducir un escritorio real

Un script de este runtime hace lo que haría una persona:

- escribe teclas en lo que tenga el foco;
- mueve el puntero real y hace clic en cosas reales;
- puede lanzar programas, y se quedan lanzados después de que el script termina;
- puede escribir el portapapeles, y el portapapeles se comparte con todo;
- puede fijar el volumen de la máquina;
- puede hacer una pregunta al usuario y esperar la respuesta.

Tres hábitos hacen eso seguro.

**Lee el script antes de ejecutarlo.** No hay sandbox y no hay aviso de permiso:
un `Send "rm -rf"` escrito en un terminal es una persona escribiéndolo. Un script
que vino de otro lugar es un script que hay que leer primero.

**Ten presente la parada de emergencia.** La ejecución se puede detener desde
fuera mediante el archivo de pid, y el archivo de pid se describe en
[el runner y el informe](../../runner-and-report.md#the-pid-file-and-the-emergency-stop).
El flag `--timeout` y el raíl de pasos son los límites dentro del runtime, y
ninguno de los dos detiene una sentencia que ya es lenta.

**Comprueba el foco, no lo supongas.** Un script que escribe en la ventana
equivocada es peor que un script que falla. Las tres lecturas que funcionan sea
cual sea el escritorio son `MouseGetPos`, `PixelGetColor` y `PixelSearch`, y se
leen del marco que dibuja el compositor. `WinActive` y `WinExist` son las
preguntas a nivel de ventana, y en un compositor que no publica el foco la
respuesta es una razón y no una suposición.

El primer uso del teclado y del puntero cuesta cuatro segundos cada uno, porque
el compositor tiene que adoptar el dispositivo. Un script que hace clic una vez y
lee un píxel es un script que tarda nueve segundos, y eso no es una regresión: es
el precio de que el dispositivo sea un dispositivo real.

---
