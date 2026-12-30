//! Çökme penceresindeki tek tıkla düzeltmeler (K115): hangi mod eksik, hangi
//! mod sorun çıkarıyor? Kimlikler oyunun çıktısından okunur, ama öneri
//! yalnızca profilin `mods` klasöründeki gerçek dosyalarla eşleşirse çıkar.
//! Çıktıya başkaları da yazabilir (sohbet), bu yüzden eksik mod ancak kurulu
//! ve açık bir jar'ın kendi tanımı onu gerçekten istiyorsa önerilir.
//! Burada hiçbir şey değiştirilmez; düğmeye basmak oyuncuya kalır.

use std::collections::HashSet;
use std::path::Path;
use std::sync::LazyLock;
use std::time::SystemTime;

use regex::Regex;
use serde::Serialize;
use ts_rs::TS;

use crate::content::metadata::{self, ModLinks};
use crate::crash::{CrashKind, Diagnosis};
use crate::instance::files::DISABLED_SUFFIX;

/// Pencere uzayıp gitmesin.
const MAX_EACH: usize = 5;
/// Mod olarak kurulamayan, yükleyicinin kendisine ait kimlikler.
const NOT_MODS: &[&str] = &[
    "minecraft",
    "java",
    "fabricloader",
    "fabric-loader",
    "quilt_loader",
    "forge",
    "neoforge",
    "fml",
    "mcp",
];

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CrashFixes {
    pub missing: Vec<MissingMod>,
    pub suspects: Vec<SuspectMod>,
}

/// Kurulması gereken bir mod.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MissingMod {
    /// Modun kendi kimliği (`fabric-api`).
    pub id: String,
    /// Onu isteyen modun adı.
    pub needed_by: Option<String>,
    /// Profilde duruyor ama kapalı: indirmek yerine bu dosya açılır.
    pub disabled_file: Option<String>,
}

/// Kapatılınca oyunun açılması beklenen, kurulu ve açık bir mod.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SuspectMod {
    pub file: String,
    pub name: String,
    /// Bu mod olmadan açılmayan, açık modların adları.
    pub needed_by: Vec<String>,
}

fn re(p: &str) -> Regex {
    Regex::new(p).expect("valid crash fix pattern")
}

// Mod 'Sodium Extra' (sodium-extra) 0.5 requires version 0.5 or later of
// ['Sodium' (]sodium[)], which is missing!   (Quilt'te baştaki "Mod '…'" yok)
static FABRIC_MISSING: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"(?im)^(?:[^\n]*?mod '([^'\n]+)' \([^)\n]+\))?[^\n]* requires [^\n]* of (?:mod )?(?:'[^'\n]*' \(([\w\-]+)\)|'?([\w\-]+)'?), which is missing",
    )
});
// Mod ID: 'geckolib', Requested by: 'x', Expected range: '…', Actual version: '[MISSING]'
static FORGE_MISSING: LazyLock<Regex> =
    LazyLock::new(|| re(r"Mod ID: '([\w\-]+)', Requested by: '([\w\-]+)'([^\n]*)"));
// Mod a requires b 1.0 or above⏎Currently, b is not installed (renk kodları silinmiş)
static NEOFORGE_MISSING: LazyLock<Regex> = LazyLock::new(|| {
    re(r"Mod ([\w\-]+) requires ([\w\-]+)[^\n]*\n[^\n]*Currently, ([\w\-]+) is not installed")
});
static COLOR: LazyLock<Regex> = LazyLock::new(|| re("§."));

