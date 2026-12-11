# SIMD neyi iyileştirir, neyi iyileştirmez

| [English](../simd.md) | [Español](../es/simd.md) | [Português (Brasil)](../pt-BR/simd.md) | [Français](../fr/simd.md) | [Italiano](../it/simd.md) | [Polski](../pl/simd.md) | [Türkçe](simd.md) | [Deutsch](../de/simd.md) | [Русский](../ru/simd.md) | [日本語](../ja/simd.md) | [中文（简体）](../zh/simd.md) | [繁體中文](../zh-Hant/simd.md) | [한국어](../ko/simd.md) |

Language: Türkçe


Ağaçta **elle yazılmış SIMD intrinsics yoktur**. Bir SIMD derlemesinden gelen
her kazanç iki yerden gelir: sıkı bir döngüyü vektör komutlarına çeviren LLVM
otomatik vektörleştiricisi ve standart kütüphanenin kendi vektörleştirilmiş
ilkelleri (`str::find` arkasındaki bayt araması, `memcpy`/`memmove`, UTF
dönüşümleri). Bir SIMD derlemesi bunları CPU tabanını yükselterek açar; yeni
bir kod yolu eklemez.

Derlemelerin yaptığı şudur:

| Derleme | Bayraklar | Nerede |
|---|---|---|
| CI `simd` işi | `x86-64-v2` / `v3` / `v4`, `neoverse-n1`, `apple-m1` | `.github/workflows/ci.yml` |
| AUR `ahk-git` | `-C target-cpu=native` (kullanıcının makinesinde derlenir) | `packaging/aur-git/PKGBUILD` |
| Nix `ahk-simd` | `x86-64-v3` / `neoverse-n1` / `apple-m1` (yeniden üretilebilir) | `flake.nix` |

Düz `ahk` paketi taşınabilir taban olarak kalır (`x86-64`, yalnız SSE2); SIMD
derlemeleri isteğe bağlıdır ve taşınabilirliği hıza değişir. `v2` SSE4.2/popcnt
ekler, `v3` AVX2/FMA/BMI2 ekler, `v4` AVX-512 ekler; ARM'de NEON tabanı zaten
açıktır ve adı anılan CPU'lar daha geniş uzantıları ekler.

Aşağıdaki bölümler, sıcak yolu vektörleştiricinin genişletebileceği bir döngü
olan fonksiyonları ve onu barındıran dosyayı adlandırır. Kazanç bir ölçüm
değil, bir şekildir: veriye bağlıdır (ASCII metin vektörleşir; astral
karakterlerden oluşan bir dize vektörleşmez, çünkü bir `char` dört bayttır ve
döngü baytların değil kod noktalarının üzerindedir).

