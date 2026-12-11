# O backend de desktop

| [English](../desktop-backend.md) | [Español](../es/desktop-backend.md) | [Português (Brasil)](desktop-backend.md) | [Français](../fr/desktop-backend.md) | [Italiano](../it/desktop-backend.md) | [Polski](../pl/desktop-backend.md) | [Türkçe](../tr/desktop-backend.md) | [Deutsch](../de/desktop-backend.md) | [Русский](../ru/desktop-backend.md) | [日本語](../ja/desktop-backend.md) | [中文（简体）](../zh/desktop-backend.md) | [繁體中文](../zh-Hant/desktop-backend.md) | [한국어](../ko/desktop-backend.md) |

Language: Português (Brasil)


A linguagem não faz I/O por conta própria. Tudo o que um script faz à máquina
-- digitar uma tecla, mover o ponteiro, ler um pixel, olhar uma janela, ler a
área de transferência, chamar uma biblioteca -- passa por um trait, e o crate
que o implementa é o `ahk-box`. É dessa implementação que este documento
trata.

A versão curta, e a que deve ser lida primeiro: **o backend é um desktop
Linux.** O teclado dele é um dispositivo uinput, o ponteiro dele é um
dispositivo uinput, a tela dele é lida com `grim`, os diálogos dele são
`zenity`, o som dele é `pactl`. Em um host que não é Linux o crate ainda
compila, e cada uma dessas ações responde um motivo -- `NotLinux` quando a
primitiva é um dispositivo do kernel, ou a falha do programa que a primitiva
chama (`grim failed: sh: line 0: grim: not found`) quando não é. Ele não
responde um valor errado e não responde `false`. Essa recusa é honesta e vale
a pena conhecê-la, mas é a resposta da caixa e não de um script em outro host:
Windows, macOS e FreeBSD têm backends nativos que respondem as suas próprias
máquinas ([platforms.md](../../platforms.md)).

Os arquivos, a rede (`curl`) e as chamadas nativas (a biblioteca do próprio
host) são do programa e não do desktop; nos outros hosts os backends nativos
respondem o resto também.

A caixa também carrega a **GUI e os menus** (pelo helper GTK da janela), o
**modelo de objetos da sessão** (D-Bus, cujo objeto é um `DBusObject`, e o
guest da caixa para os `ProgID`s que só existem no Windows), a **troca de
mensagens e os eventos do X11**, e a **leitura da memória do processo**
(`/proc/self/mem`). Isso está descrito no fim deste documento.

## Capítulos de aprofundamento

- [Capacidades, entrada, janelas, hotkeys e GUI](../../backend/capabilities.md) — teclado, ponteiro, tela, janelas, área de transferência, som, diálogos, arquivos, rede, processos de dispositivo, hotkeys, mensagens/eventos do X11 e GUI/menus do GTK
- [Chamadas nativas, variáveis, COM/D-Bus, Wayland/XKB e memória](../../backend/native-and-ipc.md) — `DllCall`, mapeamento de bibliotecas Win32, variáveis da máquina e de ambiente, shims nativos de COM e `DBusObject`, XKB/Wayland/AT-SPI2 universais, e `/proc/self/mem`
- [windows-backend.md](../../windows-backend.md) e [desktop-backend-windows.md](desktop-backend-windows.md) — detalhes do backend nativo do Windows
- [platforms.md](../../platforms.md) — matriz de plataformas entre Linux, Windows, macOS e FreeBSD

## As dezessete capacidades

`ahk::desktop::Desktop` é a soma de dezessete traits e não tem método próprio.
Um desktop escreve os que tem, e os métodos que ele não escreve caem em um
padrão; a maioria dos padrões recusa com uma frase como "este desktop não
consegue ...", e alguns respondem o valor vazio de uma máquina que não se
pronuncia.

