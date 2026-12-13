# PassWriter

Windows için kısayolla şifre yazdıran, yerel ve şifreli bir kasa. Bir klavye kombinasyonuna veya mouse tuşuna bir şifre (ya da "kullanıcı adı + Tab + şifre + Enter" gibi bir dizi) bağlarsınız; kısayola bastığınızda o an odaktaki alana yazılır.

- **Çekirdek:** Rust (Tauri 2), tüm gizli bilgiler Rust tarafında tutulur.
- **Arayüz:** React 19 + Material UI 9.

## Özellikler

**Kısayollar**
- Klavye kombinasyonları (Ctrl/Alt/Shift/Win + tuş, F tuşları, Pause…)
- Mouse: yan tuşlar (X1/X2), orta tık, değiştiricili sol/sağ tık, değiştiricili tekerlek
- Kısayolu "Kaydet" düğmesine basıp tuşa basarak atama (Türkçe Q/F düzeni tuş adlarıyla)
- Uygulamaya / pencere başlığına göre kural: aynı kısayol Chrome'da bir şifreyi, RDP'de başka şifreyi yazabilir (en özel kural kazanır)
- Çakışma uyarıları (aynı kısayol, Windows kısayolları, değiştiricisiz tuşlar)
- Genel kısayollar: hızlı seçim penceresi, tüm kısayolları duraklat, kasayı kilitle
- Test düğmesi: 3 sn sonra odaktaki alana yazar

**Yazma motoru**
- Şablonlar: `{USER}{TAB}{PASS}{ENTER}`, `{TOTP}`, `{DELAY 300}`, `{TAB 2}`, `{CLEARFIELD}`, `{F5}`, `{DATE}`…
- Üç yöntem: Unicode (düzenden bağımsız), tuş vuruşu (oyun/RDP/eski uygulamalar; ölü tuş ve CapsLock düzeltmeli), pano + yapıştır (eski pano geri yüklenir, pano geçmişine/buluta girmez)
- Hedef pencere kısayola basıldığı an yakalanır; yazma sırasında odak değişirse anında durur
- Yönetici olarak çalışan hedefler algılanır ve açıkça bildirilir (UIPI)
- Kısayolu tutan değiştirici tuşların bırakılması beklenir; Alt/Win menülerinin açılması engellenir

**Güvenlik**
- Argon2id (64 MiB, 3 tur) → XChaCha20-Poly1305; rastgele veri anahtarı (DEK) ana şifreden türetilen anahtarla sarılır
- Atomik kayıt + `.bak` yedeği; bozuk dosyada yedekten otomatik kurtarma
- İsteğe bağlı Windows DPAPI hızlı açılış (riskleri arayüzde açıklanır)
- Otomatik kilit: hareketsizlik, Windows kilidi, uyku
- Pencereler ekran kaydı/paylaşımından gizlenir
- Panoya kopyalanan şifreler süre sonunda temizlenir (siz başka bir şey kopyaladıysanız dokunulmaz)
- Gizli alanlar arayüze yalnızca "göster" ile gelir; etkinlik günlüğü şifre içermez

**Diğer**
- Güvenlik raporu: zayıf, çok yaygın, tekrar kullanılan ve bir yıldan eski şifreler (tamamen yerel; şifreler arayüze gönderilmez)
- TOTP (2FA) kodları: SHA1/256/512, `otpauth://` adresleri, canlı geri sayım
- Şifre / kelime dizisi üretici (işletim sistemi CSPRNG)
- Hızlı seçim penceresi (varsayılan `Ctrl+Shift+Space`): ara, Enter ile yaz; hedef pencereye uygun kayıtlar üstte
- Şifreli yedek al / geri yükle; Chrome, Edge, Firefox, Bitwarden, 1Password, KeePass CSV içe aktarma
- Tepsi simgesi, Windows ile başlatma, tek örnek, açık/koyu tema
- Taşınabilir mod: exe'nin yanına `portable` adlı boş bir dosya koyun, veriler `data\` klasöründe tutulur

## Geliştirme

Gereksinimler: Rust (MSVC), Node 20+, WebView2 (Windows 11'de hazır).

```bash
npm install
npm run app:dev
```

Test için ayrı bir kasa klasörü:

```powershell
$env:PASSWRITER_DATA_DIR = "$env:TEMP\pw-test"; npm run app:dev
```

Arayüzü tarayıcıda sahte verilerle incelemek için (yalnızca geliştirme modunda): `npm run dev`, ardından `http://localhost:1420/?mock` (`#palette`, `#osd` görünümleri de çalışır).

Ekran görüntüsü almaya izin vermek için (yalnızca debug derlemede): `$env:PASSWRITER_ALLOW_CAPTURE = "1"`.

Gerçek Windows hook'larıyla sistem testi: `cd src-tauri && cargo test -- --ignored hooks_probe`

Rust birim testleri (şifreleme, TOTP RFC 6238 vektörleri, şablon, üretici):

```bash
cd src-tauri && cargo test
```

Kurulum dosyası (NSIS + MSI, `src-tauri/target/release/bundle/`):

```bash
npm run app:build
```

## Sürüm yayınlama

GitHub Actions her `main` push'unda ve PR'da arayüzü derleyip Rust testlerini çalıştırır (`ci.yml`). Yeni sürüm için:

1. `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml` ve `package.json` içindeki sürümü artırın.
2. Etiketi gönderin:

```bash
git tag v1.0.1 && git push origin v1.0.1
```

`release.yml` etiketin uygulama sürümüyle eşleştiğini kontrol eder, testleri çalıştırır, NSIS ve MSI kurulum dosyalarını derler ve GitHub Release olarak yayınlar. Kurulum dosyaları imzasızdır; SmartScreen uyarısı görülebilir.

## Bilinen sınırlar

- Windows güvenli masaüstüne (UAC, Ctrl+Alt+Del, oturum açma ekranı) yazılamaz.
- Yönetici olarak çalışan bir pencereye yazmak için PassWriter'ın da yönetici olarak çalışması gerekir; bu varsayılan olarak önerilmez.
- Hile koruması olan bazı oyunlar enjekte edilen girdiyi yok sayabilir.
