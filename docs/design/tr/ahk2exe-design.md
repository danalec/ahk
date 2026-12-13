# Doğrudan Rust ile Derlenen Ana Hat `ahk2exe`

| [English](../ahk2exe-design.md) | [Español](../es/ahk2exe-design.md) | [Português (Brasil)](../pt-BR/ahk2exe-design.md) | [Français](../fr/ahk2exe-design.md) | [Italiano](../it/ahk2exe-design.md) | [Polski](../pl/ahk2exe-design.md) | [Türkçe](ahk2exe-design.md) | [Deutsch](../de/ahk2exe-design.md) | [Русский](../ru/ahk2exe-design.md) | [日本語](../ja/ahk2exe-design.md) | [中文（简体）](../zh/ahk2exe-design.md) | [繁體中文](../zh-Hant/ahk2exe-design.md) | [한국어](../ko/ahk2exe-design.md) |

Language: Türkçe


Bu belge, **ana hat AutoHotkey (v2.0.33 ve v1.1.37.02)** için Rust'a özgü bir
`ahk2exe` derleyicisinin ve paketleyicisinin (`crates/ahk-exe`, `ahk --compile`
üzerinden ya da bağımsız bir `ahk2exe` ikili dosyasıyla çağrılır) tasarımını
belirtir.

Birincil amaç, eski `Ahk2Exe.ahk` betiğini ve harici `.bin` stub boru hattını,
ana hat AutoHotkey betiklerini Windows, Linux, macOS ve FreeBSD genelinde
doğrudan bağımsız yerel çalıştırılabilir dosyalara derleyen tek bir Rust araç
zinciriyle değiştirmektir — hem **doğrudan Rust AOT derlemesini**
(`rustc`/`cargo` ile derlenen, ayıklanmış yerel ikili dosyalar) hem de
**anında saf Rust paketlemeyi** (araç zinciri gerektirmeyen tek dosyalı ikili
dosyalar) destekler.

