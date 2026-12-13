# El escritorio de una máquina Windows

| [English](../desktop-backend-windows.md) | [Español](desktop-backend-windows.md) | [Português (Brasil)](../pt-BR/desktop-backend-windows.md) | [Français](../fr/desktop-backend-windows.md) | [Italiano](../it/desktop-backend-windows.md) | [Polski](../pl/desktop-backend-windows.md) | [Türkçe](../tr/desktop-backend-windows.md) | [Deutsch](../de/desktop-backend-windows.md) | [Русский](../ru/desktop-backend-windows.md) | [日本語](../ja/desktop-backend-windows.md) | [中文（简体）](../zh/desktop-backend-windows.md) | [繁體中文](../zh-Hant/desktop-backend-windows.md) | [한국어](../ko/desktop-backend-windows.md) |

Language: Español


El escritorio de una máquina Windows vive dentro del crate `ahk-box`, en la
carpeta `crates/ahk-box/src/windows/`. El crate `ahk-box` es la caja del árbol:
los backends que responden una máquina viven en él, y el de Windows vive con el
del laboratorio (`x11.rs`).

El escritorio responde los diecisiete traits del crate `ahk`: `Machine`,
`WindowsRead`, `WindowsChange`, `Keyboard`, `Pointer`, `Screen`, `Processes`,
`Files`, `Clipboard`, `Timers`, `Hotkeys`, `Native`, `Com`, `Sound`, `Dialogs`,
`Network` y `Pictures`. La suma de ellos es el trait `Desktop`, y el script habla
con la máquina a través de él.

La medida del backend es la fuente misma:

```
python scripts/what-windows-refuses.py
```

Lee los traits del crate `ahk` y el escritorio de la máquina Windows, y dice
cuántos de los métodos están implementados y cuáles no. La respuesta de la
máquina del árbol: **391 de 397**.

## Qué responde cada capacidad

| Capacidad | Qué responde |
| --- | --- |
| `Machine` | el nombre del usuario, el nombre del ordenador, el nombre del shell, la ruta del programa, la versión del sistema, el idioma del usuario, las carpetas de la máquina, la carpeta de los programas, la carpeta de Windows, las unidades y sus etiquetas y sus números de serie, el registro, los tiempos de inactividad, el número del hilo, el icono de la bandeja |
| `Windows` | los títulos de las ventanas, sus clases, sus posiciones, sus tamaños, el proceso de una, la ventana del foco, la ventana en una posición, el habilitado de una, el siempre visible de una, los controles de una ventana, las ventanas del script |
| `Keyboard` | la escritura del texto, la pulsación de una tecla, el estado de una tecla, el estado de los bloqueos, la luz de los bloqueos, la distribución del teclado |
| `Pointer` | el clic, los botones, el movimiento, la posición del puntero, la forma del cursor, el recorte del puntero |
| `Screen` | la captura de la pantalla, el color de un píxel, el tamaño de la pantalla, la escala de ella, los monitores y sus áreas de trabajo, la ventana que se mueve, el tooltip de la máquina |
| `Processes` | la familia de los procesos, la ejecución de un programa, el arranque de uno, la ejecución con el script escribiendo en él, el entorno de la máquina |
| `Files` | la lectura, la escritura, la copia, el movimiento, el borrado, las carpetas, los atributos, los tiempos, el `.ini`, la lista de los archivos, la ruta, la papelera, los accesos directos |
| `Clipboard` | la lectura y la escritura del texto de la máquina |
| `Timers` | los temporizadores son los del árbol: el escritorio no se hace cargo de ellos |
| `Hotkeys` | el registro de una combinación de teclas y las que se dispararon |
| `Native` | la llamada de una función de una biblioteca de la máquina |
| `Com` | las clases del registro de la máquina, los objetos que hace, las interfaces de ellos, los valores de ellos y los métodos de uno de ellos |
| `Sound` | el pitido, la reproducción de un archivo, los nombres de los dispositivos del sonido, el volumen de un dispositivo y si está silenciado; los dispositivos son el COM de la máquina |
| `Dialogs` | el cuadro de la entrada del script; los selectores de los archivos son el shell de la máquina |
| `Network` | las direcciones de la máquina y la descarga de un archivo |
| `Pictures` | la carga de una imagen y la búsqueda de una imagen en la pantalla |

## Las mediciones

Una regla sin su medición es una opinión. Estas son las mediciones de la máquina
del árbol, y las respuestas del backend las llevan:

- **Los controles comunes de la máquina no responden.** La clase del árbol es
  la de la máquina —`SysTreeView32`— y los mensajes de él no responden: el fallo
  de la máquina es el número 6. Lo mismo pasa con la vista de lista
  (`SysListView32`) y con la pestaña (`SysTabControl32`). Los controles que
  tiene la biblioteca del sistema —el botón, el campo de edición, el cuadro de
  lista y el cuadro combinado— responden, y el árbol del script se construye con
  ellos.

- **La máquina hace las clases del COM.** La clase del selector de archivos está
  en el registro de la máquina —
  `HKEY_CLASSES_ROOT\CLSID\{DC1C5A9C-E88A-4DDE-A5A1-60F82A20AEF7}` — y la
  máquina la hace, y el selector de guardar como también
  (`{C0B4E2F3-BA21-4773-8DBA-335EC946EB8B}`). El árbol rechazaba ambos con el
  número `0x80040154` (REGDB_E_CLASSNOTREG) durante mucho tiempo, y el rechazo
  era del árbol: el décimo byte del número de la clase era `0x1A` donde la
  máquina tiene `0xA1`. Los bytes se midieron en la tabla de las clases de
  `comdlg32.dll` misma, donde la clase del selector de archivos es la primera de
  las cuatro.

- **El apartamento del COM pertenece al hilo.** El árbol rechazaba con el número
  `0x800401F0` (CO_E_NOTINITIALIZED) porque tomaba el apartamento una vez para
  todo el programa, en un hilo que no era el que hacía el objeto. El apartamento
  lo toma el hilo que lo pide, y el rechazo de `0x800401F0` se fue (medido en la
  máquina del árbol).

- **La arquitectura del programa no es la causa de un rechazo del COM.** El
  programa de treinta y dos bits y el programa de sesenta y cuatro bits rechazan
  las mismas clases con los mismos números, y la máquina las rechaza igual en un
  programa de C, en un programa de Rust y en un programa de C#: lo que decide es
  el número de la clase y no la arquitectura (medido en la máquina del árbol).

- **La máquina hace la clase del shell de la máquina.** La clase `CLSID_Shell`
  (`{13709620-C279-11CE-A49E-4445-5354-0000}`, el *Shell Automation Service*)
  está en el registro de la máquina y un programa normal la hace. El árbol
  llevaba dos bytes de ese número mal —el quinto y el sexto de los últimos cuatro
  eran `0x35, 0x40` donde la máquina tiene `0x53, 0x54`— y la máquina lo
  rechazaba con el número `0x80040154`. Los bytes del árbol se leían por el
  *nombre* de la clave del registro
  (`{13709620-C279-11CE-A49E-444553540000}`), y un nombre es un texto: la
  transcripción de él es cosa del árbol, y la máquina guarda la verdad en su
  tabla.

- **La tabla de las clases del shell es donde está la verdad.** La `shell32.dll`
  de la máquina tiene una tabla de las clases que sirve, y la clase del shell es
  la trigésima cuarta de ellas. La descompilación del `DllGetClassObject` de la
  máquina (con la kuna) dice cómo se lee esa tabla: cada entrada tiene el puntero
  de su número en `+0x10`, y la comparación es byte a byte. La entrada treinta y
  cuatro tiene `20 96 70 13 79 C2 CE 11 A4 9E 44 45 53 54 00 00` — y esa es la
  respuesta de la máquina cuando el programa pasa el número de la tabla en lugar
  del suyo.

- **Los accesos directos de la máquina los hace el shell de la máquina.** La
  clase del enlace la sirve la `shell32.dll` de la máquina a un programa normal,
  y el archivo que el shell hace lo vuelve a leer la máquina con los campos que
  se le dieron (medido en la máquina del árbol).

- **Los dispositivos del sonido son el COM de la máquina, y la máquina tiene
  seis que reproducen y seis que graban** (medido en la máquina del árbol). La
  clase de ellos es la *MMDeviceEnumerator class* —
  `HKEY_CLASSES_ROOT\CLSID\{BCDE0395-E52F-467C-8E3D-C4579291692E}` — y la
  máquina la hace. El nombre de un dispositivo es la propiedad
  `PKEY_Device_FriendlyName` de él (“Speakers”, “Microphone”, “Realtek Digital
  Output”), y el volumen y el silencio de él son el maestro de
  `IAudioEndpointVolume`.

