# Şematikler Sayfası — Uygulama Planı

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Litematica kurulu profillerdeki `.litematic` şematiklerini listeleyen, oyunun kendi blok modelleri ve dokularıyla döndürülebilir 3D önizleme ve malzeme listesi gösteren bir "Şematikler" sayfası.

**Architecture:** Rust (`launcher-core::schematic`) dosyayı okur, malzemeleri sayar, oyun jar'ından blockstate/model/dokuları çözer ve tek bir ikili mesh paketi (atlas PNG + vertex dizileri) üretir; Tauri komutları bunu ham bayt olarak verir. React sayfası listeyi/sekmeleri gösterir, three.js paketi yalnız ekrana çizer.

**Tech Stack:** Rust (flate2, zip, image, serde_json, ts-rs), Tauri 2 (`tauri::ipc::Response`), React + TypeScript + Tailwind, three 0.156.x (`OrbitControls`), Vitest.

**Spec:** `docs/superpowers/specs/2026-12-11-schematics-design.md`

## Global Constraints

- Yalnız `.litematic`; dosyalara asla yazılmaz (salt okunur).
- Mojang dosyaları launcher'la dağıtılmaz; her şey kullanıcının `versions/<mc>/<mc>.jar` ve mod jar'larından okunur.
- Sınırlar: dosya ≤ 64 MB, açılmış NBT ≤ 160 MB (+ NBT okuyucuda en çok 1 M etiket), toplam bölge hacmi ≤ 64 M hücre, mesh ≤ 3 M üçgen (aşılırsa yalnız dış kabuk + `simplified = true`), atlas ≤ 4096×4096.
- Ayrıştırıcıda `panic` yok (sürüm profili `panic = "abort"`); bütün uzunluklar denetlenir.
- Ağır işler `spawn_blocking` (`commands::blocking`) içinde.
- Tauri komutları dosya yolu değil `(instanceId, relPath)` alır; yol profilin `schematics/` klasörünün içinde kalmalı.
- Yeni komutlar `src-tauri/build.rs` COMMANDS + capabilities'e eklenir (`src-tauri/tests/permissions.rs`).
- Bütün yazılar `src/i18n/tr.json` + `en.json`; kod yorumları Türkçe; commit mesajları İngilizce (conventional commits) + `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.
- Menü öğesi yerel hesapta da açık (`LOCAL_LOCKED`'a eklenmez).
- Bağımlılık: `three` doğrudan eklenir, sürüm `0.156.1` (skinview3d ile aynı kopya). Lock dosyası `npm install --package-lock-only` ile güncellenir (proje npm kullanır).
- RAM: cargo `-j 2` (`CARGO_BUILD_JOBS=2`); vitest `--maxWorkers=3`.

## Review Focus

1. **Eski sürümde kaydedilmiş şematik** (ör. 1.20'deki `minecraft:grass`, 26.x jar'ında yok) → o blok gri küp, geri kalanı normal; çökme yok. → Task 5 testi `renamed_block_becomes_gray_cube`.
2. **Bozuk/yarım dosya** (oyun yazarken okunmuş, gzip değil, kesik) → listede o satır "okunamadı" uyarısıyla, diğer şematikler listelenir. → Task 2 testi `list_keeps_going_past_corrupt_file`.
3. **Hiç oynanmamış profil** (kendi client jar'ı yok) → kurulu en yeni jar kullanılır; hiç jar yoksa 3D yerine "Önizleme için oyunu bir kez başlat" mesajı, malzemeler kimlikten üretilen adlarla yine görünür. → Task 4 testi `no_client_jar_gives_none`, Task 7 testi `details_without_jar_uses_pretty_names`.
4. **Çok büyük şematik** → donma yok, `simplified = true` ve arayüzde not. → Task 6 testi `over_triangle_limit_keeps_only_shell`.
5. **Profil adında/şematik yolunda Türkçe karakter ve boşluk, alt klasör** (`schematics/evler/Büyük Ev.litematic`) → listede doğru görünür, açılır; `../` ise reddedilir. → Task 2 testleri `unicode_and_subfolder_paths_list` ve `resolve_rejects_escape`.

---

## Dosya yapısı

```
crates/launcher-core/src/schematic/
  mod.rs          // modül kökü, ortak tipler (BlockState), sınır sabitleri
  litematic.rs    // gzip+NBT → Litematic (Task 1)
  list.rs         // profilleri tarama, önbellek, yol çözümü, Litematica tespiti (Task 2)
  materials.rs    // malzeme sayımı (Task 3)
  resources.rs    // jar'lardan blockstate/model/doku/dil okuma (Task 4)
  model.rs        // blockstate+model → Quad listesi (Task 5)
  atlas.rs        // doku atlası (Task 6)
  mesh.rs         // dünya ızgarası, eleme, tint, ikili paket (Task 6)
