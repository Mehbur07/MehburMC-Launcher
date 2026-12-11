//! Profillerdeki şematikleri bulur: `<profil>/schematics/**/*.litematic`.
//! Litematica'nın kurulu olup olmadığına mod kimliğiyle (`litematica`) bakar.

use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;
use ts_rs::TS;

use super::litematic;
use crate::auth::avatar;
use crate::content::metadata;
use crate::error::{CoreError, Result};
use crate::instance::InstanceStore;

/// Litematica'nın şematik klasörü (profil klasörüne göre).
pub const DIR: &str = "schematics";
const EXT: &str = "litematic";
const MOD_ID: &str = "litematica";

/// Listede bir şematik.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SchematicEntry {
    pub instance_id: String,
    /// `schematics/` içindeki yol, `/` ile (`evler/Büyük Ev.litematic`).
    pub path: String,
    pub name: String,
    pub author: String,
    pub description: String,
    pub size: [u32; 3],
    #[ts(type = "number")]
    pub total_blocks: u64,
    pub region_count: u32,
    #[ts(type = "number")]
    pub created_ms: i64,
    #[ts(type = "number")]
    pub modified_ms: i64,
    /// Litematica'nın kaydettiği küçük resim (`data:image/png;base64,…`).
    pub preview: Option<String>,
    /// Okunamadıysa hata kodu (`schematic.invalid`).
    pub error: Option<String>,
}

/// Bir profil ve şematikleri.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SchematicProfile {
    pub instance_id: String,
    pub name: String,
    pub mc_version: String,
    pub has_litematica: bool,
    pub schematics: Vec<SchematicEntry>,
}

/// Alt klasörlerde en çok bu kadar derine inilir.
const MAX_DEPTH: usize = 8;

type CacheKey = (PathBuf, Option<SystemTime>, u64);

/// Üst bilgi önbelleği: dosya değişmedikçe yeniden okunmaz.
fn cache() -> &'static Mutex<HashMap<PathBuf, (CacheKey, SchematicEntry)>> {
    static CACHE: OnceLock<Mutex<HashMap<PathBuf, (CacheKey, SchematicEntry)>>> = OnceLock::new();
    CACHE.get_or_init(Default::default)
}

/// Profilin `mods/` klasöründe Litematica var mı (kapalı `.disabled` dahil).
pub fn has_litematica(instance_dir: &Path) -> bool {
    let Ok(rd) = std::fs::read_dir(instance_dir.join("mods")) else {
        return false;
    };
    rd.flatten().any(|e| {
        let name = e.file_name().to_string_lossy().to_lowercase();
        let jar = name.ends_with(".jar") || name.ends_with(".jar.disabled");
        jar && metadata::read_light(&e.path())
            .and_then(|m| m.id)
            .as_deref()
            == Some(MOD_ID)
    })
}

/// Şematik sayfasının gösterilip gösterilmeyeceği (menü öğesi).
pub fn any_available(store: &InstanceStore) -> bool {
    store.list().iter().any(|i| {
        store
            .dir(&i.id)
            .is_ok_and(|d| has_litematica(&d) || !files(&d.join(DIR)).is_empty())
    })
}

/// Litematica'lı ya da şematiği olan profiller; şematikler en yeni üstte.
pub fn list(store: &InstanceStore) -> Vec<SchematicProfile> {
    store
        .list()
        .into_iter()
        .filter_map(|inst| {
            let dir = store.dir(&inst.id).ok()?;
            let root = dir.join(DIR);
            let mut schematics: Vec<SchematicEntry> = files(&root)
                .into_iter()
                .map(|path| entry(&inst.id, &root, &path))
                .collect();
            let has = has_litematica(&dir);
            if !has && schematics.is_empty() {
                return None;
            }
            schematics.sort_by(|a, b| b.modified_ms.cmp(&a.modified_ms).then(a.path.cmp(&b.path)));
            Some(SchematicProfile {
                instance_id: inst.id,
                name: inst.name,
                mc_version: inst.mc_version,
                has_litematica: has,
                schematics,
            })
        })
        .collect()
}

/// Arayüzden gelen göreli yolu profilin `schematics/` klasörü içinde çözer.
pub fn resolve(store: &InstanceStore, instance_id: &str, rel: &str) -> Result<PathBuf> {
    let root = store.dir(instance_id)?.join(DIR);
    let reject = |reason: &str| CoreError::SchematicInvalid {
        path: PathBuf::from(rel),
        reason: reason.to_owned(),
    };
    let rel_path = Path::new(rel);
    let only_names = !rel.is_empty()
        && !rel.contains(':')
        && rel_path
            .components()
            .all(|c| matches!(c, Component::Normal(_)));
    if !only_names || !has_ext(rel_path) {
        return Err(reject("not a schematic path"));
    }
    let base = root.canonicalize().map_err(|e| CoreError::io(&root, e))?;
    let full = root.join(rel_path);
    let target = full.canonicalize().map_err(|e| CoreError::io(&full, e))?;
    if !target.starts_with(&base) || !target.is_file() {
        return Err(reject("outside the schematics folder"));
    }
    Ok(target)
}

