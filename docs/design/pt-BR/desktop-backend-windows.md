# O desktop de uma máquina Windows

| [English](../desktop-backend-windows.md) | [Español](../es/desktop-backend-windows.md) | [Português (Brasil)](desktop-backend-windows.md) | [Français](../fr/desktop-backend-windows.md) | [Italiano](../it/desktop-backend-windows.md) | [Polski](../pl/desktop-backend-windows.md) | [Türkçe](../tr/desktop-backend-windows.md) | [Deutsch](../de/desktop-backend-windows.md) | [Русский](../ru/desktop-backend-windows.md) | [日本語](../ja/desktop-backend-windows.md) | [中文（简体）](../zh/desktop-backend-windows.md) | [繁體中文](../zh-Hant/desktop-backend-windows.md) | [한국어](../ko/desktop-backend-windows.md) |

Language: Português (Brasil)


O desktop de uma máquina Windows vive dentro do crate `ahk-box`, na pasta
`crates/ahk-box/src/windows/`. O crate `ahk-box` é a caixa da árvore: os
backends que respondem uma máquina vivem nele, e o do Windows vive com o do
laboratório (`x11.rs`).

O desktop responde os dezessete traits do crate `ahk`: `Machine`,
`WindowsRead`, `WindowsChange`, `Keyboard`, `Pointer`, `Screen`, `Processes`,
`Files`, `Clipboard`, `Timers`, `Hotkeys`, `Native`, `Com`, `Sound`,
`Dialogs`, `Network` e `Pictures`. A soma deles é o trait `Desktop`, e o script
fala com a máquina por meio dele.

A medida do backend é o próprio código-fonte:

```
python scripts/what-windows-refuses.py
```

Ele lê os traits do crate `ahk` e o desktop da máquina Windows, e diz quantos
dos métodos são carregados e quais não são. A resposta da máquina da árvore:
**391 de 397**.

## O que cada capacidade responde

| Capacidade | O que ela responde |
| --- | --- |
| `Machine` | o nome do usuário, o nome do computador, o nome do shell, o caminho do programa, a versão do sistema, o idioma do usuário, as pastas da máquina, a pasta dos programas, a pasta do Windows, as unidades e os rótulos e os números de série delas, o registro, os tempos de inatividade, o número da thread, o ícone da bandeja |
| `Windows` | os títulos das janelas, as classes delas, os lugares delas, os tamanhos delas, o processo de uma, a janela do foco, a janela em um lugar, o habilitado de uma, o sempre no topo de uma, os controles de uma janela, as janelas do script |
| `Keyboard` | a digitação do texto, o pressionar de uma tecla, o estado de uma tecla, o estado das travas, a luz das travas, o layout do teclado |
| `Pointer` | o clique, os botões, o movimento, o lugar do ponteiro, a forma do cursor, o recorte do ponteiro |
| `Screen` | a captura da tela, a cor de um pixel, o tamanho da tela, a escala dela, os monitores e as áreas de trabalho deles, a janela que se move, a dica da máquina |
| `Processes` | a família dos processos, a execução de um programa, o início de um, a execução com o script escrevendo nele, o ambiente da máquina |
| `Files` | a leitura, a escrita, a cópia, a movimentação, a exclusão, as pastas, os atributos, os tempos, o `.ini`, a lista dos arquivos, o caminho, a lixeira, os atalhos |
| `Clipboard` | a leitura e a escrita do texto da máquina |
| `Timers` | os timers são os da árvore: o desktop não os assume |
| `Hotkeys` | o registro de uma combinação de teclas e as que dispararam |
| `Native` | a chamada de uma função de uma biblioteca da máquina |
| `Com` | as classes do registro da máquina, os objetos que ela cria, as interfaces deles, os valores deles e os métodos de um deles |
| `Sound` | o beep, a reprodução de um arquivo, os nomes dos dispositivos de som, o volume de um dispositivo e se ele está no mudo; os dispositivos são o COM da máquina |
| `Dialogs` | a caixa de entrada do script; os seletores de arquivos são o shell da máquina |
| `Network` | os endereços da máquina e o download de um arquivo |
| `Pictures` | o carregamento de uma imagem e a procura de uma imagem na tela |

## As medições

Uma regra sem a sua medição é uma opinião. Estas são as medições da máquina da
árvore, e as respostas do backend as carregam:

