//! Litematica şematikleri (K113): `.litematic` dosyalarını okur, listeler,
//! malzemelerini sayar ve 3D önizleme için mesh üretir. Hiçbir dosyaya yazmaz.

pub mod atlas;
pub mod list;
pub mod litematic;
pub mod materials;
pub mod mesh;
pub mod model;
pub mod resources;

use std::collections::HashMap;
use std::path::PathBuf;

use serde::Serialize;
use ts_rs::TS;

use crate::auth::avatar;
use crate::error::{self, Result};
use crate::instance::InstanceStore;
pub use list::{SchematicEntry, SchematicProfile};
use resources::Resources;

/// Okunacak en büyük `.litematic` dosyası.
pub const MAX_FILE_BYTES: u64 = 64 * 1024 * 1024;
/// gzip açıldıktan sonraki en büyük NBT boyutu (64 M hücre × 8 bit + pay).
pub const MAX_NBT_BYTES: u64 = 160 * 1024 * 1024;
/// Bütün bölgelerin toplam hücre sınırı.
pub const MAX_CELLS: u64 = 64 * 1024 * 1024;

/// Bir blok durumu: `minecraft:oak_stairs` + ada göre sıralı özellikler.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct BlockState {
    pub name: String,
    pub props: Vec<(String, String)>,
}

impl BlockState {
    /// Bir özelliğin değeri (`facing` → `east`).
    pub fn prop(&self, key: &str) -> Option<&str> {
        self.props
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }

    /// Ad alanı olmadan blok adı (`minecraft:stone` → `stone`).
    pub fn path(&self) -> &str {
        self.name.split_once(':').map_or(&self.name, |(_, p)| p)
    }
}

/// Malzeme listesinde bir satır (arayüz için).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MaterialEntry {
    pub id: String,
    pub name: String,
    #[ts(type = "number")]
    pub count: u64,
    pub liquid: bool,
    /// 16×16 simge (`data:image/png;base64,…`), doku bulunduysa.
    pub icon: Option<String>,
}

/// Seçilen şematiğin bilgileri + malzemeleri.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SchematicDetails {
    pub entry: SchematicEntry,
    pub materials: Vec<MaterialEntry>,
    /// Oyun dosyası (client jar) bulundu mu; yoksa 3D önizleme yapılamaz.
    pub has_textures: bool,
}

/// Profilin oyun jar'ı + açık mod jar'ları (dokular ve modeller için).
fn resources_for(store: &InstanceStore, instance_id: &str) -> Result<Option<Resources>> {
    let inst = store.get(instance_id)?;
    let Some(client) = resources::client_jar_for(store.paths(), &inst.mc_version) else {
        return Ok(None);
    };
    let mut jars = vec![client];
    if let Ok(rd) = std::fs::read_dir(store.dir(instance_id)?.join("mods")) {
        let mut mods: Vec<PathBuf> = rd
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.extension()
                    .is_some_and(|e| e.to_string_lossy().eq_ignore_ascii_case("jar"))
            })
            .collect();
        mods.sort();
        jars.extend(mods);
    }
    // Bozuk bir mod jar'ı önizlemeyi engellemesin: açılamayanlar atlanır.
    let usable: Vec<PathBuf> = jars
        .into_iter()
        .filter(|j| Resources::open(std::slice::from_ref(j)).is_ok())
        .collect();
    Ok(Resources::open(&usable).ok())
}

