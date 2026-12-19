# Windows'ta ahk kurulumu

| [English](../windows-install.md) | [Español](../es/windows-install.md) | [Português (Brasil)](../pt-BR/windows-install.md) | [Français](../fr/windows-install.md) | [Italiano](../it/windows-install.md) | [Polski](../pl/windows-install.md) | [Türkçe](windows-install.md) | [Deutsch](../de/windows-install.md) | [Русский](../ru/windows-install.md) | [日本語](../ja/windows-install.md) | [中文（简体）](../zh/windows-install.md) | [繁體中文](../zh-Hant/windows-install.md) | [한국어](../ko/windows-install.md) |

Language: Türkçe


> **İlgili sayfalar:** [Windows platform kılavuzu](../../platforms/windows.md) · [Platformlar portalı](../../platforms.md) · [Windows legacy (XP/7)](../../windows-legacy.md) · Diğer işletim sistemleri: [Linux](linux-install.md) · [macOS](macos-install.md) · [FreeBSD](freebsd-install.md)

Windows (Windows 10/11 x64, Windows 11 ARM64, 32 bit Windows ve eski
Windows XP) için adım adım kurulum kılavuzu.

- [Hangi sürüm dosyasını seçmeli](#hangi-sürüm-dosyasını-seçmeli)
- [Seçenek 1: Winget](#seçenek-1-winget)
- [Seçenek 2: Scoop](#seçenek-2-scoop)
- [Seçenek 3: Taşınabilir ZIP arşivi](#seçenek-3-taşınabilir-zip-arşivi)
- [Çalıştığını doğrula](#çalıştığını-doğrula)
- [Güncelleme ve kaldırma](#güncelleme-ve-kaldırma)
- [Bir şeyler ters gittiğinde](#bir-şeyler-ters-gittiğinde)

---

## Hangi sürüm dosyasını seçmeli

Mimarinizi PowerShell'de kontrol edin:

```powershell
$env:PROCESSOR_ARCHITECTURE
```

Eşleşen ZIP dosyasını (ve `.sha256` sağlama toplamını)
[en son sürümden](https://github.com/danalec/ahk/releases/latest) indirin:

| Windows'unuz | Sürüm arşivi | Notlar |
|---|---|---|
| Windows 10 / 11 (64 bit x86_64) | `ahk-v0.9.13-x86_64-windows.zip` | C çalışma zamanını statik olarak bağlar; VC++ Yeniden Dağıtılabilir paketi olmadan temiz bir Windows 10/11'de çalışır |
| ARM üzerinde Windows 11 (Snapdragon / ARM64) | `ahk-v0.9.13-aarch64-windows.zip` | Statik CRT'li yerel ARM64 ikili dosya; bir ARM64 trambolini eklenene kadar `DllCall` reddedilir |
| 32 bit Windows (XP SP3'ten 32 bit Windows 10'a kadar) | `ahk-v0.9.13-i686-windows-xp.zip` | XP SP3 içe aktarma tabanı için derlendi; her 32 bit veya 64 bit Windows'ta çalışır |
| Windows XP x64 SP2 | `ahk-v0.9.13-x86_64-windows-xp.zip` | XP x64 SP2 içe aktarma tabanı için derlendi (bkz. [windows-legacy.md](../../windows-legacy.md)) |

`0.9.13`, bu sayfanın yazıldığı sürümün numarasıdır; sonraki sürümlerde bunu
daha yeni sürüm numarasıyla değiştirin.

---

## Seçenek 1: Winget

PowerShell veya Windows Terminal'i açın ve şunu çalıştırın:

```powershell
winget install danalec.ahk
```

Sonradan yükseltmek için: `winget upgrade danalec.ahk`.
Kaldırmak için: `winget uninstall danalec.ahk`.

---

## Seçenek 2: Scoop

[Scoop](https://scoop.sh) kullanıyorsanız:

```powershell
scoop bucket add alts https://github.com/danalec/scoop-alts
scoop install alts/ahk
```

Sonradan yükseltmek için: `scoop update ahk`.
Kaldırmak için: `scoop uninstall ahk`.

---

## Seçenek 3: Taşınabilir ZIP arşivi

1. **ZIP dosyasını ve `.sha256` dosyasını** [en son
   sürümden](https://github.com/danalec/ahk/releases/latest) indirin ya da
   PowerShell ile (x64 örneği):

   ```powershell
   $ver = "0.9.13"
   $file = "ahk-v$ver-x86_64-windows.zip"
   Invoke-WebRequest "https://github.com/danalec/ahk/releases/download/v$ver/$file" -OutFile $file
   Invoke-WebRequest "https://github.com/danalec/ahk/releases/download/v$ver/$file.sha256" -OutFile "$file.sha256"
   ```

2. **SHA-256 sağlama toplamını doğrulayın**:

   ```powershell
   $expected = (Get-Content "$file.sha256").Split()[0].ToLower()
   $actual = (Get-FileHash $file -Algorithm SHA256).Hash.ToLower()
   if ($actual -eq $expected) { "OK" } else { throw "Checksum mismatch!" }
   ```

3. **Kalıcı bir klasöre açın** (örneğin `%LOCALAPPDATA%\Programs\ahk`):

   ```powershell
   $dest = "$env:LOCALAPPDATA\Programs\ahk"
   Expand-Archive -Path $file -DestinationPath $dest -Force
   ```

   Çalıştırılabilir dosya, açılan alt klasörün içindedir (örneğin
   `%LOCALAPPDATA%\Programs\ahk\ahk-v0.9.13-x86_64-windows\ahk.exe`). `ahk.exe`,
   `README.md` ve `LICENSE` dosyalarını doğrudan `$dest` içine taşıyabilirsiniz.

4. **`$dest` dizinini kullanıcı `PATH` değerinize ekleyin** (ardından yeni bir
   terminal açın):

   ```powershell
   $userPath = [Environment]::GetEnvironmentVariable("Path", "User")
   if ($userPath -notlike "*$dest*") {
       [Environment]::SetEnvironmentVariable("Path", "$userPath;$dest", "User")
   }
   ```

---

## Çalıştığını doğrula

Yeni bir PowerShell veya Komut İstemi penceresinde:

```powershell
ahk --surface | Select-Object -Last 1
'MsgBox "hello"' | ahk
```

İlk komut yüzey özeti sayısını yazdırır. İkincisi tek satırlık bir v2 betiğini
çalıştırır ve `"output":["hello"]` içeren JSON raporunu yazdırır.

Bir `.ahk` dosyası çalıştırmak için:

```powershell
ahk path\to\script.ahk
ahk --dialect=v1 path\to\legacy.ahk
```

---

## Güncelleme ve kaldırma

- **Winget:** `winget upgrade danalec.ahk` / `winget uninstall danalec.ahk`
- **Scoop:** `scoop update ahk` / `scoop uninstall ahk`
- **Taşınabilir ZIP:** `ahk.exe` dosyasını daha yeni sürüm arşiviyle değiştirin
  ya da kaldırmak için `%LOCALAPPDATA%\Programs\ahk` klasörünü silin.

---

## Bir şeyler ters gittiğinde

- **Windows SmartScreen "Windows protected your PC" uyarısını gösteriyor.**
  Sürüm ikili dosyası Authenticode ile imzalanmamıştır. Önce `.sha256` sağlama
  toplamını doğrulayın, sonra **Daha fazla bilgi → Yine de çalıştır**
  seçeneğine tıklayın (veya PowerShell'de `Unblock-File .\ahk.exe` komutunu
  çalıştırın).
- **`ahk` iç veya dış komut olarak tanınmıyor.** Güncellenen kullanıcı `PATH`
  değerinin etkili olması için terminali kapatıp yeniden açın ya da `ahk.exe`
  dosyasının `PATH`e eklenen klasörün doğrudan içinde olduğunu doğrulayın.
- **`DllCall` Windows 11 ARM64'te başarısız oluyor.** Yerel ARM64 `DllCall`
  trambolinleri henüz uygulanmadı; diğer tüm Windows yetenekleri (GUI,
  pencereler, girdi, kısayol tuşları, COM, kayıt defteri, dosyalar) yerel
  olarak çalışır. Bugün ARM64'te `DllCall` gerekiyorsa, Windows 11'in yerleşik
  x64 öykünmesi altında `x86_64-windows` arşivini kullanın.
- **Windows XP veya Windows 7 üzerinde çalıştırma.** Ölçülen içe aktarma tabanı
  ve hedef ayrıntıları için [windows-legacy.md](../../windows-legacy.md)
  sayfasına bakın.