| Trait | Para que serve | A caixa implementa |
| --- | --- | --- |
| `Keyboard` | Digitar texto, pressionar uma tecla, manter uma tecla, ler quais teclas estão pressionadas. | Sim, com uinput. |
| `Pointer` | Clicar, mover, manter e soltar um botão, ler a posição, definir a velocidade e o atraso. | Sim, com um ponteiro uinput absoluto. |
| `Screen` | Capturar uma região, ler um pixel, procurar uma cor, ler o tamanho da tela. | Sim, com `grim`. |
| `WindowsRead` | Se uma janela está ativa, se uma existe, o título da ativa. | Sim, pelo compositor. |
| `WindowsChange` | A mudança de uma janela: movê-la, escrever o título dela, torná-la ativa, fechá-la. | Sim, pelo compositor. |
| `Processes` | Executar um comando, iniciar um programa, ler e escrever uma variável de ambiente. | Sim, por `sh -c`. |
| `Files` | Toda operação de arquivo, pasta e ini, e o diretório de trabalho. | Sim, no sistema de arquivos. |
| `Clipboard` | Ler o texto da área de transferência, escrevê-lo. | Sim, com `wl-paste` / `wl-copy` ou `xclip` / `xsel`. |
| `Timers` | Se o desktop assume os timers. | Sim -- e ele não os assume. |
| `Hotkeys` | Registrar um hotkey, remover um, listá-los, perguntar qual disparou. | Sim, vigiando o teclado. |
| `Native` | Chamar uma função de uma biblioteca. | Sim, com um trampoline. |
| `Com` | O modelo de objetos da sessão: um objeto de outro programa, e os membros dele. | Sim, com D-Bus, com os shims do COM do v1, e com o guest para os `ProgID`s do Windows. |
| `Sound` | Ler e definir o volume, ler e definir o mudo, tocar um arquivo, tocar um tom. | Sim, com `pactl` e `paplay`. |
| `Machine` | O usuário, o computador, o shell, as pastas, a versão, o idioma, a elevação, os tempos de inatividade. | Sim, da máquina Linux. |
| `Dialogs` | Uma caixa de entrada, uma seleção de arquivo, uma seleção de pasta. | Sim, com `zenity`. |
| `Network` | Baixar um arquivo. | Sim, com `curl`. |
| `Pictures` | Carregar uma imagem, procurar uma imagem na tela. | Sim, com o crate `png` e `grim`. |

As janelas são dois traits e não um: `WindowsRead` pergunta à máquina e
`WindowsChange` escreve nela. Um nome que faz uma pergunta e um nome que
escreve uma não precisam da mesma capacidade da máquina, e um host que carrega
um deles não precisa carregar o outro. O trait `Windows` é a soma dos dois e
não tem método próprio: é o nome que o `Desktop` carrega e o nome que os
chamadores conhecem.

A decisão de design por trás da divisão está no próprio trait: um desktop com
teclado e sem ponteiro diz isso só sobre o ponteiro, e ao script que pede o
ponteiro é dito por que não pode tê-lo. Não há implementação padrão para
todos, então um novo implementador escreve os dezessete e o compilador garante
que nenhum foi esquecido.

A regra que decorre disso: **uma pergunta que a máquina não consegue responder
falha com o motivo.** Ela não responde `false`, e não responde zero. Um script
que não consegue dizer se a janela certa está na frente tem de parar, porque
um script que digita na janela errada é pior que um script que falha.

## As plataformas, lado a lado

Os nomes do dialeto são os mesmos em toda plataforma. O desktop é a única
coisa que difere, e difere muito.