/// Bir bloğun simgesi: üst yüzün dokusu, yoksa ilk yüzün dokusu.
fn icon(models: &mut model::BlockModels, res: &Resources, id: &str) -> Option<String> {
    // Malzeme listesinde yalnız blok adı var; varyant isteyen bloklar
    // (merdiven, kütük…) için blockstate'in ilk varyantı kullanılır.
    let first_variant = res.blockstate(id).and_then(|bs| {
        let vars = bs.get("variants")?.as_object()?;
        Some(vars.keys().next()?.clone())
    });
    let mut props: Vec<(String, String)> = first_variant
        .as_deref()
        .unwrap_or_default()
        .split(',')
        .filter_map(|kv| kv.split_once('='))
        .map(|(k, v)| (k.to_owned(), v.to_owned()))
        .collect();
    props.sort();
    let state = BlockState {
        name: id.to_owned(),
        props,
    };
    let baked = models.bake(&state);
    let quad = baked
        .quads
        .iter()
        .find(|q| q.shade_dir == model::Dir::Up)
        .or_else(|| baked.quads.first())?;
    if quad.texture == model::MISSING {
        return None;
    }
    let tex = res.texture(&quad.texture)?;
    let mut small = image::imageops::resize(&tex, 16, 16, image::imageops::FilterType::Nearest);
    if quad.tint {
        // Çimen, yaprak, su gibi dokular oyunda boyanır.
        let c = mesh::tint_color(&state, baked.kind);
        for p in small.pixels_mut() {
            for (ch, tint) in p.0.iter_mut().zip(c) {
                *ch = (u16::from(*ch) * u16::from(tint) / 255) as u8;
            }
        }
    }
    let mut png = Vec::new();
    small
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .ok()?;
    Some(avatar::data_uri(&png))
}

/// Şematiğin bilgileri ve malzeme listesi; `lang` arayüz dili (`tr`/`en`).
pub fn details(
    store: &InstanceStore,
    instance_id: &str,
    rel: &str,
    lang: &str,
) -> Result<SchematicDetails> {
    let path = list::resolve(store, instance_id, rel)?;
    let lit = litematic::read_file(&path)?;
    let root = store.dir(instance_id)?.join(list::DIR);
    let entry = list::entry(instance_id, &root, &path);
    let res = resources_for(store, instance_id)?;
    let mc = store.get(instance_id)?.mc_version;
    let mut langs: Vec<HashMap<String, String>> = Vec::new();
    if lang.starts_with("tr") {
        langs.extend(resources::asset_lang(store.paths(), &mc, "tr_tr"));
        if let Some(r) = &res {
            langs.push(r.lang("tr_tr"));
        }
    }
    if let Some(r) = &res {
        langs.push(r.lang("en_us"));
    }
    let lang_refs: Vec<&HashMap<String, String>> = langs.iter().collect();
    let mut models = res.as_ref().map(model::BlockModels::new);
    let materials = materials::count(&lit)
        .into_iter()
        .map(|m| MaterialEntry {
            name: resources::display_name(&m.id, &lang_refs),
            icon: match (&mut models, &res) {
                (Some(models), Some(r)) => icon(models, r, &m.id),
                _ => None,
            },
            id: m.id,
            count: m.count,
            liquid: m.liquid,
        })
        .collect();
    Ok(SchematicDetails {
        entry,
        materials,
        has_textures: res.is_some(),
    })
}

/// 3D önizleme paketi; oyun jar'ı hiç yoksa `None`.
pub fn mesh(store: &InstanceStore, instance_id: &str, rel: &str) -> Result<Option<Vec<u8>>> {
    mesh_with_limit(store, instance_id, rel, mesh::MAX_BLOCKS)
}

