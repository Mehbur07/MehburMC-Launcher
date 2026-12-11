//! Oyun ve mod jar'larından blok kaynakları: blockstate, model, doku, dil.
//! Hiçbir Mojang dosyası launcher'la gelmez; hepsi kullanıcının kurulu
//! oyunundan okunur (K59 ile aynı ilke).

use std::cell::RefCell;
use std::collections::HashMap;
use std::io::Read;
use std::path::PathBuf;

use image::RgbaImage;
use serde_json::Value;

use crate::error::{CoreError, Result};
use crate::paths::Paths;

type Zip = zip::ZipArchive<std::fs::File>;

/// Bir jar girdisinden okunacak en çok bayt (bozuk/kötü niyetli jar'a karşı).
const MAX_ENTRY_BYTES: u64 = 16 * 1024 * 1024;

/// Profilin client jar'ı; yoksa kurulu en yeni client jar.
pub fn client_jar_for(paths: &Paths, mc_version: &str) -> Option<PathBuf> {
    let own = paths
        .versions()
        .join(mc_version)
        .join(format!("{mc_version}.jar"));
    if own.is_file() {
        return Some(own);
    }
    crate::skin::defaults::client_jars(paths)
        .into_iter()
        .map(|(_, jar)| jar)
        .next()
}

/// Jar'lardaki `assets/` girdileri; aynı yol için sonraki jar kazanır.
pub struct Resources {
    zips: RefCell<Vec<Zip>>,
    /// `assets/...` yolu (`/` ile) → (jar indeksi, jar içindeki asıl ad).
    index: HashMap<String, (usize, String)>,
    json: RefCell<HashMap<String, Option<Value>>>,
    textures: RefCell<HashMap<String, Option<RgbaImage>>>,
}

impl Resources {
    /// Jar'ları açar ve `assets/` girdilerini dizinler (içerik istenince okunur).
    pub fn open(jars: &[PathBuf]) -> Result<Self> {
        let mut zips = Vec::with_capacity(jars.len());
        let mut index = HashMap::new();
        for path in jars {
            let file = std::fs::File::open(path).map_err(|e| CoreError::io(path, e))?;
            let zip = zip::ZipArchive::new(file).map_err(|source| CoreError::Archive {
                path: path.clone(),
                source,
            })?;
            let n = zips.len();
            for name in zip.file_names().flatten() {
                let norm = name.replace('\\', "/");
                if norm.starts_with("assets/") && !norm.ends_with('/') {
                    index.insert(norm, (n, name.into_owned()));
                }
            }
            zips.push(zip);
        }
        Ok(Self {
            zips: RefCell::new(zips),
            index,
            json: RefCell::default(),
            textures: RefCell::default(),
        })
    }

    fn bytes(&self, path: &str) -> Option<Vec<u8>> {
        let (n, name) = self.index.get(path)?;
        let mut zips = self.zips.borrow_mut();
        let entry = zips.get_mut(*n)?.by_name(name).ok()?;
        let mut buf = Vec::new();
        entry.take(MAX_ENTRY_BYTES).read_to_end(&mut buf).ok()?;
        Some(buf)
    }

    fn json_at(&self, path: String) -> Option<Value> {
        if let Some(v) = self.json.borrow().get(&path) {
            return v.clone();
        }
        let v = self
            .bytes(&path)
            .and_then(|b| crate::content::metadata::lenient_json(&String::from_utf8_lossy(&b)));
        self.json.borrow_mut().insert(path, v.clone());
        v
    }

    /// `minecraft:oak_stairs` → blockstate JSON.
    pub fn blockstate(&self, id: &str) -> Option<Value> {
        let (ns, path) = split_id(id);
        self.json_at(format!("assets/{ns}/blockstates/{path}.json"))
    }

    /// `minecraft:block/oak_stairs` (ad alanı yoksa `minecraft`) → model JSON.
    pub fn model(&self, id: &str) -> Option<Value> {
        let (ns, path) = split_id(id);
        self.json_at(format!("assets/{ns}/models/{path}.json"))
    }

