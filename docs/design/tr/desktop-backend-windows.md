# Bir Windows makinesinin masaüstü

| [English](../desktop-backend-windows.md) | [Español](../es/desktop-backend-windows.md) | [Português (Brasil)](../pt-BR/desktop-backend-windows.md) | [Français](../fr/desktop-backend-windows.md) | [Italiano](../it/desktop-backend-windows.md) | [Polski](../pl/desktop-backend-windows.md) | [Türkçe](desktop-backend-windows.md) | [Deutsch](../de/desktop-backend-windows.md) | [Русский](../ru/desktop-backend-windows.md) | [日本語](../ja/desktop-backend-windows.md) | [中文（简体）](../zh/desktop-backend-windows.md) | [繁體中文](../zh-Hant/desktop-backend-windows.md) | [한국어](../ko/desktop-backend-windows.md) |

Language: Türkçe


Bir Windows makinesinin masaüstü, `ahk-box` crate'inin içinde,
`crates/ahk-box/src/windows/` klasöründe yaşar. `ahk-box` crate'i ağacın
kutusudur: bir makineyi yanıtlayan arka uçlar onun içinde yaşar ve Windows
olanı, laboratuvarınkiyle (`x11.rs`) birlikte yaşar.

Masaüstü, `ahk` crate'inin on yedi traitini yanıtlar: `Machine`,
`WindowsRead`, `WindowsChange`, `Keyboard`, `Pointer`, `Screen`, `Processes`,
`Files`, `Clipboard`, `Timers`, `Hotkeys`, `Native`, `Com`, `Sound`,
`Dialogs`, `Network` ve `Pictures`. Bunların toplamı `Desktop` trait'idir ve
betik makineyle onun üzerinden konuşur.

Arka ucun ölçüsü kaynağın kendisidir:

```
python scripts/what-windows-refuses.py
```

`ahk` crate'inin traitlerini ve Windows makinesinin masaüstünü okur ve
metotların kaçının taşındığını ve hangilerinin taşınmadığını söyler. Ağacın
makinesinin yanıtı: **397'nin 391'i**.

## Her yetenek neye yanıt veriyor

| Yetenek | Neye yanıt veriyor |
| --- | --- |
| `Machine` | kullanıcının adı, bilgisayarın adı, kabuğun adı, programın yolu, sistemin sürümü, kullanıcının dili, makinenin klasörleri, programların klasörü, Windows'un klasörü, sürücüler ile etiketleri ve seri numaraları, kayıt defteri, boşta kalma süreleri, iş parçacığının numarası, tepsinin simgesi |
| `Windows` | pencerelerin başlıkları, sınıfları, yerleri, boyutları, birinin süreci, odağın penceresi, bir yerdeki pencere, birinin etkinliği, birinin her zaman üstte olması, bir pencerenin denetimleri, betiğin pencereleri |
| `Keyboard` | metnin yazılması, bir tuşa basılması, bir tuşun durumu, kilitlerin durumu, kilitlerin ışığı, klavyenin düzeni |
| `Pointer` | tıklama, düğmeler, hareket, imlecin yeri, imlecin biçimi, imlecin kırpılması |
| `Screen` | ekranın yakalanması, bir pikselin rengi, ekranın boyutu, ölçeği, monitörler ve çalışma alanları, hareket eden pencere, makinenin ipucu |
| `Processes` | süreçlerin ailesi, bir programın çalıştırılması, birinin başlatılması, betiğin içine yazdığı çalıştırma, makinenin ortamı |
| `Files` | okuma, yazma, kopyalama, taşıma, silme, klasörler, öznitelikler, zamanlar, `.ini`, dosyaların listesi, yol, çöp kutusu, kısayollar |
| `Clipboard` | makinenin metninin okunması ve yazılması |
| `Timers` | zamanlayıcılar ağacın kendileridir: masaüstü onları devralmaz |
| `Hotkeys` | bir tuş birleşiminin kaydı ve tetiklenenler |
| `Native` | makinenin bir kütüphanesinin bir fonksiyonunun çağrılması |
| `Com` | makinenin kayıt defterinin sınıfları, yaptığı nesneler, onların arayüzleri, onların değerleri ve birinin metotları |
| `Sound` | bip, bir dosyanın çalınması, ses aygıtlarının adları, bir aygıtın ses düzeyi ve sessiz olup olmadığı; aygıtlar makinenin COM'udur |
| `Dialogs` | betiğin girdi kutusu; dosya seçicileri makinenin kabuğudur |
| `Network` | makinenin adresleri ve bir dosyanın indirilmesi |
| `Pictures` | bir resmin yüklenmesi ve ekranda bir resmin aranması |