| Área | Linux + Wayland (a caixa) | Linux + X11 | FreeBSD | macOS | Windows (esta estação de trabalho) |
| --- | --- | --- | --- | --- | --- |
| Teclado | dispositivo uinput, 4 s para aparecer | XTEST pelo Xlib, ou uinput | XTEST pelo Xlib | eventos CoreGraphics, com Acessibilidade | `SendInput`, `WH_JOURNALPLAYBACK` (`SendPlay`) e `BlockInput` do user32 |
| Ponteiro | dispositivo uinput absoluto | XTEST, respeita o foco do servidor | XTEST, respeita o foco do servidor | eventos CoreGraphics, com Acessibilidade | `SendInput` do user32 |
| Tela | `grim` | `XGetImage` pelo Xlib | `XGetImage` pelo Xlib | `screencapture`; tamanho e monitores do CoreGraphics | `BitBlt` e `GetDIBits` |
| A leitura de uma janela | `ext_foreign_toplevel_list_v1` + `zcosmic_toplevel_info_v1` | janelas toplevel do Xlib | janelas toplevel do Xlib | `CGWindowListCopyWindowInfo` para a listagem e o pid, e os filhos da Acessibilidade para o texto e os controles | `EnumWindows` e os critérios do user32 |
| A janela do script | o helper GTK da janela | o helper GTK da janela | o helper GTK da janela | o helper de um Mac (`helper/ahk-gui-mac.py`), nas mesmas linhas JSON do helper da caixa | as janelas do user32 |
| A mudança de uma janela de outro programa | o IPC do compositor, e o motivo quando ele não tem nenhum | a lista de janelas toplevel do Xlib e o EWMH | a lista de janelas toplevel do Xlib e o EWMH | a Acessibilidade: `AXPosition`, `AXSize`, `AXTitle`, `AXRaise` e os botões do fechar e do zoom | `EnumWindows` e os critérios do user32 |
| Área de transferência | `wl-paste` / `wl-copy` | `xclip` ou `xsel`, ou o motivo | `xclip` ou `xsel` | `pbpaste` / `pbcopy` | A área de transferência do user32 |
| Som | `pactl` / `paplay` | Os mesmos comandos | base nativa `/usr/sbin/mixer` para volume/mudo do master e do microfone; `paplay`/`pw-play`/`play`/`aplay` para reprodução | CoreAudio, o mixer do AppleScript, `afplay` | O volume de endpoint do WASAPI |
| Diálogos | `zenity` | `zenity` | `zenity` / `notify-send` dos ports do FreeBSD | `osascript` para os seletores; a caixa de uma mensagem é desenhada pelo helper da janela, com o ícone do script | O `IFileDialog` do shell |
| Arquivos | O sistema de arquivos | O sistema de arquivos | O sistema de arquivos | O sistema de arquivos -- funciona | O sistema de arquivos -- funciona |
| Rede | `curl` | `curl` | `curl` | `curl` -- funciona | `curl` -- funciona |
| Hotkeys | Um `/dev/input/eventN` vigiado (hotkeys, hotstrings, `InputHook` seletivo via `EVIOCGRAB` + `/dev/uinput`) | As teclas do servidor X11 + `InputHook` seletivo por `/dev/input/eventN` | hotstrings e atalhos de tecla com hook via `XGrabKey` + XInput2 (`libXi.so.6` `XI_RawKey*`/`XI_RawButton*`), e `InputHook` seletivo por `XGrabKeyboard` | hotstrings e `InputHook` via `RegisterEventHotKey` do Carbon + `CGEventTap` | `InputHook` e hotstrings via `RegisterHotKey` + `WH_KEYBOARD_LL`/`WH_MOUSE_LL` |
| Chamadas nativas | `dlopen` / `dlsym` | `dlopen` / `dlsym` | `dlopen` / `dlsym` | `dlopen` / `dlsym` -- funciona, com o trampoline da máquina | `LoadLibraryW` / `GetProcAddress` -- funciona |
| Bibliotecas do Windows | O raven | O raven | recusa: não há um carregador de Windows | recusa: não há um carregador de Windows | Chamado diretamente; não há raven |
| Máquina | A máquina Linux | A máquina Linux | O ambiente | A máquina Unix | O ambiente |
| Imagens | `png` + `grim` | `png` + `XGetImage` | `png` | `png` | `png` para um arquivo, a captura para a tela |
| A memória de um processo | `/proc/self/mem` | `/proc/self/mem` | `/proc/self/mem`, quando o procfs está montado | `mach_vm_read_overwrite` e `mach_vm_write` | `ReadProcessMemory` |
| O modelo de objetos | os shims, D-Bus e o guest | os shims, D-Bus e o guest | os shims e D-Bus | o AppleScript de uma aplicação | COM |

O backend são três implementações dos mesmos dezessete traits:

- `LabDesktop`, em `ahk-box::desktop` e nos módulos irmãos, é o de
  uinput/Wayland. É o que o runner cria por padrão, e compila em todo lugar e
  funciona no Linux.
- `X11Desktop`, em `ahk-box::x11`, é o do X11. É restrito na compilação a
  Linux e FreeBSD, e é selecionado por `AHK_DESKTOP=x11` quando os símbolos do
  Xlib e do XTEST resolvem. É aditivo: nada em `desktop.rs` muda o
  comportamento quando ele é escolhido.
- `WindowsDesktop`, em `ahk-box::windows`, é o do Windows. É restrito na
  compilação ao Windows e o runner o cria lá só pelo alvo
  (`crates/ahk-cli/src/main.rs:154-171`): não há um interruptor para
  escolhê-lo, porque o desktop Linux não está lá para ser escolhido em vez
  dele. O plano dele está em [`windows-backend.md`](../../windows-backend.md).