    /// `minecraft:block/stone` → doku; animasyonluysa ilk kare (üstteki kare).
    pub fn texture(&self, id: &str) -> Option<RgbaImage> {
        if let Some(t) = self.textures.borrow().get(id) {
            return t.clone();
        }
        let (ns, path) = split_id(id);
        let img = self
            .bytes(&format!("assets/{ns}/textures/{path}.png"))
            .and_then(|b| image::load_from_memory(&b).ok())
            .map(|i| i.to_rgba8())
            .map(|mut i| {
                let (w, h) = i.dimensions();
                if h > w && w > 0 {
                    // Animasyonlu doku kareleri alt alta durur.
                    i = image::imageops::crop(&mut i, 0, 0, w, w).to_image();
                }
                i
            });
        self.textures
            .borrow_mut()
            .insert(id.to_owned(), img.clone());
        img
    }

    /// Bütün jar'lardaki `assets/*/lang/<code>.json` birleşimi.
    pub fn lang(&self, code: &str) -> HashMap<String, String> {
        let suffix = format!("/lang/{code}.json");
        let mut paths: Vec<String> = self
            .index
            .keys()
            .filter(|k| k.ends_with(&suffix))
            .cloned()
            .collect();
        paths.sort();
        let mut out = HashMap::new();
        for p in paths {
            if let Some(Value::Object(map)) = self.json_at(p) {
                for (k, v) in map {
                    if let Value::String(s) = v {
                        out.insert(k, s);
                    }
                }
            }
        }
        out
    }
}

/// `ns:path` → (`ns`, `path`); ad alanı yoksa `minecraft`.
pub fn split_id(id: &str) -> (&str, &str) {
    id.split_once(':').unwrap_or(("minecraft", id))
}

/// Oyunun indirdiği varlıklardaki dil dosyası (`tr_tr` client jar'da yok).
pub fn asset_lang(paths: &Paths, mc_version: &str, code: &str) -> Option<HashMap<String, String>> {
    let read =
        |p: PathBuf| -> Option<Value> { serde_json::from_slice(&std::fs::read(p).ok()?).ok() };
    let version = read(
        paths
            .versions()
            .join(mc_version)
            .join(format!("{mc_version}.json")),
    )?;
    let index_id = version["assetIndex"]["id"]
        .as_str()
        .or_else(|| version["assets"].as_str())?;
    let index = read(
        paths
            .assets()
            .join("indexes")
            .join(format!("{index_id}.json")),
    )?;
    let hash = index["objects"][format!("minecraft/lang/{code}.json")]["hash"].as_str()?;
    if hash.len() < 2 || !hash.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let obj = paths.assets().join("objects").join(&hash[..2]).join(hash);
    serde_json::from_slice(&std::fs::read(obj).ok()?).ok()
}