src-tauri/src/commands/schematics.rs                 (Task 7)
src/features/schematics/
  SchematicsPage.tsx, SchematicList.tsx, MaterialsTab.tsx, InfoTab.tsx,
  HowToDialog.tsx, SchematicViewer.tsx, meshPacket.ts, *.test.ts(x)
src/stores/schematics.ts
```

---

### Task 1: `.litematic` ayrıştırıcı

**Files:**
- Create: `crates/launcher-core/src/schematic/mod.rs`, `crates/launcher-core/src/schematic/litematic.rs`
- Modify: `crates/launcher-core/src/lib.rs` (`pub mod schematic;`), `crates/launcher-core/src/error.rs` (yeni hatalar), `src/i18n/tr.json`, `src/i18n/en.json` (hata anahtarları)

**Interfaces:**
- Consumes: `crate::servers::nbt::{read, write, Tag}`
- Produces:
  - `pub struct BlockState { pub name: String, pub props: Vec<(String, String)> }` (props ada göre sıralı; `mod.rs`)
  - `pub struct LitematicMeta { pub name: String, pub author: String, pub description: String, pub created_ms: i64, pub modified_ms: i64, pub enclosing: [u32; 3], pub total_blocks: u64, pub region_count: u32, pub preview_argb: Option<(u32, u32, Vec<u32>)> }`
  - `pub struct Region { pub name: String, pub min: [i32; 3], pub size: [u32; 3], pub palette: Vec<BlockState>, pub cells: Vec<u32> }` (`cells[y*sx*sz + z*sx + x]` = palet indeksi)
  - `pub struct Litematic { pub meta: LitematicMeta, pub regions: Vec<Region> }`
  - `pub fn parse_meta(bytes: &[u8]) -> Result<LitematicMeta, String>`
  - `pub fn parse(bytes: &[u8]) -> Result<Litematic, String>`
  - `pub fn read_file(path: &Path) -> crate::Result<Litematic>` ve `read_meta_file(path) -> crate::Result<LitematicMeta>` (64 MB dosya sınırı, hata → `CoreError::SchematicInvalid`/`SchematicTooLarge`)
  - `CoreError::SchematicInvalid { path: PathBuf, reason: String }` → kod `schematic.invalid`; `CoreError::SchematicTooLarge { path: PathBuf }` → kod `schematic.tooLarge`
- Test yardımcısı (yalnız `#[cfg(test)]`, Task 2–6 da kullanır): `pub(crate) fn test_litematic(name: &str, regions: &[(&str, [i32;3], [i32;3], &[&str], &[u32])]) -> Vec<u8>` — bölge adı, Position, Size (eksi olabilir), palet blok dizgileri (`"minecraft:oak_stairs[facing=east,half=bottom]"` biçimi), hücre indeksleri → gzip'li `.litematic` baytları.

- [ ] **Step 1: Failing testler** (`litematic.rs` içinde `mod tests`)
  - `parses_metadata_and_single_region`: 2×1×1 bölge, palet `[air, stone]`, hücreler `[0,1]` → `meta.name == "Ev"`, `regions[0].size == [2,1,1]`, `cells == [0,1]`, `palette[1].name == "minecraft:stone"`.
  - `bits_span_two_longs`: palet 5 öğe (3 bit), 30 hücre `i % 5` → okunan hücreler aynısı (22. hücre 63. bitten taşar).
  - `negative_size_moves_min_corner`: Position `[10,0,10]`, Size `[-3,2,-2]` → `min == [8,0,9]`, `size == [3,2,2]`.
  - `properties_are_sorted`: `"minecraft:oak_stairs[half=bottom,facing=east]"` → props `[("facing","east"),("half","bottom")]`.
  - `rejects_not_gzip`, `rejects_truncated`, `rejects_cells_out_of_palette` (indeks ≥ palet), `rejects_volume_over_limit` (Size `[5000,5000,5000]`) → hepsi `Err`, panic yok.
  - `preview_image_read`: `PreviewImageData` 2×2 → `preview_argb == Some((2,2,vec![...]))` (genişlik = karekök).