- **El conteo de los dispositivos viene de un lugar que el llamador da.**
  `IMMDeviceCollection::GetCount` responde con un número de la máquina y escribe
  el conteo en el lugar del llamador; el árbol lo llamaba como un método que
  responde el conteo mismo, y la máquina escribía el conteo en un lugar de
  ninguna parte: el árbol leyó un número de nada y llamó rota a la cadena
  (medido en la máquina del árbol).

- **La forma del dispositivo es la de la v2.0.33.** El dispositivo del nombre
  vacío es el dispositivo del sistema, un número es la posición del dispositivo
  en la lista de todos los dispositivos de la máquina, y un nombre es el primer
  dispositivo cuyo nombre empieza por él: la comparación de la v2 es un prefijo
  y no le importa la caja. La forma se lee en la fuente de la v2.0.33
  (`source/lib/sound.cpp` del árbol de referencia), y el árbol la sigue.

- **Abrir el volumen de muchos dispositivos a la vez hace tartamudear el sonido
  de la máquina.** El volumen de un dispositivo es trabajo del servicio de
  sonido, y doce de ellos juntos tartamudean (medido en la máquina del árbol).
  El dispositivo es perezoso: el nombre se lee cuando se pregunta, el volumen se
  abre cuando se pregunta.

- **El recorrido de las clases del registro cuesta 130 ms, y el árbol lo hacía
  una vez por clase.** El árbol de las clases tiene 8016 claves. Las pruebas lo
  pedían muchas veces a la vez, en varios hilos, y la máquina tartamudeaba. El
  recorrido se hace una vez ahora, detrás de un candado: la primera búsqueda
  cuesta 214 ms y el resto cuesta nanosegundos (medido en la máquina del árbol).

- **La máquina hace los objetos del COM, y las clases son las de su registro.**
  Una clase es un `ProgID` o el texto de un `CLSID`, una interfaz es el texto de
  un `IID` —el `IDispatch` cuando el script no dice—. Los números se leen de la
  máquina y nunca se escriben a mano (medido en la máquina del árbol).

- **La palabra del fallo es la de `FormatMessage`.** La v2 escribe el número y
  la palabra de la máquina, y el árbol escribe lo mismo: `0x80070057` es “The
  parameter is incorrect.” y `0x80040154` es “Class not registered” (medido en
  la máquina del árbol).

- **Un método del objeto se llama por su posición en la tabla.** El método que
  solo lleva el objeto es el `AddRef` — el segundo de la tabla — y responde con
  el conteo de las referencias (medido en la máquina del árbol).

- **La interfaz de un dispositivo del sonido es un puntero, y cero cuando la
  máquina no tiene ninguna.** `SoundGetInterface` pregunta el `QueryInterface`
  del dispositivo y, cuando la máquina rechaza, su `Activate`; la respuesta es
  el puntero, y cero para una interfaz que no está (medido en la máquina del
  árbol).

- **La clase y la interfaz de un objeto vienen de la máquina.** `ComObjType`
  pregunta la información de tipo del `IDispatch` para el `Name` y el `IID`, y
  la información de la clase —que la biblioteca de tipos de la máquina da— para
  el `Class` y el `CLSID` (medido en la máquina del árbol). El objeto del
  `Scripting.FileSystemObject` lleva la interfaz
  `{2A0B9D10-4B87-11D3-A97A-00104B365C9F}` y la clase
  `{0D43FE01-F093-11CF-8940-00A0C9054228}`, ambos números del registro de esta
  máquina.

- **Un miembro de un objeto es el `IDispatch` de la máquina.** El nombre va a
  `GetIDsOfNames` y el número a `Invoke`; los argumentos vienen invertidos —el
  último primero— y una escritura nombra su valor con el `DISPID_PROPERTYPUT` de
  menos tres. La respuesta es el `VARIANT` que la máquina dejó, y la máquina es
  dueña de su memoria (medido en la máquina del árbol: `o.readyState` da cuatro,
  `o.async := true` devuelve uno, `o.loadXML` da uno). El `DISPPARAMS` nulo hace
  caer el `MSXML2.DOMDocument`: aun sin argumentos la máquina quiere uno real.