## Ölçümler

Ölçümü olmayan bir kural bir görüştür. Bunlar ağacın makinesinin ölçümleridir
ve arka ucun yanıtları onları taşır:

- **Makinenin ortak denetimleri yanıt vermiyor.** Ağaç görünümünün sınıfı
  makinenin sınıfıdır -- `SysTreeView32` -- ve mesajları yanıt vermiyor:
  makinenin başarısızlığı 6 sayısıdır. Aynısı liste görünümü (`SysListView32`)
  ve sekme (`SysTabControl32`) için de geçerlidir. Sistemin kütüphanesinde olan
  denetimler -- düğme, düzenleme, liste kutusu ve birleşik kutu -- yanıt verir
  ve betiğin ağacı onlarla kurulur.

- **Makine COM sınıflarını yapar.** Dosya seçicisinin sınıfı makinenin kayıt
  defterindedir --
  `HKEY_CLASSES_ROOT\CLSID\{DC1C5A9C-E88A-4DDE-A5A1-60F82A20AEF7}` -- ve
  makine onu yapar, farklı kaydet seçicisini de
  (`{C0B4E2F3-BA21-4773-8DBA-335EC946EB8B}`). Ağaç ikisini de uzun süre
  `0x80040154` (REGDB_E_CLASSNOTREG) sayısıyla reddediyordu ve ret ağacın kendi
  retiydi: sınıfın numarasının onuncu baytı, makinede `0xA1` iken `0x1A`ydı.
  Baytlar `comdlg32.dll`in kendi sınıf tablosunda ölçüldü; orada dosya
  seçicisinin sınıfı dördün ilkidir.

- **COM'un apartment'ı iş parçacığına aittir.** Ağaç, apartment'ı bir kez bütün
  program için, nesneyi yapan iş parçacığı olmayan bir iş parçacığında aldığı
  için `0x800401F0` (CO_E_NOTINITIALIZED) sayısıyla reddediyordu. Apartment'ı onu
  isteyen iş parçacığı alır ve `0x800401F0` retti ortadan kalktı (ağacın
  makinesinde ölçüldü).

- **Programın mimarisi, COM'un bir rettinin nedeni değildir.** Otuz iki bitlik
  program ve altmış dört bitlik program aynı sınıfları aynı sayılarla reddeder
  ve makine onları bir C programında, bir Rust programında ve bir C#
  programında aynı şekilde reddeder: karar veren sınıfın numarasıdır, mimari
  değil (ağacın makinesinde ölçüldü).

- **Makine, kendi kabuğunun sınıfını yapar.** `CLSID_Shell` sınıfı
  (`{13709620-C279-11CE-A49E-4445-5354-0000}`, *Shell Automation Service*)
  makinenin kayıt defterindedir ve sade bir program onu yapar. Ağaç o numaranın
  iki baytını yanlış taşıyordu -- son dördün beşincisi ve altıncısı, makinede
  `0x53, 0x54` iken `0x35, 0x40`tı -- ve makine onu `0x80040154` sayısıyla
  reddediyordu. Ağacın baytları, kayıt defteri anahtarının *adından*
  (`{13709620-C279-11CE-A49E-444553540000}`) okunuyordu ve bir ad bir metindir:
  onun yazıya geçirilmesi ağacın işidir ve makine gerçeği kendi tablosunda
  tutar.