fn mesh_with_limit(
    store: &InstanceStore,
    instance_id: &str,
    rel: &str,
    max_blocks: u64,
) -> Result<Option<Vec<u8>>> {
    let path = list::resolve(store, instance_id, rel)?;
    let lit = litematic::read_file(&path)?;
    if mesh::block_count(&lit) > max_blocks {
        return Err(error::CoreError::SchematicTooLarge { path });
    }
    let Some(res) = resources_for(store, instance_id)? else {
        return Ok(None);
    };
    let packet = mesh::build(&lit, &res, mesh::MAX_TRIANGLES);
    Ok(Some(mesh::encode(&packet)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::instance::tests::{new, store};
    use crate::schematic::litematic::tests::test_litematic;
    use crate::schematic::resources::tests::{jar, png};

    fn setup(with_jar: bool) -> (tempfile::TempDir, InstanceStore, String) {
        let (t, s) = store();
        let a = s.create(new("Şema")).unwrap();
        let dir = s.dir(&a.id).unwrap().join(list::DIR);
        std::fs::create_dir_all(&dir).unwrap();
        let bytes = test_litematic(
            "Ev",
            &[(
                "r",
                [0, 0, 0],
                [3, 1, 1],
                &["minecraft:oak_planks", "minecraft:water"],
                &[0, 0, 1],
            )],
        );
        std::fs::write(dir.join("ev.litematic"), bytes).unwrap();
        if with_jar {
            let cube = br##"{"elements":[{"from":[0,0,0],"to":[16,16,16],"faces":{"up":{"texture":"#all","cullface":"up"}}}]}"##;
            jar(
                &s.paths().versions().join("26.3").join("26.3.jar"),
                &[
                    (
                        "assets/minecraft/lang/en_us.json",
                        br#"{"block.minecraft.oak_planks":"Oak Planks!"}"#,
                    ),
                    (
                        "assets/minecraft/blockstates/oak_planks.json",
                        br#"{"variants":{"":{"model":"block/oak_planks"}}}"#,
                    ),
                    ("assets/minecraft/models/block/cube_all.json", cube),
                    (
                        "assets/minecraft/models/block/oak_planks.json",
                        br#"{"parent":"block/cube_all","textures":{"all":"block/oak_planks"}}"#,
                    ),
                    (
                        "assets/minecraft/textures/block/oak_planks.png",
                        &png(16, 16, [150, 100, 50, 255]),
                    ),
                ],
            );
        }
        (t, s, a.id)
    }

    #[test]
    fn details_without_jar_uses_pretty_names() {
        let (_t, s, id) = setup(false);
        let d = details(&s, &id, "ev.litematic", "tr").unwrap();
        assert!(!d.has_textures);
        assert_eq!(d.entry.name, "Ev");
        assert_eq!(d.materials[0].name, "Oak Planks");
        assert_eq!(d.materials[0].count, 2);
        assert!(d.materials[0].icon.is_none());
        assert!(d.materials.iter().any(|m| m.liquid && m.name == "Water"));
    }

    #[test]
    fn details_with_jar_uses_game_names_and_icons() {
        let (_t, s, id) = setup(true);
        let d = details(&s, &id, "ev.litematic", "en").unwrap();
        assert!(d.has_textures);
        assert_eq!(d.materials[0].name, "Oak Planks!");
        assert!(
            d.materials[0]
                .icon
                .as_deref()
                .unwrap()
                .starts_with("data:image/png;base64,")
        );
    }

    #[test]
    fn mesh_none_without_jar() {
        let (_t, s, id) = setup(false);
        assert!(mesh(&s, &id, "ev.litematic").unwrap().is_none());
    }

    #[test]
    fn mesh_with_jar_is_a_packet() {
        let (_t, s, id) = setup(true);
        let bytes = mesh(&s, &id, "ev.litematic").unwrap().unwrap();
        assert_eq!(&bytes[..4], b"MSCH");
    }

    /// Gerçek dosyalarla deneme (yalnız okur):
    /// `MEHBUR_SCHEMATICS=<klasör> MEHBUR_JAR=<client jar> cargo test -p launcher-core --lib real_schematics -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn real_schematics() {
        let dir = std::env::var("MEHBUR_SCHEMATICS").expect("MEHBUR_SCHEMATICS");
        let jar = PathBuf::from(std::env::var("MEHBUR_JAR").expect("MEHBUR_JAR"));
        let res = Resources::open(&[jar]).unwrap();
        let mut files: Vec<_> = std::fs::read_dir(dir)
            .unwrap()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e == "litematic"))
            .collect();
        files.sort();
        // İsteğe bağlı: görsel kontrol için bir dosyanın paketini ve malzemelerini yaz.
        if let (Ok(out), Ok(name)) = (
            std::env::var("MEHBUR_DUMP"),
            std::env::var("MEHBUR_DUMP_FILE"),
        ) {
            let f = files
                .iter()
                .find(|f| f.file_name().is_some_and(|n| n.to_string_lossy() == name))
                .unwrap();
            let lit = litematic::read_file(f).unwrap();
            let out = PathBuf::from(out);
            std::fs::write(
                out.join("mesh.bin"),
                mesh::encode(&mesh::build(&lit, &res, mesh::MAX_TRIANGLES)),
            )
            .unwrap();
            let en = res.lang("en_us");
            let mut models = model::BlockModels::new(&res);
            let mats: Vec<MaterialEntry> = materials::count(&lit)
                .into_iter()
                .map(|m| MaterialEntry {
                    name: resources::display_name(&m.id, &[&en]),
                    icon: icon(&mut models, &res, &m.id),
                    id: m.id,
                    count: m.count,
                    liquid: m.liquid,
                })
                .collect();
            std::fs::write(
                out.join("materials.json"),
                serde_json::to_vec(&mats).unwrap(),
            )
            .unwrap();
        }
        for f in files {
            let start = std::time::Instant::now();
            let lit = match litematic::read_file(&f) {
                Ok(l) => l,
                Err(e) => {
                    println!("{}: OKUNAMADI {e}", f.display());
                    continue;
                }
            };
            let mats = materials::count(&lit);
            let packet = mesh::build(&lit, &res, mesh::MAX_TRIANGLES);
            let mut models = model::BlockModels::new(&res);
            let missing: Vec<String> = lit
                .regions
                .iter()
                .flat_map(|r| r.palette.iter())
                .filter(|s| models.bake(s).kind == model::BlockKind::Missing)
                .map(|s| s.name.clone())
                .collect();
            println!(
                "{}: {:?} blok={} çeşit={} üçgen={} basit={} atlas={}KB süre={:?} bilinmeyen={:?}",
                f.file_name().unwrap().to_string_lossy(),
                lit.meta.enclosing,
                lit.meta.total_blocks,
                mats.len(),
                packet.triangles(),
                packet.simplified,
                packet.atlas_png.len() / 1024,
                start.elapsed(),
                missing
            );
        }
    }

    fn icon_pixel(uri: &str) -> [u8; 4] {
        use base64::Engine;
        let b64 = uri.strip_prefix("data:image/png;base64,").unwrap();
        let png = base64::engine::general_purpose::STANDARD
            .decode(b64)
            .unwrap();
        image::load_from_memory(&png)
            .unwrap()
            .to_rgba8()
            .get_pixel(8, 8)
            .0
    }

    #[test]
    fn icon_for_block_with_variants() {
        // Sandığın tek varyantı yön ister (`facing=north`); simge için ilk
        // varyant kullanılır.
        let (_d, r) = model::tests::fixture();
        let mut models = model::BlockModels::new(&r);
        assert!(icon(&mut models, &r, "minecraft:chest").is_some());
        assert!(icon(&mut models, &r, "minecraft:yok_boyle_blok").is_none());
    }

    #[test]
    fn tinted_icon_is_colored() {
        // Çimen dokusu gri-mavidir; simgede oyundaki gibi yeşile boyanır.
        let (_d, r) = model::tests::fixture();
        let mut models = model::BlockModels::new(&r);
        let px = icon_pixel(&icon(&mut models, &r, "minecraft:short_grass").unwrap());
        assert!(px[1] > px[2], "{px:?}");
    }

    #[test]
    fn mesh_refuses_too_many_blocks() {
        // Çok fazla görünür blok: bellek dolmasın diye önizleme reddedilir.
        let (_t, s, id) = setup(true);
        let err = mesh_with_limit(&s, &id, "ev.litematic", 1).unwrap_err();
        assert_eq!(err.code(), "schematic.tooLarge");
        // Su ve tahta: 3 blok; sınır 3 ise çizilir.
        assert!(
            mesh_with_limit(&s, &id, "ev.litematic", 3)
                .unwrap()
                .is_some()
        );
    }

    #[test]
    fn block_count_skips_air() {
        let lit = litematic::parse(&test_litematic(
            "x",
            &[(
                "r",
                [0, 0, 0],
                [4, 1, 1],
                &["minecraft:air", "minecraft:stone"],
                &[0, 1, 0, 1],
            )],
        ))
        .unwrap();
        assert_eq!(mesh::block_count(&lit), 2);
    }

    #[test]
    fn details_rejects_escape() {
        let (_t, s, id) = setup(false);
        assert!(details(&s, &id, "../instance.json", "tr").is_err());
    }
}
