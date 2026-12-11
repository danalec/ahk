# FreeBSD'de ahk kurulumu

| [English](../freebsd-install.md) | [Español](../es/freebsd-install.md) | [Português (Brasil)](../pt-BR/freebsd-install.md) | [Français](../fr/freebsd-install.md) | [Italiano](../it/freebsd-install.md) | [Polski](../pl/freebsd-install.md) | [Türkçe](freebsd-install.md) | [Deutsch](../de/freebsd-install.md) | [Русский](../ru/freebsd-install.md) | [日本語](../ja/freebsd-install.md) | [中文（简体）](../zh/freebsd-install.md) | [繁體中文](../zh-Hant/freebsd-install.md) | [한국어](../ko/freebsd-install.md) |

Language: Türkçe


> **İlgili sayfalar:** [FreeBSD platform kılavuzu](../../platforms/freebsd.md) · [Platformlar portalı](../../platforms.md) · [macOS ve FreeBSD denetimi](../../freebsd-macos-audit.md) · Diğer işletim sistemleri: [Windows](windows-install.md) · [macOS](macos-install.md) · [Linux](linux-install.md)

FreeBSD için kurulum kılavuzu (yerel X11 arka ucu). FreeBSD şu anda Cargo
ile kaynaktan kuruluyor; FreeBSD için hazır derlenmiş sürüm arşivleri henüz
yayımlanmıyor.

- [Adım 1: Bağımlılıkları kur](#adım-1-bağımlılıkları-kur)
- [Adım 2: ahk'yi kur](#adım-2-ahkyi-kur)
- [Adım 3 (isteğe bağlı): süreç belleği için procfs bağla](#adım-3-isteğe-bağlı-süreç-belleği-için-procfs-bağla)
- [Adım 4: Çalıştığını doğrula](#adım-4-çalıştığını-doğrula)
- [Güncelleme ve kaldırma](#güncelleme-ve-kaldırma)
- [FreeBSD'de neler çalışıyor](#freebsdde-neler-çalışıyor)

---

## Adım 1: Bağımlılıkları kur

Rust araç zincirini ve masaüstü arka ucunun çalışma anında dinamik olarak
yüklediği X11 çalışma zamanı kütüphanelerini kurun:

```sh
sudo pkg install rust libX11 libXtst libXext libXrandr libXi libXfixes libxkbcommon
```

Betikleriniz `Gui` pencerelerini veya GTK yardımcısı üzerinden tepsi
simgelerini açıyorsa Python'u ve GTK 3 bağlarını da kurun:

```sh
sudo pkg install python3 py311-gobject3 gtk3
```

(FreeBSD paket dalınız daha yeni bir varsayılan Python sürümü kullanıyorsa
`py311-` önekini buna göre değiştirin.)

---

## Adım 2: ahk'yi kur

### crates.io'dan

```sh
cargo install ahk-cli
```

`~/.cargo/bin` dizininin `PATH` içinde olduğundan emin olun.

### Bir git kopyasından

```sh
git clone https://github.com/danalec/ahk.git
cd ahk
cargo build --release --locked -p ahk-cli
```

İkili dosya `target/release/ahk` olarak derlenir. GTK GUI/tepsi
yardımcılarını kullanmayı düşünüyorsanız onu `helper/` dizininin
(`crates/ahk-box/helper/`) yanına kopyalayın:

```sh
mkdir -p ~/.local/opt/ahk/helper ~/.local/bin
cp target/release/ahk ~/.local/opt/ahk/ahk
cp crates/ahk-box/helper/ahk-gui.py crates/ahk-box/helper/ahk-tray.py ~/.local/opt/ahk/helper/
ln -sf ../opt/ahk/ahk ~/.local/bin/ahk
```

---

## Adım 3 (isteğe bağlı): süreç belleği için procfs bağla

Süreç belleğini `/proc/self/mem` üzerinden okuyan betikler `procfs`in
bağlanmış olmasını gerektirir:

```sh
sudo mount -t procfs proc /proc
```

Yeniden başlatmalar arasında kalıcı olsun diye `/etc/fstab` dosyasına ekleyin:

```text
proc /proc procfs rw 0 0
```

---

## Adım 4: Çalıştığını doğrula

```sh
ahk --surface | tail -n 1
echo 'MsgBox "hello"' | ahk
```

İlk satır yüzey özeti sayısını yazdırır; ikincisi tek satırlık bir v2
betiğini çalıştırır ve `"output":["hello"]` içeren JSON raporunu yazdırır.

---

## Güncelleme ve kaldırma

- **Cargo:** `cargo install ahk-cli --force` / `cargo uninstall ahk-cli`
- **Elle kurulum:** yeniden derleyip `~/.local/opt/ahk/ahk` dosyasını değiştirin,
  ya da `rm -rf ~/.local/opt/ahk ~/.local/bin/ahk` komutunu çalıştırın.

---

## FreeBSD'de neler çalışıyor

FreeBSD yerel X11 arka ucunu kullanır:

- XTEST klavye ve imleç girdisi
- `XGrabKey` kök pencere kısayol tuşları
- Xlib pencere listeleme, etkinleştirme, geometri, stiller ve mesajlaşma
- RandR 1.4/1.5 monitör numaralandırma ve `XGetImage` ekran yakalama
- Yerel `dlopen`/`dlsym` (`DllCall`)
- `procfs` bağlıyken `/proc/self/mem`

Ana makine bazında tam döküm için [platforms.md](../../platforms.md), [freebsd-macos-audit.md](../../freebsd-macos-audit.md)
ve [capabilities.md](../../capabilities.md) sayfalarına bakın.