- **Kabuğun sınıf tablosu, gerçeğin olduğu yerdir.** Makinenin `shell32.dll`i,
  hizmet ettiği sınıfların bir tablosuna sahiptir ve kabuğun sınıfı onların otuz
  dördüncüsüdür. Makinenin `DllGetClassObject`unun (kuna ile) derlemesi, o
  tablonun nasıl okunduğunu söyler: her girdi numarasının işaretçisini `+0x10`da
  tutar ve karşılaştırma bayt bayttır. Otuz dördüncü girdi
  `20 96 70 13 79 C2 CE 11 A4 9E 44 45 53 54 00 00`dır -- ve program numarayı
  kendininkisi yerine tablonunkini geçirdiğinde makinenin yanıtı budur.

- **Makinenin kısayolları, makinenin kabuğu tarafından yapılır.** Bağlantının
  sınıfı, makinenin `shell32.dll`i tarafından sade bir programa hizmet edilir ve
  kabuğun yaptığı dosya, makine tarafından kendisine verilen alanlarla geri
  okunur (ağacın makinesinde ölçüldü).

- **Sesin aygıtları makinenin COM'udur ve makinenin çalan altısı, kaydeden
  altısı vardır** (ağacın makinesinde ölçüldü). Onların sınıfı *MMDeviceEnumerator
  class* --
  `HKEY_CLASSES_ROOT\CLSID\{BCDE0395-E52F-467C-8E3D-C4579291692E}` -- ve makine
  onu yapar. Bir aygıtın adı onun `PKEY_Device_FriendlyName` özelliğidir
  ("Speakers", "Microphone", "Realtek Digital Output") ve ses düzeyi ile sessizi
  `IAudioEndpointVolume`un master'ıdır.

- **Aygıtların sayısı, çağıranın verdiği bir yerden gelir.**
  `IMMDeviceCollection::GetCount`, makinenin bir sayısıyla yanıtlar ve sayıyı
  çağıranın yerine yazar; ağaç onu, sayının kendisiyle yanıtlayan bir metot gibi
  çağırıyordu ve makine sayıyı hiçbir yerin yerine yazıyordu -- ağaç hiçliğin
  bir sayısını okudu ve zinciri kopuk saydı (ağacın makinesinde ölçüldü).

- **Aygıtın biçimi v2.0.33'ünkidir.** Boş adın aygıtı sistemin aygıtıdır, bir
  sayı aygıtın makinenin bütün aygıtlarının listesindeki yeridir ve bir ad, adı
  onunla başlayan ilk aygıttır -- v2'nin karşılaştırması bir önektir ve harf
  durumuna aldırmaz. Biçim v2.0.33'ün kaynağında okunur
  (referans ağacın `source/lib/sound.cpp`) ve ağaç ona uyar.

- **Birçok aygıtın ses düzeyini birden açmak, makinenin sesini kekeletir.** Bir
  aygıtın ses düzeyi ses hizmetinin işidir ve on ikisi birlikte kekeler (ağacın
  makinesinde ölçüldü).
  Aygıt tembeldir: ad sorulduğunda okunur, ses düzeyi sorulduğunda açılır.

- **Kayıt defterinin sınıflarında yürüyüş 130 ms tutar ve ağaç bunu sınıf
  başına bir kez yapıyordu.** Sınıfların ağacında 8016 anahtar vardır. Testler
  onu birçok kez birden, birkaç iş parçacığında istedi ve makine kekeledi.
  Yürüyüş artık bir kez, bir kilidin arkasında yapılır: ilk arama 214 ms tutar,
  geri kalanlar nanosaniye tutar (ağacın makinesinde ölçüldü).

- **Makine COM'un nesnelerini yapar ve sınıflar kendi kayıt defterinin
  sınıflarıdır.** Bir sınıf bir `ProgID` ya da bir `CLSID`in metnidir, bir
  arayüz bir `IID`nin metnidir -- betik söylemediğinde `IDispatch`. Numaralar
  makineden okunur ve asla elle yazılmaz (ağacın makinesinde ölçüldü).

