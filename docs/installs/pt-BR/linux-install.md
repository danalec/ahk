# Instalando o ahk no Linux

| [English](../linux-install.md) | [Español](../es/linux-install.md) | [Português (Brasil)](linux-install.md) | [Français](../fr/linux-install.md) | [Italiano](../it/linux-install.md) | [Polski](../pl/linux-install.md) | [Türkçe](../tr/linux-install.md) | [Deutsch](../de/linux-install.md) | [Русский](../ru/linux-install.md) | [日本語](../ja/linux-install.md) | [中文（简体）](../zh/linux-install.md) | [繁體中文](../zh-Hant/linux-install.md) | [한국어](../ko/linux-install.md) |

Language: Português (Brasil)


> **Páginas relacionadas:** [Guia da plataforma Linux](../../platforms/linux.md) · [Portal das plataformas](../../platforms.md) · [Backend de desktop](../../design/pt-BR/desktop-backend.md) · Outros sistemas: [Windows](windows-install.md) · [macOS](macos-install.md) · [FreeBSD](freebsd-install.md)

Guia de instalação passo a passo do comando `ahk` no Linux, organizado por
família de distribuição. Nada aqui exige mais que um terminal.

Todo comando desta página foi executado em um sistema limpo de cada
distribuição que ela nomeia, contra os pacotes da versão 0.9.16. A lista está
no fim: [onde foi medido](#onde-foi-medido).

- [O que você recebe](#o-que-você-recebe)
- [Passo 0: descubra o que você está executando](#passo-0-descubra-o-que-você-está-executando)
- [Debian e Ubuntu: o pacote DEB](#debian-e-ubuntu-o-pacote-deb)
- [Linux Mint, passo a passo: o pacote DEB](#linux-mint-passo-a-passo-o-pacote-deb)
- [Fedora, Red Hat, Rocky Linux, AlmaLinux, CentOS Stream: o pacote RPM](#fedora-red-hat-rocky-linux-almalinux-centos-stream-o-pacote-rpm)
- [openSUSE Leap e Tumbleweed: o pacote RPM](#opensuse-leap-e-tumbleweed-o-pacote-rpm)
- [Arch Linux, Manjaro e EndeavourOS: o AUR](#arch-linux-manjaro-e-endeavouros-o-aur)
- [Qualquer outra distribuição: o arquivo portátil](#qualquer-outra-distribuição-o-arquivo-portátil)
- [Verificar se funciona](#verificar-se-funciona)
- [Atualizar e remover](#atualizar-e-remover)
- [Quando algo dá errado](#quando-algo-dá-errado)
- [Onde foi medido](#onde-foi-medido)

---

## O que você recebe

`ahk` é um comando. Ele executa um script de AutoHotkey, a linguagem do
programa de mesmo nome para Windows, no Linux: um script pode digitar, clicar,
ler a tela, vigiar o teclado à espera de um hotkey e abrir as próprias janelas.
[language-guide.md](../../language-guide.md) é a linguagem, e
[runner-and-report.md](../../runner-and-report.md) é o comando.

O pacote da sua distribuição põe quatro coisas no disco:

| O quê | Onde, com o .deb | Onde, com o .rpm |
|---|---|---|
| o comando `ahk` | `/usr/bin/ahk`, um link para o binário | o mesmo |
| o binário, e os dois programas que desenham as janelas e a bandeja de um script | `/usr/lib/ahk/ahk` e `/usr/lib/ahk/helper/` | `/usr/libexec/ahk/ahk` e `/usr/libexec/ahk/helper/` |
| a entrada do menu de aplicações, e o ícone | `/usr/share/applications/ahk.desktop` e `/usr/share/icons/hicolor/` | o mesmo |
| o README e a licença | `/usr/share/doc/ahk/` | `/usr/share/doc/ahk/` e `/usr/share/licenses/ahk/` |

O pacote também pede ao gerenciador de pacotes para instalar as bibliotecas de
que um script precisa quando toca o desktop -- Python e GTK, que desenham as
janelas, e as bibliotecas do X11, para o teclado e o ponteiro --, de modo que
um script que abre uma janela funcione logo após a instalação.

## Passo 0: descubra o que você está executando

Abra um terminal e digite estas duas linhas:

```sh
cat /etc/os-release      # the name of your distribution, and its version
uname -m                 # the kind of processor: x86_64, or aarch64
```

Duas respostas decidem qual arquivo baixar. A primeira é o nome da
distribuição (`PRETTY_NAME`, na resposta da primeira linha). A segunda é o
processador: uma máquina que responde `x86_64` leva os arquivos com `x86_64`
no nome, e uma que responde `aarch64` -- os processadores ARM, nas placas
pequenas e em alguns laptops -- leva os arquivos com `aarch64`.

Depois abra a página das versões:

https://github.com/danalec/ahk/releases/latest

e expanda **Assets**. Este é o arquivo que a sua distribuição quer:

| Sua distribuição | `x86_64` | `aarch64` (ARM64) |
|---|---|---|
| Debian, Ubuntu, Linux Mint | `ahk-v0.9.16-x86_64-linux-gnu.deb` | `ahk-v0.9.16-aarch64-linux-gnu.deb` |
| Fedora, Red Hat, Rocky Linux, AlmaLinux, CentOS Stream, openSUSE | `ahk-v0.9.16-x86_64-linux-gnu.rpm` | `ahk-v0.9.16-aarch64-linux-gnu.rpm` |
| Arch Linux, Manjaro, EndeavourOS | nenhum: veja [a seção do Arch](#arch-linux-manjaro-e-endeavouros-o-aur) | nenhum: veja [a seção do Arch](#arch-linux-manjaro-e-endeavouros-o-aur) |
| qualquer outra distribuição | `ahk-v0.9.16-x86_64-linux-gnu.tar.gz` | `ahk-v0.9.16-aarch64-linux-gnu.tar.gz` |

Ao lado de cada arquivo há um segundo cujo nome termina em `.sha256`: o
checksum do primeiro, que é como você verifica se um download está íntegro.

`0.9.16` é a versão em relação à qual esta página foi escrita. Em uma versão
mais nova os nomes carregam o número mais novo, e os comandos abaixo são os
mesmos com ele.

## Debian e Ubuntu: o pacote DEB

Este é o pacote de todo Debian e todo Ubuntu que ainda é suportado. O Linux
Mint tem uma seção própria logo depois desta.

1. **Baixe o pacote e o checksum dele**, da página da versão, ou do terminal:

   ```sh
   wget https://github.com/danalec/ahk/releases/download/v0.9.16/ahk-v0.9.16-x86_64-linux-gnu.deb
   wget https://github.com/danalec/ahk/releases/download/v0.9.16/ahk-v0.9.16-x86_64-linux-gnu.deb.sha256
   ```

   `wget: command not found` significa que a máquina não tem `wget`:
   `sudo apt install wget` o traz. `curl -LO`, seguido do mesmo endereço, faz
   o mesmo em uma máquina que tem `curl`.

2. **Verifique o download.** Na pasta dos dois arquivos:

   ```sh
   sha256sum -c ahk-v0.9.16-x86_64-linux-gnu.deb.sha256
   ```

   A resposta deve ser `ahk-v0.9.16-x86_64-linux-gnu.deb: OK`. Qualquer outra
   coisa significa que o arquivo não é o que foi publicado: baixe-o de novo.

3. **Instale-o:**

   ```sh
   sudo apt install ./ahk-v0.9.16-x86_64-linux-gnu.deb
   ```

   `sudo` pede a sua senha. O `./` na frente do nome é o que diz ao apt que o
   arquivo está no seu disco e não em um repositório; sem ele, o apt diz que
   não consegue encontrar o pacote. O apt então mostra o que está prestes a
   instalar -- o pacote e as bibliotecas que ele recomenda -- e pergunta se
   deve continuar: pressione Enter.

4. **Verifique**, como em [verificar se funciona](#verificar-se-funciona).

## Linux Mint, passo a passo: o pacote DEB

Um Linux Mint é um Ubuntu por baixo -- o Linux Mint 22 é feito do Ubuntu
24.04, e o Linux Mint 21 do Ubuntu 22.04 --, e o Linux Mint Debian Edition é
um Debian: todos eles levam o mesmo `.deb`. O pacote é o da seção acima; o que
muda é o caminho, porque em um Mint metade dele é clicar.

O Linux Mint é publicado para o processador `x86_64`, então em um Mint o
arquivo é o que tem `x86_64` no nome.

1. **Baixe no navegador.** Abra o Firefox (o primeiro ícone do painel, na
   parte de baixo da tela) e vá para:

   https://github.com/danalec/ahk/releases/latest

   Expanda **Assets** e clique nestes dois nomes, um após o outro:

   ```
   ahk-v0.9.16-x86_64-linux-gnu.deb
   ahk-v0.9.16-x86_64-linux-gnu.deb.sha256
   ```

   Cada clique salva um arquivo. Os dois vão para a sua pasta de downloads,
   que é `/home/<seu nome>/Downloads`, a menos que você a tenha mudado no
   navegador.

2. **Abra um terminal.** Pressione `Ctrl+Alt+T`, ou abra o menu, vá em
   **Acessórios** e clique em **Terminal**.

3. **Vá para a pasta dos downloads**:

   ```sh
   cd ~/Downloads
   ```

   `~` é a sua pasta de usuário, `/home/<seu nome>`, então isto é o mesmo que
   `cd /home/<seu nome>/Downloads`.

4. **Verifique se os dois arquivos estão lá e se o download está íntegro**:

   ```sh
   ls ahk-*
   sha256sum -c ahk-v0.9.16-x86_64-linux-gnu.deb.sha256
   ```

   A primeira linha lista os dois arquivos. A segunda deve responder
   `ahk-v0.9.16-x86_64-linux-gnu.deb: OK`; qualquer outra coisa significa que
   o download não terminou, e clicar no arquivo de novo na página resolve.

5. **Instale o pacote**:

   ```sh
   sudo apt install ./ahk-v0.9.16-x86_64-linux-gnu.deb
   ```

   A senha que o `sudo` pede é a com que você faz login, e nada aparece na
   tela enquanto você a digita: isso é normal, digite-a e pressione Enter. O
   apt então lista o que está prestes a instalar -- o pacote e as bibliotecas
   que ele recomenda -- e termina com `Do you want to continue? [Y/n]`:
   pressione Enter.

6. **Experimente, no mesmo terminal**:

   ```sh
   ahk --surface | tail -n 1
   echo 'MsgBox "hello"' | ahk
   ```

   O primeiro imprime uma linha que conta os nomes que o runner carrega. O
   segundo executa um script de uma linha e imprime um relatório em JSON no
   qual `"output":["hello"]` é o texto do `MsgBox`.

7. **Execute um script seu.** Abra o seu editor de texto, escreva esta linha e
   salve-a como `hello.ahk` na sua pasta de documentos
   (`/home/<seu nome>/Documents`):

   ```
   MsgBox "hello from a file"
   ```

   Depois execute-o:

   ```sh
   ahk ~/Documents/hello.ahk
   ```

   O relatório na tela diz `"output":["hello from a file"]`.

8. **O menu.** O menu de aplicações agora tem uma entrada `ahk` (procure
   `ahk` no menu). Ela abre um terminal no qual o comando espera por um script
   digitado nele, o que não é o que você quer: feche-o e execute os seus
   scripts pelo terminal como no passo acima.

Para atualizar, faça os passos 1 e 5 de novo com o arquivo da versão mais
nova. Para remover: `sudo apt remove ahk`.

## Fedora, Red Hat, Rocky Linux, AlmaLinux, CentOS Stream: o pacote RPM

Este é o pacote do Fedora, do Red Hat Enterprise Linux 9 e 10, do Rocky Linux
e do AlmaLinux, e do CentOS Stream.

1. **Baixe o pacote e o checksum dele**:

   ```sh
   wget https://github.com/danalec/ahk/releases/download/v0.9.16/ahk-v0.9.16-x86_64-linux-gnu.rpm
   wget https://github.com/danalec/ahk/releases/download/v0.9.16/ahk-v0.9.16-x86_64-linux-gnu.rpm.sha256
   ```

2. **Verifique o download**:

   ```sh
   sha256sum -c ahk-v0.9.16-x86_64-linux-gnu.rpm.sha256
   ```

   A resposta deve ser `ahk-v0.9.16-x86_64-linux-gnu.rpm: OK`.

3. **Instale-o**:

   ```sh
   sudo dnf install ./ahk-v0.9.16-x86_64-linux-gnu.rpm
   ```

   `sudo` pede a sua senha, e o `dnf` pergunta se deve continuar: pressione
   `y` e depois Enter.

4. **Verifique**, como em [verificar se funciona](#verificar-se-funciona).

O pacote não é assinado com a chave de um repositório. O `dnf` instala um
pacote que você entrega pelo caminho sem perguntar sobre isso; o checksum é o
que diz que o arquivo é o que foi publicado.

## openSUSE Leap e Tumbleweed: o pacote RPM

O openSUSE instala o mesmo `.rpm` com o `zypper`. Duas opções do terceiro
passo dizem coisas por você: `--allow-unsigned-rpm`, porque o `zypper` recusa
um pacote que não é assinado a menos que você diga o contrário, e
`--recommends`, porque o `zypper` pode estar configurado para pular o que um
pacote recomenda, e o que este recomenda é o que desenha as janelas de um
script.

1. **Baixe o pacote e o checksum dele**:

   ```sh
   wget https://github.com/danalec/ahk/releases/download/v0.9.16/ahk-v0.9.16-x86_64-linux-gnu.rpm
   wget https://github.com/danalec/ahk/releases/download/v0.9.16/ahk-v0.9.16-x86_64-linux-gnu.rpm.sha256
   ```

2. **Verifique o download**:

   ```sh
   sha256sum -c ahk-v0.9.16-x86_64-linux-gnu.rpm.sha256
   ```

   A resposta deve ser `ahk-v0.9.16-x86_64-linux-gnu.rpm: OK`.

3. **Instale-o**:

   ```sh
   sudo zypper install --recommends --allow-unsigned-rpm ./ahk-v0.9.16-x86_64-linux-gnu.rpm
   ```

   `sudo` pede a sua senha, e o `zypper` mostra um resumo -- o pacote e, entre
   o resto, Python com GTK, que desenha as janelas de um script -- e pergunta
   se deve continuar: pressione `y` e depois Enter.

4. **Verifique**, como em [verificar se funciona](#verificar-se-funciona).

O pacote não é assinado com a chave de um repositório, e a opção diz que você
sabe disso: o checksum é o que diz que o arquivo é o que foi publicado.
`--recommends` não muda nada em um desktop, onde as recomendações são seguidas
de qualquer forma; são as imagens dos contêineres do openSUSE que as desligam,
e esta página foi medida em uma delas.

## Arch Linux, Manjaro e EndeavourOS: o AUR

Não há nada para baixar à mão: o pacote está no Arch User Repository com o
nome `ahk`, e ele busca o arquivo da versão e o instala.

O caminho sem um helper para o AUR:

```sh
sudo pacman -S --needed git base-devel
git clone https://aur.archlinux.org/ahk.git
cd ahk
makepkg -si
```

`makepkg -si` compila o pacote e o instala; ele pede a sua senha e se deve
continuar.

Se você já usa um helper para o AUR, o comando dele instala o mesmo pacote
(`yay -S ahk`, para o `yay`; o comando de outro helper é o dele).

O pacote do AUR instala o comando em `/usr/bin/ahk`, com os dois programas que
desenham as janelas e a bandeja ao lado do binário, e recomenda Python com GTK
para eles: um `Gui` de um script precisa dos dois, e
`sudo pacman -S --needed python-gobject gtk3` os traz.

O pacote do AUR pode estar uma versão atrás desta página. A versão dele está
na página do pacote:
https://aur.archlinux.org/packages/ahk

## Qualquer outra distribuição: o arquivo portátil

O arquivo carrega o binário, a pasta `helper/` dele, o README e a licença. Ele
não precisa de nada instalado, e nada o instala: você o descompacta na sua
própria pasta e liga o comando no seu path. Os usuários do Nix, e do Homebrew
no Linux, têm um caminho próprio: o README o diz.

1. **Baixe o arquivo e o checksum dele**:

   ```sh
   wget https://github.com/danalec/ahk/releases/download/v0.9.16/ahk-v0.9.16-x86_64-linux-gnu.tar.gz
   wget https://github.com/danalec/ahk/releases/download/v0.9.16/ahk-v0.9.16-x86_64-linux-gnu.tar.gz.sha256
   ```

2. **Verifique o download**:

   ```sh
   sha256sum -c ahk-v0.9.16-x86_64-linux-gnu.tar.gz.sha256
   ```

3. **Descompacte-o e ligue o comando**:

   ```sh
   mkdir -p ~/.local/opt/ahk ~/.local/bin
   tar -xzf ahk-v0.9.16-x86_64-linux-gnu.tar.gz -C ~/.local/opt/ahk --strip-components=1
   ln -s ../opt/ahk/ahk ~/.local/bin/ahk
   ```

   Os dois programas que desenham as janelas e a bandeja de um script estão em
   `~/.local/opt/ahk/helper/`, ao lado do binário, e o runner os procura ali:
   mantenha a pasta inteira e ligue ao binário em vez de movê-lo.

4. **Garanta que o comando está no seu path.** A maioria das distribuições
   coloca `~/.local/bin` no path na próxima vez que você fizer login. Para
   usá-lo no terminal que você tem aberto:

   ```sh
   export PATH="$HOME/.local/bin:$PATH"
   ```

5. **Verifique**, como em [verificar se funciona](#verificar-se-funciona).

## Verificar se funciona

Em um terminal:

```sh
ahk --surface | tail -n 1
```

Isto imprime uma linha que conta os nomes da linguagem que o runner carrega, e
é a prova de que o binário roda na sua máquina.

Depois execute um script de uma linha:

```sh
echo 'MsgBox "hello"' | ahk
```

O texto entre aspas entra como o script, e o runner responde com um relatório
em JSON na tela. No relatório, `"output":["hello"]` é o texto que o script
escreveu com `MsgBox`: o comando executou um script de AutoHotkey, e o
relatório é como ele diz o que aconteceu.
[runner-and-report.md](../../runner-and-report.md) diz como ler o resto dele.

Para saber qual versão está instalada:

```sh
dpkg -l ahk          # Debian, Ubuntu, Linux Mint
rpm -q ahk           # Fedora, RHEL, Rocky, Alma, openSUSE
```

## Atualizar e remover

Para atualizar, baixe o pacote da versão mais nova e instale-o da mesma forma:
o gerenciador de pacotes substitui a versão que está lá.

Para remover:

```sh
sudo apt remove ahk          # Debian, Ubuntu, Linux Mint
sudo dnf remove ahk          # Fedora, RHEL, Rocky, Alma
sudo zypper remove ahk       # openSUSE
sudo pacman -R ahk           # Arch, Manjaro, EndeavourOS
```

Com o arquivo portátil, remover é apagar a pasta
(`rm -r ~/.local/opt/ahk`) e o link (`rm ~/.local/bin/ahk`).

## Quando algo dá errado

**`E: Unable to locate package ./ahk-v0.9.16-...`**, ou o apt não encontra o
pacote. Falta o `./` na frente do nome do arquivo, ou o terminal não está na
pasta do download (`cd ~/Downloads`, se o arquivo veio do navegador).

**`package architecture (amd64) does not match system (arm64)`**, ou o mesmo
ao contrário. O arquivo é para outro tipo de processador: olhe o que
`uname -m` responde e pegue o arquivo que tem essa palavra no nome.

**`nothing provides glibc >= 2.31 needed by ahk`**, ou o `dpkg` diz que o
pacote depende de `libc6 (>= 2.31)` e que ele não vai ser instalado. O sistema
é mais antigo que o binário: toda versão que ainda é suportada carrega a glibc
de que precisa, e uma mais antiga não. Em um sistema assim, os caminhos são o
Nix e a compilação a partir do código-fonte, como o README diz.

**`ahk: command not found`** depois do arquivo portátil. `~/.local/bin` não
está no path deste terminal: a linha
`export PATH="$HOME/.local/bin:$PATH"` o coloca lá, e um novo login faz isso
na maioria das distribuições.

**Um script que abre uma janela para com `the window helper stopped
answering`.** O runner encontrou o programa que desenha a janela, e o programa
não conseguiu continuar: ou não há sessão gráfica (um terminal por `ssh`, ou
uma máquina sem desktop), ou as bibliotecas de que o programa é feito não
estão instaladas. O segundo caso é resolvido com os pacotes de Python e GTK:

```sh
sudo apt install python3-gi gir1.2-gtk-3.0      # Debian, Ubuntu, Linux Mint
sudo dnf install python3-gobject gtk3           # Fedora, RHEL, Rocky, Alma
sudo zypper install --recommends --allow-unsigned-rpm ./ahk-v0.9.16-x86_64-linux-gnu.rpm   # openSUSE
```

No openSUSE o comando é a instalação de novo: com `--recommends` ele traz os
pacotes de Python com GTK, cujos nomes mudam com a versão do Python da versão
do sistema (`python313-gobject` no Leap 16.1 e no Tumbleweed quando isto foi
medido), e os arquivos do GTK que o Python procura (`typelib-1_0-Gtk-3_0`).

**Um script para com `a window is a Windows window, and this desktop does not
make one`.** O binário está sozinho: a pasta `helper/` que vai ao lado dele
não está lá, o que acontece quando o binário foi copiado para fora do arquivo
sozinho. Instale o pacote, ou coloque a pasta `helper/` de volta ao lado do
binário.

## Onde foi medido

Cada pacote foi instalado em um contêiner limpo de cada sistema abaixo, o
binário rodou nele, os dois helpers foram encontrados ao lado do binário, e o
gerenciador de pacotes instalou o que o pacote recomenda (Python com GTK,
verificado no Debian 13, no Fedora 43, no Rocky Linux 10 e no openSUSE). Em
todos eles a resposta de `ahk --surface` foi a linha que conta 843 nomes.

| O sistema | A glibc dele | O pacote |
|---|---|---|
| Debian 12 (bookworm) e 13 (trixie) | 2.36, 2.41 | o .deb |
| Ubuntu 22.04, 24.04, 25.10 e 26.04 | 2.35, 2.39, 2.42, 2.43 | o .deb |
| Linux Mint 22.3 (a imagem do Mint, um Ubuntu 24.04 por baixo) | 2.39 | o .deb |
| Fedora 43 | 2.42 | o .rpm |
| Rocky Linux 9 e 10, AlmaLinux 10 | 2.34, 2.39, 2.39 | o .rpm |
| openSUSE Leap 16.1 e Tumbleweed | 2.40, 2.44 | o .rpm |
| Arch Linux (um contêiner da imagem atual) | 2.44 | o pacote do AUR, `ahk` |

No Debian 13, no Fedora 43 e no Linux Mint 22.3 todo comando desta página foi
digitado como está aqui: o download, a verificação do checksum, a instalação,
`dpkg -l ahk` ou `rpm -q ahk`, um script digitado no comando e um script
executado de um arquivo, e a remoção. Os passos foram feitos de um terminal
sem desktop, então `ahk --surface` respondeu, um script de uma linha
respondeu, e o programa que desenha uma janela iniciou -- e parou, como faz
onde não há sessão gráfica
([quando algo dá errado](#quando-algo-dá-errado)). Uma janela em si não foi
desenhada em nenhum desses sistemas, e os cliques da seção do Mint são os do
desktop dele, que um contêiner não tem.

O caminho do Arch foi medido em um contêiner limpo do Arch, contra o pacote
publicado no AUR: `git clone` da página do pacote, `makepkg -si`, e a
instalação respondeu `ahk 0.9.16-1`, os dois helpers foram encontrados ao lado
do binário em `/usr/lib/ahk`, e o binário rodou. Os comandos são os da
[wiki do AUR](https://wiki.archlinux.org/title/Arch_User_Repository). O helper
do AUR (`yay -S ahk`) não foi executado aqui, e os pacotes opcionais que o
pacote nomeia (`python-gobject`, `gtk3`) foram provados no mesmo Arch: com
eles, o programa que desenha uma janela inicia.
