# Masaüstü arka ucu

| [English](../desktop-backend.md) | [Español](../es/desktop-backend.md) | [Português (Brasil)](../pt-BR/desktop-backend.md) | [Français](../fr/desktop-backend.md) | [Italiano](../it/desktop-backend.md) | [Polski](../pl/desktop-backend.md) | [Türkçe](desktop-backend.md) | [Deutsch](../de/desktop-backend.md) | [Русский](../ru/desktop-backend.md) | [日本語](../ja/desktop-backend.md) | [中文（简体）](../zh/desktop-backend.md) | [繁體中文](../zh-Hant/desktop-backend.md) | [한국어](../ko/desktop-backend.md) |

Language: Türkçe


Dil kendi G/Ç işini yapmaz. Bir betiğin makineye yaptığı her şey -- bir tuşa
basmak, imleci hareket ettirmek, bir piksel okumak, bir pencereye bakmak,
panoyu okumak, bir kütüphane çağırmak -- tek bir trait üzerinden geçer ve onu
uygulayan crate `ahk-box` crate'idir. Bu belge o uygulamayı konu alır.

Kısa sürüm ve önce okunacak olan: **arka uç bir Linux masaüstüdür.** Klavyesi
bir uinput aygıtıdır, imleci bir uinput aygıtıdır, ekranı `grim` ile okunur,
iletişim kutuları `zenity`dir, sesi `pactl`dir. Linux olmayan bir ana makinede
crate yine derlenir ve o eylemlerin her biri bir gerekçeyle yanıt verir --
ilkel bir çekirdek aygıtıysa `NotLinux`, değilse ilkelin kabuktan çağırdığı
programın başarısızlığı (`grim failed: sh: line 0: grim: not found`). Yanlış bir
değer yanıtlamaz ve `false` yanıtlamaz. Bu ret dürüsttür ve bilinmeye değerdir,
ama kutunun yanıtıdır, başka bir ana makinedeki bir betiğin değil: Windows,
macOS ve FreeBSD, kendi makinelerini yanıtlayan yerel arka uçlara sahiptir
([platforms.md](../../platforms.md)).

Dosyalar, ağ (`curl`) ve yerel çağrılar (ana makinenin kendi kütüphanesi)
masaüstünün değil programındır; diğer ana makinelerde yerel arka uçlar geri
kalanı da yanıtlar.