- **Os controles comuns da máquina não respondem.** A classe do tree view é a
  da máquina -- `SysTreeView32` -- e as mensagens dele não respondem: a falha
  da máquina é o número 6. O mesmo vale para o list view (`SysListView32`) e
  para a aba (`SysTabControl32`). Os controles que a biblioteca do sistema tem
  -- o botão, o edit, a list box e a combo box -- respondem, e o tree view do
  script é construído com eles.

- **A máquina cria as classes do COM.** A classe do seletor de arquivos está
  no registro da máquina --
  `HKEY_CLASSES_ROOT\CLSID\{DC1C5A9C-E88A-4DDE-A5A1-60F82A20AEF7}` -- e a
  máquina a cria, e o seletor do salvar também
  (`{C0B4E2F3-BA21-4773-8DBA-335EC946EB8B}`). A árvore recusava ambos com o
  número `0x80040154` (REGDB_E_CLASSNOTREG) por muito tempo, e a recusa era da
  árvore: o décimo byte do número da classe era `0x1A` onde a máquina tem
  `0xA1`. Os bytes foram medidos na tabela das classes do próprio
  `comdlg32.dll`, onde a classe do seletor de arquivos é a primeira das quatro.

- **O apartment do COM pertence à thread.** A árvore recusava com o número
  `0x800401F0` (CO_E_NOTINITIALIZED) porque tomava o apartment uma vez para o
  programa inteiro, em uma thread que não era a que criou o objeto. O apartment
  é tomado pela thread que o pede, e a recusa de `0x800401F0` sumiu (medido na
  máquina da árvore).

- **A arquitetura do programa não é a causa de uma recusa do COM.** O programa
  de trinta e dois bits e o programa de sessenta e quatro bits recusam as
  mesmas classes com os mesmos números, e a máquina as recusa da mesma forma em
  um programa em C, em um programa em Rust e em um programa em C#: o que
  decide é o número da classe e não a arquitetura (medido na máquina da
  árvore).

- **A máquina cria a classe do shell da máquina.** A classe `CLSID_Shell`
  (`{13709620-C279-11CE-A49E-4445-5354-0000}`, o *Shell Automation Service*)
  está no registro da máquina e um programa comum a cria. A árvore carregava
  dois bytes desse número errados -- o quinto e o sexto dos últimos quatro eram
  `0x35, 0x40` onde a máquina tem `0x53, 0x54` -- e a máquina a recusava com o
  número `0x80040154`. Os bytes da árvore eram lidos pelo *nome* da chave do
  registro (`{13709620-C279-11CE-A49E-444553540000}`), e um nome é um texto: a
  transcrição dele é uma coisa da árvore, e a máquina guarda a verdade na
  tabela dela.

- **A tabela das classes do shell é onde a verdade está.** O `shell32.dll` da
  máquina tem uma tabela das classes que ele serve, e a classe do shell é a
  trigésima quarta delas. A descompilação do `DllGetClassObject` da máquina
  (com o kuna) diz como essa tabela é lida: cada entrada tem o ponteiro do seu
  número em `+0x10`, e a comparação é byte a byte. A entrada trigésima quarta
  tem `20 96 70 13 79 C2 CE 11 A4 9E 44 45 53 54 00 00` -- e essa é a resposta
  da máquina quando o programa passa o número da tabela em vez do seu próprio.

- **Os atalhos da máquina são feitos pelo shell da máquina.** A classe do link
  é servida pelo `shell32.dll` da máquina a um programa comum, e o arquivo que
  o shell cria é lido de volta pela máquina com os campos que lhe foram dados
  (medido na máquina da árvore).

- **Os dispositivos de som são o COM da máquina, e a máquina tem seis deles
  que reproduzem e seis que gravam** (medido na máquina da árvore). A classe
  deles é a *MMDeviceEnumerator class* --
  `HKEY_CLASSES_ROOT\CLSID\{BCDE0395-E52F-467C-8E3D-C4579291692E}` -- e a
  máquina a cria. O nome de um dispositivo é a propriedade
  `PKEY_Device_FriendlyName` dele ("Speakers", "Microphone",
  "Realtek Digital Output"), e o volume e o mudo dele são o master do
  `IAudioEndpointVolume`.

