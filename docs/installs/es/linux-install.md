# Instalación de ahk en Linux

| [English](../linux-install.md) | [Español](linux-install.md) | [Português (Brasil)](../pt-BR/linux-install.md) | [Français](../fr/linux-install.md) | [Italiano](../it/linux-install.md) | [Polski](../pl/linux-install.md) | [Türkçe](../tr/linux-install.md) | [Deutsch](../de/linux-install.md) | [Русский](../ru/linux-install.md) | [日本語](../ja/linux-install.md) | [中文（简体）](../zh/linux-install.md) | [繁體中文](../zh-Hant/linux-install.md) | [한국어](../ko/linux-install.md) |

Language: Español


> **Páginas relacionadas:** [Guía de la plataforma Linux](../../platforms/linux.md) · [Portal de plataformas](../../platforms.md) · [Backend del escritorio](../../design/es/desktop-backend.md) · Otros sistemas: [Windows](windows-install.md) · [macOS](macos-install.md) · [FreeBSD](freebsd-install.md)

Guía de instalación paso a paso para Linux, para el comando `ahk`, organizada
por familia de distribución. Nada de lo que hay aquí necesita más que un
terminal.

Todos los comandos de esta página se ejecutaron en un sistema limpio de cada
distribución que nombra, contra los paquetes de la versión 0.9.15. La lista está
al final: [dónde se midió](#dónde-se-midió).

- [Qué obtienes](#qué-obtienes)
- [Paso 0: averigua qué estás ejecutando](#paso-0-averigua-qué-estás-ejecutando)
- [Debian y Ubuntu: el paquete DEB](#debian-y-ubuntu-el-paquete-deb)
- [Linux Mint, paso a paso: el paquete DEB](#linux-mint-paso-a-paso-el-paquete-deb)
- [Fedora, Red Hat, Rocky Linux, AlmaLinux, CentOS Stream: el paquete RPM](#fedora-red-hat-rocky-linux-almalinux-centos-stream-el-paquete-rpm)
- [openSUSE Leap y Tumbleweed: el paquete RPM](#opensuse-leap-y-tumbleweed-el-paquete-rpm)
- [Arch Linux, Manjaro y EndeavourOS: el AUR](#arch-linux-manjaro-y-endeavouros-el-aur)
- [Cualquier otra distribución: el archivo portable](#cualquier-otra-distribución-el-archivo-portable)
- [Comprobar que funciona](#comprobar-que-funciona)
- [Actualizar y desinstalar](#actualizar-y-desinstalar)
- [Cuando algo va mal](#cuando-algo-va-mal)
- [Dónde se midió](#dónde-se-midió)

---

## Qué obtienes

`ahk` es un solo comando. Ejecuta un script de AutoHotkey, el lenguaje del
programa del mismo nombre para Windows, en Linux: un script puede escribir,
hacer clic, leer la pantalla, vigilar el teclado en busca de un atajo y abrir
sus propias ventanas. [language-guide.md](../../language-guide.md) es el
lenguaje, y [runner-and-report.md](../../runner-and-report.md) es el comando.

El paquete de tu distribución pone cuatro cosas en el disco:

| Qué | Dónde, con el .deb | Dónde, con el .rpm |
|---|---|---|
| el comando `ahk` | `/usr/bin/ahk`, un enlace al binario | lo mismo |
| el binario, y los dos programas que dibujan las ventanas y la bandeja de un script | `/usr/lib/ahk/ahk` y `/usr/lib/ahk/helper/` | `/usr/libexec/ahk/ahk` y `/usr/libexec/ahk/helper/` |
| la entrada del menú de aplicaciones, y el icono | `/usr/share/applications/ahk.desktop` y `/usr/share/icons/hicolor/` | lo mismo |
| el README y la licencia | `/usr/share/doc/ahk/` | `/usr/share/doc/ahk/` y `/usr/share/licenses/ahk/` |

El paquete también le pide al gestor de paquetes que instale las bibliotecas que
un script necesita cuando toca el escritorio —Python y GTK, que dibujan las
ventanas, y las bibliotecas de X11, para el teclado y el puntero—, de modo que
un script que abre una ventana funciona justo después de la instalación.

## Paso 0: averigua qué estás ejecutando

Abre un terminal y escribe estas dos líneas:

```sh
cat /etc/os-release      # the name of your distribution, and its version
uname -m                 # the kind of processor: x86_64, or aarch64
```

Dos respuestas deciden qué archivo descargar. La primera es el nombre de la
distribución (`PRETTY_NAME`, en la respuesta de la primera línea). La segunda es
el procesador: una máquina que responde `x86_64` toma los archivos con `x86_64`
en el nombre, y una que responde `aarch64` —los procesadores de ARM, en las
placas pequeñas y en algunos portátiles— toma los archivos con `aarch64`.

Después abre la página de las versiones:

https://github.com/danalec/ahk/releases/latest

y despliega **Assets**. Este es el archivo que quiere tu distribución:

| Tu distribución | `x86_64` | `aarch64` (ARM64) |
|---|---|---|
| Debian, Ubuntu, Linux Mint | `ahk-v0.9.15-x86_64-linux-gnu.deb` | `ahk-v0.9.15-aarch64-linux-gnu.deb` |
| Fedora, Red Hat, Rocky Linux, AlmaLinux, CentOS Stream, openSUSE | `ahk-v0.9.15-x86_64-linux-gnu.rpm` | `ahk-v0.9.15-aarch64-linux-gnu.rpm` |
| Arch Linux, Manjaro, EndeavourOS | ninguno: consulta [la sección de Arch](#arch-linux-manjaro-y-endeavouros-el-aur) | ninguno: consulta [la sección de Arch](#arch-linux-manjaro-y-endeavouros-el-aur) |
| cualquier otra distribución | `ahk-v0.9.15-x86_64-linux-gnu.tar.gz` | `ahk-v0.9.15-aarch64-linux-gnu.tar.gz` |

Junto a cada archivo hay un segundo cuyo nombre termina en `.sha256`: la suma de
comprobación del primero, que es como se comprueba que una descarga está
completa.

`0.9.15` es la versión con la que se escribió esta página. En una versión más
reciente los nombres llevan el número más reciente, y los comandos de abajo son
los mismos con él.

## Debian y Ubuntu: el paquete DEB

Este es el paquete de cada Debian y de cada Ubuntu que todavía tiene soporte.
Linux Mint tiene su propia sección justo después de esta.

1. **Descarga el paquete y su suma de comprobación**, de la página de la
   versión, o desde el terminal:

   ```sh
   wget https://github.com/danalec/ahk/releases/download/v0.9.15/ahk-v0.9.15-x86_64-linux-gnu.deb
   wget https://github.com/danalec/ahk/releases/download/v0.9.15/ahk-v0.9.15-x86_64-linux-gnu.deb.sha256
   ```

   `wget: command not found` significa que la máquina no tiene `wget`:
   `sudo apt install wget` lo trae. `curl -LO`, seguido de la misma dirección,
   hace lo mismo en una máquina que tenga un `curl`.

2. **Comprueba la descarga.** En la carpeta de los dos archivos:

   ```sh
   sha256sum -c ahk-v0.9.15-x86_64-linux-gnu.deb.sha256
   ```

   La respuesta debe ser `ahk-v0.9.15-x86_64-linux-gnu.deb: OK`. Cualquier otra
   cosa significa que el archivo no es el que se publicó: descárgalo otra vez.

3. **Instálalo:**

   ```sh
   sudo apt install ./ahk-v0.9.15-x86_64-linux-gnu.deb
   ```

   `sudo` pide tu contraseña. El `./` delante del nombre es lo que le dice a apt
   que el archivo está en tu disco y no en un repositorio; sin él, apt dice que
   no encuentra el paquete. Luego apt muestra lo que está a punto de instalar
   —el paquete, y las bibliotecas que recomienda— y pregunta si continuar: pulsa
   Enter.

4. **Compruébalo**, como en [comprobar que funciona](#comprobar-que-funciona).

## Linux Mint, paso a paso: el paquete DEB

Un Linux Mint es un Ubuntu por debajo —Linux Mint 22 está hecho de Ubuntu 24.04,
y Linux Mint 21 de Ubuntu 22.04— y Linux Mint Debian Edition es un Debian: todos
ellos toman el mismo `.deb`. El paquete es el de la sección de arriba; lo que
cambia es el camino hasta él, porque en un Mint la mitad es hacer clic.

Linux Mint se publica para el procesador `x86_64`, así que en un Mint el archivo
es el que tiene `x86_64` en el nombre.

1. **Descarga en el navegador.** Abre Firefox (el primer icono del panel, en la
   parte inferior de la pantalla) y ve a:

   https://github.com/danalec/ahk/releases/latest

   Despliega **Assets**, y haz clic en estos dos nombres, uno tras otro:

   ```
   ahk-v0.9.15-x86_64-linux-gnu.deb
   ahk-v0.9.15-x86_64-linux-gnu.deb.sha256
   ```

   Cada clic guarda un archivo. Los dos van a tu carpeta de descargas, que es
   `/home/<tu nombre>/Downloads` a menos que la hayas cambiado en el navegador.

2. **Abre un terminal.** Pulsa `Ctrl+Alt+T`, o abre el menú, ve a
   **Accesorios**, y haz clic en **Terminal**.

3. **Ve a la carpeta de las descargas**:

   ```sh
   cd ~/Downloads
   ```

   `~` es tu carpeta de usuario, `/home/<tu nombre>`, así que esto es lo mismo
   que `cd /home/<tu nombre>/Downloads`.

4. **Comprueba que los dos archivos están ahí, y que la descarga está completa**:

   ```sh
   ls ahk-*
   sha256sum -c ahk-v0.9.15-x86_64-linux-gnu.deb.sha256
   ```

   La primera línea lista los dos archivos. La segunda debe responder
   `ahk-v0.9.15-x86_64-linux-gnu.deb: OK`; cualquier otra cosa significa que la
   descarga no terminó, y volver a hacer clic en el archivo en la página lo
   arregla.

5. **Instala el paquete**:

   ```sh
   sudo apt install ./ahk-v0.9.15-x86_64-linux-gnu.deb
   ```

   La contraseña que pide `sudo` es la con la que inicias sesión, y no se muestra
   nada en la pantalla mientras la escribes: eso es normal, escríbela y pulsa
   Enter. Luego apt lista lo que está a punto de instalar —el paquete, y las
   bibliotecas que recomienda— y termina con `Do you want to continue? [Y/n]`:
   pulsa Enter.

6. **Pruébalo, en el mismo terminal**:

   ```sh
   ahk --surface | tail -n 1
   echo 'MsgBox "hello"' | ahk
   ```

   La primera imprime una línea que cuenta los nombres que lleva el runner. La
   segunda ejecuta un script de una línea, e imprime un informe en JSON en el
   que `"output":["hello"]` es el texto del `MsgBox`.

7. **Ejecuta un script tuyo.** Abre tu editor de texto, escribe esta línea, y
   guárdala como `hello.ahk` en tu carpeta de documentos
   (`/home/<tu nombre>/Documents`):

   ```
   MsgBox "hello from a file"
   ```

   Luego ejecútalo:

   ```sh
   ahk ~/Documents/hello.ahk
   ```

   El informe en la pantalla dice `"output":["hello from a file"]`.

8. **El menú.** El menú de aplicaciones tiene ahora una entrada `ahk` (busca
   `ahk` en el menú). Abre un terminal en el que el comando espera un script
   escrito ahí, que no es lo que quieres: ciérralo, y ejecuta tus scripts desde
   el terminal como en el paso anterior.

Para actualizar, haz otra vez los pasos 1 y 5 con el archivo de la versión más
reciente. Para desinstalar: `sudo apt remove ahk`.

## Fedora, Red Hat, Rocky Linux, AlmaLinux, CentOS Stream: el paquete RPM

Este es el paquete de Fedora, de Red Hat Enterprise Linux 9 y 10, de Rocky Linux
y AlmaLinux, y de CentOS Stream.

1. **Descarga el paquete y su suma de comprobación**:

   ```sh
   wget https://github.com/danalec/ahk/releases/download/v0.9.15/ahk-v0.9.15-x86_64-linux-gnu.rpm
   wget https://github.com/danalec/ahk/releases/download/v0.9.15/ahk-v0.9.15-x86_64-linux-gnu.rpm.sha256
   ```

2. **Comprueba la descarga**:

   ```sh
   sha256sum -c ahk-v0.9.15-x86_64-linux-gnu.rpm.sha256
   ```

   La respuesta debe ser `ahk-v0.9.15-x86_64-linux-gnu.rpm: OK`.

3. **Instálalo**:

   ```sh
   sudo dnf install ./ahk-v0.9.15-x86_64-linux-gnu.rpm
   ```

   `sudo` pide tu contraseña, y `dnf` pregunta si continuar: pulsa `y` y luego
   Enter.

4. **Compruébalo**, como en [comprobar que funciona](#comprobar-que-funciona).

El paquete no está firmado con la clave de un repositorio. `dnf` instala un
paquete que le entregas por su ruta sin preguntar por eso; la suma de
comprobación es lo que dice que el archivo es el que se publicó.

## openSUSE Leap y Tumbleweed: el paquete RPM

openSUSE instala el mismo `.rpm` con `zypper`. Dos opciones del tercer paso dicen
cosas por ti: `--allow-unsigned-rpm`, porque `zypper` rechaza un paquete que no
está firmado a menos que se lo digas, y `--recommends`, porque `zypper` puede
estar configurado para omitir lo que un paquete recomienda, y lo que este
recomienda es lo que dibuja las ventanas de un script.

1. **Descarga el paquete y su suma de comprobación**:

   ```sh
   wget https://github.com/danalec/ahk/releases/download/v0.9.15/ahk-v0.9.15-x86_64-linux-gnu.rpm
   wget https://github.com/danalec/ahk/releases/download/v0.9.15/ahk-v0.9.15-x86_64-linux-gnu.rpm.sha256
   ```

2. **Comprueba la descarga**:

   ```sh
   sha256sum -c ahk-v0.9.15-x86_64-linux-gnu.rpm.sha256
   ```

   La respuesta debe ser `ahk-v0.9.15-x86_64-linux-gnu.rpm: OK`.

3. **Instálalo**:

   ```sh
   sudo zypper install --recommends --allow-unsigned-rpm ./ahk-v0.9.15-x86_64-linux-gnu.rpm
   ```

   `sudo` pide tu contraseña, y `zypper` muestra un resumen —el paquete, y entre
   el resto Python con GTK, que dibuja las ventanas de un script— y pregunta si
   continuar: pulsa `y` y luego Enter.

4. **Compruébalo**, como en [comprobar que funciona](#comprobar-que-funciona).

El paquete no está firmado con la clave de un repositorio, y la opción dice que
lo sabes: la suma de comprobación es lo que dice que el archivo es el que se
publicó. `--recommends` no cambia nada en un escritorio, donde las
recomendaciones se siguen de todos modos; son las imágenes de los contenedores
de openSUSE las que las desactivan, y esta página se midió en una de ellas.

## Arch Linux, Manjaro y EndeavourOS: el AUR

No hay nada que descargar a mano: el paquete está en el Arch User Repository con
el nombre `ahk`, y descarga el archivo de la versión y lo instala.

El camino sin un ayudante para el AUR:

```sh
sudo pacman -S --needed git base-devel
git clone https://aur.archlinux.org/ahk.git
cd ahk
makepkg -si
```

`makepkg -si` compila el paquete y lo instala; pide tu contraseña, y pregunta si
continuar.

Si ya usas un ayudante para el AUR, su propio comando instala el mismo paquete
(`yay -S ahk`, para el `yay`; el comando de otro ayudante es el suyo).

El paquete del AUR instala el comando en `/usr/bin/ahk`, con los dos programas
que dibujan las ventanas y la bandeja junto al binario, y recomienda Python con
GTK para ellos: un `Gui` de un script necesita los dos, y
`sudo pacman -S --needed python-gobject gtk3` los trae.

El paquete del AUR puede ir una versión por detrás de esta página. Su versión
está en la página del paquete:
https://aur.archlinux.org/packages/ahk

## Cualquier otra distribución: el archivo portable

El archivo lleva el binario, su carpeta `helper/`, el README y la licencia. No
necesita nada instalado, y nada lo instala: lo descomprimes en tu propia carpeta
y enlazas el comando en tu path. Los usuarios de Nix, y de Homebrew en Linux,
tienen un camino propio: el README lo dice.

1. **Descarga el archivo y su suma de comprobación**:

   ```sh
   wget https://github.com/danalec/ahk/releases/download/v0.9.15/ahk-v0.9.15-x86_64-linux-gnu.tar.gz
   wget https://github.com/danalec/ahk/releases/download/v0.9.15/ahk-v0.9.15-x86_64-linux-gnu.tar.gz.sha256
   ```

2. **Comprueba la descarga**:

   ```sh
   sha256sum -c ahk-v0.9.15-x86_64-linux-gnu.tar.gz.sha256
   ```

3. **Descomprímelo, y enlaza el comando**:

   ```sh
   mkdir -p ~/.local/opt/ahk ~/.local/bin
   tar -xzf ahk-v0.9.15-x86_64-linux-gnu.tar.gz -C ~/.local/opt/ahk --strip-components=1
   ln -s ../opt/ahk/ahk ~/.local/bin/ahk
   ```

   Los dos programas que dibujan las ventanas y la bandeja de un script están en
   `~/.local/opt/ahk/helper/`, junto al binario, y el runner los busca ahí:
   mantén la carpeta entera, y enlaza al binario en lugar de moverlo.

4. **Asegúrate de que el comando está en tu path.** La mayoría de las
   distribuciones ponen `~/.local/bin` en el path la próxima vez que inicias
   sesión. Para usarlo en el terminal que tienes abierto:

   ```sh
   export PATH="$HOME/.local/bin:$PATH"
   ```

5. **Compruébalo**, como en [comprobar que funciona](#comprobar-que-funciona).

## Comprobar que funciona

En un terminal:

```sh
ahk --surface | tail -n 1
```

Esto imprime una línea que cuenta los nombres del lenguaje que lleva el runner,
y es la prueba de que el binario se ejecuta en tu máquina.

Luego ejecuta un script de una línea:

```sh
echo 'MsgBox "hello"' | ahk
```

El texto entre las comillas entra como el script, y el runner responde con un
informe en JSON en la pantalla. En el informe, `"output":["hello"]` es el texto
que el script escribió con `MsgBox`: el comando ejecutó un script de AutoHotkey,
y el informe es cómo te dice lo que pasó.
[runner-and-report.md](../../runner-and-report.md) dice cómo leer el resto.

Para saber qué versión está instalada:

```sh
dpkg -l ahk          # Debian, Ubuntu, Linux Mint
rpm -q ahk           # Fedora, RHEL, Rocky, Alma, openSUSE
```

## Actualizar y desinstalar

Para actualizar, descarga el paquete de la versión más reciente e instálalo de
la misma manera: el gestor de paquetes reemplaza la versión que está ahí.

Para desinstalar:

```sh
sudo apt remove ahk          # Debian, Ubuntu, Linux Mint
sudo dnf remove ahk          # Fedora, RHEL, Rocky, Alma
sudo zypper remove ahk       # openSUSE
sudo pacman -R ahk           # Arch, Manjaro, EndeavourOS
```

Con el archivo portable, desinstalar es borrar la carpeta
(`rm -r ~/.local/opt/ahk`) y el enlace (`rm ~/.local/bin/ahk`).

## Cuando algo va mal

**`E: Unable to locate package ./ahk-v0.9.15-...`**, o apt no encuentra el
paquete. Falta el `./` delante del nombre del archivo, o el terminal no está en
la carpeta de la descarga (`cd ~/Downloads`, si el archivo vino del navegador).

**`package architecture (amd64) does not match system (arm64)`**, o lo mismo al
revés. El archivo es para otro tipo de procesador: mira lo que `uname -m`
responde, y toma el archivo que tiene esa palabra en el nombre.

**`nothing provides glibc >= 2.31 needed by ahk`**, o `dpkg` dice que el paquete
depende de `libc6 (>= 2.31)` y que no se va a instalar. El sistema es más viejo
que el binario: cada versión que todavía tiene soporte lleva la glibc que
necesita, y una más vieja no. En un sistema así los caminos son Nix y compilar
desde las fuentes, como dice el README.

**`ahk: command not found`** después del archivo portable. `~/.local/bin` no
está en el path de este terminal: la línea
`export PATH="$HOME/.local/bin:$PATH"` lo pone ahí, y un inicio de sesión nuevo
lo hace en la mayoría de las distribuciones.

**Un script que abre una ventana se detiene con `the window helper stopped
answering`.** El runner encontró el programa que dibuja la ventana, y el
programa no pudo seguir: o no hay una sesión gráfica (un terminal por `ssh`, o
una máquina sin escritorio), o las bibliotecas de las que está hecho el programa
no están instaladas. Lo segundo se arregla con los paquetes de Python y GTK:

```sh
sudo apt install python3-gi gir1.2-gtk-3.0      # Debian, Ubuntu, Linux Mint
sudo dnf install python3-gobject gtk3           # Fedora, RHEL, Rocky, Alma
sudo zypper install --recommends --allow-unsigned-rpm ./ahk-v0.9.15-x86_64-linux-gnu.rpm   # openSUSE
```

En openSUSE el comando es la instalación otra vez: con `--recommends` trae los
paquetes de Python con GTK, cuyos nombres cambian con la versión de Python de la
versión (`python313-gobject` en Leap 16.1 y en Tumbleweed cuando esto se midió),
y los archivos de GTK que Python busca (`typelib-1_0-Gtk-3_0`).

**Un script se detiene con `a window is a Windows window, and this desktop does
not make one`.** El binario está solo: la carpeta `helper/` que va junto a él no
está, lo que pasa cuando el binario se copió fuera del archivo por su cuenta.
Instala el paquete, o devuelve la carpeta `helper/` junto al binario.

## Dónde se midió

Cada paquete se instaló en un contenedor limpio de cada sistema de abajo, el
binario se ejecutó en él, los dos ayudantes se encontraron junto al binario, y el
gestor de paquetes instaló lo que el paquete recomienda (Python con GTK,
comprobado en Debian 13, Fedora 43, Rocky Linux 10 y openSUSE). En todos ellos
la respuesta de `ahk --surface` fue la línea que cuenta 843 nombres.

| El sistema | Su glibc | El paquete |
|---|---|---|
| Debian 12 (bookworm) y 13 (trixie) | 2.36, 2.41 | el .deb |
| Ubuntu 22.04, 24.04, 25.10 y 26.04 | 2.35, 2.39, 2.42, 2.43 | el .deb |
| Linux Mint 22.3 (la imagen del Mint, un Ubuntu 24.04 por debajo) | 2.39 | el .deb |
| Fedora 43 | 2.42 | el .rpm |
| Rocky Linux 9 y 10, AlmaLinux 10 | 2.34, 2.39, 2.39 | el .rpm |
| openSUSE Leap 16.1 y Tumbleweed | 2.40, 2.44 | el .rpm |
| Arch Linux (un contenedor de la imagen actual) | 2.44 | el paquete del AUR, `ahk` |

En Debian 13, en Fedora 43 y en Linux Mint 22.3 cada comando de esta página se
escribió tal como está aquí: la descarga, la comprobación de la suma, la
instalación, `dpkg -l ahk` o `rpm -q ahk`, un script escrito en el comando y un
script ejecutado desde un archivo, y la desinstalación. Los pasos se hicieron
desde un terminal sin escritorio, así que `ahk --surface` respondió, un script
de una línea respondió, y el programa que dibuja una ventana arrancó —y se
detuvo, como hace donde no hay una sesión gráfica— ([cuando algo va
mal](#cuando-algo-va-mal)). Una ventana en sí no se dibujó en ninguno de estos
sistemas, y los clics de la sección del Mint son los de su escritorio, que un
contenedor no tiene.

El camino de Arch se midió en un contenedor limpio de Arch, contra el paquete
publicado en el AUR: `git clone` de la página del paquete, `makepkg -si`, y la
instalación respondió con `ahk 0.9.15-1`, los dos ayudantes se encontraron junto
al binario bajo `/usr/lib/ahk`, y el binario se ejecutó. Los comandos son los de
la [wiki del AUR](https://wiki.archlinux.org/title/Arch_User_Repository). El
ayudante del AUR (`yay -S ahk`) no se ejecutó aquí, y los paquetes opcionales
que el paquete nombra (`python-gobject`, `gtk3`) se probaron en el mismo Arch:
con ellos, el programa que dibuja una ventana arranca.