- **Başarısızlığın sözü `FormatMessage`unkidir.** v2 numarayı ve makinenin
  sözünü yazar, ağaç da aynısını yazar: `0x80070057` "The parameter is
  incorrect." ve `0x80040154` "Class not registered" (ağacın makinesinde
  ölçüldü).

- **Bir nesnenin bir metodu, tablodaki yeriyle çağrılır.** Yalnızca nesneyle
  çağrılan metot `AddRef`tir -- tablonun ikincisi -- ve başvuru sayısıyla
  yanıtlar (ağacın makinesinde ölçüldü).

- **Bir ses aygıtının arayüzü bir işaretçidir ve makinede yoksa sıfırdır.**
  `SoundGetInterface`, aygıtın `QueryInterface`ini ve makine reddettiğinde
  `Activate`ini sorar; yanıt işaretçidir ve orada olmayan bir arayüz için
  sıfırdır (ağacın makinesinde ölçüldü).

- **Bir nesnenin sınıfı ve arayüzü makineden gelir.** `ComObjType`, `Name` ve
  `IID` için `IDispatch`in tür bilgisini, `Class` ve `CLSID` için sınıfın
  bilgisini -- ki onu makinenin tür kütüphanesi verir -- sorar (ağacın
  makinesinde ölçüldü). `Scripting.FileSystemObject` nesnesi
  `{2A0B9D10-4B87-11D3-A97A-00104B365C9F}` arayüzünü ve
  `{0D43FE01-F093-11CF-8940-00A0C9054228}` sınıfını taşır; ikisi de bu
  makinenin kayıt defterinin numaralarıdır.

- **Bir nesnenin bir üyesi makinenin `IDispatch`idir.** Ad `GetIDsOfNames`e,
  numara `Invoke`a gider; argümanlar ters gelir -- sonuncusu önce -- ve bir
  yazma değerini eksi üçün `DISPID_PROPERTYPUT`u ile adlandırır. Yanıt makinenin
  bıraktığı `VARIANT`tır ve belleği makine sahiplenir (ağacın makinesinde
  ölçüldü: `o.readyState` dört verir, `o.async := true` bir geri verir,
  `o.loadXML` bir verir). Boş `DISPPARAMS`, `MSXML2.DOMDocument`u düşürür:
  argüman olmasa bile makine gerçek bir tane ister.

- **Bir nesnenin olayları, betiği makinenin çağrısına taşır.** `ComObjConnect`,
  makinenin tür kütüphanesinde nesnenin sınıfında yürür, bayrakları varsayılan
  ve kaynak olan uygulamayı alır -- bir ve iki, üç --, o arayüzün numarasının
  bağlantı noktasını bulur ve `sink`i onun `Advise`ine verir. `sink`, yığın
  üzerinde yapılmış bir `IDispatch`tir; `Invoke`u üyenin adını olaylar
  arayüzünün tür bilgisinden alır ve olayı, masaüstünün betiğin deyimleri
  arasında ve `Sleep`in içinde okuduğu kuyruğa koyar. Ağacın makinesinde uçtan
  uca ölçüldü: `MSXML2.DOMDocument` nesnesi `onreadystatechange`i `sink`e
  ateşler ve betiğin `Eonreadystatechange` fonksiyonu çalışır -- bağlantının
  öneki ve üyenin adı -- olayın kaynak nesnesi parametresiyle. Makine, `sink`in
  olaylar arayüzünü, türlerin sayısını ve onların tür bilgisini yanıtlamasını
  ister: bunlar reddedilirse nesne hiçbir şey çağırmaz. Ağaçta tablonun bir
  metodunun okunması bir başvuru eksikti -- nesnenin alanını metodun adresi
  olarak alıyordu -- ve makinenin olayı sessizlikte kayboldu.