- [ ] **Step 2:** `cargo test -p launcher-core --lib schematic::litematic` → derleme hatası/FAIL.

- [ ] **Step 3: Uygula.** Bit okuma algoritması (Litematica `LitematicaBitArray`):

```rust
let bits = (usize::BITS - (palette_len.max(2) - 1).leading_zeros()).max(2) as u64;
// i'inci hücre:
let start = i as u64 * bits;
let (s, e) = ((start >> 6) as usize, (((i as u64 + 1) * bits - 1) >> 6) as usize);
let off = start & 63;
let v = if s == e { (a[s] as u64 >> off) & mask }
        else { ((a[s] as u64 >> off) | ((a[e] as u64) << (64 - off))) & mask };
```
  Long dizisi uzunluğu `ceil(volume*bits/64)`'ten kısaysa `Err`. gzip açarken `flate2::read::GzDecoder` + `take(512 MB)`; sınır aşılırsa `Err`. `Version < 4` → `Err("unsupported version")`.

- [ ] **Step 4:** Aynı komut → PASS. `cargo clippy -p launcher-core --all-targets -- -D warnings` temiz.

- [ ] **Step 5: Commit** — `feat(schematic): read Litematica .litematic files`

---

### Task 2: Liste, yol güvenliği, Litematica tespiti

**Files:**
- Create: `crates/launcher-core/src/schematic/list.rs`

**Interfaces:**
- Consumes: Task 1 `read_meta_file`, `LitematicMeta`; `InstanceStore::{list, dir}`; `content::metadata::read_light(path) -> Option<LocalMeta>` (`.id`)
- Produces (`#[derive(Serialize, TS)] #[serde(rename_all = "camelCase")] #[ts(export)]`):
  - `pub struct SchematicEntry { pub instance_id: String, pub path: String /* schematics/ içinde, '/' ile */, pub name: String, pub author: String, pub description: String, pub size: [u32; 3], pub total_blocks: u64, pub region_count: u32, pub created_ms: i64, pub modified_ms: i64, pub preview: Option<String> /* data:image/png;base64 */, pub error: Option<String> /* okunamadıysa hata kodu */ }`
  - `pub struct SchematicProfile { pub instance_id: String, pub name: String, pub mc_version: String, pub has_litematica: bool, pub schematics: Vec<SchematicEntry> }`
  - `pub fn has_litematica(instance_dir: &Path) -> bool` (mods/ içinde `.jar` veya `.jar.disabled`, `read_light(..).id == Some("litematica")`)
  - `pub fn list(store: &InstanceStore) -> Vec<SchematicProfile>` — yalnız `has_litematica` ya da ≥1 `.litematic`'i olan profiller; şematikler `modified_ms` azalan.
  - `pub fn any_available(store: &InstanceStore) -> bool`
  - `pub fn resolve(store: &InstanceStore, instance_id: &str, rel: &str) -> crate::Result<PathBuf>` — kanonikleştirilmiş yol `<dir>/schematics` altında ve `.litematic` değilse `CoreError::SchematicInvalid`.
  - Önbellek: `static CACHE: OnceLock<Mutex<HashMap<PathBuf, (SystemTime, u64, SchematicEntry)>>>`.