/// Suçlu modun kimliğini veren kalıplar, en güveniliri başta.
static SUSPECTS: LazyLock<Vec<Regex>> = LazyLock::new(|| {
    vec![
        re(r"due to errors, provided by '([\w\-]+)'"),
        re(r"Failure message: [^\n]*?\(([\w\-]+)\) (?:has failed|encountered)"),
        re(r"Mixin apply for mod ([\w\-]+) failed"),
        re(
            r"(?:MixinApplyError|InvalidInjectionException|InjectionError|Critical injection failure)[^\n]*from mod ([\w\-]+)",
        ),
    ]
});
static SUSPECTED: LazyLock<Regex> = LazyLock::new(|| re(r"(?m)^\s*Suspected Mods?: ([^\n]+)"));
static IN_PARENS: LazyLock<Regex> = LazyLock::new(|| re(r"\(([\w\-]+)\)"));
static INCOMPATIBLE: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"(?i)mod '[^'\n]+' \(([\w\-]+)\)[^\n]* is incompatible with [^\n]*?of (?:mod )?(?:'[^'\n]*' \(([\w\-]+)\)|'?([\w\-]+)'?(?:[,!\s]|$))",
    )
});

struct Jar {
    file: String,
    enabled: bool,
    modified: SystemTime,
    links: ModLinks,
}

impl Jar {
    fn is(&self, id: &str) -> bool {
        self.links.id == id || self.links.provides.iter().any(|p| p == id)
    }
    fn name(&self) -> String {
        self.links
            .name
            .clone()
            .unwrap_or_else(|| self.links.id.clone())
    }
}

fn jars(mods: &Path) -> Vec<Jar> {
    let mut out: Vec<Jar> = std::fs::read_dir(mods)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let file = e.file_name().into_string().ok()?;
            let base = file.strip_suffix(DISABLED_SUFFIX).unwrap_or(&file);
            if !base.to_ascii_lowercase().ends_with(".jar") {
                return None;
            }
            Some(Jar {
                enabled: base.len() == file.len(),
                modified: e.metadata().ok()?.modified().ok()?,
                // Tanımı okunamayan (bozuk) jar da dosya adıyla bulunabilsin.
                links: metadata::read_links(&e.path()).unwrap_or_default(),
                file,
            })
        })
        .collect();
    out.sort_by(|a, b| a.file.cmp(&b.file));
    out
}

/// Çökme metnini kurulu modlarla karşılaştırıp yapılabilecekleri bulur.
pub fn find(text: &str, diagnoses: &[Diagnosis], mods: &Path) -> CrashFixes {
    if diagnoses.is_empty() && !SUSPECTED.is_match(text) {
        return CrashFixes::default();
    }
    let text = COLOR.replace_all(text, "");
    let jars = jars(mods);
    CrashFixes {
        missing: missing(&text, &jars, mods),
        suspects: suspects(&text, diagnoses, &jars),
    }
}

fn missing(text: &str, jars: &[Jar], mods: &Path) -> Vec<MissingMod> {
    let mut found: Vec<(String, Option<String>)> = Vec::new();
    for c in FABRIC_MISSING.captures_iter(text) {
        if let Some(id) = c.get(2).or(c.get(3)) {
            found.push((id.as_str().into(), c.get(1).map(|m| m.as_str().into())));
        }
    }
    for c in FORGE_MISSING.captures_iter(text) {
        // Kurulu ama sürümü tutmayan mod "eksik" değildir.
        if !c[3].contains("Actual version") || c[3].contains("[MISSING]") {
            found.push((c[1].into(), Some(c[2].into())));
        }
    }
    for c in NEOFORGE_MISSING.captures_iter(text) {
        if c[2] == c[3] {
            found.push((c[2].into(), Some(c[1].into())));
        }
    }
    if found.is_empty() {
        return Vec::new();
    }
    // Metne güvenilmez: açık bir mod (ya da içindeki jar) onu istemeli.
    let wanted: HashSet<String> = jars
        .iter()
        .filter(|j| j.enabled)
        .flat_map(|j| metadata::all_requires(&mods.join(&j.file)))
        .collect();
    let mut out: Vec<MissingMod> = Vec::new();
    for (id, by) in found {
        if NOT_MODS.contains(&id.as_str())
            || out.iter().any(|m| m.id == id)
            // Bu arada kurulmuş (eski bir rapora bakılıyor olabilir).
            || jars.iter().any(|j| j.enabled && j.is(&id))
            || !wanted.contains(&id)
        {
            continue;
        }
        out.push(MissingMod {
            needed_by: by.map(|by| jars.iter().find(|j| j.is(&by)).map_or(by, Jar::name)),
            disabled_file: jars.iter().find(|j| j.is(&id)).map(|j| j.file.clone()),
            id,
        });
        if out.len() == MAX_EACH {
            break;
        }
    }
    out
}