- **Los eventos de un objeto llevan el script a la llamada de la máquina.**
  `ComObjConnect` recorre la clase del objeto en la biblioteca de tipos de la
  máquina, toma la implementación cuyas flags son las predeterminadas y la
  fuente —uno y dos, tres—, encuentra el punto de conexión del número de esa
  interfaz y da el `sink` a su `Advise`. El `sink` es un `IDispatch` hecho en el
  montón; su `Invoke` toma el nombre del miembro de la información de tipo de la
  interfaz de los eventos y pone el evento en la cola que el escritorio lee entre
  las sentencias del script y dentro del `Sleep`. Medido de extremo a extremo en
  la máquina del árbol: el objeto del `MSXML2.DOMDocument` dispara
  `onreadystatechange` en el `sink` y la función `Eonreadystatechange` del
  script se ejecuta —el prefijo de la conexión y el nombre del miembro— con el
  objeto fuente del evento como parámetro. La máquina quiere que el `sink`
  responda la interfaz de los eventos, el conteo de los tipos uno, y la
  información del tipo de ellos: con esos rechazados, el objeto no llama nada.
  El árbol tenía la lectura de un método de la tabla una desreferencia corta
  —tomaba el campo del objeto como la dirección del método— y el evento de la
  máquina se perdía en silencio.

- **Los números de las interfaces de la conexión son los de esta máquina, no
  los de las cabeceras.** El registro de la máquina nombra `{B196B283-...}`
  `IProvideClassInfo`, `{B196B284-...}` `IConnectionPointContainer` y
  `{B196B286-...}` `IConnectionPoint`, y los objetos de la máquina responden el
  `QueryInterface` para estos números (medido en la máquina del árbol). El árbol
  los lee de la máquina; los números que había escrito a mano de memoria eran
  otra familia, y la máquina los rechazaba todos.
- **La versión del sistema** es `10.0.26300`, y el nombre del ordenador es
  `RAPHAEL`: el runner responde la máquina de verdad.

- **La velocidad y el retardo del puntero son ajustes del script.**
  `SetDefaultMouseSpeed` y `SetMouseDelay` llevan `g->DefaultMouseSpeed` y
  `g->MouseDelay` de la fuente de la v2.0.33, y el árbol mantiene lo mismo: la
  máquina del árbol envía con `SendInput`, y la fuente dice que el `SendInput`
  ignora ambos ajustes —“Mouse speed (aSpeed) is ignored for SendInput/Play
  mode: the mouse always moves instantaneously” y `DoMouseDelay()` “Inserts
  delay for all modes except SendInput, for which it does nothing”
  (`source/keyboard_mouse.cpp`). Medido en la máquina del árbol
  `SetDefaultMouseSpeed(5)` responde `2` y `SetMouseDelay(20)` responde `10`
  —los valores predeterminados de la v2— y un `MouseMove` de velocidad 3 se
  mueve de una vez.

- **La etiqueta de una unidad la escribe la máquina.** `DriveSetLabel` es
  `SetVolumeLabelW` de la raíz de la unidad, y la etiqueta vacía es el puntero
  nulo del texto: la forma en que la máquina quita una etiqueta. Medido en la
  máquina del árbol: una unidad que no está responde con su palabra, “(3) The
  system cannot find the path specified.”

## Los rechazos que llevan una razón

Las reglas del árbol: un rechazo lleva una razón, nunca `false`.

Los rechazos que quedan son cinco, y cada uno dice qué falta:

- `control_get_items` y `control_get_choice` de `WindowsRead`, y
  `control_choose_index` de `WindowsChange`: un control en forma de lista de una
  ventana de otro programa responde el vacío en lugar de sus elementos;
- `menu_add_rtl` y `menu_show_wait` de `WindowsChange`: esas dos operaciones de
  un menú de derecha a izquierda no están escritas todavía.

El joystick está implementado: su estado viene de `winmm.dll` (`joyGetPosEx`), y
el mando que `winmm` no conoce —el error 165 de los modernos— se lee mediante
`XInputGetState` (`xinput1_4.dll`, `xinput1_3.dll`, `xinput9_1_0.dll`). El que
no es ninguno de los dos responde el texto vacío.

El tooltip de la máquina, el correo y las unidades están implementados:
`tooltip_show` hace una ventana propia, `send_mail` habla SMTP sobre
`TcpStream`, y `drive_eject`/`lock`/`unlock`/`retract` pasan por
`DeviceIoControl`.

## El suelo

- La máquina del árbol es Windows 11 (la versión `10.0.26300`).
- La puerta de CI compila todo el workspace para el Windows de 32 bits
  (`i686-pc-windows-msvc`), y la puerta de la caja Linux ejecuta las pruebas, el
  clippy y el formato del árbol.
- El runner y las pruebas del escritorio llevan el manifiesto de los controles
  comunes de la versión seis: la vista de árbol de los viejos habla solo el
  lenguaje viejo, y los textos de un script son anchos. El manifiesto está en
  `ahk.manifest`, y los scripts de compilación del runner y del escritorio se lo
  dan al enlazador de Microsoft.