- [Metin arama ve değiştirme](#metin-arama-ve-değiştirme)
- [Metin tarama ve harf durumu](#metin-tarama-ve-harf-durumu)
- [Kodlamalar](#kodlamalar)
- [Koleksiyonlar ve bellek taşımaları](#koleksiyonlar-ve-bellek-taşımaları)
- [Ekran](#ekran)
- [SIMD'in iyileştirmediği şeyler](#simdin-iyileştirmediği-şeyler)

---

## Metin arama ve değiştirme

`InStr`, `StrReplace`, `StrSplit` (ve `ks` uzantılarının `find`'i) hepsi
`find_in_sense` (`crates/ahk/src/builtins.rs`) üzerinden geçer. Büyük/küçük
harfe duyarlı anlamda bu `text.find(needle)`dır — standart kütüphanenin iki
yönlü alt dize araması; içindeki bayt karşılaştırması `core`un
vektörleştirilmiş `memchr` tarzı taramasıdır. Bir SIMD tabanında bu tarama bir
seferde bir bayt yerine 16/32 bayt okur, bu yüzden kazancın göründüğü yer,
nadir bir iğne içeren uzun bir samanlıktır.

Büyük/küçük harfe duyarsız anlamlar `find_ignoring_case` üzerinden geçer; bu,
metin üzerinde katla-ve-karşılaştır döngüsüdür. Vektörleştiricinin ASCII
dizileri için genişletebileceği bir döngüdür, ama katlama her karakterin harf
durumuna göre dallanır, bu yüzden kazanç duyarlı yoldan daha küçüktür.

`StrReplace`, aramanın kalan metin üzerindeki halini her değiştirme başına bir
kez yineler, bu yüzden aramanın kazancını isabet sayısıyla çarpılmış olarak
devralır.

## Metin tarama ve harf durumu

`StrLen`, `Trim`, `LTrim`/`RTrim`, `StrLower`/`StrUpper` ve `StrSplit`ın
ayırması, bir dizenin karakterleri veya baytları üzerinde taramalardır
(`crates/ahk/src/builtins.rs`). `Trim`in boşluk sınaması ve ASCII harf
katlaması, vektörleştiricinin genişlettiği bayt yüklemleridir; `StrLen`in bir
UTF-8 dizesi üzerindeki sayımı, ASCII dizilerinde genişleyen (karakter başına
bir bayt) ve çok baytlı dizilerde skalere geri dönen bir çözme döngüsüdür.

## Kodlamalar

UTF-8 ↔ UTF-16 dönüşümleri (`crates/ahk/src/text16.rs` ve dosya katmanının
kodlama/kod çözmesi `crates/ahk/src/files.rs`) kod birimleri üzerinde
döngülerdir. ASCII hızlı yolu — 0x80'in altındaki birimlerden oluşan bir dizi —
vektörleştiricinin bir paketleme/açma komutuna çevirdiği genişleterek/daraltarak
kopyalamadır, bu yüzden çoğunlukla ASCII olan bir dosyayı okumak ve yazmak, bir
SIMD derlemesinin karşılığını verdiği yerdir. `text16.rs`in surrogate işlemesi
(tek başına bir surrogate'i temsil eden özel kullanım alanı) birim başına bir
dallanmadır ve skaler kalır.

## Koleksiyonlar ve bellek taşımaları

`Array.Clone`, `Array`in dilimi, `Join` ve `Array`/`Map` tablolarının büyümesi,
`Value` vektörlerini `memcpy`/`memmove` ile taşır; bunlar, adı anılmaya değer her
tabanda SIMD'dir. `Sort` (`crates/ahk/src/builtins.rs`) bir karşılaştırma
sıralamasıdır: karşılaştırmaların kendisi skalerdir, ama öğelerin taşınması ve
sıralama anahtarının çıkarılması (öğe başına bir metin veya bir sayı) yukarıdaki
vektörleştirilmiş taşımaları ve metin taramalarını kullanır. `Map` bir
`BTreeMap`tir, bu yüzden aramaları bir SIMD hash değil, karşılaştırma
ağaçlarıdır.

## Ekran

`PixelSearch` ve `PixelGetColor`, yakalama tamponunu okur ve pikselleri
karşılaştırır (`crates/ahk/src/pictures.rs` ve masaüstünün ekranı). Bir bölge
üzerinde arama, bir hedef renge karşı bir toleransla piksel başına
karşılaştırmadır — vektörleştiricinin genişlettiği, tampon üzerinde bir döngü;
bu yüzden dar toleranslı büyük bir bölge, ekranın SIMD durumudur. Yakalamanın
kendisi ağacın değil makinenindir (`grim`, `XGetImage`, `BitBlt`) ve
bayraklarla değişmez.

## SIMD'in iyileştirmediği şeyler

Geri kalanı hakkında dürüstlük:

- **Yorumlayıcı.** Bir deyimin dağıtımı, ayrıştırma, bir ifadenin
  değerlendirilmesi dallanan ağaç yürüyüşleridir, veri paralel döngüler değil.
  Bir SIMD derlemesi çok sayıda küçük deyimden oluşan bir betiği
  hızlandırmaz.
- **Skaler matematik.** `Abs`, `Floor`, `Ceil`, `Round`, `Mod`, `Sqrt`, `Sin`,
  `Cos`, `Log`, `Exp` (`crates/ahk/src/math.rs`) her seferinde tek bir sayı
  üzerinde işler; aşkın olanlar libm çağrılarıdır. Vektörleştirilecek bir dizi
  matematiği yoktur, bu yüzden bir betik onları vektörleştiricinin görebileceği
  sıkı bir döngüde beslemedikçe kazanç yoktur.
- **`Map` aramaları.** Bir `BTreeMap` bir karşılaştırma ağacıdır; hash yok,
  SIMD yok.
- **`Format`ın sayı → metin dönüşümü.** `format_integer`/`format_float`
  (`crates/ahk/src/builtins.rs`, `crates/ahk/src/float_text.rs`) rakam
  çıkarması sayı başına kısa bir skaler döngüdür; tek bir sayının genişliği
  vektörleştirmek için çok küçüktür.
- **Astral ağırlıklı her şey.** `char` üzerinde bir döngü, dört baytlık kod
  noktaları üzerinde bir döngüdür; vektörleştiricinin bayt hileleri ASCII hızlı
  yoluna uygulanır, emoji dizisine değil.

Yani SIMD derlemesi, çok bayt taşıyan betikler için kazançtır — uzun metin
araması veya değiştirmesi, çoğunlukla ASCII dosyaların okunması veya yazılması,
büyük dizilerin kopyalanması veya sıralanması, büyük piksel bölgeleri — ve
çoğunlukla denetim akışı ve skaler aritmetik olan betikler için etkisizdir. CI
`simd` işi tabanları derler ve test eder, böylece bu yollardan herhangi birindeki
bir gerileme yakalanır; döngünün veremeyeceği bir hızlanma iddia etmez.