fn has_ext(p: &Path) -> bool {
    p.extension()
        .is_some_and(|e| e.to_string_lossy().eq_ignore_ascii_case(EXT))
}

/// `root` altındaki `.litematic` dosyaları (sembolik bağlantılar izlenmez).
fn files(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![(root.to_path_buf(), 0)];
    while let Some((dir, depth)) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&dir) else {
            continue;
        };
        for e in rd.flatten() {
            let Ok(ft) = e.file_type() else { continue };
            if ft.is_dir() && depth < MAX_DEPTH {
                stack.push((e.path(), depth + 1));
            } else if ft.is_file() && has_ext(&e.path()) {
                out.push(e.path());
            }
        }
    }
    out
}

pub(crate) fn entry(instance_id: &str, root: &Path, path: &Path) -> SchematicEntry {
    let rel = path
        .strip_prefix(root)
        .unwrap_or(path)
        .components()
        .map(|c| c.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/");
    let fs_meta = std::fs::metadata(path).ok();
    let mtime = fs_meta.as_ref().and_then(|m| m.modified().ok());
    let key = (
        path.to_path_buf(),
        mtime,
        fs_meta.as_ref().map_or(0, |m| m.len()),
    );
    if let Some((k, e)) = cache().lock().ok().and_then(|c| c.get(path).cloned())
        && k == key
        && e.instance_id == instance_id
    {
        return e;
    }
    let file_ms = mtime
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_millis() as i64);
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let e = match litematic::read_meta_file(path) {
        Ok(m) => SchematicEntry {
            instance_id: instance_id.to_owned(),
            path: rel,
            name: if m.name.trim().is_empty() {
                stem
            } else {
                m.name
            },
            author: m.author,
            description: m.description,
            size: m.enclosing,
            total_blocks: m.total_blocks,
            region_count: m.region_count,
            created_ms: m.created_ms,
            modified_ms: if m.modified_ms > 0 {
                m.modified_ms
            } else {
                file_ms
            },
            preview: m.preview_argb.and_then(|(w, h, px)| preview_png(w, h, &px)),
            error: None,
        },
        Err(err) => SchematicEntry {
            instance_id: instance_id.to_owned(),
            path: rel,
            name: stem,
            author: String::new(),
            description: String::new(),
            size: [0; 3],
            total_blocks: 0,
            region_count: 0,
            created_ms: 0,
            modified_ms: file_ms,
            preview: None,
            error: Some(err.code().to_owned()),
        },
    };
    if let Ok(mut c) = cache().lock() {
        c.insert(path.to_path_buf(), (key, e.clone()));
    }
    e
}

