<div align="right">

[English](README.md) | [Türkçe](README.tr.md)

</div>

<div align="center">

<img src="docs/screenshots/hero.jpeg" alt="Kairos: Ekran Süresi İzleyici" width="800"/>

# Kairos: Ekran Süresi İzleyici

**Zamanınızın nereye gittiğini bilin. Kontrolü geri kazanın.**

[![GitHub Release](https://img.shields.io/github/v/release/osklc/kairos?include_prereleases&style=flat-square&color=blue)](https://github.com/osklc/kairos/releases)
[![Platform](https://img.shields.io/badge/platform-Windows%20%7C%20macOS%20%7C%20Linux-0078D4?style=flat-square)](https://github.com/osklc/kairos/releases)
[![Built with Tauri](https://img.shields.io/badge/built%20with-Tauri%202-FFC131?style=flat-square&logo=tauri)](https://tauri.app)
[![Rust](https://img.shields.io/badge/backend-Rust-CE422B?style=flat-square&logo=rust)](https://www.rust-lang.org)
[![License: GPL v3](https://img.shields.io/badge/license-GPL%20v3-green?style=flat-square)](LICENSE)

[⬇ İndir: Windows | macOS | Linux](https://github.com/osklc/kairos/releases/latest)&nbsp;&nbsp;·&nbsp;&nbsp;[Sürümler](https://github.com/osklc/kairos/releases)&nbsp;&nbsp;·&nbsp;&nbsp;[Hata Bildir](https://github.com/osklc/kairos/issues)

</div>

---

## İçindekiler

- [Kairos Nedir?](#kairos-nedir)
- [✨ Özellikler](#-özellikler)
- [⚙️ Kurulum](#-kurulum)
- [🛠️ Yapılandırma](#-yapılandırma)
- [💻 Geliştirme](#-geliştirme)
- [🏗️ Mimari](#-mimari)
- [🤝 Katkıda Bulunma](#-katkıda-bulunma)
- [📄 Lisans](#-lisans)

---

## Kairos Nedir?

Kairos, Windows, macOS ve Linux için sistem tepsisinde sessizce çalışan **hafif, gizlilik odaklı bir ekran süresi izleyicisidir**. Gün boyunca hangi uygulamalara, web sitelerine ve kategorilere ne kadar zaman harcadığınızı ayrıntılı olarak gösterir.

Bulut tabanlı rakiplerin aksine **tüm ekran süresi, görev ve kullanım verileriniz cihazınızda** yerel bir SQLite veritabanında saklanır; abonelik veya hesap gerekmez. Kairos ayrıca basit zaman takibinin ötesine geçerek **Pomodoro zamanlayıcı**, **odak sesleri**, **yapılacaklar listesi**, **haftalık/aylık raporlar**, **CSV/JSON dışa aktarma** ve **canlı elektrik tüketim monitörü** sunar.

> [!NOTE]
> **Gizlilik ve Ağ Kullanımı:** Aktivite geçmişiniz, pencere başlıklarınız, görevleriniz ve ayarlarınız cihazınızdan dışarı çıkmaz. Kairos yalnızca iki bakım amacıyla ağ isteği yapar: GitHub Releases üzerinden yeni sürüm kontrolü (`tauri-plugin-updater`) ve hataları gidermek için anonim çökme raporlaması (Sentry).

---

## ✨ Özellikler

| Özellik | Açıklama |
|---|---|
| 🪟 **Otomatik Uygulama Takibi** | Aktif pencereyi her saniye sessizce algılar — manuel giriş gerekmez |
| 🧠 **Akıllı Sınıflandırma** | Uygulamaları Üretken, Nötr veya Dikkat Dağıtıcı olarak otomatik kategorize eder |
| 🌐 **Tarayıcı Düzeyinde Ayrıntı** | `Chrome (GitHub)` ile `Chrome (YouTube)` oturumlarını birbirinden ayırır |
| ⚡ **Canlı Elektrik Monitörü** | GPU/CPU sensörlerinden veya batarya telemetrisinden gerçek zamanlı watt tüketimi |
| 📊 **Günlük, Haftalık ve Aylık Raporlar** | Ekran süresi grafikleri, enerji tüketim grafikleri, kategori dağılımı ve geçmiş özetleri |
| 📤 **Veri Dışa Aktarma (CSV / JSON)** | Yerel kullanım verilerinizi dilediğiniz zaman dışa aktarın ve yedekleyin |
| 🍅 **Pomodoro Zamanlayıcı** | Animasyonlu halka, özelleştirilebilir süreler, sesli uyarılar ve mola takibi |
| 🎵 **Odak Sesleri** | Canlı ses görselleştirici ile ortam sesleri (yağmur, orman, beyaz gürültü) |
| ✅ **Yapılacaklar Listesi** | İstatistiklerinizin yanında yaşayan kalıcı görev listesi |
| 🎨 **7 Tema** | Hegemon Classic, Black, Midnight, Nord, Cyberpunk, Rose Pine, Forest |
| 🌍 **Çift Dil Desteği** | Tam İngilizce ve Türkçe arayüz |
| 🔄 **Otomatik Güncelleme** | GitHub Releases üzerinden yerleşik sürüm bildirimi ve tek tıkla güncelleme |
| 🚀 **Başlangıçta Çalıştır** | İsteğe bağlı otomatik başlatma — arka planda kesintisiz takip |
| 🔒 **Yerel Öncelikli Depolama** | Tüm kullanım verileri yerel SQLite veritabanında — hesap veya bulut senkronizasyonu yok |

---

## ⚙️ Kurulum

İşletim sisteminiz için en güncel kurulum dosyasını [Sürümler](https://github.com/osklc/kairos/releases/latest) sayfasından indirin.

### 🪟 Windows

1. `Kairos_x.x.x_x64_en-US.msi` (veya `.exe` kurulum dosyasını) indirin.
2. Kurulum dosyasını çalıştırın.
3. Kairos hemen takibe başlar ve sistem tepsisinde görünür.

> [!NOTE]
> **Windows Güvenliği:** Kairos bağımsız ve açık kaynaklı bir proje olduğu ve ücretli bir sertifika ile imzalanmadığı için Windows SmartScreen uyarısı gösterebilir. Devam etmek için **Ek bilgi** → **Yine de çalıştır** adımlarını izleyebilirsiniz.

### 🍎 macOS

1. `Kairos_x.x.x_aarch64.dmg` (Apple Silicon) veya `Kairos_x.x.x_x64.dmg` (Intel) dosyasını indirin.
2. `.dmg` dosyasını açın ve **Kairos** uygulamasını **Uygulamalar (Applications)** klasörüne sürükleyin.
3. İlk açılışta "tanımlanamayan geliştirici" uyarısını geçmek için **Kairos**'a sağ tıklayıp (veya Control+tık) **Aç** seçeneğini kullanın.

> [!NOTE]
> **macOS İzinleri:** Aktif pencere algılama özelliği *Sistem Ayarları → Gizlilik ve Güvenlik* altından **Erişilebilirlik (Accessibility)** ve/veya **Ekran Kaydı (Screen Recording)** izni gerektirebilir.

### 🐧 Linux

- **DEB Paketi (Debian / Ubuntu):**
  1. `kairos_x.x.x_amd64.deb` dosyasını indirin.
  2. `apt` ile kurun:
     ```bash
     sudo apt install ./kairos_*.deb
     ```
- **AppImage:**
  1. `Kairos_x.x.x_amd64.AppImage` dosyasını indirin.
  2. Çalıştırma izni verip başlatın:
     ```bash
     chmod +x Kairos_*.AppImage
     ./Kairos_*.AppImage
     ```

> [!NOTE]
> **Linux Görüntü Sunucusu:** Aktif pencere başlığı algılama en iyi **X11** üzerinde çalışır. **Wayland** ortamında kullandığınız masaüstü yöneticisine bağlı olarak pencere başlığı erişimi kısıtlanabilir.

---

## 🛠️ Yapılandırma

Tüm yerel veriler ve ayarlar işletim sisteminizin uygulama veri dizininde saklanır (`tracker.db` — oturumlar, kategoriler, görevler ve tercihleri içeren SQLite veritabanı):

| Platform | Veri Dizini |
|---|---|
| **Windows** | `%APPDATA%\com.osklc.kairos\` |
| **macOS** | `~/Library/Application Support/com.osklc.kairos/` |
| **Linux** | `~/.local/share/com.osklc.kairos/` |

Tüm tercihleri uygulama içindeki **Ayarlar** sayfasından yönetebilirsiniz:

| Ayar | Açıklama |
|---|---|
| **Tema** | 7 yerleşik temadan birini seçin |
| **Dil** | İngilizce / Türkçe |
| **Başlangıçta Çalıştır** | `tauri-plugin-autostart` ile bilgisayar açıldığında otomatik başlatma |
| **Güncellemeler** | Yeni sürümleri kontrol etme ve uygulama içinden doğrudan güncelleme |
| **Veri Dışa Aktarma** | Kaydedilen ekran süresi verilerini CSV veya JSON olarak dışa aktarma |
| **Kategori Sorularını Kapat** | "Yeni Uygulama Algılandı" penceresini gizleme |
| **Uygulamaları Sınıflandır** | Takip edilen herhangi bir uygulamanın kategorisini manuel olarak değiştirme |

### Donanım Notu: AMD GPU Güç Okuma (Windows)

Kairos, AMD GPU güç tüketimini AMD Radeon Software ile birlikte gelen **ADL2** arayüzü (`atiadlxx.dll`) üzerinden okur. Radeon Software kurulu değilse, herhangi bir manuel ayar gerektirmeden otomatik olarak WMI tabanlı GPU kullanım tahminine geçer.

---

## 💻 Geliştirme

Bu bölüm ve sonrası, Kairos'u kaynak koddan derlemek veya projeye katkıda bulunmak isteyen geliştiriciler içindir.

### Gereksinimler

| Araç | Sürüm | Kurulum |
|---|---|---|
| Rust | ≥ 1.78 | [rustup.rs](https://rustup.rs) |
| Node.js | ≥ 18 | [nodejs.org](https://nodejs.org) |

Tauri 2 için platforma özel sistem bağımlılıkları:

- **Windows:** [WebView2](https://developer.microsoft.com/en-us/microsoft-edge/webview2/) (Windows 11'de ön yüklüdür) ve Microsoft C++ Build Tools.
- **macOS:** Xcode Command Line Tools (`xcode-select --install`).
- **Linux (Debian/Ubuntu):**
  ```bash
  sudo apt update
  sudo apt install libwebkit2gtk-4.1-dev build-essential curl wget file \
    libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev
  ```

### Kaynak Koddan Derleme

```bash
# 1. Depoyu klonlayın
git clone https://github.com/osklc/kairos.git
cd kairos

# 2. Frontend ve Tauri CLI bağımlılıklarını yükleyin
npm install

# 3. Geliştirme modunda çalıştırın (hot-reload)
npm run tauri dev

# 4. İşletim sisteminiz için üretim paketi oluşturun
npm run tauri build
```

> [!NOTE]
> İlk derlemede Cargo yaklaşık 200 crate derlediği için 5–10 dakika sürebilir. Sonraki derlemeler artımlı (incremental) olarak çok daha hızlı tamamlanır. Oluşturulan kurulum dosyaları `src-tauri/target/release/bundle/` altında yer alır.

---

## 🏗️ Mimari

Kairos bir **Tauri 2** uygulamasıdır: Rust arka ucu, sıfır ek yüklü bir IPC köprüsü üzerinden (`esbuild` ile paketlenen) Vanilla JS ön yüzüne bağlanır. Electron veya gömülü Node.js çalışma zamanı olmadan, yerel WebView kullanan tek bir ikili dosya olarak çalışır.

### Temel Tasarım Kararları

- **≥5 saniyede bir oturum kaydı** — izleyici iş parçacığı aktif oturum için her adımda `UPDATE sessions SET end_time = now` çalıştırır. Oturum ortasında yapılan kategori değişiklikleri grafiklere anında yansır.
- **YouTube akıllı sınıflandırması** — YouTube içeren tarayıcı oturumları başlık anahtar kelimelerine göre ayrıca sınıflandırılır. Eğitim içerikleri (`tutorial`, `lecture`, `coding`, …) → `Üretken`; eğlence içerikleri (`shorts`, `gameplay`, `trailer`, …) → `Dikkat Dağıtıcı`; belirsiz içerikler ise 2 dakika sonra inceleme için işaretlenir.
- **Güç kaynağı öncelik sırası** — batarya deşarj hızı (dizüstü) → NVML (NVIDIA GPU) → ADL2 (AMD GPU, `atiadlxx.dll`) → LibreHardwareMonitor WMI → WMI GPU kullanım tahmini → CPU % × TDP tahmini + 30 W taban tüketim. Dairesel tampon (ring buffer), anlık sıçramaların ortalamayı bozmasını engeller.
- **Tepsiye küçültme (Close-to-tray)** — `CloseRequested` pencere olayı yakalanarak uygulama kapatılmak yerine gizlenir; böylece pencereyi yanlışlıkla kapattığınızda takip kesintiye uğramaz.

### Teknoloji Yığını

| Katman | Teknoloji |
|---|---|
| Uygulama çatısı | [Tauri 2](https://tauri.app) (`autostart`, `updater`, `notification`, `dialog`, `single-instance`) |
| Arka uç dili | Rust (edition 2021) |
| Veritabanı | `rusqlite` ile SQLite (gömülü, harici kurulum gerektirmez) |
| Pencere algılama | `active-win-pos-rs` |
| Sistem ve güç telemetrisi | `sysinfo`, `battery`, `nvml-wrapper`, `libloading` (ADL2), `wmi` |
| Asenkron çalışma zamanı | `tokio` |
| Ön yüz ve paketleyici | Vanilla JS, [esbuild](https://esbuild.github.io), [Chart.js](https://www.chartjs.org) |
| Hata tanılama | Sentry (`sentry`, `@sentry/browser`) |
| Yazı tipleri | [Cinzel](https://fonts.google.com/specimen/Cinzel) + [Inter](https://fonts.google.com/specimen/Inter) |

---

## 🤝 Katkıda Bulunma

Pull request'ler memnuniyetle karşılanır. Büyük değişiklikler için önce bir issue açarak önerinizi tartışabilirsiniz.

1. Depoyu forklayın
2. Özellik dalınızı oluşturun (`git checkout -b feature/harika-ozellik`)
3. Değişikliklerinizi commit edin (`git commit -m 'feat: harika özellik ekle'`)
4. Dalınızı gönderin (`git push origin feature/harika-ozellik`)
5. Bir Pull Request açın

---

## 📄 Lisans

Kairos özgür yazılımdır; Özgür Yazılım Vakfı (FSF) tarafından yayımlanan **GNU Genel Kamu Lisansı v3.0** koşulları altında yeniden dağıtabilir ve/veya değiştirebilirsiniz.

Tam lisans metni için [LICENSE](LICENSE) dosyasına bakın.

---

<div align="center">

☕ ve Rust ile yapıldı &nbsp;·&nbsp; © 2026 osklc

</div>