- **Bağlantının arayüzlerinin numaraları bu makinenin numaralarıdır, başlık
  dosyalarının değil.** Makinenin kayıt defteri `{B196B283-...}`ı
  `IProvideClassInfo`, `{B196B284-...}`ü `IConnectionPointContainer` ve
  `{B196B286-...}`yı `IConnectionPoint` olarak adlandırır ve makinenin nesneleri
  bu numaralar için `QueryInterface`i yanıtlar (ağacın makinesinde ölçüldü).
  Ağaç onları makineden okur;
  ezberden elle yazdığı numaralar başka bir aileydi ve makine hepsini reddetti.
- **Sistemin sürümü** `10.0.26300`tür ve bilgisayarın adı `RAPHAEL`tir:
  çalıştırıcı makineyi gerçekten yanıtlar.

- **İmlecin hızı ve gecikmesi betiğin ayarlarıdır.** `SetDefaultMouseSpeed` ve
  `SetMouseDelay`, v2.0.33 kaynağının `g->DefaultMouseSpeed` ve
  `g->MouseDelay` değerlerini taşır ve ağaç aynısını korur: ağacın makinesi
  `SendInput` ile gönderir ve kaynak, `SendInput`un iki ayarı da yok saydığını
  söyler -- "Mouse speed (aSpeed) is ignored for SendInput/Play mode: the mouse
  always moves instantaneously" ve `DoMouseDelay()` "Inserts delay for all modes
  except SendInput, for which it does nothing" (`source/keyboard_mouse.cpp`).
  Ağacın makinesinde ölçüldü: `SetDefaultMouseSpeed(5)` `2` yanıtlar ve
  `SetMouseDelay(20)` `10` yanıtlar -- v2'nin varsayılanları -- ve hızı 3 olan
  bir `MouseMove` birden hareket eder.

- **Bir sürücünün etiketi makine tarafından yazılır.** `DriveSetLabel`,
  sürücünün kökünün `SetVolumeLabelW`sidir ve boş etiket metnin boş
  işaretçisidir -- makinenin bir etiketi kaldırma biçimi. Ağacın makinesinde
  ölçüldü: orada olmayan bir sürücü kendi sözüyle yanıtlar, "(3) The system
  cannot find the path specified."

## Gerekçe taşıyan retler

Ağacın kuralları: bir ret bir gerekçe taşır, asla `false` taşımaz.

Geriye kalan retler beştir ve her biri neyin eksik olduğunu söyler:

- `WindowsRead`in `control_get_items` ve `control_get_choice`i ile
  `WindowsChange`in `control_choose_index`i -- başka bir programın penceresinin
  liste biçimli bir denetimi, öğeleri yerine boş olanı yanıtlar;
- `WindowsChange`in `menu_add_rtl` ve `menu_show_wait`i -- sağdan sola bir
  menünün bu iki işlemi henüz yazılmadı.

Joystick taşınıyor: durumu `winmm.dll`den (`joyGetPosEx`) gelir ve `winmm`in
tanımadığı denetleyici -- modern olanların 165 hatası -- `XInputGetState`
(`xinput1_4.dll`, `xinput1_3.dll`, `xinput9_1_0.dll`) üzerinden okunur. İkisinden
de olmayan, boş metni yanıtlar.

Makinenin ipucu, posta ve sürücüler taşınıyor: `tooltip_show` kendi penceresini
yapar, `send_mail` `TcpStream` üzerinden SMTP konuşur ve
`drive_eject`/`lock`/`unlock`/`retract` `DeviceIoControl` üzerinden gider.

## Alt sınır

- Ağacın makinesi Windows 11'dir (`10.0.26300` sürümü).
- CI'ın geçidi bütün çalışma alanını otuz iki bitlik Windows
  (`i686-pc-windows-msvc`) için derler ve Linux kutusunun geçidi ağacın
  testlerini, clippy'sini ve biçimini çalıştırır.
- Çalıştırıcı ve masaüstünün testleri, altıncı sürümün ortak denetimlerinin
  manifestini taşır: eskilerin ağaç görünümü yalnızca eski dili konuşur ve bir
  betiğin metinleri geniştir. Manifest `ahk.manifest` dosyasındadır ve
  çalıştırıcının ile masaüstünün derleme betikleri onu Microsoft'un
  bağlayıcısına verir.
