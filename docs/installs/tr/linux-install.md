# Linux'ta ahk kurulumu

| [English](../linux-install.md) | [Español](../es/linux-install.md) | [Português (Brasil)](../pt-BR/linux-install.md) | [Français](../fr/linux-install.md) | [Italiano](../it/linux-install.md) | [Polski](../pl/linux-install.md) | [Türkçe](linux-install.md) | [Deutsch](../de/linux-install.md) | [Русский](../ru/linux-install.md) | [日本語](../ja/linux-install.md) | [中文（简体）](../zh/linux-install.md) | [繁體中文](../zh-Hant/linux-install.md) | [한국어](../ko/linux-install.md) |

Language: Türkçe


> **İlgili sayfalar:** [Linux platform kılavuzu](../../platforms/linux.md) · [Platformlar portalı](../../platforms.md) · [Masaüstü arka ucu](../../design/tr/desktop-backend.md) · Diğer işletim sistemleri: [Windows](windows-install.md) · [macOS](macos-install.md) · [FreeBSD](freebsd-install.md)

`ahk` komutu için, dağıtım ailelerine göre düzenlenmiş adım adım Linux
kurulum kılavuzu. Buradaki hiçbir şey bir terminalden fazlasını gerektirmez.

Bu sayfanın her komutu, adını andığı her dağıtımın temiz bir sisteminde,
0.9.10 sürümünün paketlerine karşı çalıştırıldı. Liste sonda:
[nerede ölçüldü](#nerede-ölçüldü).

- [Ne elde edersiniz](#ne-elde-edersiniz)
- [Adım 0: ne çalıştırdığınızı öğrenin](#adım-0-ne-çalıştırdığınızı-öğrenin)
- [Debian ve Ubuntu: deb paketi](#debian-ve-ubuntu-deb-paketi)
- [Linux Mint, adım adım: deb paketi](#linux-mint-adım-adım-deb-paketi)
- [Fedora, Red Hat, Rocky Linux, AlmaLinux, CentOS Stream: rpm paketi](#fedora-red-hat-rocky-linux-almalinux-centos-stream-rpm-paketi)
- [openSUSE Leap ve Tumbleweed: rpm paketi](#opensuse-leap-ve-tumbleweed-rpm-paketi)
- [Arch Linux, Manjaro ve EndeavourOS: AUR](#arch-linux-manjaro-ve-endeavouros-aur)
- [Diğer her dağıtım: taşınabilir arşiv](#diğer-her-dağıtım-taşınabilir-arşiv)
- [Çalıştığını doğrula](#çalıştığını-doğrula)
- [Güncelleme ve kaldırma](#güncelleme-ve-kaldırma)
- [Bir şeyler ters gittiğinde](#bir-şeyler-ters-gittiğinde)
- [Nerede ölçüldü](#nerede-ölçüldü)

---

## Ne elde edersiniz

`ahk` tek bir komuttur. Windows için aynı adı taşıyan programın dili olan
AutoHotkey'in bir betiğini Linux'ta çalıştırır: bir betik yazı yazabilir,
tıklayabilir, ekranı okuyabilir, bir kısayol tuşu için klavyeyi izleyebilir ve
kendi pencerelerini açabilir. [language-guide.md](../../language-guide.md) dilin
kendisidir ve [runner-and-report.md](../../runner-and-report.md) komuttur.

Dağıtımınızın paketi diske dört şey koyar:

| Ne | .deb ile nerede | .rpm ile nerede |
|---|---|---|
| `ahk` komutu | `/usr/bin/ahk`, ikili dosyaya bir bağlantı | aynısı |
| ikili dosya ve bir betiğin pencerelerini ve tepsisini çizen iki program | `/usr/lib/ahk/ahk` ve `/usr/lib/ahk/helper/` | `/usr/libexec/ahk/ahk` ve `/usr/libexec/ahk/helper/` |
| uygulama menüsünün girdisi ve simge | `/usr/share/applications/ahk.desktop` ve `/usr/share/icons/hicolor/` | aynısı |
| README ve lisans | `/usr/share/doc/ahk/` | `/usr/share/doc/ahk/` ve `/usr/share/licenses/ahk/` |

Paket ayrıca paket yöneticisinden, bir betiğin masaüstüne dokunduğunda
gereksinim duyduğu kütüphaneleri kurmasını ister -- pencereleri çizen Python
ve GTK ile klavye ve imleç için X11 kütüphaneleri -- böylece pencere açan bir
betik kurulumdan hemen sonra çalışır.

## Adım 0: ne çalıştırdığınızı öğrenin

Bir terminal açın ve şu iki satırı yazın:

```sh
cat /etc/os-release      # the name of your distribution, and its version
uname -m                 # the kind of processor: x86_64, or aarch64
```

İndirilecek dosyaya iki yanıt karar verir. Birincisi dağıtımın adıdır (ilk
satırın yanıtında `PRETTY_NAME`). İkincisi işlemcidir: `x86_64` yanıtı veren
bir makine adında `x86_64` geçen dosyaları alır, `aarch64` yanıtı veren bir
makine -- ARM işlemcileri, küçük kartlarda ve birkaç dizüstünde -- adında
`aarch64` geçen dosyaları alır.

Sonra sürümlerin sayfasını açın:

https://github.com/danalec/ahk/releases/latest

ve **Assets** bölümünü açın. Dağıtımınızın istediği dosya şudur:

| Dağıtımınız | `x86_64` | `aarch64` (ARM64) |
|---|---|---|
| Debian, Ubuntu, Linux Mint | `ahk-v0.9.10-x86_64-linux-gnu.deb` | `ahk-v0.9.10-aarch64-linux-gnu.deb` |
| Fedora, Red Hat, Rocky Linux, AlmaLinux, CentOS Stream, openSUSE | `ahk-v0.9.10-x86_64-linux-gnu.rpm` | `ahk-v0.9.10-aarch64-linux-gnu.rpm` |
| Arch Linux, Manjaro, EndeavourOS | yok: [Arch bölümüne](#arch-linux-manjaro-ve-endeavouros-aur) bakın | yok: [Arch bölümüne](#arch-linux-manjaro-ve-endeavouros-aur) bakın |
| diğer her dağıtım | `ahk-v0.9.10-x86_64-linux-gnu.tar.gz` | `ahk-v0.9.10-aarch64-linux-gnu.tar.gz` |

Her dosyanın yanında adı `.sha256` ile biten ikinci bir dosya vardır:
birincisinin sağlama toplamı; bir indirmenin eksiksiz olduğunu böyle kontrol
edersiniz.

`0.9.10`, bu sayfanın yazıldığı sürümün numarasıdır. Daha yeni bir sürümde
adlar daha yeni numarayı taşır ve aşağıdaki komutlar onunla aynıdır.

## Debian ve Ubuntu: deb paketi

Bu, hâlâ desteklenen her Debian ve her Ubuntu'nun paketidir. Linux Mint'in
kendi bölümü hemen bunun ardından gelir.

1. **Paketi ve sağlama toplamını indirin**, sürümün sayfasından ya da
   terminalden:

   ```sh
   wget https://github.com/danalec/ahk/releases/download/v0.9.10/ahk-v0.9.10-x86_64-linux-gnu.deb
   wget https://github.com/danalec/ahk/releases/download/v0.9.10/ahk-v0.9.10-x86_64-linux-gnu.deb.sha256
   ```

   `wget: command not found`, makinede `wget` olmadığı anlamına gelir:
   `sudo apt install wget` onu getirir. Aynı adresin ardına yazılan
   `curl -LO`, `curl` olan bir makinede aynı işi yapar.

2. **İndirmeyi kontrol edin.** İki dosyanın bulunduğu klasörde:

   ```sh
   sha256sum -c ahk-v0.9.10-x86_64-linux-gnu.deb.sha256
   ```

   Yanıt `ahk-v0.9.10-x86_64-linux-gnu.deb: OK` olmalıdır. Başka bir şey,
   dosyanın yayımlanan dosya olmadığı anlamına gelir: yeniden indirin.

3. **Kurun:**

   ```sh
   sudo apt install ./ahk-v0.9.10-x86_64-linux-gnu.deb
   ```

   `sudo` sizden parola ister. Adın önündeki `./`, apt'ye dosyanın diskte
   olduğunu ve bir depoda olmadığını söyleyen şeydir; o olmadan apt paketi
   bulamadığını söyler. Sonra apt neyi kurmak üzere olduğunu -- paketi ve
   önerdiği kütüphaneleri -- gösterir ve devam edip etmeyeceğinizi sorar:
   Enter'a basın.

4. **Kontrol edin**, [çalıştığını doğrula](#çalıştığını-doğrula) bölümündeki
   gibi.

## Linux Mint, adım adım: deb paketi

Bir Linux Mint, altında bir Ubuntu'dur -- Linux Mint 22, Ubuntu 24.04'ten
yapılmıştır ve Linux Mint 21, Ubuntu 22.04'ten -- ve Linux Mint Debian Edition
bir Debian'dır: hepsi aynı `.deb` dosyasını alır. Paket, yukarıdaki bölümün
paketidir; değişen, oraya giden yoldur, çünkü bir Mint'te bunun yarısı
tıklamaktır.

Linux Mint `x86_64` işlemcisi için yayımlanır, bu yüzden bir Mint'te dosya,
adında `x86_64` geçendir.

1. **Tarayıcıda indirin.** Firefox'u açın (panelin ilk simgesi, ekranın
   altında) ve şu adrese gidin:

   https://github.com/danalec/ahk/releases/latest

   **Assets** bölümünü açın ve şu iki ada sırayla tıklayın:

   ```
   ahk-v0.9.10-x86_64-linux-gnu.deb
   ahk-v0.9.10-x86_64-linux-gnu.deb.sha256
   ```

   Her tıklama bir dosya kaydeder. İkisi de indirilenler klasörünüze gider;
   tarayıcıda değiştirmediyseniz bu klasör `/home/<your name>/Downloads`.

2. **Bir terminal açın.** `Ctrl+Alt+T` tuşlarına basın ya da menüyü açın,
   **Donatılar** bölümüne gidin ve **Terminal**'e tıklayın.

3. **İndirilenler klasörüne gidin**:

   ```sh
   cd ~/Downloads
   ```

   `~` kullanıcınızın klasörüdür, `/home/<your name>`, yani bu
   `cd /home/<your name>/Downloads` ile aynıdır.

4. **İki dosyanın orada olduğunu ve indirmenin eksiksiz olduğunu kontrol
   edin**:

   ```sh
   ls ahk-*
   sha256sum -c ahk-v0.9.10-x86_64-linux-gnu.deb.sha256
   ```

   İlk satır iki dosyayı listeler. İkincisi
   `ahk-v0.9.10-x86_64-linux-gnu.deb: OK` yanıtını vermelidir; başka bir şey,
   indirmenin bitmediği anlamına gelir ve sayfada dosyaya yeniden tıklamak
   bunu düzeltir.

5. **Paketi kurun**:

   ```sh
   sudo apt install ./ahk-v0.9.10-x86_64-linux-gnu.deb
   ```

   `sudo`nun istediği parola, oturum açtığınız paroladır ve siz yazarken
   ekranda hiçbir şey görünmez: bu normaldir, yazın ve Enter'a basın. Sonra
   apt neyi kurmak üzere olduğunu -- paketi ve önerdiği kütüphaneleri --
   listeler ve `Do you want to continue? [Y/n]` ile biter: Enter'a basın.

6. **Deneyin, aynı terminalde**:

   ```sh
   ahk --surface | tail -n 1
   echo 'MsgBox "hello"' | ahk
   ```

   Birincisi, çalıştırıcının taşıdığı adları sayan tek bir satır yazdırır.
   İkincisi tek satırlık bir betiği çalıştırır ve içinde
   `"output":["hello"]` değerinin `MsgBox` metni olduğu JSON biçiminde bir
   rapor yazdırır.

7. **Kendi betiğinizi çalıştırın.** Metin düzenleyicinizi açın, şu tek satırı
   yazın ve belgeler klasörünüze (`/home/<your name>/Documents`) `hello.ahk`
   olarak kaydedin:

   ```
   MsgBox "hello from a file"
   ```

   Sonra çalıştırın:

   ```sh
   ahk ~/Documents/hello.ahk
   ```

   Ekrandaki rapor `"output":["hello from a file"]` der.

8. **Menü.** Uygulamalar menüsünde artık bir `ahk` girdisi var (menüde `ahk`
   diye arayın). Kendisine yazılan bir betiği bekleyen bir komutla terminal
   açar; istediğiniz bu değildir: kapatın ve betiklerinizi yukarıdaki adımdaki
   gibi terminalden çalıştırın.

Güncellemek için 1. ve 5. adımları daha yeni sürümün dosyasıyla yeniden yapın.
Kaldırmak için: `sudo apt remove ahk`.

## Fedora, Red Hat, Rocky Linux, AlmaLinux, CentOS Stream: rpm paketi

Bu, Fedora'nın, Red Hat Enterprise Linux 9 ve 10'un, Rocky Linux ve
AlmaLinux'ın ve CentOS Stream'in paketidir.

1. **Paketi ve sağlama toplamını indirin**:

   ```sh
   wget https://github.com/danalec/ahk/releases/download/v0.9.10/ahk-v0.9.10-x86_64-linux-gnu.rpm
   wget https://github.com/danalec/ahk/releases/download/v0.9.10/ahk-v0.9.10-x86_64-linux-gnu.rpm.sha256
   ```

2. **İndirmeyi kontrol edin**:

   ```sh
   sha256sum -c ahk-v0.9.10-x86_64-linux-gnu.rpm.sha256
   ```

   Yanıt `ahk-v0.9.10-x86_64-linux-gnu.rpm: OK` olmalıdır.

3. **Kurun**:

   ```sh
   sudo dnf install ./ahk-v0.9.10-x86_64-linux-gnu.rpm
   ```

   `sudo` sizden parola ister ve `dnf` devam edip etmeyeceğinizi sorar: `y`
   ve ardından Enter'a basın.

4. **Kontrol edin**, [çalıştığını doğrula](#çalıştığını-doğrula) bölümündeki
   gibi.

Paket bir deponun anahtarıyla imzalanmamıştır. `dnf`, yolunu verdiğiniz
paketi bunu sormadan kurar; dosyanın yayımlanan dosya olduğunu söyleyen şey
sağlama toplamıdır.

## openSUSE Leap ve Tumbleweed: rpm paketi

openSUSE aynı `.rpm` dosyasını `zypper` ile kurar. Üçüncü adımın iki seçeneği
sizin yerinize bir şeyler söyler: `--allow-unsigned-rpm`, çünkü `zypper`
imzalanmamış bir paketi siz söylemedikçe reddeder, ve `--recommends`, çünkü
`zypper` bir paketin önerdiklerini atlayacak şekilde ayarlanabilir ve bu
paketin önerdiği şey, bir betiğin pencerelerini çizen şeydir.

1. **Paketi ve sağlama toplamını indirin**:

   ```sh
   wget https://github.com/danalec/ahk/releases/download/v0.9.10/ahk-v0.9.10-x86_64-linux-gnu.rpm
   wget https://github.com/danalec/ahk/releases/download/v0.9.10/ahk-v0.9.10-x86_64-linux-gnu.rpm.sha256
   ```

2. **İndirmeyi kontrol edin**:

   ```sh
   sha256sum -c ahk-v0.9.10-x86_64-linux-gnu.rpm.sha256
   ```

   Yanıt `ahk-v0.9.10-x86_64-linux-gnu.rpm: OK` olmalıdır.

3. **Kurun**:

   ```sh
   sudo zypper install --recommends --allow-unsigned-rpm ./ahk-v0.9.10-x86_64-linux-gnu.rpm
   ```

   `sudo` sizden parola ister ve `zypper` bir özet gösterir -- paket ve geri
   kalanlar arasında, bir betiğin pencerelerini çizen Python ile GTK -- ve
   devam edip etmeyeceğinizi sorar: `y` ve ardından Enter'a basın.

4. **Kontrol edin**, [çalıştığını doğrula](#çalıştığını-doğrula) bölümündeki
   gibi.

Paket bir deponun anahtarıyla imzalanmamıştır ve seçenek bunu bildiğinizi
söyler: dosyanın yayımlanan dosya olduğunu söyleyen şey sağlama toplamıdır.
`--recommends` bir masaüstünde hiçbir şeyi değiştirmez, çünkü orada öneriler
zaten izlenir; onları kapatanlar openSUSE'un konteyner imajlarıdır ve bu sayfa
onlardan birinde ölçüldü.

## Arch Linux, Manjaro ve EndeavourOS: AUR

Elle indirilecek bir şey yok: paket, Arch User Repository içinde `ahk` adıyla
bulunur; sürümün arşivini indirir ve kurar.

AUR için yardımcı kullanmadan yol:

```sh
sudo pacman -S --needed git base-devel
git clone https://aur.archlinux.org/ahk.git
cd ahk
makepkg -si
```

`makepkg -si` paketi derler ve kurar; parolanızı ve devam edip etmeyeceğinizi
sorar.

AUR için zaten bir yardımcı kullanıyorsanız, onun kendi komutu aynı paketi
kurar (`yay` için `yay -S ahk`; başka bir yardımcının komutu kendininkidir).

AUR'un paketi komutu `/usr/bin/ahk` altına kurar; pencereleri ve tepsiyi
çizen iki program ikili dosyanın yanındadır ve onlar için Python ile GTK'yı
önerir: bir betiğin `Gui`'si ikisine de ihtiyaç duyar ve
`sudo pacman -S --needed python-gobject gtk3` onları getirir.

AUR'un paketi bu sayfanın bir sürüm gerisinde olabilir. Sürümü paketin
sayfasındadır:
https://aur.archlinux.org/packages/ahk

## Diğer her dağıtım: taşınabilir arşiv

Arşiv ikili dosyayı, `helper/` klasörünü, README'yi ve lisansı taşır. Kurulu
bir şeye ihtiyaç duymaz ve hiçbir şey onu kurmaz: kendi klasörünüze açarsınız
ve komutu yolunuza bağlarsınız. Nix ve Linux'taki Homebrew kullanıcılarının
kendi yolları vardır: README bunu söyler.

1. **Arşivi ve sağlama toplamını indirin**:

   ```sh
   wget https://github.com/danalec/ahk/releases/download/v0.9.10/ahk-v0.9.10-x86_64-linux-gnu.tar.gz
   wget https://github.com/danalec/ahk/releases/download/v0.9.10/ahk-v0.9.10-x86_64-linux-gnu.tar.gz.sha256
   ```

2. **İndirmeyi kontrol edin**:

   ```sh
   sha256sum -c ahk-v0.9.10-x86_64-linux-gnu.tar.gz.sha256
   ```

3. **Arşivi açın ve komutu bağlayın**:

   ```sh
   mkdir -p ~/.local/opt/ahk ~/.local/bin
   tar -xzf ahk-v0.9.10-x86_64-linux-gnu.tar.gz -C ~/.local/opt/ahk --strip-components=1
   ln -s ../opt/ahk/ahk ~/.local/bin/ahk
   ```

   Bir betiğin pencerelerini ve tepsisini çizen iki program
   `~/.local/opt/ahk/helper/` içinde, ikili dosyanın yanındadır ve çalıştırıcı
   onları orada arar: klasörü bütün tutun ve ikili dosyayı taşımak yerine ona
   bağlantı verin.

4. **Komutun yolunuzda olduğundan emin olun.** Çoğu dağıtım, bir sonraki
   oturum açışınızda `~/.local/bin` dizinini yola koyar. Açık olan terminalde
   kullanmak için:

   ```sh
   export PATH="$HOME/.local/bin:$PATH"
   ```

5. **Kontrol edin**, [çalıştığını doğrula](#çalıştığını-doğrula) bölümündeki
   gibi.

## Çalıştığını doğrula

Bir terminalde:

```sh
ahk --surface | tail -n 1
```

Bu, çalıştırıcının taşıdığı dilin adlarını sayan tek bir satır yazdırır ve
ikili dosyanın makinenizde çalıştığının kanıtıdır.

Sonra tek satırlık bir betik çalıştırın:

```sh
echo 'MsgBox "hello"' | ahk
```

Tırnaklar arasındaki metin betik olarak girer ve çalıştırıcı ekranda JSON
biçiminde bir raporla yanıt verir. Raporda `"output":["hello"]`, betiğin
`MsgBox` ile yazdığı metindir: komut bir AutoHotkey betiği çalıştırdı ve
rapor, ne olduğunu size böyle söyler.
[runner-and-report.md](../../runner-and-report.md) geri kalanının nasıl
okunacağını anlatır.

Hangi sürümün kurulu olduğunu öğrenmek için:

```sh
dpkg -l ahk          # Debian, Ubuntu, Linux Mint
rpm -q ahk           # Fedora, RHEL, Rocky, Alma, openSUSE
```

## Güncelleme ve kaldırma

Güncellemek için daha yeni sürümün paketini indirin ve aynı şekilde kurun:
paket yöneticisi oradaki sürümü değiştirir.

Kaldırmak için:

```sh
sudo apt remove ahk          # Debian, Ubuntu, Linux Mint
sudo dnf remove ahk          # Fedora, RHEL, Rocky, Alma
sudo zypper remove ahk       # openSUSE
sudo pacman -R ahk           # Arch, Manjaro, EndeavourOS
```

Taşınabilir arşivde kaldırmak, klasörü (`rm -r ~/.local/opt/ahk`) ve
bağlantıyı (`rm ~/.local/bin/ahk`) silmektir.

## Bir şeyler ters gittiğinde

**`E: Unable to locate package ./ahk-v0.9.10-...`** ya da apt paketi bulamıyor.
Dosyanın adının önünde `./` eksik ya da terminal indirmenin klasöründe değil
(dosya tarayıcıdan geldiyse `cd ~/Downloads`).

**`package architecture (amd64) does not match system (arm64)`** ya da aynısı
ters yönde. Dosya başka bir işlemci türü içindir: `uname -m` ne yanıtlıyor
bakın ve adında o kelime geçen dosyayı alın.

**`nothing provides glibc >= 2.31 needed by ahk`** ya da `dpkg`, paketin
`libc6 (>= 2.31)` dosyasına bağlı olduğunu ve kurulmayacağını söylüyor. Sistem
ikili dosyadan daha eski: hâlâ desteklenen her sürüm ihtiyaç duyduğu glibc'yi
taşır, daha eski bir sürüm taşımaz. Böyle bir sistemde yollar Nix ve kaynaktan
derlemedir, README'nin söylediği gibi.

**`ahk: command not found`**, taşınabilir arşivden sonra. `~/.local/bin` bu
terminalin yolunda değil: `export PATH="$HOME/.local/bin:$PATH"` satırı onu
oraya koyar ve çoğu dağıtımda yeni bir oturum açışı bunu yapar.

**Pencere açan bir betik `the window helper stopped answering` ile duruyor.**
Çalıştırıcı pencereyi çizen programı buldu ve program devam edemedi: ya grafik
oturum yok (`ssh` üzerinden bir terminal ya da masaüstü olmayan bir makine) ya
da programın yapıldığı kütüphaneler kurulu değil. İkincisi Python ve GTK
paketleriyle düzeltilir:

```sh
sudo apt install python3-gi gir1.2-gtk-3.0      # Debian, Ubuntu, Linux Mint
sudo dnf install python3-gobject gtk3           # Fedora, RHEL, Rocky, Alma
sudo zypper install --recommends --allow-unsigned-rpm ./ahk-v0.9.10-x86_64-linux-gnu.rpm   # openSUSE
```

openSUSE'de komut yeniden kurulumdur: `--recommends` ile Python'un GTK'lı
paketlerini getirir; adları sürümün Python sürümüyle değişir (bu ölçüldüğünde
Leap 16.1'de ve Tumbleweed'de `python313-gobject`) ve Python'ın aradığı GTK
dosyalarını (`typelib-1_0-Gtk-3_0`) getirir.

**Bir betik `a window is a Windows window, and this desktop does not make one`
ile duruyor.** İkili dosya yalnız: yanına giden `helper/` klasörü orada değil;
bu, ikili dosya arşivden tek başına kopyalandığında olur. Paketi kurun ya da
`helper/` klasörünü ikili dosyanın yanına geri koyun.

## Nerede ölçüldü

Her paket aşağıdaki her sistemin temiz bir konteynerine kuruldu, ikili dosya
içinde çalıştı, iki yardımcı ikili dosyanın yanında bulundu ve paket yöneticisi
paketin önerdiklerini kurdu (Python ile GTK; Debian 13, Fedora 43, Rocky Linux
10 ve openSUSE üzerinde kontrol edildi). Hepsinde `ahk --surface` yanıtı 843
adı sayan satırdı.

| Sistem | glibc'si | Paket |
|---|---|---|
| Debian 12 (bookworm) ve 13 (trixie) | 2.36, 2.41 | deb paketi |
| Ubuntu 22.04, 24.04, 25.10 ve 26.04 | 2.35, 2.39, 2.42, 2.43 | deb paketi |
| Linux Mint 22.3 (Mint'in imajı, altında bir Ubuntu 24.04) | 2.39 | deb paketi |
| Fedora 43 | 2.42 | rpm paketi |
| Rocky Linux 9 ve 10, AlmaLinux 10 | 2.34, 2.39, 2.39 | rpm paketi |
| openSUSE Leap 16.1 ve Tumbleweed | 2.40, 2.44 | rpm paketi |
| Arch Linux (güncel imajın bir konteyneri) | 2.44 | AUR'un paketi, `ahk` |

Debian 13'te, Fedora 43'te ve Linux Mint 22.3'te bu sayfanın her komutu buradaki
gibi yazıldı: indirme, sağlama toplamının kontrolü, kurulum, `dpkg -l ahk` veya
`rpm -q ahk`, komuta yazılan bir betik ve dosyadan çalıştırılan bir betik ve
kaldırma. Adımlar masaüstü olmayan bir terminalden yapıldı, bu yüzden
`ahk --surface` yanıt verdi, tek satırlık bir betik yanıt verdi ve pencereyi
çizen program başladı -- ve grafik oturumun olmadığı yerlerde yaptığı gibi
durdu ([bir şeyler ters gittiğinde](#bir-şeyler-ters-gittiğinde)). Bu
sistemlerin hiçbirinde bir pencere çizilmedi ve Mint bölümünün tıklamaları, bir
konteynerde olmayan masaüstünün tıklamalarıdır.

Arch'ın yolu, AUR'da yayımlanan pakete karşı temiz bir Arch konteynerinde
ölçüldü: paketin sayfasının `git clone`'u, `makepkg -si` ve kurulum
`ahk 0.9.10-1` ile yanıt verdi, iki yardımcı ikili dosyanın yanında
`/usr/lib/ahk` altında bulundu ve ikili dosya çalıştı. Komutlar
[AUR wiki](https://wiki.archlinux.org/title/Arch_User_Repository)
sayfasındakilerdir. AUR'un yardımcısı (`yay -S ahk`) burada çalıştırılmadı ve
paketin adlandırdığı isteğe bağlı paketler (`python-gobject`, `gtk3`) aynı
Arch üzerinde doğrulandı: onlarla birlikte pencereyi çizen program başlıyor.
