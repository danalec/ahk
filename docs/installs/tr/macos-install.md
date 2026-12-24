# macOS'ta ahk kurulumu

| [English](../macos-install.md) | [Español](../es/macos-install.md) | [Português (Brasil)](../pt-BR/macos-install.md) | [Français](../fr/macos-install.md) | [Italiano](../it/macos-install.md) | [Polski](../pl/macos-install.md) | [Türkçe](macos-install.md) | [Deutsch](../de/macos-install.md) | [Русский](../ru/macos-install.md) | [日本語](../ja/macos-install.md) | [中文（简体）](../zh/macos-install.md) | [繁體中文](../zh-Hant/macos-install.md) | [한국어](../ko/macos-install.md) |

Language: Türkçe


> **İlgili sayfalar:** [macOS platform kılavuzu](../../platforms/macos.md) · [Platformlar portalı](../../platforms.md) · [macOS ve FreeBSD denetimi](../../freebsd-macos-audit.md) · Diğer işletim sistemleri: [Windows](windows-install.md) · [Linux](linux-install.md) · [FreeBSD](freebsd-install.md)

macOS için adım adım kurulum kılavuzu (Apple Silicon `aarch64`, Intel
`x86_64` ve universal2 ikili dosyaları).

- [Hangi sürüm dosyasını seçmeli](#hangi-sürüm-dosyasını-seçmeli)
- [Seçenek 1: Homebrew](#seçenek-1-homebrew)
- [Seçenek 2: Sürüm arşivi](#seçenek-2-sürüm-arşivi)
- [Masaüstü otomasyonu için izinler](#masaüstü-otomasyonu-için-izinler)
- [İsteğe bağlı: GUI yardımcısı (PyObjC)](#isteğe-bağlı-gui-yardımcısı-pyobjc)
- [Çalıştığını doğrula](#çalıştığını-doğrula)
- [Güncelleme ve kaldırma](#güncelleme-ve-kaldırma)
- [Bir şeyler ters gittiğinde](#bir-şeyler-ters-gittiğinde)

---

## Hangi sürüm dosyasını seçmeli

Mimarinizi Terminal'de kontrol edin:

```sh
uname -m    # arm64 (Apple Silicon) or x86_64 (Intel)
```

Eşleşen arşivi (ve `.sha256` sağlama toplamını)
[en son sürümden](https://github.com/danalec/ahk/releases/latest) indirin:

| Mac'iniz | Sürüm arşivi | En düşük macOS |
|---|---|---|
| Herhangi bir Mac (Apple Silicon veya Intel) | `ahk-v0.9.17-universal2-macos.tar.gz` | 11.0 (Apple Silicon) / 10.13 (Intel) |
| Apple Silicon (`arm64`: M1/M2/M3/M4) | `ahk-v0.9.17-aarch64-macos.tar.gz` | macOS 11.0 (Big Sur) |
| Intel (`x86_64`) | `ahk-v0.9.17-x86_64-macos.tar.gz` | macOS 10.13 (High Sierra) |

`0.9.17`, bu sayfanın yazıldığı sürümün numarasıdır; sonraki sürümlerde bunu
daha yeni sürüm numarasıyla değiştirin.

---

## Seçenek 1: Homebrew

```sh
brew install danalec/ahk/ahk
```

Sonradan yükseltmek için: `brew upgrade ahk`.
Kaldırmak için: `brew uninstall ahk`.

---

## Seçenek 2: Sürüm arşivi

1. **Arşivi ve sağlama toplamını indirin** (`universal2` ile örnek; bu, hem
   Apple Silicon hem Intel Mac'lerde yerel olarak çalışır):

   ```sh
   VER=0.9.17
   FILE="ahk-v${VER}-universal2-macos.tar.gz"
   curl -LO "https://github.com/danalec/ahk/releases/download/v${VER}/${FILE}"
   curl -LO "https://github.com/danalec/ahk/releases/download/v${VER}/${FILE}.sha256"
   ```

2. **Sağlama toplamını doğrulayın**:

   ```sh
   shasum -a 256 -c "${FILE}.sha256"
   ```

   Çıktı `: OK` ile bitmelidir.

3. **Arşivi açın ve `PATH` içine kurun**:

   ```sh
   mkdir -p ~/.local/opt/ahk ~/.local/bin
   tar -xzf "${FILE}" -C ~/.local/opt/ahk --strip-components=1
   ln -sf ../opt/ahk/ahk ~/.local/bin/ahk
   ```

4. **Gatekeeper karantinasını kaldırın.** Sürüm ikili dosyaları Apple
   Developer ID ile imzalanmadığından macOS, genişletilmiş özniteliği
   temizleyene kadar indirilen dosyaları karantinada tutar:

   ```sh
   xattr -dr com.apple.quarantine ~/.local/opt/ahk/ahk
   ```

5. **`~/.local/bin` dizininin `PATH` içinde olduğundan emin olun** (macOS'un
   varsayılan kabuğu olan `zsh` için):

   ```sh
   echo 'export PATH="$HOME/.local/bin:$PATH"' >> ~/.zshrc
   source ~/.zshrc
   ```

---

## Masaüstü otomasyonu için izinler

Saf betikleri (dosyalar, matematik, metin, JSON, regex) çalıştırmak ek izin
gerektirmez. Tuş ve tık gönderen, genel kısayol tuşları veya hotstring'ler
kaydeden, `InputHook` çalıştıran ya da başka uygulamaların pencerelerini
inceleyen veya taşıyan betikler, `ahk` çalıştıran terminal uygulaması
(Terminal, iTerm2, WezTerm vb.) için macOS gizlilik izinleri gerektirir:

1. **Sistem Ayarları → Gizlilik ve Güvenlik → Erişilebilirlik**: terminal
   uygulamanızı etkinleştirin (`Send`, `Click`, `WinMove`, `WinActivate`,
   `ControlGet*` ve `AXUIElement` pencere incelemesi için gereklidir).
2. **Sistem Ayarları → Gizlilik ve Güvenlik → Girdi İzleme**: terminal
   uygulamanızı etkinleştirin (`CGEventTap` hotstring'leri ve canlı `InputHook`
   için gereklidir).
3. **Sistem Ayarları → Gizlilik ve Güvenlik → Ekran ve Sistem Sesi Kaydı**:
   betiğiniz `PixelGetColor`, `PixelSearch` veya `ImageSearch` kullanıyorsa
   terminal uygulamanızı etkinleştirin.

İzinleri verdikten sonra terminali yeniden başlatın.

---

## İsteğe bağlı: GUI yardımcısı (PyObjC)

macOS'ta `Gui` sınıfını kullanan betikler, Python 3 ve
`pyobjc-framework-Cocoa` ile çalışan Cocoa yardımcısını
(`crates/ahk-box/helper/ahk-gui-mac.py`) kullanır. Kaynaktan derliyorsanız
veya yardımcıyı ikili dosyanın yanında tutuyorsanız PyObjC'yi bir sanal
ortama kurun:

```sh
python3 -m venv ~/.local/opt/ahk/venv
~/.local/opt/ahk/venv/bin/pip install pyobjc-framework-Cocoa
```

---

## Çalıştığını doğrula

```sh
ahk --surface | tail -n 1
echo 'MsgBox "hello"' | ahk
```

İlk satır yüzey özeti sayısını yazdırır; ikincisi tek satırlık bir v2
betiğini çalıştırır ve `"output":["hello"]` içeren JSON raporunu yazdırır.

---

## Güncelleme ve kaldırma

- **Homebrew:** `brew upgrade ahk` / `brew uninstall ahk`
- **Sürüm arşivi:** daha yeni arşivi indirip `~/.local/opt/ahk` içine açın,
  sonra `xattr -dr com.apple.quarantine ~/.local/opt/ahk/ahk` komutunu yeniden
  çalıştırın. Kaldırmak için: `rm -rf ~/.local/opt/ahk ~/.local/bin/ahk`.

---

## Bir şeyler ters gittiğinde

- **"ahk" cannot be opened because the developer cannot be verified.** Şu
  komutu çalıştırın: `xattr -dr com.apple.quarantine "$(readlink -f "$(command -v ahk)")"`.
- **Kısayol tuşları, hotstring'ler, `Send` veya `WinList` başarısız oluyor ya
  da hiç pencere görmüyor.** Sistem Ayarları'nda terminalinize
  **Erişilebilirlik** ve **Girdi İzleme** izinlerini verin, sonra terminali
  yeniden başlatın.
- **Pencere her zaman üstte, saydamlık (`WinSetTransparent`) veya pencere
  bölgesi (`WinSetRegion`) reddediliyor.** macOS Erişilebilirliği
  (`AXUIElement`) bu öznitelikleri başka uygulamaların pencereleri için
  sunmaz; bkz. [platforms.md](../../platforms.md) ve
  [freebsd-macos-audit.md](../../freebsd-macos-audit.md).