Kutu ayrıca **GUI'yi ve menüleri** (pencerenin GTK yardımcısı üzerinden),
**oturumun nesne modelini** (nesnesi bir `DBusObject` olan D-Bus ve yalnızca
Windows'ta var olan `ProgID`ler için kutunun konuğu), **X11'in mesajlaşmasını
ve olaylarını** ve **sürecin belleğinin okunmasını** (`/proc/self/mem`) taşır.
Bunlar bu belgenin sonunda anlatılır.

## Derinlemesine bölümler

- [Yetenekler, girdi, pencereler, kısayol tuşları ve GUI](../../backend/capabilities.md) — klavye, imleç, ekran, pencereler, pano, ses, iletişim kutuları, dosyalar, ağ, aygıt süreçleri, kısayol tuşları, X11 mesajlaşması/olayları ve GTK GUI/menüler
- [Yerel çağrılar, değişkenler, COM/D-Bus, Wayland/XKB ve bellek](../../backend/native-and-ipc.md) — `DllCall`, Win32 kütüphane eşlemesi, makine ve ortam değişkenleri, yerel COM shim'leri ve `DBusObject`, evrensel XKB/Wayland/AT-SPI2 ve `/proc/self/mem`
- [windows-backend.md](../../windows-backend.md) ve [desktop-backend-windows.md](desktop-backend-windows.md) — yerel Windows arka ucunun ayrıntıları
- [platforms.md](../../platforms.md) — Linux, Windows, macOS ve FreeBSD genelinde platform matrisi

## On yedi yetenek

`ahk::desktop::Desktop`, on yedi traitin toplamıdır ve kendi metodu yoktur. Bir
masaüstü sahip olduklarını yazar ve yazmadığı metotlar bir varsayılana geri
döner; varsayılanların çoğu "this desktop cannot ..." gibi bir cümleyle
reddeder ve birkaçı, söylemeyen bir makinenin boş değerini yanıtlar.

| Trait | Ne içindir | Kutunun uygulaması |
| --- | --- | --- |
| `Keyboard` | Metin yaz, bir tuşa bas, bir tuşu basılı tut, hangi tuşların basılı olduğunu oku. | Evet, uinput ile. |
| `Pointer` | Tıkla, hareket et, bir düğmeyi basılı tut ve bırak, konumu oku, hızı ve gecikmeyi ayarla. | Evet, mutlak bir uinput imleciyle. |
| `Screen` | Bir bölgeyi yakala, bir pikseli oku, bir renk ara, ekranın boyutunu oku. | Evet, `grim` ile. |
| `WindowsRead` | Bir pencerenin etkin olup olmadığı, birinin var olup olmadığı, etkin olanın başlığı. | Evet, kompozitör üzerinden. |
| `WindowsChange` | Bir pencerenin değiştirilmesi: taşı, başlığını yaz, etkin yap, kapat. | Evet, kompozitör üzerinden. |
| `Processes` | Bir komut çalıştır, bir program başlat, bir ortam değişkenini oku ve yaz. | Evet, `sh -c` üzerinden. |
| `Files` | Her dosya, klasör ve ini işlemi ile çalışma dizini. | Evet, dosya sistemi üzerinde. |
| `Clipboard` | Panonun metnini oku, yaz. | Evet, `wl-paste` / `wl-copy` veya `xclip` / `xsel` ile. |
| `Timers` | Masaüstünün zamanlayıcıları devralıp devralmadığı. | Evet -- ve devralmıyor. |
| `Hotkeys` | Bir kısayol tuşu kaydet, birini kaldır, listele, hangisinin tetiklendiğini sor. | Evet, klavyeyi izleyerek. |
| `Native` | Bir kütüphanenin fonksiyonunu çağır. | Evet, bir trambolinle. |
| `Com` | Oturumun nesne modeli: başka bir programın bir nesnesi ve onun üyeleri. | Evet, D-Bus ile, v1'in COM shim'leriyle ve Windows'un `ProgID`leri için konukla. |
| `Sound` | Ses düzeyini oku ve ayarla, sessizi oku ve ayarla, bir dosya çal, bir ton çal. | Evet, `pactl` ve `paplay` ile. |
| `Machine` | Kullanıcı, bilgisayar, kabuk, klasörler, sürüm, dil, yetki yükseltmesi, boşta kalma süreleri. | Evet, Linux makinesinden. |
| `Dialogs` | Bir girdi kutusu, bir dosya seçimi, bir klasör seçimi. | Evet, `zenity` ile. |
| `Network` | Bir dosya indir. | Evet, `curl` ile. |
| `Pictures` | Bir resim yükle, ekranda bir resim ara. | Evet, `png` crate'i ve `grim` ile. |

Pencereler bir değil iki traittir: `WindowsRead` makineye sorar ve
`WindowsChange` ona yazar. Bir soru soran ad ile bir yazan ad, makinenin aynı
yeteneğine ihtiyaç duymaz ve bunlardan birini taşıyan bir ana makine diğerini
taşımak zorunda değildir. `Windows` trait'i ikisinin toplamıdır ve kendi metodu
yoktur: `Desktop`un taşıdığı ad ve çağıranların bildiği ad odur.

Bölünmenin arkasındaki tasarım kararı trait'in kendisindedir: klavyesi olup
imleci olmayan bir masaüstü bunu yalnızca imleç hakkında söyler ve imleci
isteyen betiğe neden ona sahip olamayacağı söylenir. Her şeyi kapsayan bir
uygulama yoktur, bu yüzden yeni bir uygulayıcı on yedisini de yazar ve derleyici
hiçbirinin unutulmadığından emin olur.

Bundan çıkan kural: **makinenin yanıtlayamadığı bir soru, gerekçeyle başarısız
olur.** `false` yanıtlamaz ve sıfır yanıtlamaz. Doğru pencerenin önde olup
olmadığını anlayamayan bir betik durmak zorundadır, çünkü yanlış pencereye yazan
bir betik, başarısız olan bir betikten daha kötüdür.

## Platformlar, yan yana

Lehçenin adları her platformda aynıdır. Farklı olan tek şey masaüstüdür ve çok
farklıdır.

| Alan | Linux + Wayland (kutu) | Linux + X11 | FreeBSD | macOS | Windows (bu iş istasyonu) |
| --- | --- | --- | --- | --- | --- |
| Klavye | uinput aygıtı, görünmesi 4 sn | Xlib üzerinden XTEST veya uinput | Xlib üzerinden XTEST | CoreGraphics olayları, Erişilebilirlik ile | user32'nin `SendInput`, `WH_JOURNALPLAYBACK` (`SendPlay`) ve `BlockInput` |
| İmleç | Mutlak uinput aygıtı | XTEST, sunucunun odağına uyar | XTEST, sunucunun odağına uyar | CoreGraphics olayları, Erişilebilirlik ile | user32'nin `SendInput` |
| Ekran | `grim` | Xlib üzerinden `XGetImage` | Xlib üzerinden `XGetImage` | `screencapture`; boyut ve monitörler CoreGraphics'ten | `BitBlt` ve `GetDIBits` |
| Bir pencerenin okunması | `ext_foreign_toplevel_list_v1` + `zcosmic_toplevel_info_v1` | Xlib toplevel'ları | Xlib toplevel'ları | listeleme ve pid için `CGWindowListCopyWindowInfo`, metin ve denetimler için Erişilebilirliğin çocukları | `EnumWindows` ve user32'nin ölçütleri |
| Betiğin penceresi | pencerenin GTK yardımcısı | pencerenin GTK yardımcısı | pencerenin GTK yardımcısı | bir Mac'in yardımcısı (`helper/ahk-gui-mac.py`), kutunun yardımcısının aynı JSON satırlarında | user32'nin pencereleri |
| Başka bir programın penceresinin değiştirilmesi | kompozitörün IPC'si ve yoksa gerekçesi | Xlib toplevel listesi ve EWMH | Xlib toplevel listesi ve EWMH | Erişilebilirlik: `AXPosition`, `AXSize`, `AXTitle`, `AXRaise` ve kapatma ile yakınlaştırma düğmeleri | `EnumWindows` ve user32'nin ölçütleri |
| Pano | `wl-paste` / `wl-copy` | `xclip` veya `xsel` ya da gerekçe | `xclip` veya `xsel` | `pbpaste` / `pbcopy` | user32'nin panosu |
| Ses | `pactl` / `paplay` | Aynı komutlar | master ve mikrofon ses düzeyi/sessizi için yerel taban `/usr/sbin/mixer`; çalma için `paplay`/`pw-play`/`play`/`aplay` | CoreAudio, AppleScript miksajı, `afplay` | WASAPI'nin uç nokta ses düzeyi |
| İletişim kutuları | `zenity` | `zenity` | FreeBSD ports'tan `zenity` / `notify-send` | seçiciler için `osascript`; bir iletinin kutusu, betiğin simgesiyle pencerenin yardımcısı tarafından çizilir | kabuğun `IFileDialog`u |
| Dosyalar | Dosya sistemi | Dosya sistemi | Dosya sistemi | Dosya sistemi -- çalışır | Dosya sistemi -- çalışır |
| Ağ | `curl` | `curl` | `curl` | `curl` -- çalışır | `curl` -- çalışır |
| Kısayol tuşları | İzlenen bir `/dev/input/eventN` (kısayol tuşları, hotstring'ler, `EVIOCGRAB` + `/dev/uinput` ile seçici `InputHook`) | sunucunun X11 tuşları + `/dev/input/eventN` seçici `InputHook` | `XGrabKey` + XInput2 (`libXi.so.6` `XI_RawKey*`/`XI_RawButton*`) hotstring'leri ve kanca tuş bağlamaları ile `XGrabKeyboard` seçici `InputHook` | Carbon `RegisterEventHotKey` + `CGEventTap` hotstring'leri ve `InputHook` | `RegisterHotKey` + `WH_KEYBOARD_LL`/`WH_MOUSE_LL` `InputHook` ve hotstring'ler |
| Yerel çağrılar | `dlopen` / `dlsym` | `dlopen` / `dlsym` | `dlopen` / `dlsym` | `dlopen` / `dlsym` -- çalışır, makinenin tramboliniyle | `LoadLibraryW` / `GetProcAddress` -- çalışır |
| Windows kütüphaneleri | raven | raven | reddeder: Windows yükleyicisi yok | reddeder: Windows yükleyicisi yok | Doğrudan çağrılır; raven yok |
| Makine | Linux makinesi | Linux makinesi | Ortam | Unix makinesi | Ortam |
| Resimler | `png` + `grim` | `png` + `XGetImage` | `png` | `png` | bir dosya için `png`, ekran için yakalama |
| Bir sürecin belleği | `/proc/self/mem` | `/proc/self/mem` | procfs bağlıyken `/proc/self/mem` | `mach_vm_read_overwrite` ve `mach_vm_write` | `ReadProcessMemory` |
| Nesne modeli | shim'ler, D-Bus ve konuk | shim'ler, D-Bus ve konuk | shim'ler ve D-Bus | bir uygulamanın AppleScript'i | COM |

Arka uç, aynı on yedi traitin üç uygulamasıdır:

- `LabDesktop`, `ahk-box::desktop` ve kardeş modüllerinde, uinput/Wayland
  olanıdır. Çalıştırıcının varsayılan olarak yaptığı odur ve her yerde derlenir,
  Linux'ta çalışır.
- `X11Desktop`, `ahk-box::x11` içinde, X11 olanıdır. Linux ve FreeBSD'ye derleme
  kapısıyla bağlıdır ve Xlib ile XTEST simgeleri çözüldüğünde
  `AHK_DESKTOP=x11` ile seçilir. Eklemelidir: seçildiğinde `desktop.rs` içinde
  hiçbir şey davranışını değiştirmez.
- `WindowsDesktop`, `ahk-box::windows` içinde, Windows olanıdır. Windows'a
  derleme kapısıyla bağlıdır ve çalıştırıcı orada onu yalnızca hedefe göre yapar
  (`crates/ahk-cli/src/main.rs:154-171`): onu seçecek bir anahtar yoktur, çünkü
  yerine seçilecek Linux masaüstü orada değildir. Planı
  [`windows-backend.md`](../../windows-backend.md) içindedir.

Bir Mac'in masaüstü, kutunun `LabDesktop`ının macOS dallarıyla olan halidir:
pano, ekran, iletişim kutuları, bir sesin çalınması ve bir dosyanın açılması
sistemin araçları üzerinden gider ve klavye, imleç ve monitörler makinenin
CoreGraphics'idir (`ahk-box::macos::desktop`). Kişinin olay göndermesine izin
vermediği bir süreç, Erişilebilirlik izninin adıyla reddeder ve tuttuğu tuşlar
çalışma bittiğinde bırakılır. Oturumun pencereleri ve yabancı pencere denetimleri
`ahk-box::macos::windows` ve `ahk-box::macos::accessibility`'den gelir, kısayol
tuşları (Carbon `RegisterEventHotKey`), hotstring'ler (`CGEventTap` +
`CGEventKeyboardGetUnicodeString`) ve canlı `InputHook` (`CGEventTap`)
`ahk-box::macos::hotkeys`'ten, ses `ahk-box::macos::sound`'dan, uygulama
otomasyonu `ahk-box::macos::applescript`'ten, süreç belleği
`mach_vm_read_overwrite`/`mach_vm_write`'ten ve betiğin GUI'si ile açılır
menüleri PyObjC yardımcısından (`helper/ahk-gui-mac.py`). Kişinin olay
göndermesine veya ekranı okumasına izin vermediği bir süreç, iznin adıyla
reddeder ve tuttuğu tuşlar, düğmeler ve kısayol tuşları çalışma bittiğinde
bırakılır. Yabancı pencere mesajlaşması, klasör kaydetme/ad seçici, AppleScript'in
nesne arayüzü ve macOS GUI yardımcısının her işlemi (`64/64`, 0 reddedilen) artık
taşınıyor; makinenin gerekçesiyle hâlâ reddedilen, yabancı bir pencerede her
zaman üstte/alfa/bölge (bir Mac'in Erişilebilirliğinde o türden bir öznitelik
yoktur).

FreeBSD'nin masaüstü `ahk-box::x11`in `X11Desktop`udur ve oradaki varsayılandır
(`ahk-box::freebsd`): bir FreeBSD'de uinput aygıtı yoktur ve çalıştırıcı,
klavyesi reddeden bir masaüstünde başlamaz. İki masaüstü ayrıdır: paylaştıkları
tek kod `ahk-box::bsd`dir; iki makinenin gerçekten ortak olduğu birkaç veri
katmanı ilkeli (`ps`ten süreç tablosu, bir `sockaddr`in BSD düzeni,
`O_NONBLOCK`un numarası). Paylaşımın tamamı o modüldür ve her masaüstü ondan ne
aldığını adlandırır, böylece ikisi tek bir dosya silinerek yeniden ayrılabilir.

Adlar her platformda v2'nin adlarıdır; bu ağacın masaüstü Linux olanıdır ve
Windows olanı, betiğin makinesinin çalıştığı soruları yanıtlar.

FreeBSD, crate'in adını andığı diğer ana makinedir: `/dev/uinput` yoktur, bu
yüzden X11 arka ucudur ve başka bir şey değil.

### "Başarısız" tam olarak ne demek

Ana makinenin sahip olmadığı bir yetenek `false` yanıtlamaz ve sıfır yanıtlamaz.
Bir cümleyle `Err` yanıtlar ve çalışma zamanı bunu raporun `error` alanına
çevirir. Bir betik onu `try` ile yakalayabilir ve bir istemci onu `error`dan
okur.

Hiçbir ana makinede başarısızlık olmayan tek şey, yanıtı gerçekten "hayır" olan
bir sorudur: orada olmayan bir pencere `Absent`tir ve `WinExist` 0 yanıtlar,
orada olmayan bir dosya boş metindir. "Hayır" ile "anlayamıyorum" arasındaki
fark, `WindowAnswer` enum'unun bütün amacıdır ve bir Wayland oturumunda odak
denetiminin bir pencere başlığı değil bir piksel olmasının nedenidir.

## Gerçek bir masaüstünü sürmek

Bu çalışma zamanının bir betiği, bir insanın yapacağını yapar:

- odağı olan her neyse ona tuşlar yazar;
- gerçek imleci hareket ettirir ve gerçek şeylere tıklar;
- programlar başlatabilir ve betik bittikten sonra da başlatılmış kalırlar;
- panoya yazabilir ve pano her şeyle paylaşılır;
- makinenin ses düzeyini ayarlayabilir;
- kullanıcıya bir soru sorabilir ve yanıtı bekleyebilir.

Üç alışkanlık bunu güvenli kılar.

**Betiği çalıştırmadan önce okuyun.** Ne bir korumalı alan ne de bir izin istemi
vardır: bir terminale yazılan `Send "rm -rf"`, onu yazan bir insandır. Başka bir
yerden gelen bir betik, önce okunacak bir betiktir.

**Acil durdurmayı aklınızda tutun.** Çalışma, dışarıdan pid dosyası üzerinden
durdurulabilir ve pid dosyası [çalıştırıcı ve
rapor](../../runner-and-report.md#the-pid-file-and-the-emergency-stop)
sayfasında anlatılır. `--timeout` bayrağı ve adım rayı, çalışma zamanının
içindeki sınırlardır ve ikisi de zaten yavaş olan bir deyimi durdurmaz.

**Odağı kontrol edin, varsaymayın.** Yanlış pencereye yazan bir betik, başarısız
olan bir betikten daha kötüdür. Masaüstü ne olursa olsun çalışan üç okuma
`MouseGetPos`, `PixelGetColor` ve `PixelSearch`tır ve kompozitörün çizdiği
kareden okunurlar. `WinActive` ve `WinExist` pencere düzeyindeki sorulardır ve
odağı yayımlamayan bir kompozitörde yanıt bir tahmin değil bir gerekçedir.

Klavyenin ve imlecin ilk kullanımı, kompozitörün aygıtı benimsemesi
gerektiğinden her biri dört saniye tutar. Bir kez tıklayan ve bir piksel okuyan
bir betik, dokuz saniye süren bir betiktir ve bu bir gerileme değildir: aygıtın
gerçek bir aygıt olmasının bedelidir.

---