- **A contagem dos dispositivos vem de um lugar que o chamador fornece.**
  `IMMDeviceCollection::GetCount` responde com um número da máquina e escreve a
  contagem no lugar do chamador; a árvore o chamava como um método que responde
  com a contagem em si, e a máquina escrevia a contagem em um lugar nenhum --
  a árvore lia um número de nada e chamava a cadeia de quebrada (medido na
  máquina da árvore).

- **A forma do dispositivo é a da v2.0.33.** O dispositivo de nome vazio é o
  dispositivo do sistema, um número é o lugar do dispositivo na lista de todo
  dispositivo da máquina, e um nome é o primeiro dispositivo cujo nome começa
  com ele -- a comparação do v2 é de prefixo e não se importa com a caixa. A
  forma é lida no código-fonte da v2.0.33 (`source/lib/sound.cpp` da árvore de
  referência), e a árvore a segue.

- **Abrir o volume de muitos dispositivos de uma vez faz o som da máquina
  engasgar.** O volume de um dispositivo é trabalho do serviço de som, e doze
  deles juntos engasgam (medido na máquina da árvore).
  O dispositivo é preguiçoso: o nome é lido quando pedido, o volume aberto
  quando pedido.

- **A varredura das classes do registro custa 130 ms, e a árvore a fazia uma
  vez por classe.** A árvore das classes tem 8016 chaves. Os testes a pediam
  muitas vezes de uma vez, em várias threads, e a máquina engasgava. A
  varredura é feita uma vez agora, atrás de um lock: a primeira consulta custa
  214 ms e as demais custam nanossegundos (medido na máquina da árvore).

- **A máquina cria os objetos do COM, e as classes são as do registro dela.**
  Uma classe é um `ProgID` ou o texto de um `CLSID`, uma interface é o texto de
  um `IID` -- o `IDispatch` quando o script não diz. Os números são lidos da
  máquina e nunca escritos à mão (medido na máquina da árvore).

- **A palavra da falha é a do `FormatMessage`.** O v2 escreve o número e a
  palavra da máquina, e a árvore escreve o mesmo: `0x80070057` é "The parameter
  is incorrect." e `0x80040154` é "Class not registered" (medido na máquina da
  árvore).

- **Um método do objeto é chamado pelo lugar dele na tabela.** O método com só
  o objeto é o `AddRef` -- o segundo da tabela -- e ele responde com a contagem
  das referências (medido na máquina da árvore).

- **A interface de um dispositivo de som é um ponteiro, e zero quando a
  máquina não tem nenhuma.** `SoundGetInterface` pede o `QueryInterface` do
  dispositivo e, quando a máquina recusa, o `Activate` dele; a resposta é o
  ponteiro, e zero para uma interface que não está lá (medido na máquina da
  árvore).

- **A classe e a interface de um objeto vêm da máquina.** `ComObjType` pede a
  informação de tipo do `IDispatch` para o `Name` e o `IID`, e a informação da
  classe -- que a biblioteca de tipos da máquina dá -- para o `Class` e o
  `CLSID` (medido na máquina da árvore). O objeto do
  `Scripting.FileSystemObject`
  carrega a interface `{2A0B9D10-4B87-11D3-A97A-00104B365C9F}` e a
  classe `{0D43FE01-F093-11CF-8940-00A0C9054228}`, ambos os números do
  registro desta máquina.

- **Um membro de um objeto é o `IDispatch` da máquina.** O nome vai para
  `GetIDsOfNames` e o número para `Invoke`; os argumentos vêm invertidos -- o
  último primeiro -- e uma escrita nomeia o valor dela com o
  `DISPID_PROPERTYPUT` de menos três. A resposta é o `VARIANT` que a máquina
  deixou, e a máquina é dona da memória dele (medido na máquina da árvore:
  `o.readyState` dá quatro, `o.async := true` devolve um,
  `o.loadXML` dá um). O `DISPPARAMS` nulo faz o
  `MSXML2.DOMDocument` cair: mesmo sem argumentos a máquina quer um de verdade.

