# Gizlilik Politikası — MehburMC Launcher

Son güncelleme: 30 Aralık 2026

MehburMC Launcher, Minecraft Java Edition'ı başlatmak için ücretsiz bir masaüstü uygulamasıdır.
Bu sayfa, launcher'ın hangi verileri nerede tuttuğunu anlatır. Reklam yoktur, veriler satılmaz
veya paylaşılmaz.

*English summary at the bottom.*

## 1. Yalnızca bilgisayarında kalan veriler

Oyun dosyaları, profiller (instance'lar), modlar, dünyalar, ayarlar, oyun hesaplarının adları,
skin kütüphanen ve günlük (log) dosyaları `%APPDATA%\MehburMC` altında, **yalnızca senin
bilgisayarında** durur ve bize gönderilmez.

**Çevrim dışı hesap** kullanıyorsan launcher sunucumuza hiçbir şey göndermez.

## 2. Sunucuda tutulan veriler

E-posta ya da Google hesabıyla giriş yaparsan aşağıdakiler [Supabase](https://supabase.com)
üzerindeki sunucumuzda saklanır:

| Veri | Neden |
|---|---|
| E-posta adresin (Google ile girişte Google hesabının e-postası, adı ve profil resmi bağlantısı) | Hesabını tanımak, giriş ve şifre sıfırlama |
| Şifren | Yalnızca Supabase'de, şifrelenmiş (hash) olarak; launcher saklamaz. Google ile girişte şifren bize hiç gelmez |
| Oyun hesabı adların | Aynı adın iki kişide olmaması için |
| Arkadaş kodun, görünen adın, profil fotoğrafın, son görülme zamanın | Arkadaşlar özelliği (açarsan) |
| Arkadaşlıkların, mesajların, sohbet grupların ve grup mesajların, arkadaşlarına verdiğin takma adlar (yalnızca sen görürsün) | Arkadaşlar özelliği |
| Şu an oynadığın Minecraft sürümü ve mod yükleyicin; ayrıca **yalnızca sen açarsan** bağlı olduğun sunucunun adresi | Arkadaşlarının ne oynadığını görmesi (bkz. 2.1) |
| Sesli aramalar: kim kimi ne zaman aradı (arama bittikten bir gün sonra silinir) ve bağlantıyı kurmak için gereken teknik bilgiler (teslim edilince, en geç 2 dakikada silinir). **Ses kaydedilmez ve sunucumuzdan geçmez** | Sesli sohbet |
| Paylaştığın skin/pelerinler, yüklediğin modlar ve bunların güvenlik tarama sonuçları, bildirimler | Topluluk ve MehburMC Kütüphanesi |
| Yönetici rütbeleri, yasaklar ve yönetici işlem kayıtları | Kuralların uygulanması |

### 2.1 Arkadaşlarının ne oynadığını görmesi

Arkadaşlar özelliği açıksa, oyun çalışırken bu bilgi sunucuya gönderilir ve yalnızca **kabul ettiğin
arkadaşların** görür:

- **Ne oynadığımı göster** (Ayarlar → Arkadaşlar, açık başlar): Minecraft sürümü ve mod yükleyici.
  Profilinin adı, modların ve dünyaların gönderilmez.
- **Hangi sunucuda olduğumu göster** (kapalı başlar): bağlandığın sunucunun adresi. Launcher bunu oyunun
  günlüğündeki bağlantı satırından okur; sohbet satırlarına bakmaz, günlüğü bir yere göndermez.
  Ev ağındaki (yerel) adresler hiç gönderilmez. Sunucu kendi evindeyse ve ona internet adresinle (IP)
  bağlanıyorsan arkadaşların bu adresi görür.

Yalnız **son durum** tutulur, geçmiş tutulmaz. Oyun kapanınca ya da şalteri kapatınca kayıt silinir.
Launcher beklenmedik biçimde kapanırsa kayıt 90 saniye sonra kimseye gösterilmez ve sonraki temizlikte
silinir. Oyun, sunucudan kendi isteğinle ayrıldığını günlüğe her zaman yazmaz; o zaman adres, sen başka
bir sunucuya ya da dünyaya girene veya oyunu kapatana kadar görünebilir.

Yöneticiler, kuralları uygulamak için hesap adlarını, arkadaş kodlarını, katılma ve son görülme
tarihlerini görebilir; **e-posta adreslerini göremez**.

## 3. Üçüncü taraflar

- **Supabase** — hesap ve sunucu verilerinin barındırıldığı hizmet.
- **Google** — yalnızca "Google ile giriş yap"ı seçersen; giriş Google'ın kendi sayfasında yapılır.
- **Cloudflare** — sesli aramalarda ses aktarım (TURN) sunucusu. "IP adresimi gizle" açıkken (varsayılan)
  ses şifreli olarak Cloudflare üzerinden gider ve aramadaki diğer kişiler IP adresini göremez; kapalıysa
  ses doğrudan gider ve karşı taraf IP adresini görebilir. Bağlantı adresini bulmak için Cloudflare ve
  Google STUN sunucuları da kullanılır.
- **Mojang/Microsoft, Modrinth, CurseForge, SkinMC, Adoptium** — oyun dosyaları, modlar, skinler
  ve Java bu sitelerden doğrudan indirilir. Bu istekler o sitelerin kendi gizlilik politikalarına tabidir.

## 4. Verilerini silmek

- **Arkadaşlar → Arkadaşları kapat ve verilerimi sil**: profilin, fotoğrafın, arkadaşlıkların,
  mesajların, grup üyeliklerin ve grup mesajların, takma adların ve paylaşımların sunucudan silinir.
- Paylaştığın skinleri ve yüklediğin modları istediğin an geri çekebilirsin.
- Hesabının tamamen silinmesi için [GitHub Issues](https://github.com/Mehbur07/MehburMC-Launcher/issues)
  üzerinden istekte bulun (e-posta adresini oraya yazma; seninle iletişime geçilir).

## 5. Değişiklikler

Bu politika değişirse bu sayfa güncellenir ve tarih yenilenir.

---

## English summary

MehburMC Launcher is a free desktop launcher for Minecraft Java Edition. Game files, settings, logs
and skins stay on your computer. If you sign in with email or Google, your email (and, with Google,
your name and profile picture link), game account names, and — only for features you use — your
friend code, profile photo, last-seen time, friendships, messages, shared skins and uploaded mods are
stored on our [Supabase](https://supabase.com) server. While a game runs, accepted friends can see its
Minecraft version and mod loader (on by default) and, only if you turn it on, the address of the server
you are on; both can be switched off in Settings → Friends. Only the current state is kept, no history,
and local network addresses are never sent. Passwords are handled only by Supabase (hashed);
with Google sign-in the launcher never sees your password. Admins can see names and friend codes but
not emails. Offline accounts send nothing to our server. We do not sell or share data and show no ads.
To delete your data use "Friends → Turn off friends and delete my data", withdraw your shares, or
request full account deletion via [GitHub Issues](https://github.com/Mehbur07/MehburMC-Launcher/issues).