- [ ] **Step 1: Failing testler** (tempdir + `InstanceStore`, mevcut instance testlerindeki kurulum kalıbıyla)
  - `lists_only_profiles_with_litematica_or_files`
  - `list_keeps_going_past_corrupt_file` (bir bozuk + bir sağlam → 2 satır, bozukta `error == Some("schematic.invalid")`)
  - `unicode_and_subfolder_paths_list` (`schematics/evler/Büyük Ev.litematic` → `path == "evler/Büyük Ev.litematic"`)
  - `resolve_rejects_escape` (`"../options.txt"`, `"evler/../../x.litematic"`, mutlak yol → `Err`)
  - `disabled_litematica_still_counts` (`litematica.jar.disabled`; test jar'ı `fabric.mod.json` ile `{"id":"litematica"}`)
  - `preview_becomes_png_data_uri`

- [ ] **Step 2:** `cargo test -p launcher-core --lib schematic::list` → FAIL.
- [ ] **Step 3:** Uygula (önizleme ARGB → `image::RgbaImage` → PNG → base64).
- [ ] **Step 4:** PASS + clippy temiz.
- [ ] **Step 5: Commit** — `feat(schematic): list schematics of Litematica profiles`

---

### Task 3: Malzeme sayımı

**Files:**
- Create: `crates/launcher-core/src/schematic/materials.rs`

**Interfaces:**
- Consumes: Task 1 `Litematic`, `BlockState`
- Produces: `pub struct MaterialCount { pub id: String, pub count: u64, pub liquid: bool }`; `pub fn count(lit: &Litematic) -> Vec<MaterialCount>` (adede göre azalan, eşitse id).

- [ ] **Step 1: Failing testler**
  - `skips_air_kinds` (`air`, `cave_air`, `void_air` sayılmaz)
  - `two_part_blocks_count_once` (`oak_door[half=upper]` + `[half=lower]` → 1; `red_bed[part=head]`+`[part=foot]` → 1; `tall_grass[half=upper]` sayılmaz)
  - `double_slab_counts_two` (`stone_slab[type=double]` → `stone_slab` 2)
  - `non_items_skipped` (`piston_head`, `moving_piston`, `fire`, `soul_fire`, `nether_portal`, `end_portal`, `end_gateway`, `bubble_column`, `frosted_ice` yok)
  - `liquids_flagged` (`water`, `lava` → `liquid: true`; `waterlogged=true` blok ayrıca su saymaz)
  - `sorted_by_count`
- [ ] **Step 2:** `cargo test -p launcher-core --lib schematic::materials` → FAIL.
- [ ] **Step 3:** Uygula: iki parçalı = `half=upper` (kapı, uzun bitki) ve `part=head` (yatak) atlanır.
- [ ] **Step 4:** PASS.
- [ ] **Step 5: Commit** — `feat(schematic): count the materials of a schematic`

---

### Task 4: Kaynaklar (jar'lardan blockstate/model/doku/dil)

**Files:**
- Create: `crates/launcher-core/src/schematic/resources.rs`
- Modify: `crates/launcher-core/src/skin/defaults.rs` (`client_jars` → `pub(crate)`)

**Interfaces:**
- Consumes: `archive::{entry_names, read_entries}`, `skin::defaults::client_jars`, `Paths::{versions, assets}`
- Produces:
  - `pub fn client_jar_for(paths: &Paths, mc_version: &str) -> Option<PathBuf>` (önce `versions/<mc>/<mc>.jar`, yoksa en yeni)
  - `pub struct Resources` + `pub fn open(jars: &[PathBuf]) -> crate::Result<Resources>` — sıra: client jar önce, sonra mod jar'ları; aynı yol için **sonraki kazanır**. Yalnız `assets/<ns>/{blockstates,models,textures,lang}/` girişleri dizinlenir, içerik istenince okunur ve önbelleğe alınır.
  - `fn blockstate(&self, id: &str) -> Option<serde_json::Value>` (`"minecraft:oak_stairs"`), `fn model(&self, id: &str) -> Option<serde_json::Value>` (`"minecraft:block/oak_stairs"`; ad alanı yoksa `minecraft`), `fn texture(&self, id: &str) -> Option<image::RgbaImage>` (`.mcmeta` animasyonunda ilk kare = üstten kare), `fn lang(&self, code: &str) -> HashMap<String, String>`
  - `pub fn asset_lang(paths: &Paths, mc_version: &str, code: &str) -> Option<HashMap<String, String>>` (`versions/<mc>/<mc>.json` → `assetIndex.id` → `assets/indexes/<id>.json` → `objects["minecraft/lang/<code>.json"].hash` → `assets/objects/<ilk2>/<hash>`)
  - `pub fn display_name(id: &str, langs: &[&HashMap<String,String>]) -> String` (`block.<ns>.<path>`, sonra `item.<ns>.<path>`, yoksa `"oak_planks"` → `"Oak Planks"`)

- [ ] **Step 1: Failing testler** (tempdir'de `zip` ile sahte jar)
  - `later_jar_overrides_earlier`
  - `animated_texture_uses_first_frame` (16×48 + `.mcmeta` → 16×16)
  - `no_client_jar_gives_none`
  - `asset_lang_reads_tr_tr` (sahte index + objects)
  - `display_name_prefers_lang_then_prettifies`
- [ ] **Step 2:** `cargo test -p launcher-core --lib schematic::resources` → FAIL.
- [ ] **Step 3:** Uygula.
- [ ] **Step 4:** PASS.
- [ ] **Step 5: Commit** — `feat(schematic): read block models and textures from game jars`

---

### Task 5: Blok modelleri → dörtgenler (quads)

**Files:**
- Create: `crates/launcher-core/src/schematic/model.rs`

**Interfaces:**
- Consumes: Task 4 `Resources`, Task 1 `BlockState`
- Produces:
  - `#[derive(Clone, Copy, PartialEq, Eq, Hash)] pub enum Dir { Down, Up, North, South, West, East }`
  - `#[derive(Clone, Copy, PartialEq, Eq)] pub enum Layer { Opaque, Cutout, Translucent }`
  - `pub struct Quad { pub pos: [[f32; 3]; 4] /* blok içi 0..1 */, pub uv: [[f32; 2]; 4] /* 0..1, doku içinde */, pub texture: String /* "minecraft:block/stone"; bulunamazsa MISSING */, pub tint: bool, pub cull: Option<Dir>, pub shade_dir: Dir }`
  - `pub const MISSING: &str = "mehbur:missing";`
  - `pub struct BakedBlock { pub quads: Vec<Quad>, pub full_faces: [bool; 6] /* yön sırası Dir */, pub layer: Layer, pub kind: BlockKind }`, `pub enum BlockKind { Normal, Water, Lava, Missing }`
  - `pub struct BlockModels<'a>` + `pub fn new(res: &'a Resources) -> Self` + `pub fn bake(&mut self, state: &BlockState) -> Rc<BakedBlock>` (duruma göre önbellek)

- [ ] **Step 1: Failing testler** (sahte jar'da küçük blockstate/model seti)
  - `cube_all_has_six_full_faces`
  - `parent_chain_and_texture_refs_resolve` (`block/cube_all` ← `block/cube` ← `block/block`; `#all` → `#side` zinciri)
  - `variant_y_rotation_turns_stairs` (`facing=east` `y=0` vs `facing=south` `y=90` → dörtgen konumları 90° dönmüş)
  - `multipart_when_and_or` (çit: `east=true` parçası var, `west=false` yok; `OR` koşulu)
  - `element_rotation_rescale` (22.5°, `rescale: true`)
  - `renamed_block_becomes_gray_cube` (`minecraft:grass` blockstate yok → `kind == Missing`, 6 yüz, `texture == MISSING`)
  - `builtin_entity_block_is_textured_box` (`chest` → `particle` dokulu 1/16 içeri kutu)
  - `water_is_translucent_lowered` (`kind == Water`, üst yüz `y = 14/16`)
  - `layer_from_texture_alpha` (tam opak → Opaque, 0/255 alfa → Cutout, ara alfa → Translucent)
- [ ] **Step 2:** `cargo test -p launcher-core --lib schematic::model` → FAIL.
- [ ] **Step 3:** Uygula. Varsayılan UV yoksa `from/to`'dan (vanilla kuralı). `uvlock` yaklaşık: döndürülen yüzün UV'si dönüşten önceki dünya ekseninden yeniden hesaplanır. `full_faces[d]` = o yöndeki tam 0..1 kare bir `cullface == d` yüzle kaplı **ve** katman Opaque.
- [ ] **Step 4:** PASS.
- [ ] **Step 5: Commit** — `feat(schematic): bake Minecraft block models into quads`

---

### Task 6: Atlas, mesh ve ikili paket

**Files:**
- Create: `crates/launcher-core/src/schematic/atlas.rs`, `crates/launcher-core/src/schematic/mesh.rs`

**Interfaces:**
- Consumes: Task 1 `Litematic`, Task 4 `Resources`, Task 5 `BlockModels`, `Quad`, `Layer`
- Produces:
  - `pub struct Atlas { pub png: Vec<u8>, pub rects: HashMap<String, [f32; 4]> /* u0,v0,u1,v1 */ }`, `pub fn build_atlas(textures: Vec<(String, RgbaImage)>) -> Atlas` (raf paketleme, kenar ≤ 4096; sığmazsa dokular yarı boyuta küçültülür; `MISSING` = 16×16 `#8a8a8a`)
  - `pub struct MeshPacket { pub min: [f32; 3], pub max: [f32; 3], pub simplified: bool, pub atlas_png: Vec<u8>, pub layers: [LayerMesh; 3] }`, `pub struct LayerMesh { pub positions: Vec<f32>, pub uvs: Vec<f32>, pub colors: Vec<u8>, pub indices: Vec<u32> }`
  - `pub fn build(lit: &Litematic, res: &Resources, max_triangles: u32) -> MeshPacket`
  - `pub fn encode(p: &MeshPacket) -> Vec<u8>` — biçim (little endian, her blok 4 bayta hizalı):

```
"MSCH" | u32 sürüm=1 | f32×3 min | f32×3 max | u32 simplified(0/1)
u32 atlasLen | atlas PNG | 0-3 dolgu
3 kez (Opaque, Cutout, Translucent):
  u32 vertexCount | u32 indexCount
  f32×3n positions | f32×2n uvs | u8×4n colors (RGBA) | 0-3 dolgu | u32×m indices
```
  - Tint renkleri (sabit): çimen `#91BD59`, yaprak `#77AB2F`, su `#3F76E4`, ladin yaprağı `#619961`, huş `#80A755`, `redstone_wire` `#FF0000`. Yüz gölgesi: Up 1.0, Down 0.5, N/S 0.8, W/E 0.6 (renge çarpılır).

- [ ] **Step 1: Failing testler**
  - `hidden_faces_between_full_blocks_culled` (2 taş yan yana → 10 yüz, 12 değil)
  - `cutout_neighbour_does_not_cull` (taş + cam → taşın o yüzü kalır)
  - `regions_placed_by_min_corner` (iki bölge, `min/max` doğru)
  - `atlas_has_rect_for_every_texture` + `atlas_never_exceeds_4096`
  - `encode_layout_roundtrip` (Rust tarafında kendi küçük çözücüyle uzunluklar/hizalama)
  - `over_triangle_limit_keeps_only_shell` (`max_triangles` küçük verilir → `simplified == true`, iç bloklar yok)
- [ ] **Step 2:** `cargo test -p launcher-core --lib schematic::mesh schematic::atlas` → FAIL.
- [ ] **Step 3:** Uygula. Dünya ızgarası: bölgeler `min`'e göre tek bir seyrek haritada (`HashMap<[i32;3], u32 /*durum indeksi*/>`; aynı hücrede sonraki bölge kazanır). Kabuk modu: yalnız 6 komşusundan en az biri hava/`full_faces` olmayan bloklar.
- [ ] **Step 4:** PASS.
- [ ] **Step 5: Commit** — `feat(schematic): build a textured 3D mesh for the preview`

---

### Task 7: Launcher API + Tauri komutları

**Files:**
- Create: `src-tauri/src/commands/schematics.rs`
- Modify: `src-tauri/src/commands/mod.rs`, `src-tauri/src/lib.rs` (generate_handler), `src-tauri/build.rs` (COMMANDS), `src-tauri/capabilities/*.json` (izinler), `crates/launcher-core/src/schematic/mod.rs` (aşağıdaki fonksiyonlar)

**Interfaces:**
- Consumes: Task 2 `list`, `any_available`, `resolve`, `SchematicEntry`; Task 3 `count`; Task 4 `client_jar_for`, `Resources::open`, `asset_lang`, `display_name`; Task 5/6 `build`, `encode`
- Produces (`launcher-core::schematic`):
  - `#[derive(Serialize, TS)] pub struct MaterialEntry { pub id: String, pub name: String, pub count: u64, pub liquid: bool, pub icon: Option<String> /* 16×16 PNG data URI */ }`
  - `#[derive(Serialize, TS)] pub struct SchematicDetails { pub entry: SchematicEntry, pub materials: Vec<MaterialEntry>, pub has_textures: bool /* jar bulundu mu */ }`
  - `pub fn details(store: &InstanceStore, paths: &Paths, instance_id: &str, rel: &str, lang: &str) -> crate::Result<SchematicDetails>`
  - `pub fn mesh(store: &InstanceStore, paths: &Paths, instance_id: &str, rel: &str) -> crate::Result<Option<Vec<u8>>>` (`None` = hiç client jar yok)
  - Tauri komutları: `list_schematics() -> Vec<SchematicProfile>`, `schematics_available() -> bool`, `schematic_details(instance_id, path, lang) -> SchematicDetails`, `schematic_mesh(instance_id, path) -> tauri::ipc::Response` (jar yoksa boş gövde), `open_schematics_folder(instance_id)` (klasör yoksa hata, oluşturmaz)

- [ ] **Step 1: Failing testler**
  - core: `details_without_jar_uses_pretty_names` (`has_textures == false`, ad `"Oak Planks"`)
  - core: `mesh_none_without_jar`
  - `src-tauri/tests/permissions.rs` mevcut testi (yeni komutlar listede yoksa FAIL)
- [ ] **Step 2:** `cargo test -p launcher-core --lib schematic` ve `cargo test -p mehbur-launcher --test permissions` → FAIL.
- [ ] **Step 3:** Uygula; ağır işler `blocking(...)`; `lang` = arayüz dili (`tr` → `tr_tr`, diğerleri `en_us`). `Resources::open` listesi = `client_jar_for(mc)` + profilin `mods/` içindeki açık `.jar`'ları (`.disabled` hariç). Malzeme simgesi = `BlockModels::bake` sonucunda ilk `Up` yüzünün dokusu, yoksa ilk dörtgenin dokusu, 16×16 PNG data URI; `liquid` satırlarında su/lava dokusu.
- [ ] **Step 4:** PASS; `cargo test -p launcher-core` (ts-rs bağları `src/lib/ipc/bindings/` içine yazılır) ve `cargo clippy --workspace --all-targets -- -D warnings` temiz.
- [ ] **Step 5: Commit** — `feat(schematic): expose schematics to the app`

---

### Task 8: Sayfa, menü, liste, sekmeler, "Nasıl kullanılır?"

**Files:**
- Create: `src/stores/schematics.ts`, `src/features/schematics/{SchematicsPage,SchematicList,MaterialsTab,InfoTab,HowToDialog}.tsx`, `src/features/schematics/SchematicsPage.test.tsx`
- Modify: `src/lib/ipc/index.ts`, `src/stores/app.ts` (`View` += `"schematics"`), `src/components/Sidebar.tsx`, `src/components/Sidebar.test.tsx`, sayfa yönlendirmesi (`src/App.tsx` içindeki view → sayfa eşlemesi, tembel yükleme kalıbıyla), `src/i18n/tr.json`, `src/i18n/en.json`

**Interfaces:**
- Consumes: Task 7 komutları ve ts-rs bağları (`SchematicProfile`, `SchematicEntry`, `SchematicDetails`, `MaterialEntry`)
- Produces:
  - `ipc.listSchematics()`, `ipc.schematicsAvailable()`, `ipc.schematicDetails(instanceId, path, lang)`, `ipc.schematicMesh(instanceId, path): Promise<ArrayBuffer>`, `ipc.openSchematicsFolder(instanceId)`
  - `useSchematics` store: `{ available: boolean; refreshAvailable(): Promise<void> }` — açılışta, pencere odaklanınca ve bir görev (task) bitince yenilenir.
  - `SchematicViewer` için yer tutucu prop arayüzü (Task 9 doldurur): `<SchematicViewer instanceId={string} path={string} />`

- [ ] **Step 1: Failing testler** (sahte ipc)
  - Sidebar: `shows Schematics only when available`
  - Sayfa: `lists schematics newest first with size`, `profile filter narrows the list`, `materials tab shows counts and liquids row`, `info tab shows author and dates`, `corrupt entry shows a warning but others open`, `empty state links to how-to`, `how-to dialog has three steps` (TR metinleri: "Alanı seç", "Kaydet", "Başka dünyada yükle")
- [ ] **Step 2:** `npx vitest run src/features/schematics src/components/Sidebar.test.tsx --maxWorkers=3` → FAIL.
- [ ] **Step 3:** Uygula (yerleşim A: sol liste ~240 px, sağ önizleme + sekmeler; üstte "Tüm profiller" + profil hapları; sağ üstte "Nasıl kullanılır?"; "Klasörü aç"). Menü ikonu lucide `Box`, `ITEMS`'te `modToggle`'dan sonra, `available` false ise gizli.
- [ ] **Step 4:** PASS; `npm run lint` ve `npx tsc --noEmit` temiz.
- [ ] **Step 5: Commit** — `feat(schematics): add the Schematics page with materials and how-to`

---

### Task 9: 3D görüntüleyici

**Files:**
- Create: `src/features/schematics/meshPacket.ts`, `src/features/schematics/meshPacket.test.ts`, `src/features/schematics/SchematicViewer.tsx`
- Modify: `package.json`, `package-lock.json` (`three@0.156.1`, `@types/three` uygun sürüm — devDependency)

**Interfaces:**
- Consumes: Task 6 paket biçimi, Task 8 `ipc.schematicMesh`
- Produces: `export function decodeMeshPacket(buf: ArrayBuffer): { min: [number,number,number]; max: [number,number,number]; simplified: boolean; atlasPng: Uint8Array; layers: { positions: Float32Array; uvs: Float32Array; colors: Uint8Array; indices: Uint32Array }[] }` (hatalı sihirli sözcük/uzunlukta `Error`)

- [ ] **Step 1: Failing testler** — `decodes header and three layers`, `rejects wrong magic`, `rejects truncated buffer` (elle kurulmuş küçük ArrayBuffer'larla).
- [ ] **Step 2:** `npx vitest run src/features/schematics/meshPacket.test.ts` → FAIL.
- [ ] **Step 3:** Uygula. Görüntüleyici: `WebGLRenderer` (antialias), arka plan şeffaf; katman başına `BufferGeometry` + `MeshBasicMaterial({ map: atlas, vertexColors: true })` — Cutout `alphaTest: 0.5`, Translucent `transparent: true, depthWrite: false`; doku `NearestFilter`; `OrbitControls` hedef = kutunun ortası, kamera uzaklığı kutu köşegeninden; "Görünümü sıfırla" düğmesi; `simplified` ise not; boş gövde (jar yok) → "Önizleme için bu profili bir kez başlat" mesajı; unmount'ta `dispose()` (geometri, materyal, doku, renderer).
- [ ] **Step 4:** PASS; `npm run build` başarılı.
- [ ] **Step 5: Commit** — `feat(schematics): rotatable 3D preview with game textures`

---

### Task 10: Gerçek dosya denemesi, görsel kontrol, belgeler, PR

**Files:**
- Create: `crates/launcher-core/src/schematic/mod.rs` içine `#[ignore] fn real_schematics()` (ortam: `MEHBUR_SCHEMATICS=<klasör>`, `MEHBUR_JAR=<client jar>`; her dosya için süre, blok, üçgen, `simplified` yazar)
- Modify: `ARCHITECTURE.md` (K113 satırı), `CHANGELOG.md` (`[Unreleased]` → Eklendi), `docs/KULLANIM.md` ("Şematikler" bölümü), `README.md` (özellik listesinde bir satır, varsa)

- [ ] **Step 1:** Kullanıcının gerçek `schematics/` klasörü varsa (`%APPDATA%/MehburMC/game/mc/instances/*/schematics`) yalnız **okuyarak** `real_schematics` çalıştır; yoksa Litematica'nın örnek şematikleriyle değil, testteki üreticiyle 200×100×200'lük dolu bir dosya üretip süre ölç. Beklenen: panic yok, büyük dosya < 10 sn.
- [ ] **Step 2:** Görsel kontrol: sahte arka uçlu tarayıcı düzeneği (vite + headless Edge, kullanıcının launcher'ına dokunmadan) ile sayfa + gerçek mesh paketi; ekran görüntüsünü incele.
- [ ] **Step 3:** Belgeleri yaz.
- [ ] **Step 4:** Tam doğrulama: `cargo test --workspace` (`-j 2`), `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`, `npx vitest run --maxWorkers=3`, `npm run lint`, `npm run build`.
- [ ] **Step 5:** Secret taraması (`python ~/.claude/scripts/secret_scan.py .`), commit `docs: record the Schematics page (K113)`, `git fetch` + push, PR (başlık `feat: Schematics page with 3D preview and material list`, açıklama kısa Türkçe), CI yeşil → `gh pr merge --merge`, branch silme, `git merge --ff-only origin/main`.