- **Os eventos de um objeto levam o script à chamada da máquina.**
  `ComObjConnect` percorre a classe do objeto na biblioteca de tipos da
  máquina, pega a implementação cujas flags são a default e a source -- um e
  dois, três --, encontra o ponto de conexão do número daquela interface e dá o
  `sink` ao `Advise` dele. O `sink` é um `IDispatch` feito no heap; o `Invoke`
  dele pega o nome do membro da informação de tipo da interface dos eventos e
  põe o evento na fila que o desktop lê entre os comandos do script e dentro do
  `Sleep`. Medido de ponta a ponta na máquina da árvore: o objeto do
  `MSXML2.DOMDocument` dispara `onreadystatechange` no `sink` e a função
  `Eonreadystatechange` do script roda -- o prefixo da conexão e o nome do
  membro -- com o objeto de origem do evento como parâmetro. A máquina quer
  que o `sink` responda a interface dos eventos, a contagem dos tipos deles e a
  informação do tipo deles: com essas recusadas, o objeto não chama nada. A
  árvore tinha a leitura de um método da tabela um dereference curta -- tomava
  o campo do objeto como o endereço do método -- e o evento da máquina se
  perdia em silêncio.

- **Os números das interfaces da conexão são os desta máquina, não os dos
  headers.** O registro da máquina nomeia `{B196B283-...}` `IProvideClassInfo`,
  `{B196B284-...}` `IConnectionPointContainer` e `{B196B286-...}`
  `IConnectionPoint`, e os objetos da máquina respondem o `QueryInterface` para
  esses números (medido na máquina da árvore). A árvore os lê da máquina;
  os números que ela tinha escrito à mão de memória eram de outra família, e a
  máquina os recusou todos.
- **A versão do sistema** é `10.0.26300`, e o nome do computador é
  `RAPHAEL`: o runner responde a máquina de verdade.

- **A velocidade e o atraso do ponteiro são configurações do script.**
  `SetDefaultMouseSpeed` e `SetMouseDelay` carregam `g->DefaultMouseSpeed`
  e `g->MouseDelay` do código-fonte da v2.0.33, e a árvore mantém o mesmo: a
  máquina da árvore envia com `SendInput`, e o código-fonte diz que o
  `SendInput` ignora as duas configurações -- "Mouse speed
  (aSpeed) is ignored for SendInput/Play mode: the mouse always moves
  instantaneously" e `DoMouseDelay()` "Inserts delay for all modes
  except SendInput, for which it does nothing"
  (`source/keyboard_mouse.cpp`). Medido na máquina da árvore,
  `SetDefaultMouseSpeed(5)` responde `2` e
  `SetMouseDelay(20)` responde `10` -- os padrões do v2 -- e um
  `MouseMove` de velocidade 3 se move de imediato.

- **O rótulo de uma unidade é escrito pela máquina.** `DriveSetLabel`
  é o `SetVolumeLabelW` da raiz da unidade, e o rótulo vazio é o ponteiro nulo
  do texto -- a forma como a máquina tira um rótulo. Medido na máquina da
  árvore: uma unidade que não está lá responde com a palavra dela, "(3) The
  system cannot find the path specified."

## As recusas que carregam um motivo

As regras da árvore: uma recusa carrega um motivo, nunca `false`.

As recusas que restam são cinco, e cada uma diz o que falta:

- `control_get_items` e `control_get_choice` de `WindowsRead`, e
  `control_choose_index` de `WindowsChange` -- um controle em forma de lista de
  uma janela de outro programa responde o vazio em vez dos itens dele;
- `menu_add_rtl` e `menu_show_wait` de `WindowsChange` -- essas duas operações
  de um menu da direita para a esquerda ainda não estão escritas.

O joystick é carregado: o estado dele vem de `winmm.dll` (`joyGetPosEx`), e o
controle que o `winmm` não conhece -- o erro 165 dos modernos -- é lido por
`XInputGetState` (`xinput1_4.dll`, `xinput1_3.dll`, `xinput9_1_0.dll`). O que
não é nenhum dos dois responde o texto vazio.

A tooltip da máquina, o correio e as unidades são carregados: `tooltip_show`
faz uma janela própria, `send_mail` fala SMTP por `TcpStream`, e
`drive_eject`/`lock`/`unlock`/`retract` passam pelo `DeviceIoControl`.

## O piso

- A máquina da árvore é o Windows 11 (a versão `10.0.26300`).
- O gate da CI compila todo o workspace para o Windows de
  trinta e dois bits (`i686-pc-windows-msvc`), e o gate da caixa
  Linux roda os testes, o clippy e o formato da árvore.
- O runner e os testes do desktop carregam o manifesto dos
  controles comuns da versão seis: o tree view dos antigos
  fala só a linguagem antiga, e os textos de um script são largos. O
  manifesto está em `ahk.manifest`, e os scripts de build do runner e
  do desktop o entregam ao linker da Microsoft.
