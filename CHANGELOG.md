# Değişiklik Günlüğü

Biçim [Keep a Changelog](https://keepachangelog.com/tr/1.1.0/) temellidir; sürümler
[SemVer](https://semver.org/lang/tr/) izler.

## [Unreleased]

### Eklendi
- **Dünya yedekleme:** oyun açılmadan önce değişen dünyalar kendiliğinden yedeklenir. Profilin
  **Dünyalar** sekmesinden elle yedek alabilir, bozulan ya da silinen bir dünyayı **Geri yükle** ile
  kurtarabilirsin. Dünya silerken önce yedeklemek ister misin diye sorulur. Kaç yedek saklanacağı
  Ayarlar → Oyun'dan seçilir.
- **Çökünce tek tıkla düzeltme:** oyun bir mod yüzünden çökerse çöküş penceresinde **Eksik modu kur**
  ve **Sorunlu modu kapat** düğmeleri çıkar, ardından **Tekrar oyna** ile devam edersin.
- **Arkadaşın ne oynuyor:** Arkadaşlar sayfasında oyundaki arkadaşının hangi sürümü oynadığı yazar.
  Sunucusunu da paylaşıyorsa **Yanına git** ile seçtiğin profille aynı sunucuya bağlanabilirsin.
  Ayarlar → Arkadaşlar'da iki şalter var: oyun bilgisi açık, sunucu adresi kapalı başlar.

### Düzeltildi
- **Android'de oyun hiç açılmıyordu:** OYNA'ya basınca oyun ekranı hemen kapanıyordu. Ekranın açılış
  sırası düzeltildi, oyun motorunun ve Java'nın eksik olan iki parçası eklendi.

### Güvenlik
- Linux sürümünün masaüstüyle konuşmak için kullandığı kütüphane (zbus) güvenlik açıkları
  kapatılmış sürüme güncellendi.

## [0.37.0] — 2026-12-27

### Değişti
- **Yeni logo:** launcher'ın logosu ve uygulama simgesi yenilendi: turkuaz MMC bloğu ve üstünde duran
  karakter.

## [0.36.1] — 2026-12-12

### Düzeltildi
- **Şematiklerin 3D önizlemesi açılmıyordu:** önizleme her zaman "3D önizleme açılamadı" diyordu, çünkü
  launcher'ın güvenlik kuralı doku resminin yüklenme yolunu engelliyordu. Artık önizleme açılıyor.

## [0.36.0] — 2026-12-11

### Eklendi
- **Şematikler:** Litematica kurulu bir profilin varsa kenar çubuğunda yeni **Şematikler** sayfası
  çıkar. Oyunda kaydettiğin yapıları döndürülebilen 3D önizlemede oyundaki dokularıyla görebilir,
  kurmak için hangi bloktan kaç tane gerektiğini (malzeme listesi) okuyabilirsin. **Nasıl
  kullanılır?** düğmesi Litematica'yla yapı kaydetmeyi ve yüklemeyi 3 adımda anlatır.

### Güvenlik
- İnternetten gelen verileri okuyan kütüphaneler güvenlik açıkları kapatılmış sürümlere güncellendi.

## [0.35.0] — 2026-11-18

### Eklendi
- **Launcher'da aç:** MehburMC Kütüphane sitesindeki bir içeriğin **Launcher'da aç** düğmesi
  launcher'ı açar (açıksa öne getirir) ve içeriği Kütüphane sekmesinde vurgular; oradan tek tıkla
  kurabilirsin. Bağlantı hiçbir şeyi kendiliğinden kurmaz.

## [0.34.0] — 2026-11-18

### Eklendi
- **Performans modları:** modlu bir profilin Genel sekmesindeki **Tek tıkla kur** düğmesi ModernFix
  (daha hızlı açılış) ve FerriteCore'u (daha az bellek) kurar. Sürüm için olmayan mod atlanır.

### Değişti
- **Daha hızlı ilk açılış:** aynı anda inen dosya sayısının varsayılanı 8'den 32'ye çıktı; bir sürümün
  ilk hazırlığı ölçümde ~105 sn'den ~76 sn'ye indi. Ayarı elle değiştirdiysen dokunulmaz.

## [0.33.0] — 2026-11-18

### Eklendi
- **MehburMC Kütüphane sitesi için hazırlık:** onaylı modlar, modpack'ler, resource pack'ler ve
  shader'lar yakında [mehburmclibrary.github.io](https://mehburmclibrary.github.io) adresinde giriş
  yapmadan görülüp indirilebilecek. Sunucu tarafı `supabase/library_web.sql` ile eklendi.
- **Admin → Onay kuyruğu:** siteden yüklenen içerik "Siteden yüklendi" rozetiyle görünür.

## [0.32.1] — 2026-12-27

### Eklendi
- **Android sürümüne ilk adım:** launcher artık telefona kurulabilen bir APK olarak da derlenebiliyor
  (arm64, `npm run package:android`).
- **Telefon arayüzü:** telefonda altta Oyna, Profiller, Mod Tarayıcı, Arkadaşlar sekmeleri ve bütün
  sayfaları açan bir Menü var; Android'in geri tuşu önceki sayfaya döner, açık pencereyi ya da
  sohbeti kapatır. Arkadaş sohbeti ve "Admine yaz" konuları telefonda tam ekran açılır; sayfalar
  dar ekrana sığar. Sesli aramalar için mikrofon izni eklendi.
- **Oyun telefonda açılıyor (deneme):** Android sürümünde OYNA artık Minecraft'ı telefonda başlatıyor.
  Gereken Java ilk oyunda indirilir; oyun ayrı bir ekranda açılır. Menülerde dokunarak gezinebilir,
  dünyada sürükleyerek etrafa bakabilir, dokunarak blok koyup basılı tutarak kırabilirsin; geri tuşu
  ESC'dir, sağ üstteki düğme klavyeyi açar.
- **Telefonda oyun içi düğmeler:** dünyadayken sol altta yürüme çubuğu (sonuna kadar itince koşarsın),
  sağ altta zıpla, eğil ve envanter, sol üstte duraklat, sohbet, kamera açısı ve eşya at düğmeleri
  var; alttaki eşya çubuğuna dokunarak yuva seçebilirsin. Menülerde düğmeler gizlenir.
- **Telefon ayarları:** Ayarlar'daki yeni "Telefonda oyun" bölümünden grafik çevirmenini,
  çözünürlüğü, bakış hassasiyetini, düğme boyutunu ve görünürlüğünü değiştirebilirsin.
- **Launcher telefondaki oyunu takip ediyor:** oyun açıkken "oynanıyor" görünür ve Durdur ile
  kapatılabilir; oyun bitince oynama süresi kaydedilir, çökerse nedeni gösterilir.

### Düzeltildi
- **Android uygulaması açıldıktan birkaç saniye sonra kapanıyordu:** telefonda ilk internet
  bağlantısında güvenlik sertifikası doğrulanamayıp uygulama çöküyordu. Artık sertifikalar
  uygulamayla gelen güvenilir listeyle doğrulanıyor.
- Güvenlik açığı bulunan üç kütüphane (serde_json, url, cookie) güvenli sürümlerine yükseltildi.

## [0.32.0] — 2026-11-10

### Eklendi
- **Admine yaz:** kenar çubuğundaki yeni sayfadan MehburMC yöneticilerine konu açıp yazabilirsin;
  cevaplar aynı yerde görünür, yeni cevap gelince rozet çıkar. Banlıysan ban ekranındaki
  **Admine yaz (itiraz et)** düğmesiyle itiraz edebilirsin.
- **Admin → Mesajlar:** bütün yöneticiler oyuncuların konularını görür, cevaplar, kapatır ya da yeniden
  açar. Konuyu açan oyuncunun hesap adları görünür; kötü bir şey yazdıysa **Banla** ile oradan banlanır.

## [0.31.2] — 2026-11-03

### Güvenlik
- Güvenli bağlantı (TLS) kütüphaneleri, zip okuyucu ve güncelleme eklentisi bilinen açıklardan
  arındırılmış sürümlere güncellendi (rustls 0.23.46, rustls-webpki 0.103.16, webpki-root-certs
  1.0.11, zip 9.3.0, tauri-plugin-updater 2.14.1).
- Adı okunamayan bir dosya içeren arşivler kütüphane taramasında güvensiz sayılır.

### Diğer
- Proje GPL-3.0 lisansıyla yayımlanıyor; testler her gönderimde GitHub'da otomatik çalışıyor.

## [0.31.1] — 2026-11-02

### Değişti
- **Arkadaş kodu 8 karakter oldu:** kodlar artık `MEHBUR-XXXXXXXX` biçiminde. Mevcut kodlar ilk 4
  karakterini korur, sonuna 4 karakter eklenir; eski kısa kod artık çalışmaz. Arkadaşlıklar ve
  mesajlar etkilenmez.

## [0.31.0] — 2026-11-01

### Eklendi
- **Modları başka profile aktarma:** Mod Toggle sayfasındaki **Başka profile aktar** düğmesi bir
  profilin bütün modlarını seçtiğin profile gönderir. Hedef aynı sürümdeyse dosyalar kopyalanır;
  sürüm ya da mod yükleyici farklıysa her modun o sürümü Modrinth'te aranır, gerekli bağımlılıklarıyla
  birlikte indirilir. Kapalı modlar kapalı kalır, hedefteki modlara dokunulmaz. Bulunamayan modlar
  aktarılmaz, adları sonunda listelenir.

## [0.30.0] — 2026-11-01

### Eklendi
- **Linux sürümü:** Ubuntu 26.04 ve MehburOS için `.deb` paketi. Launcher, Java kurulumu ve oyun
  Linux'ta çalışır, launcher kendini imzalı paketle günceller. Sesli arama ve ekran paylaşımı
  Linux sürümünde henüz yoktur.
- **Profil fotoğrafına hareketli GIF:** GIF artık ilk karesiyle sınırlı değil, launcher'da hareket
  eder. Arkadaşların da hareketli görür; sunucu sınırına sığması için onlara giden kopya gerekirse
  küçültülür ya da kare atlar.

## [0.29.1] — 2026-11-01

### Düzeltildi
- **İki hesap aynı anda "Aktif" görünmüyor:** bir hesabı yeniden adlandırıp eski adıyla yeni hesap
  açınca ikisi aynı kimliği paylaşıyordu. Yeni hesap artık kendi kimliğini alıyor; bu durumdaki
  mevcut hesaplar launcher açılınca kendiliğinden ayrılıyor. Paylaşılan fotoğraf ve skin eski
  hesapta kalıyor.

## [0.29.0] — 2026-10-31

### Eklendi
- **Profil fotoğrafı artık her türden olabilir:** JPG, PNG, WebP, GIF, BMP, TIFF, ICO, TGA, QOI,
  PNM, HDR, EXR, DDS; bilgisayarda bileşeni varsa HEIC (iPhone), AVIF, JPEG XL, JPEG XR ve kamera
  RAW dosyaları da. Windows uzantısı eksikse launcher hangisini kuracağını söyler.
- Telefon fotoğrafları yan görünmez: fotoğrafın yön bilgisi uygulanır.

### Değişti
- Fotoğraf dosyası sınırı 10 MB'tan 200 MB'a, 4096 pikselden 30000 piksele çıktı; 48 MP'lik
  telefon fotoğrafları da açılır.

## [0.28.0] — 2026-10-30

### Eklendi
- **Ayarlar → Vurgu rengi → Özel renk**: tema artık dört renkle sınırlı değil. Renk alanı, ton
  çubuğu ya da renk koduyla (`#FF8800`) istediğin rengi seç; launcher sen sürüklerken anında
  o renge döner. Çok koyu renkler yazılar okunabilsin diye biraz daha açık gösterilir. Hazır
  renklerden birine tıklamak özel rengi kaldırır.

### Düzeltildi
- Vurgu rengi değişince arka plan efekti artık yeni rengi hemen alıyor.

## [0.27.0] — 2026-10-29

### Eklendi
- **Ayarlar → Oyun açılınca → Kapat, oyun kapanınca aç**: oyun ana menüye gelince launcher
  penceresi kapanır (belleği boşaltır), launcher arka planda oyunu bekler ve oyun kapanınca
  kendiliğinden yeniden açılır. "Kapat"tan farklı olarak oynama süresi kaydedilir. Sesli
  aramadaysan launcher kapanmaz, küçülür.

## [0.26.1] — 2026-10-29

### Değişti
- **Mod grupları** artık modları tek tek seçtirmiyor: **Yeni grup** modların o anki açık/kapalı
  halini kaydeder, **Uygula** tek tıkla o hale getirir. Kartta grup modlarla aynıysa **Etkin**
  yazar; disket simgesi grubu şu anki halle günceller. 0.26.0'da oluşturulan gruplar, içindeki
  modları açan gruplar olarak çalışmaya devam eder.

## [0.26.0] — 2026-10-27

### Eklendi
- **Mod grupları** (Mod Toggle): birlikte açılıp kapanan modları adlandırılmış gruplara topla ve
  bir grubu tek tıkla aç/kapat; gruba girmeyen modlara dokunulmaz. Grupların adı değiştirilebilir,
  modları düzenlenebilir, silinebilir. Her profilin grupları ayrıdır.

## [0.25.1] — 2026-10-25

### Düzeltildi
- Sunucu modpack, resource pack ve shader yüklemelerine henüz hazır değilken Kütüphane ham bir
  sunucu hatası ("mime type … is not supported") yerine ne yapılması gerektiğini söyler.

## [0.25.0] — 2026-10-25

### Değişti
- **Kütüphaneye modpack yüklemek** artık dosya seçmek yerine **profillerinden birini seçmek**:
  launcher profili otomatik olarak Modrinth modpack'ine çevirir. Modrinth'teki mod, resource
  pack ve shader'lar bağlantı olarak eklenir; diğer dosyalar ve ayarlar pakete konur. Dünyalar,
  loglar, ekran görüntüleri ve kişisel ayarlar eklenmez. Hazır `.mrpack` dosyası seçmek hâlâ
  mümkün.

## [0.24.0] — 2026-10-24

### Eklendi
- **Ekran paylaşma:** sesli aramada (ikili veya grup) çubuktaki **Ekranı paylaş** ile tüm ekranı
  ya da bir pencereyi paylaş. Kalite seçilebilir (720p 30 / 1080p 30 / 1080p 60 FPS);
  istersen bilgisayar sesi de gider. İzleyen taraf paylaşımı launcher içinde bir panelde ya da
  **tam ekran** görür; birden çok kişi paylaşıyorsa aralarında geçiş yapar.

## [0.23.0] — 2026-10-24

### Eklendi
- **MehburMC Kütüphanesi** artık modların yanında **modpack** (Modrinth `.mrpack`), **resource
  pack** ve **shader** (`.zip`) da kabul eder. **Yükle**'ye basınca önce türü seçersin; her dosya
  yine otomatik kontrolden geçer ve admin onayından sonra yayınlanır. Paketler 50 MB'ye kadar.
- Kütüphanede **Tümü / Modlar / Modpackler / Resource packler / Shaderlar** süzgeci ve her
  kartta tür rozeti.
- Modpack'i **Profil olarak kur** ile yeni bir profil olarak kurarsın; resource pack ve shader
  seçili profile kurulur (shader için profilde Iris veya OptiFine gerekir).

### Değişti
- Kütüphanedeki yüklemelerin toplamı kişi başı 200 MB ile sınırlı.

## [0.22.1] — 2026-10-22

### Değişti
- **Minecraft haberleri** ana sayfada canlı yenilenir: sayfa açıkken birkaç dakikada bir ve
  launcher'a geri döndüğünde. Sonradan gelen haberlerde **Yeni** rozeti çıkar.

## [0.22.0] — 2026-10-21

### Eklendi
- **Sesli sohbet:** arkadaşını sohbet başlığındaki telefon simgesiyle ara ya da bir grupta
  **Sesli sohbet başlat** (en fazla 16 kişi). Gelen aramada zil çalar ve görev çubuğu yanıp söner.
  Aramadayken sağ alttaki çubukta konuşanın etrafında yeşil halka, kişi başı ses düzeyi,
  **Mikrofonu kapat**, **Sesi kapat** ve **Aramadan ayrıl** var. Launcher küçültülmüşken ve oyun
  açıkken de arama sürer.
- **Ayarlar → Sesli sohbet:** mikrofon seçimi, mikrofon testi ve **IP adresimi gizle** (varsayılan
  açık: ses aktarım sunucusundan geçer, aramadaki kişiler IP adresini görmez).

### Değişti
- "Oyun açılınca kapat" seçiliyken sesli aramadaysan launcher kapanmaz, küçülür.

## [0.21.0] — 2026-10-21

### Eklendi
- **Takma ad:** Arkadaşlar'da bir arkadaşının sohbet başlığındaki kalem simgesiyle ona kendi
  verdiğin bir ad koy. Bu adı yalnızca sen görürsün; gerçek adı yanında parantez içinde durur.
- **Grup sohbetleri:** Arkadaşlar sayfasının solunda **Gruplar** bölümü. **+** ile ad verip
  arkadaşlarını seç (en fazla 16 kişi). Grubun kurucusu adı değiştirir, üye ekler veya çıkarır;
  herkes gruptan ayrılabilir. Okunmamış grup mesajları da kenar çubuğundaki sayıya eklenir.

## [0.20.1] — 2026-10-20

### Kaldırıldı
- Ayarlar → Gelişmiş'teki **CurseForge API anahtarı** alanı. CurseForge `.zip` paketi kurulamazsa launcher
  artık paketin Modrinth (`.mrpack`) sürümünü kullanmanı önerir.

## [0.20.0] — 2026-10-20

### Eklendi
- **Google ile giriş yap:** giriş ekranında yeni düğme. Tarayıcıda Google hesabını seçip launcher'a
  dönmen yeterli; parolan launcher'a hiç gelmez.

### Değişti
- **Çıkış yap** artık Ayarlar'ın en altında neon kırmızı bir düğme (onay sorar).

## [0.19.0] — 2026-10-20

### Eklendi
- **Çevrim dışı hesap:** Hesap oluştur ekranında **Çevrim dışı hesap oluştur**. E-posta ve şifre gerekmez,
  hesap yalnızca bu bilgisayarda durur. Bu hesapla oyun Demo modunda açılır (sunuculara girilemez);
  Mod Tarayıcısı, Sunucular, Arkadaşlar, SkinMC, topluluk skinleri ve skin paylaşma kapalıdır;
  MehburMC Kütüphanesine mod yüklenemez, admin olunamaz ve özel skin alınamaz. Ayarlar → Hesap'tan
  çıkıp istediğin zaman e-postayla kayıt olabilirsin.

## [0.18.1] — 2026-10-15

### Eklendi
- **Admin → Oyuncular:** satırdan **Özel skin gönder** (kurucu): her özel skin/pelerin için şalterle ver veya
  geri al. Yöneticiler için **Yöneticilikten çıkar** düğmesi; satır işlemleri tek yerde toplandı.

## [0.18.0] — 2026-10-15

### Eklendi
- **Admin → Oyuncular:** e-postayla kayıtlı bütün oyuncular tek listede; çevrimiçi olanlar üstte,
  isim veya arkadaş koduyla süzme, katılma ve son görülme tarihi, satırdan banla / banı kaldır /
  yönetici yap. E-posta adresleri gösterilmez.

### Değişti
- Mod şalterleri artık kayarak açılıp kapanıyor ve tıkladığın anda dönüyor.

### Düzeltildi
- Mod listelerinde şalterin animasyonu hiç oynamıyordu (satır her seferinde baştan çiziliyordu).
- Profilin İçerik ve Dosyalar sekmesinde şaltere hızlı çift tıklamak "dosya bulunamadı" hatası veriyordu.
- Mod Aç/Kapa'da hızlı profil değiştirince eski profilin modları görünebiliyordu.
- **Tümünü aç/kapat** bir modda hata alınca geri kalanları işlemeden duruyordu.
- "Açık"/"Kapalı" filtresindeyken kapatılan mod animasyon görünmeden kayboluyordu.

## [0.17.2] — 2026-10-14

### Düzeltildi
- 0.17.1 güncellemesinden sonra masaüstü ve Başlat menüsü kısayollarının simgesi boş görünüyordu;
  kısayollar artık simgesiyle birlikte yeni yere yönlendiriliyor.

## [0.17.1] — 2026-10-14

### Değişti
- Launcher artık `%LOCALAPPDATA%`'ya hiçbir şey yazmıyor; her şey `%APPDATA%\MehburMC` altında.
  Program `%APPDATA%\MehburMC\app`'e kuruluyor, arayüzün tarayıcı verisi `game\mc\cache\webview`'da.
  Güncelleme eski kurulumu ve verisini otomatik taşır, Local'deki klasörleri siler, kısayolları düzeltir.

## [0.17.0] — 2026-10-09

### Eklendi
- **SkinMC:** Skin & Cape → Hazırlar'da yeni **SkinMC** bölümü. skinmc.net'teki skinlere launcher'dan
  göz at: en yeni, bugünün, bu haftanın, bu ayın veya rastgele skinler; etiketle ara (ör. cat, ninja);
  **Daha fazla yükle** ile sayfa sayfa devam et. Tıkla önizle, **+** ile kütüphanene ekle. Her skin
  yapan kişinin adıyla gösterilir.

## [0.16.0] — 2026-10-08

### Eklendi
- **104 skin ve 104 pelerin:** MehburMC koleksiyonuna 73 yeni skin (pilot, hemşire, dedektif,
  kovboy, sihirbaz, DJ, kaykaycı, hokeyci, kral, kraliçe, melek, viking, samuray, mumya, hayalet,
  kardan adam, noel baba, dalgıç…) ve 80 yeni pelerin (kalp, kılıç, taç, çapa, roket, kale,
  kelebek, şerit, şevron, puantiye, mermer, tuğla, kristal, kutup ışıkları…) eklendi.
- **Koleksiyonda arama:** Skin & Cape → Hazırlar → MehburMC koleksiyonu'nda adıyla ara; liste ilk
  24 tasarımla açılır, **Tümünü göster** ile hepsi görünür.

## [0.15.0] — 2026-10-08

### Eklendi
- **Aynı profili iki hesapla aynı anda aç:** oyun açıkken başka bir hesaba geçip **OYNA**'ya
  basarak aynı profili ikinci kez başlatabilirsin (ör. ana hesabınla oynarken bir sunucuda AFK
  hesabın açık kalsın). Oyna sayfası profilde açık olan her oyunu hesap adıyla ve kendi
  **Durdur** düğmesiyle gösterir. Aynı hesapla iki kez girilemez; oyunlardan biri açıkken
  modları değiştirme/silme ve onarım yine kilitlidir.

## [0.14.2] — 2026-10-07

### Değişti
- MehburMC Kütüphanesi yine yalnızca modlar için. 20 skin ve 15 pelerin yalnızca
  **Skin & Cape → Hazırlar → MehburMC koleksiyonu** bölümünde.

## [0.14.1] — 2026-10-07

### Değişti
- Yeni 20 skin ve 15 pelerin artık **Skin & Cape → Hazırlar → MehburMC koleksiyonu** bölümünde de
  listeleniyor (MehburMC Kütüphanesi'ndeki Skinler/Pelerinler sekmeleri de duruyor).

## [0.14.0] — 2026-10-07

### Eklendi
- **MehburMC Kütüphanesi'nde Skinler ve Pelerinler:** Mod Tarayıcı → MehburMC Kütüphanesi'nde
  artık **Modlar / Skinler / Pelerinler** var. 20 yeni özgün skin (aşçı, doktor, itfaiyeci,
  vampir, elf, peri, basketbolcu, kayakçı, dört mevsim, madenci, oduncu…) ve 15 yeni pelerin
  (okyanus, lav, sakura, ejderha pulu, dolunay, kamuflaj…). Hepsi ücretsiz: tıkla 3B önizle,
  **Ekle** ile Skin & Cape kütüphanene al.

## [0.13.1] — 2026-10-07

### Eklendi
- **Admin → Topluluk** (yalnızca kurucu): topluluktaki tüm skin ve pelerinleri (arkadaşlara özel
  olanlar dahil) önizlemeleriyle gör, **Kaldır**, yanlışlıkla kaldırdığını **Kaldırılanlar**'dan
  **Geri getir**, gerekirse paylaşanı banla.

## [0.13.0] — 2026-10-07

### Değişti
- **MehburMC skin'i ve pelerini artık herkese açık değil.** Kütüphanelerde hazır gelen eski
  MehburMC skin/pelerini ve Hazırlar'daki MehburMC kartı kaldırıldı; launcher açılınca
  kütüphanenden de silinir ve artık toplulukta paylaşılamaz.

### Eklendi
- **Özel MehburMC dokuları:** yeni MehburMC tasarımları yalnızca sunucuda durur. Kurucu bir
  kişiye gönderdiğinde skin/pelerin o kişinin launcher'ına kendiliğinden eklenir (kartında
  kilit simgesi var, paylaşılamaz); geri alındığında kaldırılır.
- **Admin → Özel dokular** (yalnızca kurucu): PNG yükle, kişileri seç, gönder/geri al, sil.
- Kurucu, Topluluk'taki bir paylaşımı **Topluluktan kaldır (admin)** ile kaldırabilir.

## [0.12.0] — 2026-10-06

### Eklendi
- **MehburMC hesabı (zorunlu):** launcher artık e-posta ve şifreyle giriş istiyor. Hesap
  oluştururken ve şifre sıfırlarken e-postana gelen 6 haneli kodu launcher'a yazman yeterli.
  Daha önce arkadaşlar özelliğini ya da hesap adlarını kullandıysan **Hesap oluştur** mevcut
  kimliğini hesaba dönüştürür: arkadaşların, ayrılmış adların ve paylaşımların kaybolmaz.
  Bir kez giriş yaptıktan sonra internet yokken de oynayabilirsin.
- **Ayarlar → MehburMC hesabı:** hangi e-postayla girdiğini gör, **Çıkış yap**.
- **Admin bildirimleri** (yalnızca yöneticilere görünür): MehburMC Kütüphanesi onay kuyruğu
  (mod, onaylayan adminin launcher'ında yeniden taranır), yayındaki modlar, bildirilen
  mod/skin/pelerinler, süreli veya kalıcı ban, yönetici atama.
- Yasaklanan hesap launcher'ı kullanamaz; ekranda bitiş tarihi ve sebep görünür.

## [0.11.0] — 2026-10-06

### Eklendi
- **MehburMC Kütüphanesi:** Mod Tarayıcı'da yeni sekme. Kendi mod jar'ını **Mod yükle** ile
  kütüphaneye gönder; launcher dosyayı önce **otomatik güvenlik kontrolünden** geçirir
  (veri sızdırma adresleri, hesap/tarayıcı dosyalarına erişim, gizli kod yükleme, gömülü
  .exe, zip bombası, geçersiz mod tanımı engellenir; ağ, program çalıştırma gibi davranışlar
  uyarı olarak gösterilir). Geçen modlar **admin onayından sonra** herkese yayınlanır;
  o zamana kadar **Yüklediklerim** bölümünde "Onay bekliyor" olarak görünür, istediğin an
  **Geri çek**.
- Onaylı modları tek tıkla kur: dosya indirildikten sonra SHA-1 ile doğrulanır ve senin
  launcher'ında yeniden taranır; uyarı varsa kurmadan önce sorulur. Profilin mod loader'ına
  uymayan modlar kurulamaz. Şüpheli modu **Bildir**.

## [0.10.0] — 2026-10-06

### Eklendi
- **Mod Toggle sayfası:** bir profilin bütün modları ikon, ad ve sürümüyle tek listede; her
  birini anahtarla aç/kapat. Arama, Tümü/Açık/Kapalı süzgeci, "X / Y açık" sayacı ve
  **Hepsini aç / Hepsini kapat** (arama ya da süzgeç varken yalnızca görünenler). Oyun
  çalışırken liste kilitlenir.
- Modrinth'in tanımadığı modlar (ve internet yokken hepsi) artık dosya adı yerine jar'ın
  içindeki gerçek ad, sürüm ve ikonla görünür (Fabric, Quilt, Forge, NeoForge).

### Düzeltildi
- Bir modun hem açık hem kapalı kopyası varken (`a.jar` ve `a.jar.disabled`) aç/kapa
  yapmak birini sessizce siliyordu; artık reddediliyor.
- Oyun çalışırken profil sayfasından da mod/resource pack/shader açılıp kapatılamaz.

## [0.9.0] — 2026-10-06

### Eklendi
- **Skin ve pelerin paylaşma:** kütüphanendeki her kartta **Paylaş** var. **Herkes** ya da
  **Arkadaşlara özel** seçip paylaşırsın; paylaşan olarak seçili hesabının adı görünür.
  Paylaşılan kartta küçük bir dünya/kişiler simgesi çıkar; aynı düğmeden **Geri çek**.
- **Topluluk:** Hazır skinler'in en üstünde diğer MehburMC kullanıcılarının paylaştıkları.
  Önizle, **+** ile kütüphanene ekle, istersen tasarımcıda düzenle.
- **Bildir:** uygunsuz ya da izinsiz paylaşımları sebebiyle bildir; bildirdiğin paylaşım sana
  artık gösterilmez (bildirimler yöneticiler için kaydedilir).

## [0.8.0] — 2026-10-06

### Eklendi
- **Mod Tarayıcı'da kurulu olanlar:** hedef profilde zaten kurulu olan mod, resource pack ve
  shader'lar aramada **Kurulu** olarak görünür (kapalı olanlar "Kurulu (kapalı)").
- **Kurulu** düğmesine basınca **Sil** seçeneği çıkar; "Silmek istediğinize emin misiniz?"
  sorusunu **Sil** ile onaylarsan projenin profildeki tüm dosyaları silinir, **İptal** ile
  vazgeçersin. Kurduktan hemen sonra da düğme **Kurulu** olur.

### Değişti
- Oyun çalışırken profilin mod, resource pack ve shader dosyaları silinemez (anlaşılır bir
  uyarı verilir).

## [0.7.0] — 2026-10-06

### Eklendi
- **Sunucular sayfası:** favori sunucuların ve her profilin oyun içi Çok Oyunculu listesi
  tek yerde. Her sunucunun simgesi, renkli açıklaması (MOTD), oyuncu sayısı ve pingi canlı
  görünür; **Yenile** ile tekrar sorgulanır.
- **Bağlan:** seçili profili başlatır ve oyun açılınca sunucuya doğrudan bağlanır
  (1.20+ Hızlı Oyun, eski sürümlerde `--server`).
- Sunucu ekle (favorilere ya da profilin oyun içi listesine), yıldızla favorile, adresi
  kopyala, onaylayarak sil. Oyun çalışırken oyunun listesi değiştirilemez.
- `play.ornek.com` gibi portsuz adreslerde SRV kayıtları oyundaki gibi kullanılır.

## [0.6.0] — 2026-10-06

### Eklendi
- **Benzersiz kullanıcı adları:** bir ad tüm MehburMC kullanıcıları arasında yalnızca bir
  kişiye ait. Başkası almışsa "Bu kullanıcı adı alındı. Lütfen başka bir ad seçiniz." yazar.
  Hesap oluşturmak ve adı değiştirmek için internet gerekir; hesabı silince adı serbest kalır.
- Önceden oluşturduğun bir hesabın adını başkası senden önce aldıysa hesap kartında
  "yeniden adlandır" uyarısı çıkar.

### Değişti
- "Arkadaşları kapat ve verilerimi sil" artık hesap adlarını silmiyor; adların ayrılmış kalıyor.

## [0.5.0] — 2026-10-06

### Eklendi
- **Çevrimiçi göstergesi:** launcher açıkken arkadaşların seni çevrimiçi görür. Çevrimiçi
  olanların profil fotoğrafının sağ altında neon lime bir daire yanar ve listenin en üstüne
  çıkarlar. Kendi aktif hesabının fotoğrafındaki daire, arkadaşlarına çevrimiçi göründüğünü
  gösterir; launcher'ı kapatınca çevrimdışı olursun.

## [0.4.0] — 2026-10-05

### Eklendi
- **Profil fotoğrafı:** Hesaplar'da her hesabın fotoğrafı var. Başta skininin kafası (skin
  yoksa oyunun o hesaba verdiği varsayılan skin); sol alttaki **+** ile bilgisayarından `.png`
  seçebilirsin. **Skin kafasına dön** ile geri alırsın.
- Arkadaşların seçili hesabının fotoğrafını Arkadaşlar listesinde ve sohbette görür.

### Düzeltildi
- Arkadaşın paylaştığı Modrinth modları artık sürüm adı yerine mod adıyla görünüyor.

## [0.3.0] — 2026-10-05

### Eklendi
- **Arkadaşlar:** arkadaş koduyla (`MEHBUR-XXXX`) arkadaş ekle, mesajlaş, okunmamış mesajları
  kenar çubuğunda gör. İsteğe bağlıdır; ilk açışta onay istenir.
- **Mod paylaşma:** bir profilin mod listesini arkadaşlarınla paylaş; arkadaşının modlarını
  seçip kendi profiline tek tıkla kur. Modrinth'teki modlar Modrinth'ten indirilir, diğerleri
  arkadaşının yüklediği dosyadan doğrulanarak gelir.
- Arkadaşları kapatınca tüm verilerin sunucudan silinir.

### Değişti
- Yeni MehburMC logosu (uygulama ikonu, kurulum ve başlık çubuğu).

## [0.2.2] — 2026-10-04

### Değişti
- İndirme sayfası sadeleşti: sürümlerde yalnızca kurulum dosyası (`setup.exe`) var.
- Güncelleme bilgisi artık ayrı bir yerden okunuyor. **0.2.1 ve öncesinden** gelenler bu sürümü
  bir kez elle kurmalı; sonraki güncellemeler yine Güncelle butonuyla gelir.

## [0.2.1] — 2026-10-04

### Değişti
- Başlık çubuğunda "MehburMC Launcher" yazısının yanında yüklü sürüm görünüyor; **Güncelle**
  butonu sürümün hemen yanında.

## [0.2.0] — 2026-10-04

### Eklendi
- **Güncelle butonu:** yeni sürüm çıktığında başlık çubuğunda, "MehburMC Launcher" yazısının
  yanında görünür. Tıklayınca güncelleme indirilir, kurulum açılır ve launcher yeni sürümle
  yeniden başlar.
- **Yenilikler sekmesi:** güncellemeden sonraki ilk açılışta bu sayfa kendiliğinden açılır;
  önceki sürümlerin notları da burada.
- **Skin stüdyosu:** hazır skin ve pelerinler (oyunun varsayılan skinleri kurulu sürümden
  okunur + 12 skin / 10 pelerinlik özgün MehburMC koleksiyonu) ve canlı 3B önizlemeli piksel
  editörü (kalem, silgi, kova, damlalık, çizgi, ayna modu, katmanlar, geri al/ileri al).
- **MehburMC skin'i ve pelerini** her kullanıcının kütüphanesine hazır gelir.
- **Hesap adını değiştirme:** Hesaplar ekranında kalem simgesiyle; oyundaki ad yeni ada göre
  değişir, skin atamaları korunur.

### Değişti
- Hesaplar ekranında "Offline hesap" yazıları kaldırıldı; kutu artık "Yeni hesap oluştur".
- Kurulum dosyası (setup .exe) artık MehburMC logosunu taşıyor.
- Proje GitHub'da herkese açık; otomatik güncelleme bu sürümle çalışmaya başladı.

### Kaldırıldı
- Premium kavramı: "premium değil" rozeti ve oyuncu adından skin kopyalama.

## [0.1.0] — 2026-10-04

İlk sürüm. Geliştirme fazları ve kararlar için [ARCHITECTURE.md](ARCHITECTURE.md).

### Eklendi
- **Temel (Faz 1):** Tauri 2 + React kabuğu, neon tema ve vurgu renkleri, çerçevesiz pencere,
  TR/EN arayüz, `Paths` (standart / portable / yönlendirme), dönen loglar, hata modeli.
- **Vanilla başlatma (Faz 2):** sürüm manifesti, paralel ve devam ettirilebilir indirici,
  kütüphane/native/asset kurulumu, otomatik Java (Temurin), offline başlatma, eski sürüm desteği.
- **Profiller (Faz 3):** izole profiller, sürükle-bırak sıralama, kopyala/içe/dışa aktar,
  canlı konsol, indirme kuyruğu (duraklat/devam), offline hesaplar, oynama süresi.
- **Mod yükleyiciler (Faz 4):** Fabric, Quilt, Legacy Fabric, Forge (1.7–güncel), NeoForge,
  OptiFine içe aktarma, tek tıkla shader desteği (Iris/Sodium, Oculus/Embeddium).
- **İçerik (Faz 6):** Modrinth tarayıcısı (mod, modpack, resource pack, shader), zorunlu
  bağımlılık çözümü, güncelleme denetimi, `.mrpack` ve CurseForge içe aktarma.
- **Skin & Cape (Faz 7):** skin/pelerin kütüphanesi, 3B önizleme, CustomSkinLoader ile oyunda
  gösterim.
- **Cila (Faz 8):** Minecraft haberleri, çöküş analizi ve çözüm önerileri, gerçek "oyun
  açılınca kapat", veri klasörünü taşıma, imzalı otomatik güncelleme, NSIS kurulum + portable
  zip, CI iş akışları, animasyonlar, Ayarlar'da Oyun bölümü.
- **Sertleştirme (Faz 9):** dosya diyalogları Rust'a taşındı (webview dosya yolu gönderemez,
  `dialog` izni kaldırıldı); Java yolu ve tehlikeli JVM argümanı doğrulaması; içe aktarılan
  profillerin temizlenmesi; ağ yanıtı boyut sınırı; API anahtarı log maskelemesi; sayfa bazlı
  kod bölme (başlangıç JS'i −%19); uçtan uca hazırlık/içerik/Java entegrasyon testleri;
  kullanım kılavuzu, sorun giderme, geliştirici rehberi, güvenlik politikası.

### Kaldırıldı
- Microsoft girişi — kullanıcı isteğiyle (yalnızca offline hesaplar).
