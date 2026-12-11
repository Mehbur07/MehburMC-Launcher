# Şematikler sayfası — tasarım

Tarih: 2026-12-11 · Branch: `feature/schematics` · Karar no: K113 (ARCHITECTURE.md'ye eklenecek)

## Amaç ve neden

Litematica modunu kullanan oyuncular, oyunda kaydettikleri yapıları (şematikleri)
launcher'dan oyunu açmadan görebilsin. Kullanıcının kendi sözüyle amaç:
**"insanların kendi kaydettiği yapılara bakması"**. Yani sayfa, oyuncunun kendi
yapılarını tanıyacağı kadar gerçekçi göstermeli; yapıyı yeniden kurmak isteyene de
malzeme listesi vermeli.

## Kullanıcının verdiği kararlar

1. Soldaki menüde (sidebar) yeni bir **Şematikler** sayfası; yalnızca Litematica
   kurulu bir profil varsa görünür.
2. Sayfada Litematica'nın nasıl çalıştığını anlatan bir **"Nasıl kullanılır?"**
   bölümü.
3. Önizleme **döndürülebilen 3D** (fareyle döndür, tekerlekle yakınlaştır),
   bloklar oyundaki dokularıyla.
4. **Malzeme listesi** (hangi bloktan kaç tane).
5. Yerleşim **A**: liste solda, 3D önizleme sağda; önizlemenin altında
   "Malzemeler" ve "Bilgiler" sekmeleri; üstte profil filtreleri; sağ üstte
   "Nasıl kullanılır?" düğmesi. (Taslak: brainstorm oturumundaki `layout.html`.)
6. Blok şekilleri **Minecraft'ın kendi blockstate/model dosyalarından** okunur
   (merdiven merdiven, çit bağlantılı, meşale ince görünür). Mod blokları için
   modun jar'ına da bakılır; bulunamayan blok düz gri küp olur. Görünmeyen iç
   yüzeyler çizilmez.

## Hedefler

- Profillerdeki `.litematic` dosyalarını listelemek (ad, boyut, blok sayısı, tarih).
- Seçilen şematiği 3D göstermek: gerçek blok şekilleri ve dokuları.
- Malzeme listesi: blok adı (oyunun kendi çevirisiyle), adet, küçük simge.
- Bilgiler: ad, yazar, açıklama, boyut, toplam blok, bölge (region) sayısı,
  oluşturma/değiştirme tarihi.
- "Nasıl kullanılır?": 3 adım (alan seç → kaydet → başka dünyada yükle),
  Türkçe + İngilizce.

## Hedef olmayanlar (bu sürümde yok)

- Şematik silme, yeniden adlandırma, içe aktarma, paylaşma, internetten indirme.
- `.schem` (Sponge), `.nbt` (yapı bloğu) ve eski `.schematic` biçimleri — yalnız `.litematic`.
- Oyun içindeki gibi ışık/gölge hesabı, animasyonlu dokular (ilk kare kullanılır),
  biyoma göre renk (sabit "plains" renkleri kullanılır).
- Android branch'i (bu iş masaüstü — Windows/Linux — içindir).

## Asla olmaması gerekenler (anti-goals)

- Şematik dosyalarına **yazmak** — sayfa salt okunurdur.
- Mojang dokularını/dosyalarını launcher'la **dağıtmak** — her şey kullanıcının
  bilgisayarındaki oyun jar'ından okunur (K59 ile aynı ilke).
- Büyük bir şematik açınca arayüzün **donması** ya da launcher'ın çökmesi.
- Var olan sayfaları/özellikleri bozmak.

## Kısıtlar

- Rust tarafı `launcher-core` + Tauri komutu; arayüz React + TypeScript + Tailwind.
- Yeni Tauri komutları `src-tauri/build.rs` COMMANDS listesine ve capabilities'e
  eklenmeli (`src-tauri/tests/permissions.rs` bunu denetler).
- Bütün yazılar `src/i18n` içinde TR + EN.
- Yerel (çevrimdışı) MehburMC hesabında da açık olmalı (ağ gerektirmez →
  `LOCAL_LOCKED`'a girmez).
- RAM sınırlı bir bilgisayar: ayrıştırma ve mesh üretimi `spawn_blocking` ile,
  boyut sınırlarıyla.

## Yaklaşımlar

**Önizleme türü** (kullanıcı seçti: C)
- A. Litematica'nın kendi küçük resmi + bilgiler — kolay ama resim her dosyada yok.
- B. Üstten harita görünümü — her dosyada çalışır ama yükseklik görünmez.
- **C. Döndürülebilen 3D** — oyundakine en yakın his; en büyük iş. ✔

**Blok şekilleri** (kullanıcı seçti: 3)
- 1. Her blok küp — hızlı ama merdiven/meşale/çiçek kutu görünür.
- 2. Sık blokları elle yazmak — hep eksik kalır, her sürümde bakım ister.
- **3. Oyunun blockstate/model dosyalarını okumak** — neredeyse her blok doğru,
  yeni sürüm blokları kendiliğinden gelir. ✔

**Yerleşim** (kullanıcı seçti: A — liste + yan önizleme; B kart ızgarasıydı).

## Nasıl yapılacak

### 1. Litematica'yı bulmak ve menü görünürlüğü

- Bir profil "Litematica'lı" sayılır: `mods/` klasöründe mod kimliği (jar
  metadata, `content/metadata.rs`) `litematica` olan bir jar varsa — açık ya da
  `.disabled` fark etmez. *(Benim kararım: mod kapatılsa da kaydedilen yapılar
  durur, bakılabilmeli.)*
- Menüdeki **Şematikler** öğesi: en az bir profil Litematica'lıysa görünür.
  Profil listesi değiştikçe (mod kurma/silme) yeniden hesaplanır.
- Sayfadaki profil filtrelerinde yalnız Litematica'lı **ya da** `schematics/`
  klasöründe `.litematic` olan profiller listelenir.

### 2. `.litematic` okuma (`launcher-core::schematic`)

- Dosya gzip'li NBT. Var olan NBT okuyucu (`servers/nbt.rs`) kullanılır
  (gerekirse ortak bir yere taşınır), gzip açma `flate2` ile.
- Sınırlar: dosya ≤ 64 MB, açılmış NBT ≤ 160 MB (+ NBT okuyucuda en çok 1 M etiket); bölge hacmi toplamı ≤ 64 M hücre
  — aşılırsa anlaşılır bir hata (Türkçe/İngilizce) gösterilir.
  *(Sayılar benim kararım; gerçek dosyalarla denenip ayarlanabilir.)*
- `Metadata`: `Name`, `Author`, `Description`, `TimeCreated`, `TimeModified`
  (ms), `EnclosingSize`, `TotalBlocks`, `TotalVolume`, `RegionCount`,
  `PreviewImageData` (int dizisi, ARGB, genelde 140×140; varsa listede küçük
  resim olarak kullanılır). Üst düzeyde `Version`, `MinecraftDataVersion`.
- `Regions/<ad>`: `Position`, `Size` (eksi olabilir), `BlockStatePalette`
  (her biri `Name` + isteğe bağlı `Properties`), `BlockStates` (long dizisi).
  - Bit sayısı = `max(2, ceil(log2(palette_len)))`.
  - Değerler iki long'a taşabilir (Litematica'nın `LitematicaBitArray`'i gibi):
    `start = i*bits`, `startLong = start>>6`, `endLong = ((i+1)*bits-1)>>6`,
    `off = start&63`; aynı long'daysa `(a[s]>>>off)&mask`, değilse
    `((a[s]>>>off) | (a[e]<<(64-off)))&mask`.
  - Sıra: `index = y*sx*sz + z*sx + x` (`sx,sy,sz` = |Size|).
  - Bölgenin en küçük köşesi: her eksende `Position + (Size<0 ? Size+1 : 0)`.
- `TileEntities`/`Entities`/`PendingTicks` bu sürümde okunmaz.

### 3. Liste

- `list_schematics()` → her profil için `schematics/` altı (alt klasörler dahil)
  `.litematic` dosyaları + yalnız Metadata. Önbellek: (yol, değiştirilme zamanı,
  boyut) anahtarıyla bellekte.
- Liste en son değiştirilen üstte. Alt klasör adı listede küçük yazıyla görünür.
- Sayfada "Klasörü aç" düğmesi (profilin `schematics/` klasörü; yoksa oluşturulmaz,
  düğme gizlenir).

### 4. Malzeme listesi

- Bölgelerdeki bütün bloklar sayılır, `air`/`cave_air`/`void_air` hariç.
- Kurallar *(benim kararım, Litematica'nın kendi listesine yakın)*:
  iki parçalı bloklar (kapı, yatak, uzun bitki) yalnız bir parça sayılır;
  `type=double` yarım blok 2 sayılır; `piston_head`, `moving_piston`, `fire`,
  `nether_portal`, `end_portal` gibi eşya olmayanlar sayılmaz; su/lava ayrı bir
  "Sıvılar" satırında gösterilir.
- Adlar oyunun kendi çevirisinden: önce kurulu varlıklardaki (`assets/`)
  `tr_tr.json` (arayüz Türkçeyse), yoksa jar'daki `en_us.json`, o da yoksa
  kimlikten üretilmiş ad ("oak_planks" → "Oak Planks").
- Simge: bloğun modelinden bir doku (üst yüz ya da `particle`), 16×16.
- Liste adede göre çoktan aza; üstte toplam.

### 5. 3D mesh (Rust'ta üretilir)

- **Kaynaklar:** profilin Minecraft sürümünün client jar'ı
  (`versions/<mc>/<mc>.jar`); yoksa kurulu en yeni client jar (`skin/defaults.rs`
  `client_jars` gibi). Üstüne profilin mod jar'larındaki `assets/<ns>/...`
  (blockstates, models, textures). Jar içerik dizini bir kez okunup önbelleğe alınır.
- **Blockstate çözümü:** `variants` (özellik eşleşmesi, liste ise ilki) ve
  `multipart` (`when`, `OR`/`AND` dahil). Varyantın `x`/`y` dönüşü ve `uvlock`.
- **Model çözümü:** `parent` zinciri (`block/cube_all` vb.), `textures` `#ref`
  çözümü, `elements` (`from`/`to`, `rotation` açı + eksen + `rescale`), yüzler
  (`uv`, `texture`, `cullface`, `rotation`, `tintindex`). `builtin/*` veya
  elemansız modeller özel durum (aşağıda).
- **Yüz eleme:** `cullface`'li bir yüz, o yöndeki komşu tam opak bir küpse
  (komşunun modelinin o tarafı tamamen kapatıyor ve dokusu saydam değilse)
  çizilmez. Böylece görünmeyen iç yüzeyler gider.
- **Renk tonu (tint):** çimen, yaprak, su, liken vb. için sabit plains renkleri;
  `redstone_wire` güce göre değil sabit kırmızı.
- **Özel durumlar:**
  - Su/lava: üstü biraz alçak, saydam (su) blok; dokular `water_still`/`lava_still`.
  - Model dosyası olmayan "varlık" blokları (sandık, tabela, yatak, afiş,
    shulker kutusu, kafa vb.): bloğun boyutuna yakın bir kutu, bloğun
    `particle` dokusuyla. *(Benim kararım: tam doğruluk bu sürümde yok.)*
  - Bulunamayan blok/model/doku: düz gri küp.
- **Doku atlası:** kullanılan dokular tek bir PNG atlasında toplanır (en çok
  4096×4096); `.mcmeta` animasyonunda ilk kare.
- **Saydamlık:** üç grup — opak, kesik (`cutout`: yaprak, cam, çiçek; alfa testi),
  yarı saydam (`translucent`: renkli cam, su, buz; harmanlama).
- **Çıktı:** ikili (binary) paket: atlas PNG + üç grup için konum/UV/renk
  dizileri (Float32) + indeksler + sınır kutusu. Tauri'de JSON yerine ham
  bayt yanıtı (`tauri::ipc::Response`) ile gönderilir.
- **Sınır:** toplam üçgen sayısı ≤ 3 M; aşılırsa önizleme yine çizilir ama
  yalnız dış kabuk (iç bloklar atlanır) ve kullanıcıya "çok büyük, basitleştirildi"
  notu gösterilir.

### 6. Arayüz (`src/features/schematics/`)

- `View` türüne `"schematics"`; `Sidebar.tsx` `ITEMS`'e (Mod Toggle'dan sonra),
  ikon lucide'dan (`Box` ya da benzeri). Yalnız Litematica'lı profil varsa.
- `SchematicsPage`: başlık + "Nasıl kullanılır?" düğmesi; profil filtreleri
  ("Tüm profiller" + her profil); sol liste (küçük resim/ikon, ad, boyut);
  sağda önizleme + sekmeler (Malzemeler / Bilgiler). Boş durum: "Henüz şematik
  yok" + "Nasıl kullanılır?"a yönlendirme.
- `SchematicViewer`: three.js (`three` doğrudan bağımlılık olarak eklenir,
  skinview3d'nin kullandığı 0.156.x ile aynı sürüm ki iki kopya olmasın);
  `OrbitControls` (sürükle: döndür, tekerlek: yakınlaştır, sağ tık: kaydır);
  açılışta yapıya göre kamera; "Görünümü sıfırla" düğmesi; yükleniyor durumu.
  Sayfadan çıkınca WebGL kaynakları serbest bırakılır.
- `HowToDialog`: 3 adım (alan seç → kaydet → yükle), kısa ve sade.
- Telefon düzeni (Android branch'i) bu sürümde ele alınmaz.

### 7. Güvenlik

- Tauri komutları dosya yolunu doğrudan almaz: `(instanceId, göreli yol)` alır;
  yol kanonikleştirilip o profilin `schematics/` klasörünün içinde olduğu
  doğrulanır (`..` ve sembolik bağlantı kaçışları reddedilir).
- Ayrıştırıcı güvenilmeyen dosya varsayar: her uzunluk/sınır kontrol edilir,
  `panic` yok (sürümde `panic = "abort"` → çökme olur).

### 8. Testler

- Rust birim testleri: elle üretilmiş küçük `.litematic` (nbt yazıcı + gzip);
  long sınırını aşan bit paketleme; eksi `Size`; malzeme kuralları;
  sahte bir jar (tempdir'de zip) ile model `parent` zinciri, varyant dönüşü,
  multipart `when`, cullface eleme; bozuk/çok büyük dosya → hata, panic yok;
  yol kaçışı reddi.
- Gerçek dosya denemesi (ignored): `MEHBUR_SCHEMATICS=<klasör> cargo test -p launcher-core --lib real_schematics -- --ignored --nocapture`.
- Vitest: sayfa (sahte ipc ile liste, filtre, sekmeler, boş durum), menü
  görünürlüğü; 3D görüntüleyici jsdom'da sahte (mock).
- Gerçek uygulamada görsel kontrol: kullanıcının launcher'ı açıkken değil,
  test kopyasıyla ya da sahte arka uçlu tarayıcı düzeneğiyle (bkz. önceki
  K94/README ekran görüntüsü düzenekleri).

### 9. Belgeler

- ARCHITECTURE.md: K113 satırı.
- CHANGELOG.md `[Unreleased]` → Eklendi.
- docs/KULLANIM.md: "Şematikler" bölümü.

## Yapanın kararına bırakılanlar

- Dosya/modül adları, NBT okuyucunun nereye taşınacağı.
- Sınır sayılarının gerçek dosyalarla ince ayarı.
- Malzeme simgesinin hangi yüzden alınacağı.
- Kamera açılış açısı ve ışık (basit yönlü ışık + ortam ışığı yeterli).
- İş birden fazla PR'a bölünecekse sırası (ör. önce okuma + liste + malzeme,
  sonra 3D) — her PR tek başına anlamlı olmalı.