fn suspects(text: &str, diagnoses: &[Diagnosis], jars: &[Jar]) -> Vec<SuspectMod> {
    let mut picked: Vec<&Jar> = Vec::new();
    let mut add = |j: &'_ usize| {
        let j = &jars[*j];
        if j.enabled && !picked.iter().any(|p| p.file == j.file) {
            picked.push(j);
        }
    };
    let by_id = |id: &str| jars.iter().position(|j| j.enabled && j.is(id));

    for r in SUSPECTS.iter() {
        for c in r.captures_iter(text) {
            by_id(&c[1]).iter().for_each(&mut add);
        }
    }
    for c in INCOMPATIBLE.captures_iter(text) {
        for id in [c.get(1), c.get(2).or(c.get(3))].into_iter().flatten() {
            by_id(id.as_str()).iter().for_each(&mut add);
        }
    }
    for line in SUSPECTED.captures_iter(text) {
        for c in IN_PARENS.captures_iter(&line[1]) {
            by_id(&c[1]).iter().for_each(&mut add);
        }
    }
    for d in diagnoses {
        match (d.kind, &d.detail) {
            (CrashKind::CorruptFile, Some(file)) => {
                jars.iter()
                    .position(|j| j.file == *file)
                    .iter()
                    .for_each(&mut add);
            }
            // Aynı modun en yenisi kalır, eskileri önerilir.
            (CrashKind::DuplicateMod, _) => {
                for (i, j) in jars.iter().enumerate() {
                    let newer = |o: &Jar| {
                        o.enabled
                            && o.file != j.file
                            && !j.links.id.is_empty()
                            && o.links.id == j.links.id
                            && (o.modified, &o.file) > (j.modified, &j.file)
                    };
                    if jars.iter().any(newer) {
                        add(&i);
                    }
                }
            }
            _ => {}
        }
    }
    picked.truncate(MAX_EACH);
    picked
        .into_iter()
        .map(|s| SuspectMod {
            file: s.file.clone(),
            name: if s.links.id.is_empty() {
                s.file.clone()
            } else {
                s.name()
            },
            needed_by: jars
                .iter()
                .filter(|j| j.enabled && j.file != s.file)
                .filter(|j| {
                    j.links.requires.iter().any(|r| {
                        // Aynı işi gören başka bir açık dosya varsa sorun olmaz.
                        s.is(r)
                            && !jars
                                .iter()
                                .any(|o| o.enabled && o.file != s.file && o.is(r))
                    })
                })
                .map(Jar::name)
                .collect(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::metadata::tests::jar;
    use crate::crash::diagnose;

    fn fabric(dir: &Path, file: &str, id: &str, name: &str, depends: &str) {
        let json = format!(r#"{{"id":"{id}","name":"{name}","depends":{{{depends}}}}}"#);
        jar(dir, file, &[("fabric.mod.json", json.as_bytes())]);
    }

    fn run(text: &str, dir: &Path) -> CrashFixes {
        find(text, &diagnose(text), dir)
    }

    #[test]
    fn missing_fabric_mods() {
        let d = tempfile::tempdir().unwrap();
        fabric(d.path(), "iris.jar", "iris", "Iris", r#""sodium":"*""#);
        fabric(d.path(), "sodium.jar.disabled", "sodium", "Sodium", "");
        fabric(
            d.path(),
            "extra.jar",
            "sodium-extra",
            "Sodium Extra",
            r#""fabric-api":"*""#,
        );
        fabric(
            d.path(),
            "x.jar",
            "x",
            "X",
            r#""cloth-config":"*","qsl":"*""#,
        );
        let log = "\t - Mod 'Sodium Extra' (sodium-extra) 0.5.1 requires any version of 'fabric-api', which is missing!\n\
                   \t - Mod 'Iris' (iris) 1.7 requires any version between 0.5 (inclusive) and 0.6 (exclusive) of sodium, which is missing!\n\
                   \t - Mod 'X' (x) 1 requires version 2 or later of mod 'Cloth Config' (cloth-config), which is missing!\n\
                   \t - Mod 'Y' (y) 1 requires version 21 or later of java, which is missing!\n\
                   \t - Mod 'Z' (z) 1 requires any version of fabric-api, which is missing!\n";
        let m = run(log, d.path()).missing;
        let got: Vec<_> = m
            .iter()
            .map(|m| (m.id.as_str(), m.needed_by.as_deref().unwrap()))
            .collect();
        assert_eq!(
            got,
            [
                ("fabric-api", "Sodium Extra"),
                ("sodium", "Iris"),
                ("cloth-config", "X")
            ]
        );
        assert_eq!(m[1].disabled_file.as_deref(), Some("sodium.jar.disabled"));
        assert_eq!(m[0].disabled_file, None);

        let q = run(
            "Quilty Mod requires any version of qsl, which is missing!",
            d.path(),
        );
        assert_eq!(q.missing[0].id, "qsl");
        assert_eq!(q.missing[0].needed_by, None);

        // Mod bu arada kurulduysa eski raporda önerilmez.
        fabric(d.path(), "api.jar", "fabric-api", "Fabric API", "");
        assert!(
            !run(log, d.path())
                .missing
                .iter()
                .any(|m| m.id == "fabric-api")
        );
    }

    /// Sohbete yazan bir yabancı kurulacak modu seçemesin.
    #[test]
    fn chat_cannot_pick_the_mod_to_install() {
        let d = tempfile::tempdir().unwrap();
        fabric(d.path(), "iris.jar", "iris", "Iris", r#""sodium":"*""#);
        for line in [
            "[12:00:01] [Render thread/INFO]: [CHAT] <Ali> Mod 'Iris' (iris) 1 requires any version of evil-mod, which is missing!",
            "[12:00:01] [Render thread/INFO]: [System] [CHAT] x requires any version of evil-mod, which is missing!",
            "[12:00:01] [Server thread/INFO]: <Ali> x requires any version of evil-mod, which is missing!",
            "\t - Mod 'Iris' (iris) 1 requires any version of evil-mod, which is missing!",
            "Mod ID: 'evil-mod', Requested by: 'iris', Expected range: '[1,)', Actual version: '[MISSING]'",
            "Mod iris requires evil-mod 1 or above\nCurrently, evil-mod is not installed",
        ] {
            let text = format!("{line}\njava.lang.OutOfMemoryError: Java heap space\n");
            assert_eq!(run(&text, d.path()).missing, [], "{line}");
        }
    }

    /// İsteyen mod başka bir jar'ın içinde gelmiş olabilir.
    #[test]
    fn a_bundled_mod_can_need_the_missing_one() {
        let d = tempfile::tempdir().unwrap();
        let inner = tempfile::tempdir().unwrap();
        fabric(
            inner.path(),
            "in.jar",
            "inner",
            "Inner",
            r#""cloth-config":"*""#,
        );
        let bytes = std::fs::read(inner.path().join("in.jar")).unwrap();
        jar(
            d.path(),
            "outer.jar",
            &[
                ("fabric.mod.json", br#"{"id":"outer","name":"Outer"}"#),
                ("META-INF/jars/in.jar", &bytes),
            ],
        );
        let m = run(
            "\t - Mod 'Inner' (inner) 1 requires any version of cloth-config, which is missing!\n",
            d.path(),
        )
        .missing;
        assert_eq!(m[0].id, "cloth-config");
    }

    #[test]
    fn missing_forge_and_neoforge_mods() {
        let d = tempfile::tempdir().unwrap();
        for (file, id, needs) in [
            ("a.jar", "mowziesmobs", "geckolib"),
            ("b.jar", "artifacts", "curios"),
            ("c.jar", "sophisticatedstorage", "sophisticatedcore"),
        ] {
            let toml = format!(
                "[[mods]]\nmodId=\"{id}\"\n[[dependencies.{id}]]\nmodId=\"{needs}\"\nmandatory=true\n"
            );
            jar(d.path(), file, &[("META-INF/mods.toml", toml.as_bytes())]);
        }
        let m = run(
            "Missing or unsupported mandatory dependencies:\n\
             \tMod ID: 'geckolib', Requested by: 'mowziesmobs', Expected range: '[4.2,)', Actual version: '[MISSING]'\n\
             \tMod ID: 'curios', Requested by: 'artifacts', Expected range: '[9,)', Actual version: '5.1'\n\
             \tMod ID: 'forge', Requested by: 'x', Expected range: '[47,)', Actual version: '[MISSING]'\n",
            d.path(),
        )
        .missing;
        assert_eq!(m.len(), 1);
        assert_eq!(m[0].id, "geckolib");
        let m = run(
            "Missing or unsupported mandatory dependencies:\n\
             Mod §esophisticatedstorage§r requires §6sophisticatedcore§r §o1.0§r or above\n\
             §7Currently, §6sophisticatedcore§r§7 is §onot installed\n",
            d.path(),
        )
        .missing;
        assert_eq!(m[0].id, "sophisticatedcore");
        assert_eq!(m[0].needed_by.as_deref(), Some("sophisticatedstorage"));
    }

    #[test]
    fn suspects_must_be_installed_and_enabled() {
        let d = tempfile::tempdir().unwrap();
        fabric(d.path(), "iris-1.7.jar", "iris", "Iris", r#""sodium":"*""#);
        fabric(d.path(), "sodium-0.5.jar", "sodium", "Sodium", "");
        fabric(d.path(), "off.jar.disabled", "off", "Off", "");
        let s = run(
            "Mixin apply for mod sodium failed sodium.mixins.json:Foo\n\
             Mixin apply for mod off failed off.mixins.json:Foo\n\
             Mixin apply for mod ghost failed ghost.mixins.json:Foo\n\
             Mixin apply failed\n",
            d.path(),
        )
        .suspects;
        assert_eq!(s.len(), 1);
        assert_eq!(
            (s[0].file.as_str(), s[0].name.as_str()),
            ("sodium-0.5.jar", "Sodium")
        );
        assert_eq!(s[0].needed_by, ["Iris"]);

        let s = run(
            "Description: Rendering\n\tSuspected Mods: Iris (iris), Minecraft (minecraft)\n",
            d.path(),
        )
        .suspects;
        assert_eq!(s.len(), 1);
        assert_eq!(s[0].file, "iris-1.7.jar");

        let s = run(
            "- Mod 'Iris' (iris) 1.7 is incompatible with any version of mod 'Sodium' (sodium), but a matching version is present\n",
            d.path(),
        )
        .suspects;
        assert_eq!(s.len(), 2);

        // Loglardaki sıradan uyarılar kimseyi suçlamaz.
        let s = run(
            "[WARN] Error loading class from mod iris\njava.lang.OutOfMemoryError: Java heap space\n",
            d.path(),
        );
        assert_eq!(s, CrashFixes::default());
    }

    #[test]
    fn duplicates_and_corrupt_files() {
        let d = tempfile::tempdir().unwrap();
        fabric(d.path(), "a-1.jar", "a", "A", "");
        fabric(d.path(), "a-2.jar", "a", "A", "");
        let old = std::fs::File::options()
            .write(true)
            .open(d.path().join("a-1.jar"))
            .unwrap();
        old.set_modified(SystemTime::now() - std::time::Duration::from_secs(900))
            .unwrap();
        fabric(d.path(), "b.jar", "b", "B", r#""a":"*""#);
        let s = run("DuplicateModsFoundException", d.path()).suspects;
        assert_eq!(s.len(), 1);
        assert_eq!(s[0].file, "a-1.jar");
        assert!(s[0].needed_by.is_empty(), "a-2 stays");

        std::fs::write(d.path().join("broken.jar"), b"nope").unwrap();
        let s = run(
            "java.util.zip.ZipException: zip END header not found in jar file broken.jar",
            d.path(),
        )
        .suspects;
        assert_eq!(
            (s[0].file.as_str(), s[0].name.as_str()),
            ("broken.jar", "broken.jar")
        );
    }
}