/// ARGB pikselleri PNG data URI'ye çevirir.
fn preview_png(w: u32, h: u32, px: &[u32]) -> Option<String> {
    let rgba: Vec<u8> = px
        .iter()
        .flat_map(|p| {
            let [a, r, g, b] = p.to_be_bytes();
            [r, g, b, a]
        })
        .collect();
    let img = image::RgbaImage::from_raw(w, h, rgba)?;
    let mut png = Vec::new();
    img.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .ok()?;
    Some(avatar::data_uri(&png))
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;
    use crate::instance::tests::{new, store};
    use crate::schematic::litematic::tests::{build, test_litematic};
    use crate::servers::nbt::Tag;

    fn ev(name: &str) -> Vec<u8> {
        test_litematic(
            name,
            &[(
                "r",
                [0, 0, 0],
                [2, 1, 1],
                &["minecraft:air", "minecraft:stone"],
                &[0, 1],
            )],
        )
    }

    fn put(dir: &Path, rel: &str, bytes: &[u8]) {
        let p = dir.join(DIR).join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, bytes).unwrap();
    }

    fn litematica_jar(dir: &Path, file: &str) {
        let mods = dir.join("mods");
        std::fs::create_dir_all(&mods).unwrap();
        let mut z = zip::ZipWriter::new(std::fs::File::create(mods.join(file)).unwrap());
        z.start_file("fabric.mod.json", zip::write::SimpleFileOptions::default())
            .unwrap();
        z.write_all(br#"{"schemaVersion":1,"id":"litematica","version":"1.0"}"#)
            .unwrap();
        z.finish().unwrap();
    }

    #[test]
    fn lists_only_profiles_with_litematica_or_files() {
        let (_t, s) = store();
        let a = s.create(new("Yapı")).unwrap();
        let b = s.create(new("Dosyalı")).unwrap();
        let _c = s.create(new("Boş")).unwrap();
        litematica_jar(&s.dir(&a.id).unwrap(), "litematica-1.0.jar");
        put(&s.dir(&b.id).unwrap(), "ev.litematic", &ev("Ev"));
        let got = list(&s);
        let mut ids: Vec<_> = got.iter().map(|p| p.instance_id.clone()).collect();
        ids.sort();
        let mut want = vec![a.id.clone(), b.id.clone()];
        want.sort();
        assert_eq!(ids, want);
        let pa = got.iter().find(|p| p.instance_id == a.id).unwrap();
        assert!(pa.has_litematica);
        assert!(pa.schematics.is_empty());
        let pb = got.iter().find(|p| p.instance_id == b.id).unwrap();
        assert!(!pb.has_litematica);
        assert_eq!(pb.schematics[0].name, "Ev");
        assert_eq!(pb.schematics[0].size, [2, 1, 1]);
        assert!(any_available(&s));
    }

    #[test]
    fn nothing_available_without_litematica() {
        let (_t, s) = store();
        s.create(new("Boş")).unwrap();
        assert!(!any_available(&s));
        assert!(list(&s).is_empty());
    }

    #[test]
    fn disabled_litematica_still_counts() {
        let (_t, s) = store();
        let a = s.create(new("Kapalı")).unwrap();
        let dir = s.dir(&a.id).unwrap();
        litematica_jar(&dir, "litematica-1.0.jar.disabled");
        assert!(has_litematica(&dir));
        assert!(any_available(&s));
    }

    #[test]
    fn list_keeps_going_past_corrupt_file() {
        let (_t, s) = store();
        let a = s.create(new("Bozuk")).unwrap();
        let dir = s.dir(&a.id).unwrap();
        put(&dir, "iyi.litematic", &ev("İyi"));
        put(&dir, "bozuk.litematic", b"yarim");
        let p = &list(&s)[0];
        assert_eq!(p.schematics.len(), 2);
        let bad = p
            .schematics
            .iter()
            .find(|e| e.path == "bozuk.litematic")
            .unwrap();
        assert_eq!(bad.error.as_deref(), Some("schematic.invalid"));
        assert_eq!(bad.name, "bozuk");
        let good = p
            .schematics
            .iter()
            .find(|e| e.path == "iyi.litematic")
            .unwrap();
        assert_eq!(good.error, None);
    }

    #[test]
    fn unicode_and_subfolder_paths_list() {
        let (_t, s) = store();
        let a = s.create(new("Türkçe")).unwrap();
        let dir = s.dir(&a.id).unwrap();
        put(&dir, "evler/Büyük Ev.litematic", &ev("Büyük Ev"));
        put(&dir, "notlar.txt", b"yok sayilir");
        let p = &list(&s)[0];
        assert_eq!(p.schematics.len(), 1);
        assert_eq!(p.schematics[0].path, "evler/Büyük Ev.litematic");
        let resolved = resolve(&s, &a.id, "evler/Büyük Ev.litematic").unwrap();
        assert!(resolved.ends_with("Büyük Ev.litematic"));
    }

    #[test]
    fn newest_first() {
        let (_t, s) = store();
        let a = s.create(new("Sıra")).unwrap();
        let dir = s.dir(&a.id).unwrap();
        let older = build(
            "Eski",
            &[("r", [0, 0, 0], [1, 1, 1], &["minecraft:air"], &[0])],
            vec![("TimeModified".into(), Tag::Long(5))],
        );
        put(&dir, "eski.litematic", &older);
        put(&dir, "yeni.litematic", &ev("Yeni"));
        let names: Vec<_> = list(&s)[0]
            .schematics
            .iter()
            .map(|e| e.name.clone())
            .collect();
        assert_eq!(names.len(), 2);
        assert_eq!(names[0], "Yeni");
    }

    #[test]
    fn resolve_rejects_escape() {
        let (_t, s) = store();
        let a = s.create(new("Kaçış")).unwrap();
        let dir = s.dir(&a.id).unwrap();
        put(&dir, "ev.litematic", &ev("Ev"));
        std::fs::write(dir.join("options.txt"), "x").unwrap();
        for bad in [
            "../options.txt",
            "evler/../../options.txt",
            "../schematics/../options.txt",
            "ev.txt",
            "",
        ] {
            assert!(resolve(&s, &a.id, bad).is_err(), "{bad}");
        }
        let abs = dir.join(DIR).join("ev.litematic");
        assert!(resolve(&s, &a.id, &abs.display().to_string()).is_err());
        assert!(resolve(&s, &a.id, "ev.litematic").is_ok());
    }

    #[test]
    fn preview_becomes_png_data_uri() {
        let (_t, s) = store();
        let a = s.create(new("Resim")).unwrap();
        let bytes = build(
            "Resimli",
            &[("r", [0, 0, 0], [1, 1, 1], &["minecraft:air"], &[0])],
            vec![("PreviewImageData".into(), Tag::IntArray(vec![-1; 4]))],
        );
        put(&s.dir(&a.id).unwrap(), "r.litematic", &bytes);
        let e = &list(&s)[0].schematics[0];
        assert!(
            e.preview
                .as_deref()
                .unwrap()
                .starts_with("data:image/png;base64,")
        );
    }
}