/// Oyunun çevirisiyle ad; yoksa kimlikten üretilir (`oak_planks` → `Oak Planks`).
pub fn display_name(id: &str, langs: &[&HashMap<String, String>]) -> String {
    let (ns, path) = split_id(id);
    let keys = [format!("block.{ns}.{path}"), format!("item.{ns}.{path}")];
    for lang in langs {
        for k in &keys {
            if let Some(v) = lang.get(k) {
                return v.clone();
            }
        }
    }
    path.split('_')
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut c = w.chars();
            c.next()
                .map(|f| f.to_uppercase().chain(c).collect::<String>())
                .unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
pub(crate) mod tests {
    use std::io::Write;

    use std::path::Path;

    use super::*;

    pub(crate) fn png(w: u32, h: u32, rgba: [u8; 4]) -> Vec<u8> {
        let img = RgbaImage::from_pixel(w, h, image::Rgba(rgba));
        let mut out = Vec::new();
        img.write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
            .unwrap();
        out
    }

    /// Testler için jar (zip) yazar.
    pub(crate) fn jar(path: &Path, files: &[(&str, &[u8])]) -> PathBuf {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let mut z = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
        for (n, b) in files {
            z.start_file(*n, zip::write::SimpleFileOptions::default())
                .unwrap();
            z.write_all(b).unwrap();
        }
        z.finish().unwrap();
        path.to_path_buf()
    }

    #[test]
    fn later_jar_overrides_earlier() {
        let d = tempfile::tempdir().unwrap();
        let a = jar(
            &d.path().join("a.jar"),
            &[
                (
                    "assets/minecraft/blockstates/stone.json",
                    br#"{"variants":{"":{"model":"a"}}}"#,
                ),
                (
                    "assets/minecraft/models/block/dirt.json",
                    br#"{"parent":"x"}"#,
                ),
            ],
        );
        let b = jar(
            &d.path().join("b.jar"),
            &[(
                "assets/minecraft/blockstates/stone.json",
                br#"{"variants":{"":{"model":"b"}}}"#,
            )],
        );
        let r = Resources::open(&[a, b]).unwrap();
        let bs = r.blockstate("minecraft:stone").unwrap();
        assert_eq!(bs["variants"][""]["model"], "b");
        assert_eq!(r.model("block/dirt").unwrap()["parent"], "x");
        assert!(r.model("minecraft:block/yok").is_none());
    }

    #[test]
    fn animated_texture_uses_first_frame() {
        let d = tempfile::tempdir().unwrap();
        let tall = png(16, 48, [10, 20, 30, 255]);
        let j = jar(
            &d.path().join("c.jar"),
            &[
                ("assets/minecraft/textures/block/water_still.png", &tall),
                (
                    "assets/minecraft/textures/block/water_still.png.mcmeta",
                    br#"{"animation":{}}"#,
                ),
            ],
        );
        let r = Resources::open(&[j]).unwrap();
        let t = r.texture("minecraft:block/water_still").unwrap();
        assert_eq!(t.dimensions(), (16, 16));
        assert_eq!(t.get_pixel(0, 0).0, [10, 20, 30, 255]);
    }

    #[test]
    fn no_client_jar_gives_none() {
        let d = tempfile::tempdir().unwrap();
        let paths = Paths::at(d.path().join("MehburMC"));
        paths.ensure_layout().unwrap();
        assert!(client_jar_for(&paths, "26.3").is_none());
        let own = paths.versions().join("26.3").join("26.3.jar");
        jar(&own, &[("x", b"y")]);
        assert_eq!(client_jar_for(&paths, "26.3"), Some(own.clone()));
        // Kendi jar'ı olmayan sürüm en yeni jar'ı kullanır.
        assert_eq!(client_jar_for(&paths, "1.20.1"), Some(own));
    }

    #[test]
    fn asset_lang_reads_tr_tr() {
        let d = tempfile::tempdir().unwrap();
        let paths = Paths::at(d.path().join("MehburMC"));
        paths.ensure_layout().unwrap();
        let vdir = paths.versions().join("26.3");
        std::fs::create_dir_all(&vdir).unwrap();
        std::fs::write(vdir.join("26.3.json"), r#"{"assetIndex":{"id":"30"}}"#).unwrap();
        let idx = paths.assets().join("indexes");
        std::fs::create_dir_all(&idx).unwrap();
        let hash = "ab0123456789abcdef0123456789abcdef012345";
        std::fs::write(
            idx.join("30.json"),
            format!(
                r#"{{"objects":{{"minecraft/lang/tr_tr.json":{{"hash":"{hash}","size":1}}}}}}"#
            ),
        )
        .unwrap();
        let obj = paths.assets().join("objects").join("ab");
        std::fs::create_dir_all(&obj).unwrap();
        std::fs::write(obj.join(hash), r#"{"block.minecraft.stone":"Taş"}"#).unwrap();
        let lang = asset_lang(&paths, "26.3", "tr_tr").unwrap();
        assert_eq!(lang["block.minecraft.stone"], "Taş");
        assert!(asset_lang(&paths, "26.3", "de_de").is_none());
    }

    #[test]
    fn display_name_prefers_lang_then_prettifies() {
        let tr: HashMap<String, String> =
            [("block.minecraft.stone".to_owned(), "Taş".to_owned())].into();
        let en: HashMap<String, String> = [
            ("block.minecraft.stone".to_owned(), "Stone".to_owned()),
            (
                "item.minecraft.water_bucket".to_owned(),
                "Water Bucket".to_owned(),
            ),
        ]
        .into();
        assert_eq!(display_name("minecraft:stone", &[&tr, &en]), "Taş");
        assert_eq!(
            display_name("minecraft:oak_planks", &[&tr, &en]),
            "Oak Planks"
        );
        assert_eq!(display_name("create:shaft", &[]), "Shaft");
    }

    #[test]
    fn jar_lang_is_merged() {
        let d = tempfile::tempdir().unwrap();
        let j = jar(
            &d.path().join("m.jar"),
            &[(
                "assets/create/lang/en_us.json",
                br#"{"block.create.shaft":"Shaft!"}"#,
            )],
        );
        let r = Resources::open(&[j]).unwrap();
        assert_eq!(r.lang("en_us")["block.create.shaft"], "Shaft!");
    }
}