O desktop de um Mac é o `LabDesktop` da caixa com os ramos do macOS: a área de
transferência, a tela, os diálogos, a reprodução de um som e a abertura de um
arquivo passam pelas ferramentas do sistema, e o teclado, o ponteiro e os
monitores são o CoreGraphics da máquina (`ahk-box::macos::desktop`). Um
processo que a pessoa não permitiu postar eventos recusa com o nome da
permissão de Acessibilidade, e as teclas que ele mantinha são soltas quando a
execução termina. As janelas da sessão e os controles de janela estrangeira
vêm de `ahk-box::macos::windows` e `ahk-box::macos::accessibility`, os hotkeys
(`RegisterEventHotKey` do Carbon), os hotstrings (`CGEventTap` +
`CGEventKeyboardGetUnicodeString`), e o `InputHook` ao vivo (`CGEventTap`) de
`ahk-box::macos::hotkeys`, o som de `ahk-box::macos::sound`, a automação de
aplicações de `ahk-box::macos::applescript`, a memória de processo de
`mach_vm_read_overwrite`/`mach_vm_write`, e a GUI e os menus popup do script
do helper PyObjC (`helper/ahk-gui-mac.py`). Um processo que a pessoa não
permitiu postar eventos ou ler a tela recusa com o nome da permissão, e as
teclas, botões e hotkeys que ele mantinha são liberados quando a execução
termina. A troca de mensagens com janelas estrangeiras, o seletor de
salvar/nomear pasta, a interface de objetos do AppleScript e toda operação do
helper de GUI do macOS (`64/64`, 0 recusadas) estão carregados agora; o que
ainda recusa com o motivo da máquina é sempre no topo/alpha/região em uma
janela estrangeira (a Acessibilidade de um Mac não tem atributo desse tipo).

O desktop do FreeBSD é o `X11Desktop` de `ahk-box::x11`, e é o padrão lá
(`ahk-box::freebsd`): um FreeBSD não tem dispositivo uinput, e o runner não
inicia em um desktop cujo teclado recusa. Os dois desktops são separados: o
único código que eles compartilham é `ahk-box::bsd`, as poucas primitivas da
camada de dados que as duas máquinas realmente têm em comum (a tabela de
processos vinda do `ps`, o layout BSD de um `sockaddr`, o número de
`O_NONBLOCK`). Esse módulo é toda a partilha, e cada desktop nomeia o que tira
dele, para que os dois possam ser separados de novo apagando um arquivo.

Os nomes são os nomes do v2 em toda plataforma; o desktop desta árvore é o do
Linux, e o do Windows responde as perguntas da máquina em que o script roda.

O FreeBSD é o outro host que o crate nomeia: ele não tem `/dev/uinput`, então é
o backend X11 e nada mais.

### O que "falha" significa, precisamente

Uma capacidade que o host não tem não responde `false` e não responde zero.
Responde `Err` com uma frase, e o runtime transforma isso no `error` do
relatório. Um script pode capturá-la com `try`, e um cliente a lê de `error`.

A única coisa que não é uma falha em nenhum host é uma pergunta cuja resposta é
genuinamente "não": uma janela que não está lá é `Absent` e `WinExist` responde
0, e um arquivo que não está lá é o texto vazio. A diferença entre "não" e "não
dá para saber" é o ponto todo do enum `WindowAnswer`, e é a razão de a
checagem de foco em uma sessão Wayland ser um pixel e não um título de janela.

## Conduzindo um desktop real

Um script deste runtime faz o que uma pessoa faria:

- ele digita teclas em qualquer coisa que tenha o foco;
- ele move o ponteiro real e clica em coisas reais;
- ele consegue iniciar programas, e eles continuam iniciados depois que o
  script termina;
- ele consegue escrever a área de transferência, e a área de transferência é
  compartilhada com tudo;
- ele consegue definir o volume da máquina;
- ele consegue fazer uma pergunta ao usuário e esperar a resposta.

Três hábitos tornam isso seguro.

**Leia o script antes de executá-lo.** Não há sandbox nem aviso de permissão:
`Send "rm -rf"` digitado em um terminal é uma pessoa digitando. Um script que
veio de outro lugar é um script para ler primeiro.

**Tenha a parada de emergência em mente.** A execução é parável de fora pelo
arquivo pid, e o arquivo pid está descrito em
[o runner e o relatório](../../runner-and-report.md#the-pid-file-and-the-emergency-stop).
A flag `--timeout` e o trilho de passos são os limites dentro do runtime, e
nenhum dos dois para um comando que já está lento.

**Verifique o foco, não o presuma.** Um script que digita na janela errada é
pior que um script que falha. As três leituras que funcionam qualquer que seja
o desktop são `MouseGetPos`, `PixelGetColor` e `PixelSearch`, e elas são lidas
do quadro que o compositor desenha. `WinActive` e `WinExist` são as perguntas
de nível de janela, e em um compositor que não publica o foco a resposta é um
motivo e não um palpite.

O primeiro uso do teclado e do ponteiro custa quatro segundos cada, porque o
compositor tem de adotar o dispositivo. Um script que clica uma vez e lê um
pixel é um script que leva nove segundos, e isso não é uma regressão: é o preço
de o dispositivo ser um dispositivo real.

---