> **Kapsam notu.** 1'den 5'e kadar olan bölümlerdeki her şey **ana hat
> AutoHotkey v2.0.33 ve v1.1.37.02**yi hedefler (`--dialect=v2` ve
> `--dialect=v1`, ayrıca `v2.1` ve `ks`). İsteğe bağlı AHK_H paketleme
> uzantıları (`ResDllCreate`, `BinRun`, `DynaRun`, `LIB\*.AHK` gömme)
> [§6](#bölüm-6-paylaşılan-pe-altyapısı-ve-isteğe-bağlı-ahk_h-uzantıları)
> bölümünde kısaca ele alınır; böylece aynı PE ve süreç ilkellerini yeniden
> kullanırlar ve ana hat lehçelerine sızmazlar.

---

## Bölüm 1: Mevcut durum ve gerekçe

Ağaç zaten [`crates/ahk-cli/src/compile.rs`](../../../crates/ahk-cli/src/compile.rs)
içinde asgari bir paketleyici taşır: `ahk --compile script.ahk`, `#Include`
yönergelerini çözer, çalışan `ahk` çalıştırılabilir dosyasını kopyalar ve sonuna
bir kuyruk ekler (`\n;ahk-compiled-script-v1\n` + ad + kaynak). Başlangıçta
`ahk` kendini kuyruk için tarar ve gömülü betiği çalıştırır.

Bu prototip bağımsız teslimi kanıtlar, ama ana hat `ahk2exe` kullanıcılarının
beklediği şeyler eksiktir:

1. **Doğrudan Rust AOT derlemesi yok** — her derlenmiş ikili dosya, beş satırlık
   başsız bir yardımcı program için bile `ahk-cli` çalışma zamanının tamamını
   (MCP sunucusu, Window Spy, bütün lehçeler, GUI/COM/FFI/ses arka uçları)
   taşır.
2. **`A_IsCompiled` / `FileInstall` gömme yok** — `FileInstall`, derlenmiş ikili
   dosyadan paketlenmiş varlıkları çıkaramaz ve derlenmiş çalıştırılabilir
   dosyalar her argümanı `A_Args` / `%1%..%n%` değerine iletmek yerine hâlâ
   çalıştırıcının CLI bayraklarını ayrıştırır.
3. **`;@Ahk2Exe-*` derleyici yönergeleri yok** — simgeler (`SetMainIcon`), sürüm
   bilgisi (`SetVersion`, `SetDescription`, `SetCompanyName`, `SetCopyright`),
   özel kaynaklar (`AddResource`), manifest seçenekleri (`UpdateManifest`), alt
   sistem değiştirme (`ConsoleApp`) ve koşullu derleme blokları
   (`IgnoreBegin`/`IgnoreEnd`) yok sayılır.
4. **Yerel Windows PE kaynak enjeksiyonu yok** — Windows Explorer simgeleri,
   sürüm özellikleri, UAC manifestleri ve `>AUTOHOTKEY SCRIPT<`, sonuna eklenen
   bir dosya kuyruğunda değil PE `.rsrc` bölümünde yaşar.

---

## Bölüm 2: Mimariye genel bakış

`crates/ahk-exe`, **paylaşılan bir ana hat ön ucuna** ve **birbirinin yerine
geçebilen iki arka uca** (Mod A ve Mod B) ayrılır:

```text
  script.ahk (+ #Include / Lib\ / FileInstall assets / ;@Ahk2Exe-* directives)
                                     │
                                     ▼
  ┌──────────────────────────────────────────────────────────────────────┐
  │                 crates/ahk-exe :: Mainline Frontend                  │
  │  1. Dialect detection (#Requires / --dialect=v2|v1|v2.1|ks)          │
  │  2. Directive scanner (mainline ;@Ahk2Exe-* comments & Ignore blocks)│
  │  3. Static #Include / #IncludeAgain / Lib\ resolver                  │
  │  4. AST parse (crates/ahk::parse_with) & capability analysis         │
  │  5. Static FileInstall & AddResource asset collector                 │
  └───────────────────┬──────────────────────────────┬───────────────────┘
                      │                              │
        --mode=aot    ▼                --mode=pack   ▼
  ┌───────────────────────────────────┐ ┌────────────────────────────────┐
  │  Mode A: Direct Rust AOT Backend  │ │  Mode B: Pure-Rust Packer      │
  │  • Generates tiny Rust main crate │ │  • Zero rustc/cargo required   │
  │  • Tree-shakes Cargo features     │ │  • Copies prebuilt runner stub │
  │    from AST capability graph      │ │  • Windows PE: rewrites .rsrc  │
  │  • Embeds script, FileInstall &   │ │    (>AUTOHOTKEY SCRIPT<, icon, │
  │    resources via include_bytes!   │ │    version info, manifest)     │
  │  • Emits Windows .rc/res + LTO    │ │  • Unix ELF/Mach-O: appends    │
  │  • Invokes cargo/rustc directly   │ │    checksummed Bundle v2 tail  │
  └───────────────────────────────────┘ └────────────────────────────────┘
```

### Modun seçimi

| Ölçüt | Mod A (`--mode=aot`, doğrudan Rust) | Mod B (`--mode=pack`, saf Rust paketleme) |
|---|---|---|
| Gereken derleme araç zinciri | `rustc` + `cargo` (hedef std/bağlayıcı) | Yok (`ahk`nın çalıştığı her yerde çalışır) |
| Derleme gecikmesi | Saniyeler (önbelleğe alınmış çalışma alanı bağımlılıkları) | Milisaniyeler (< 50 ms) |
| İkili dosya boyutu | Asgari (yalnızca kullanılan özellikler + LTO + strip) | temel çalıştırıcı stub'ının boyutu + yük |
| Başlangıç gecikmesi | En hızlı (isteğe bağlı önceden derlenmiş AST/IR, sıfır kullanılmayan başlatma) | Hızlı (gömülü yükü bir kez okur) |
| Çapraz derleme | Kurulu her Rust hedef üçlüsü | Bir Windows temel stub'ı verildiğinde Linux/macOS'tan Windows PE `.exe` çapraz paketler |
| En uygun olduğu yer | Dağıtım ikili dosyaları, küçük CLI'lar, sıkılaştırılmış sürümler | Anında yerel derlemeler, Rust'sız CI, hızlı yineleme |

CLI, açıkça istendiğinde (ya da `ahk2exe` AOT araç zinciri entegrasyonuyla
derlendiğinde) `--mode=aot`u varsayılan alır ve `--mode=pack` geçirildiğinde ya
da Rust araç zinciri yoksa temiz biçimde `--mode=pack`e geri döner.

---

## Bölüm 3: Ana hat ön ucu (`crates/ahk-exe`)

### 3.1 CLI arayüzü (ana hat `Ahk2Exe` ile uyumlu)

Hem geleneksel `Ahk2Exe` anahtarları hem de modern `ahk` bayrakları kabul
edilir:

- `/in <script.ahk>` (ya da konumsal `<script.ahk>`) — girdi betiği.
- `/out <target.exe>` (ya da `-o <path>`) — çıktı çalıştırılabilir dosyasının
  yolu.
- `/icon <app.ico>` (ya da `--icon <path>`) — ana çalıştırılabilir dosyanın
  simgesi.
- `/base <base.exe>` (ya da `/bin <base.bin>`) — Mod B paketleme için temel
  stub.
- `/compress 0|1|2` — yük sıkıştırma (Mod B paket sıkıştırması / isteğe bağlı
  harici paketleyici kancası; `0` = yok, `1` = paket içinde deflate/zlib).
- `/silent [verbose]` — etkileşimli iletişim kutularını bastır ve tanılamayı
  stderr'e yazdır.
- `--dialect=v2|v1|v2.1|ks` — `#Requires` otomatik algılamasını geçersiz kıl.
- `--mode=aot|pack` — doğrudan Rust AOT derlemesini saf Rust paketlemeye karşı
  seç.
- `--target=<triple>` — Mod A için hedef üçlü (ya da Mod B için eşleşen stub
  araması).
- `--console` — konsol alt sistemini zorla (`;@Ahk2Exe-ConsoleApp` ile eşdeğer).

### 3.2 `;@Ahk2Exe-*` yönerge desteği

Ön uç, son paketlemeden önce yorumları tarar ve ana hat AutoHotkey derleyici
yönergelerine uyar:

| Yönerge | `crates/ahk-exe` içinde ana hat semantiği |
|---|---|
| `;@Ahk2Exe-IgnoreBegin` / `;@Ahk2Exe-IgnoreEnd` | Derlerken içine alınan satırları çıkar (yalnızca derlenmemiş çalışmalarda bulunur). |
| `;@Ahk2Exe-Keep` | Yorumu yalnızca derlenmiş çıktıda, izleyen satır(lar)da kaldır. |
| `;@Ahk2Exe-SetMainIcon [file.ico]` | Ana `RT_GROUP_ICON` / `RT_ICON`u (Windows) ya da paket üst verisini (Unix) ayarla. |
| `;@Ahk2Exe-ConsoleApp` | Windows alt sistemini `windows`tan `console`a çevir (Mod A'da `#![windows_subsystem]` atlanır; Mod B `OptionalHeader.Subsystem`ı `2`den `3`e çevirir). |
| `;@Ahk2Exe-AddResource [*type] file [, name]` | `.rsrc` (Windows) ve paket tablosuna (platformlar arası) ek bir kaynak göm. |
| `;@Ahk2Exe-SetName`, `SetDescription`, `SetVersion` / `SetFileVersion`, `SetProductVersion`, `SetCopyright`, `SetCompanyName`, `SetOrigFilename`, `SetInternalName`, `SetLegalTrademarks`, `SetProp` | Windows `VS_VERSIONINFO` (`RT_VERSION`) kaynağını ve derlenmiş üst veriyi doldur. |
| `;@Ahk2Exe-UpdateManifest [requireAdmin] [, name] [, version] [, uiAccess]` | `RT_MANIFEST` üret ya da yamala (PerMonitorV2 DPI + Common Controls v6 + UAC yürütme düzeyi). |
| `;@Ahk2Exe-Bin` / `;@Ahk2Exe-Base` | Temel stub'ı (Mod B) ya da hedef mimari ipucunu (Mod A) seç. |
| `;@Ahk2Exe-Let Name = Value` / `;@Ahk2Exe-Obey` | Sürüm/yol yönergeleri için derleme zamanı değişken değiştirmesi (`%U_Name%`). |
| `;@Ahk2Exe-PostExec cmd` | İsteğe bağlı derleme sonrası komut (güvenilmeyen betikler için isteğe bağlı / `--no-post-exec` altında devre dışı). |

### 3.3 `#Include`, standart `Lib\` ve statik `FileInstall`

1. **Include ve kütüphane paketleme**: [`crates/ahk-cli/src/includes.rs`](../../../crates/ahk-cli/src/includes.rs)
   dosyasını, `#Include`, `#IncludeAgain` ve üç ana hat AutoHotkey kütüphane
   klasöründen (`A_ScriptDir\Lib\`, `My Documents\AutoHotkey\Lib\` ve
   `A_AhkDir\Lib\`) otomatik dahil edilen fonksiyonları resmî öncelik sırasıyla
   satır içine alacak biçimde genişletir; çalışma zamanı hata satır
   numaralarının doğru olması için `#Include` satır haritalarını korur.
2. **Statik `FileInstall` toplama**: her `FileInstall(Source, Dest [,
   Overwrite])` çağrısı (v2) ya da `FileInstall, Source, Dest [, Overwrite]`
   komutu (v1) için ayrıştırılmış AST'de (`crates/ahk`) yürür. Ana hat
   AutoHotkey kurallarına uyar:
   - `Source` derleme zamanı sabit bir dize olmalıdır (`Source` içindeki
     değişkenler, resmî `Ahk2Exe` gibi, derleme zamanı hatası olarak tanılanır).
   - Her benzersiz `Source` yolu, onu bildiren betiğin dizinine göre çözülür,
     derleme zamanında bir kez okunur ve derlenmiş pakette kanonik anahtarının
     altında saklanır.

---

## Bölüm 4: Mod A — doğrudan Rust AOT derlemesi

Mod A, ana hat AutoHotkey betiğini doğrudan yerel bir Rust ikili dosyasına
çevirir — `.bin` stub kopyalama yok ve kullanılmayan alt sistemler bağlanmaz.

### 4.1 AST güdümlü Cargo özellik ayıklaması

Rust giriş noktasını üretmeden önce ön uç, ayrıştırılmış `Vec<Stmt>` üzerinde
hızlı bir statik geçiş yaparak bir `CapabilitySet` hesaplar:

| `crates/ahk` / `crates/ahk-box` içindeki özellik bayrağı | Betik şunu kullandığında açılır… |
|---|---|
| `dialect-v1` / `dialect-v2` / `dialect-v21` / `dialect-ks` | Algılanan lehçeyle eşleşen (varsayılan: yalnızca tek hedef lehçe derlenir). |
| `gui` | `Gui`, `Menu`, `MsgBox`, `InputBox`, `FileSelect`, `DirSelect`, `ToolTip`, `TrayTip`, `Progress`, `SplashTextOn`. |
| `input` | `Send*`, `Click`, `Mouse*`, `HotKey`, `Hotstring`, `InputHook`, `GetKeyState`, kısayol tuşu/hotstring etiketleri. |
| `windows` | `Win*`, `Control*`, `Monitor*`, `Pixel*`, `ImageSearch`. |
| `com` | `ComObject`, `ComObj*`, `ComValue`, `ComCall`. |
| `ffi` | `DllCall`, `CallbackCreate`, `NumGet`/`NumPut` harici işaretçi çağrıları. |
| `network` | `Download`. |
| `sound` | `SoundBeep`, `SoundPlay`, `SoundGet*`, `SoundSet*`. |
| `crypto-zip` | Sıkıştırma veya karma uzantıları (düz ana hat betiklerinde devre dışı). |

Betik dinamik çağrı sözdizimi (`%name%(...)` ya da yerleşikler üzerinde yansıma)
kullanıyorsa çözümleyici, çalışma zamanı davranışı asla bozulmasın diye tam ana
hat lehçe yüzeyini ihtiyatlı biçimde açar.

### 4.2 Üretilen Rust crate düzeni

Mod A, kullanıcının önbellek klasörü altında belirlenimci bir derleme dizini
yazar (derlemeler arasında Cargo'nun artımlı yapıt önbelleğini yeniden kullanır,
böylece aynı özellik kümesinin yeniden derlemeleri birkaç saniyede bağlanır):

```text
<cache>/ahk2exe/<hash>/
├── Cargo.toml            # path dep on workspace crates/ahk + crates/ahk-box with tree-shaken features
├── build.rs              # (Windows target) embeds compiled .res (RT_ICON, RT_VERSION, RT_MANIFEST)
└── src/
    ├── main.rs           # minimal entrypoint: constructs CompiledBundle, starts Desktop, runs Runtime
    └── bundle.rs         # static SCRIPT, DIALECT, FILE_INSTALLS (include_bytes!), RESOURCES (include_bytes!)
```

Üretilen `main.rs`in temel özellikleri:

- **Alt sistem denetimi**: `;@Ahk2Exe-ConsoleApp` ya da `--console` etkin
  değilse `#![cfg_attr(windows, windows_subsystem = "windows")]` yayar.
- **Sıfır çalıştırıcı CLI yükü**: `--mcp`, `--spy`, `--surface`, `--compile` ve
  `--check` atlanır; `argv[0]`dan sonraki her işletim sistemi komut satırı
  argümanı doğrudan `Runtime::with_args(...)` içine gider (`A_Args` /
  `%1%..%n%`).
- **Önceden ayrıştırılmış ya da kaynağı gömülü betik**:
  - **Aşama 1 (hemen)**: ön işlenmiş UTF-8 betik kaynağını `include_str!` ile
    (ya da sıkıştırılmış baytları `include_bytes!` ile) gömer, başlangıçta
    `ahk::parse_with` ile bir kez ayrıştırılır.
  - **Aşama 2 (serileştirilmiş AST)**: ayrıştırılmış `Vec<Stmt>`i derleme
    zamanında, `include_bytes!` ile gömülen kompakt bir ikili blob'a
    serileştirir; başlatmada sözlüksel çözümleme/ayrıştırma maliyetini ortadan
    kaldırır ve ikili dosyada düz metin betik gerekmemesini sağlar.
  - **Aşama 3 (isteğe bağlı tipli Rust indirgemesi)**: saf ve yan etkisiz
    fonksiyonları ve sıkı sayı/dize döngülerini doğrudan `src/lowered.rs` içinde
    Rust `fn`lerine indirger; dinamik özellikler (`%var%`, çalışma zamanı
    değerlendirmeli kapanışlar, dinamik COM dağıtımı) için `crates/ahk::Runtime`a
    geri döner.
- **Sürüm profili**: `opt-level = "z"` (`--opt` ile `"s"` / `3`),
  `lto = "thin"`, `codegen-units = 1`, `strip = true`, `panic = "abort"`.

### 4.3 Mod A'da MSVC SDK bağımlılığı olmadan Windows kaynakları

Windows için derlerken (Windows'ta yerel olarak ya da Linux'tan çapraz
derleyerek) `build.rs`, `rc.exe` ya da `windres` **gerektirmez**:
`crates/ahk-exe` içindeki saf Rust kaynak derleyicisini kullanır (`RT_ICON`,
`RT_GROUP_ICON`, `RT_VERSION`, `RT_MANIFEST` ve `RT_RCDATA` için doğrudan
standart COFF `.res` / `.rsrc` bölümleri derler) ve nesneyi/kaynağı
`cargo:rustc-link-arg` ile `rustc`ye verir.

---

## Bölüm 5: Mod B — anında saf Rust paketleme ve çalışma zamanı semantiği

Mod B, `rustc` ya da `cargo` gerektirmeden bir betiği milisaniyeler içinde
derler.

### 5.1 Windows PE `.rsrc` paketleme (saf Rust, platformlar arası)

Win32 `BeginUpdateResourceW` / `UpdateResourceW` işlevlerini çağırmak yerine (ki
bunlar yalnızca Windows ana makinelerinde çalışır), `crates/ahk-exe`,
[`crates/ahk/src/h/pe_write.rs`](../../../crates/ahk/src/h/pe_write.rs) içinde
sunulan aynı temiz oda PE kodlayıcısı üzerine kurulu saf Rust bir PE32 / PE32+
kaynak yazıcısı uygular:

1. Temel çalıştırıcının `.exe` başlıklarını ve var olan `.rsrc` ağacını
   ayrıştırır.
2. Şunları birleştirir/değiştirir:
   - `RT_RCDATA` / `>AUTOHOTKEY SCRIPT<` (paketlenmiş ana hat betiği + lehçe
     başlığı, resmî AutoHotkey'in kaynak adıyla eşleşir),
   - her `FileInstall` varlığı için `RT_RCDATA` / `FILEINSTALL/<key>` girdileri,
   - `;@Ahk2Exe-SetMainIcon` ya da `/icon`dan `RT_ICON` + `RT_GROUP_ICON`,
   - `;@Ahk2Exe-Set*` yönergelerinden `RT_VERSION` (`VS_VERSIONINFO`),
   - `;@Ahk2Exe-UpdateManifest`ten `RT_MANIFEST`,
   - her özel `;@Ahk2Exe-AddResource` girdisi.
3. `.rsrc`i `FileAlignment` / `SectionAlignment`a hizalı olarak yeniden yayar,
   `SizeOfImage`, `DataDirectory[IMAGE_DIRECTORY_ENTRY_RESOURCE]` ve
   (`;@Ahk2Exe-ConsoleApp` ayarlıysa) `OptionalHeader.Subsystem` değerlerini
   günceller ve isteğe bağlı PE sağlama toplamını yeniden hesaplar.

Bu yazıcı saf Rust (`no_std` + `alloc` çekirdeği) olduğundan, **bir Linux ya da
macOS ana makinesi geçerli bir Windows `.exe`si derleyebilir**; doğrudan,
simgeleri, manifestleri ve sürüm üst verisi bozulmamış önceden derlenmiş bir
Windows çalıştırıcı stub'ından.

### 5.2 Unix ELF / Mach-O Bundle v2 kuyruğu

Linux, macOS ve FreeBSD çalıştırılabilir dosyaları için Mod B, var olan
`compile.rs` v1 kuyruğunu **Bundle v2**ye geliştirir:

```text
[ prebuilt runner binary ]
[ Bundle v2 payload:
    magic:        b"\n;ahk-compiled-bundle-v2\n"
    version:      u16 (2)
    flags:        u16 (bit 0 = deflate compressed, bit 1 = console)
    dialect:      length-prefixed UTF-8 ("v2" | "v1" | "v2.1" | "ks" | ...)
    script_name:  length-prefixed UTF-8
    script_bytes: length-prefixed UTF-8 (or deflate stream)
    file_installs: u32 count, each (key: String, bytes: Vec<u8>)
    resources:    u32 count, each (kind: u16/String, name: u16/String, lang: u16, bytes: Vec<u8>)
    crc32:        u32 (over payload body)
    footer_size:  u64 (byte length from magic to end of footer_size)
    footer_magic: b"AHK2EXE2"
]
```

Son 16 baytı (`footer_size` + `footer_magic`) okumak, derlenmiş bir Unix ikili
dosyasının bütün çalıştırılabilir dosyayı bayt bayt taramak yerine paketini
`O(1)` aramayla bulmasını sağlar (`compile.rs` içindeki v1 kuyruğuyla geriye
dönük uyumluluğu korurken).

### 5.3 Ana hattın derlenmiş çalışma zamanı semantiği (`A_IsCompiled`)

Mod A ya da Mod B ile derlenmiş olsun, derlenmiş bir ana hat çalıştırılabilir
dosyası resmî AutoHotkey sözleşmesini karşılar:

- **`A_IsCompiled`**: derlendiğinde `1` (derlenmemişse v1'de `""` ve v2'de `0`).
- **Betik kimlik değişkenleri**:
  - `A_ScriptFullPath` = `A_AhkPath` = çalışan derlenmiş ikili dosyanın tam
    yolu.
  - `A_ScriptName` = derlenmiş ikili dosyanın dosya adı.
  - `A_ScriptDir` = derlenmiş ikili dosyayı içeren dizin.
- **`FileInstall(Source, Dest [, Overwrite])`**:
  - `A_IsCompiled` doğruyken `Source`u derlenmiş paketin `FILE_INSTALLS`
    tablosunda arar (Windows'ta büyük/küçük harf duyarsız yol normalleştirmesi,
    her yerde eğik çizgi normalleştirmesi) ve o baytları `Dest`e yazar;
    [`docs/file-family-v2.md`](../../file-family-v2.md) içinde ölçülen
    `Overwrite` kurallarına tam olarak uyar.
  - `A_IsCompiled` yanlışken `Source`u eskisi gibi diskten kopyalar.
- **Argümanlar**: bütün işletim sistemi komut satırı argümanları `A_Args` (v2)
  ve `%1%..%n%` / `%0%` (v1) değerlerine iletilir.
- **`Reload` / `Edit`**: `Reload`, derlenmiş ikili dosyayı argümanlarıyla
  yeniden çalıştırır; `Edit`, derlenmiş bir çalıştırılabilir dosyanın
  düzenlenebilir betik dosyası olmadığı için açık bir hatayla reddeder.

---

## Bölüm 6: Paylaşılan PE altyapısı ve isteğe bağlı AHK_H uzantıları

Ana hat `ahk2exe` için tasarlanan temiz oda PE derleyicisi ve süreç
başlatıcıları, isteğe bağlı AHK_H lehçesinin (`--dialect=h1` / `--dialect=h2`)
ana hat derlemelerini karmaşıklaştırmadan onları yeniden kullanabilmesi için
bilerek modüler tutulur:

1. **Asgari PE32+ yalnız kaynak DLL derleyicisi
   (`crates/ahk/src/h/pe_write.rs`)**: DOS başlığı, PE imzası, COFF başlığı
   (`IMAGE_FILE_DLL`), PE32+ isteğe bağlı başlığı (`.rsrc`i işaret eden
   `DataDirectory[2]`), bir `.rsrc` bölüm başlığı ve boş bir
   `IMAGE_RESOURCE_DIRECTORY` içeren geçerli 1024 baytlık bir PE32+ DLL yayan
   `no_std`, yalnız `alloc` bir kodlayıcı.
   - AHK_H `ResDllCreate(Path)`i hemen besler.
   - Mod B'nin tam `.rsrc` yazıcısının ana hat `RT_ICON`, `RT_VERSION`,
     `RT_MANIFEST` ve `>AUTOHOTKEY SCRIPT<` için genişlettiği alt düzey PE
     başlık/bölüm yayıcısını oluşturur.
2. **Süreç başlatma ilkelleri (`Processes::launch_with_stdin` ve
   `Processes::run_binary`)**:
   - AHK_H `DynaRun` (stdin'de bir betikle alt çalıştırıcı başlatma) ve `BinRun`
     (bellekteki bir ikili imajı yürütme) işlevlerini besler.
   - Mod A'nın `;@Ahk2Exe-PostExec` ve derlenmiş kendini yeniden yükleme akışları
     tarafından da yeniden kullanılabilir.
3. **İsteğe bağlı AHK_H paketleme anahtarları** (yalnızca
   `--dialect=h1|h2` altında etkin):
   - `LIB\*.AHK` kaynaklarını gömme, `/Execute` komut satırı kipi ve betik
     kaynağının isteğe bağlı parola korumalı sıkıştırması. Ana hat v1 ve v2
     derlemeleri AHK_H kaynak kütüphanelerini asla yaymaz veya yüklemez.

---

## Bölüm 7: Uygulama yol haritası

| Aşama | Teslimat | Kapsam |
|---|---|---|
| **E0** | `docs/design/ahk2exe-design.md` + `crates/ahk/src/h/pe_write.rs` (temiz oda `no_std` PE32+ `.rsrc` DLL yayıcısı) + `ResDllCreate`, `BinRun`, `DynaRun` | Paylaşılan PE temeli + kalan H7 bekleyen satırlarını kapatır |
| **E1** | `crates/ahk-exe` ön ucu: ana hat `;@Ahk2Exe-*` yönerge ayrıştırıcısı, `#Include`/`Lib\` paketleyicisi, statik `FileInstall` toplayıcısı, `A_IsCompiled` çalışma zamanı desteği | Ana hat v2 / v1 |
| **E2** | Mod B saf Rust paketleyicisi: tam PE `.rsrc` yazıcısı (`>AUTOHOTKEY SCRIPT<`, `RT_ICON`, `RT_VERSION`, `RT_MANIFEST`, `ConsoleApp` bayrağı) + Unix Bundle v2 kuyruğu | Ana hat v2 / v1 (araç zinciri gerektirmeyen hızlı yol) |
| **E3** | Mod A doğrudan Rust AOT derleyicisi: AST yetenek çözümleyicisi, Cargo özellik ayıklaması, üretilen Rust giriş noktası + `include_bytes!` gömme, yerleşik `.res` bağlayıcısı | Ana hat v2 / v1 (yerel Rust AOT) |
| **E4** | Serileştirilmiş AST gömme + isteğe bağlı sıcak yol Rust indirgemesi + çapraz hedef CI matrisi (`windows-msvc`, `linux-gnu`, `apple-darwin`, `freebsd`) | Performans ve dağıtım |
