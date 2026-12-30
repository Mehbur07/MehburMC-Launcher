//! Dünya yedekleri (K114). Her yedek tek bir zip dosyasıdır:
//! `backups/<profil>/<unix saniye>-<sıra>.zip`. Dünyanın dosyaları `world/`
//! altında, yedeğin bilgileri ([`Meta`]) zip yorumunda durur; böylece dosya
//! tek başına taşınabilir ve elle de açılabilir.
//!
//! Oyun açıkken dünya dosyaları yarım yazılmış olabilir. Bu yüzden buradaki
//! işlevler yalnızca profil boştayken çağrılır (bkz. `session.rs`).

use std::collections::HashMap;
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};
use sha1::{Digest, Sha1};
use tokio_util::sync::CancellationToken;
use ts_rs::TS;

use super::files::{Folder, checked_name, folder_path};
use super::{InstanceStore, now_secs};
use crate::archive;
use crate::error::{CoreError, Result};
use crate::events::Progress;

/// Bundan büyük dünyalar kendiliğinden yedeklenmez: her açılışı dakikalarca
/// bekletir ve diski doldurur. Elle yedeklenebilir.
pub const AUTO_MAX_BYTES: u64 = 2 * 1024 * 1024 * 1024;
/// Yedekten sonra diskte en az bu kadar boş yer kalmalı.
const DISK_RESERVE: u64 = 512 * 1024 * 1024;
const PREFIX: &str = "world/";
/// Oyunun dünya kilidi; açık oyunda okunamaz, geri yüklemenin de işine yaramaz.
const LOCK_FILE: &str = "session.lock";
/// Geri yükleme sırasında `saves/` içindeki geçici klasörler (listelerde
/// görünmez, `.` ile başlar).
const TMP_NEW: &str = ".mehbur-restore-new";
const TMP_OLD: &str = ".mehbur-restore-old";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum BackupKind {
    /// Oyun açılmadan önce; eskileri kendiliğinden silinir.
    Auto,
    /// Geri yüklemeden önceki hal. Ayrı sayılır: otomatik yedeklerin yerini
    /// almaz, eskileri yine kendiliğinden silinir.
    BeforeRestore,
    /// Oyuncunun istediği yedek; yalnızca oyuncu siler.
    Manual,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Meta {
    world: String,
    created_at: u64,
    kind: BackupKind,
    /// Dünyanın açılmış boyutu.
    world_bytes: u64,
    /// [`Snapshot::fingerprint`]; dünya değişmediyse yeniden yedeklenmez.
    fingerprint: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct WorldBackup {
    /// Dosya adı.
    pub id: String,
    pub world: String,
    #[ts(type = "number")]
    pub created_at: u64,
    pub kind: BackupKind,
    /// Zip dosyasının boyutu.
    #[ts(type = "number")]
    pub size: u64,
    #[ts(type = "number")]
    pub world_bytes: u64,
}

/// Dünyalar sekmesinin bir satırı.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct WorldEntry {
    pub name: String,
    #[ts(type = "number")]
    pub size: u64,
    /// Dünya klasöründeki en yeni dosyanın zamanı.
    #[ts(type = "number")]
    pub modified: u64,
    /// `false`: silinmiş, yalnızca yedekleri duran dünya.
    pub exists: bool,
    /// Otomatik yedek için çok büyük ([`AUTO_MAX_BYTES`]).
    pub too_big_for_auto: bool,
    /// En yenisi başta.
    pub backups: Vec<WorldBackup>,
}

/// Bir dünya klasörünün dosya listesi.
struct Snapshot {
    /// `(göreli yol, boyut)`, yola göre sıralı.
    files: Vec<(String, u64)>,
    bytes: u64,
    modified: u64,
    fingerprint: String,
}

fn snapshot(world: &Path) -> Result<Snapshot> {
    fn walk(root: &Path, dir: &Path, out: &mut Vec<(String, u64, u128)>) -> Result<()> {
        for e in fs::read_dir(dir).map_err(|e| CoreError::io(dir, e))? {
            let e = e.map_err(|e| CoreError::io(dir, e))?;
            let path = e.path();
            // Bağlantılar izlenmez: dünya klasörünün dışına çıkabilir.
            let ty = e.file_type().map_err(|e| CoreError::io(&path, e))?;
            if ty.is_dir() {
                walk(root, &path, out)?;
            } else if ty.is_file() && e.file_name() != LOCK_FILE {
                let meta = e.metadata().map_err(|e| CoreError::io(&path, e))?;
                let rel = path.strip_prefix(root).unwrap_or(&path);
                // Adı yazılamayan dosya sessizce atlanırsa yedek eksik kalır.
                let rel = rel.to_str().ok_or_else(|| {
                    CoreError::io(&path, io::Error::other("file name is not valid Unicode"))
                })?;
                let modified = meta
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                    .map_or(0, |d| d.as_nanos());
                out.push((rel.replace('\\', "/"), meta.len(), modified));
            }
        }
        Ok(())
    }
    let mut files = Vec::new();
    walk(world, world, &mut files)?;
    files.sort();
    let mut h = Sha1::new();
    for (name, len, modified) in &files {
        h.update(format!("{name}\0{len}\0{modified}\n").as_bytes());
    }
    Ok(Snapshot {
        bytes: files.iter().map(|f| f.1).sum(),
        modified: files
            .iter()
            .map(|f| (f.2 / 1_000_000_000) as u64)
            .max()
            .unwrap_or_default(),
        fingerprint: hex::encode(h.finalize()),
        files: files.into_iter().map(|(n, l, _)| (n, l)).collect(),
    })
}

/// Dünya bir oyunda açık mı? Oyun `session.lock` dosyasını kilitli tutar;
/// böylece bu launcher'ın başlatmadığı bir oyun da fark edilir. Yalnızca
/// Windows'ta kesin sonuç verir (Linux'ta Java'nın kilidi buradan görünmez).
fn in_use(world: &Path) -> bool {
    File::open(world.join(LOCK_FILE))
        .is_ok_and(|f| matches!(f.try_lock(), Err(fs::TryLockError::WouldBlock)))
}

fn ensure_closed(store: &InstanceStore, id: &str, world: &Path) -> Result<()> {
    if in_use(world) {
        return Err(CoreError::InstanceBusy {
            name: store.get(id)?.name,
        });
    }
    Ok(())
}

fn backup_dir(store: &InstanceStore, id: &str) -> Result<PathBuf> {
    super::validate_id(id)?;
    Ok(store.paths().backups().join(id))
}

fn zip_error(path: &Path) -> impl Fn(zip::result::ZipError) -> CoreError + '_ {
    move |source| CoreError::Archive {
        path: path.to_owned(),
        source,
    }
}

fn read_meta(path: &Path) -> Option<Meta> {
    let zip = zip::ZipArchive::new(File::open(path).ok()?).ok()?;
    let meta: Meta = serde_json::from_slice(zip.comment()).ok()?;
    checked_name(&meta.world).ok()?;
    Some(meta)
}

/// Profilin yedekleri, en yenisi başta. Okunamayan dosyalar atlanır.
fn read_all(store: &InstanceStore, id: &str) -> Result<Vec<(WorldBackup, Meta)>> {
    let Ok(rd) = fs::read_dir(backup_dir(store, id)?) else {
        return Ok(vec![]);
    };
    let mut out: Vec<(WorldBackup, Meta)> = rd
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "zip"))
        .filter_map(|e| {
            let meta = read_meta(&e.path())?;
            Some((
                WorldBackup {
                    id: e.file_name().to_str()?.to_owned(),
                    world: meta.world.clone(),
                    created_at: meta.created_at,
                    kind: meta.kind,
                    size: e.metadata().ok()?.len(),
                    world_bytes: meta.world_bytes,
                },
                meta,
            ))
        })
        .collect();
    out.sort_by(|a, b| (b.0.created_at, &b.0.id).cmp(&(a.0.created_at, &a.0.id)));
    Ok(out)
}

/// `saves/` içindeki dünya klasörlerinin adları.
fn world_names(store: &InstanceStore, id: &str) -> Result<Vec<String>> {
    let Ok(rd) = fs::read_dir(folder_path(store, id, Folder::Saves)?) else {
        return Ok(vec![]);
    };
    Ok(rd
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| !n.starts_with('.') && checked_name(n).is_ok())
        .collect())
}

/// Dünyalar (en son oynanan başta), ardından yalnızca yedeği kalanlar.
pub fn list(store: &InstanceStore, id: &str) -> Result<Vec<WorldEntry>> {
    store.get(id)?;
    recover(store, id)?;
    let saves = folder_path(store, id, Folder::Saves)?;
    let mut by_world: HashMap<String, Vec<WorldBackup>> = HashMap::new();
    for (b, _) in read_all(store, id)? {
        by_world.entry(b.world.clone()).or_default().push(b);
    }
    let mut out = Vec::new();
    for name in world_names(store, id)? {
        // Açık oyunda okurken kaybolan bir dosya listeyi bozmasın.
        let (size, modified) =
            snapshot(&saves.join(&name)).map_or((0, 0), |s| (s.bytes, s.modified));
        out.push(WorldEntry {
            backups: by_world.remove(&name).unwrap_or_default(),
            too_big_for_auto: size > AUTO_MAX_BYTES,
            exists: true,
            name,
            size,
            modified,
        });
    }
    out.sort_by_key(|w| std::cmp::Reverse(w.modified));
    let mut deleted: Vec<WorldEntry> = by_world
        .into_iter()
        .map(|(name, backups)| WorldEntry {
            name,
            size: backups[0].world_bytes,
            modified: backups[0].created_at,
            exists: false,
            too_big_for_auto: false,
            backups,
        })
        .collect();
    deleted.sort_by_key(|w| std::cmp::Reverse(w.modified));
    out.extend(deleted);
    Ok(out)
}

/// Elektrik kesintisi gibi bir nedenle yarım kalmış yedekleri siler. Profil
/// başına aynı anda tek yedek yazıldığı için bulunan her `.part` artıktır.
fn remove_partial(dir: &Path) {
    for e in fs::read_dir(dir).into_iter().flatten().flatten() {
        if e.path().extension().is_some_and(|x| x == "part") {
            let _ = fs::remove_file(e.path());
        }
    }
}

/// Bir dünyayı yedekler. Zip önce `.part` adıyla yazılır, tamamlanınca adını
/// alır: yarım kalan bir dosya hiçbir zaman yedek gibi görünmez.
fn write_backup(
    store: &InstanceStore,
    id: &str,
    world: &str,
    kind: BackupKind,
    snap: &Snapshot,
    progress: Option<&Progress>,
    cancel: &CancellationToken,
) -> Result<WorldBackup> {
    let source = folder_path(store, id, Folder::Saves)?.join(checked_name(world)?);
    let dir = backup_dir(store, id)?;
    fs::create_dir_all(&dir).map_err(|e| CoreError::io(&dir, e))?;
    remove_partial(&dir);
    if let Ok(available) = fs4::available_space(&dir)
        && available < snap.bytes + DISK_RESERVE
    {
        return Err(CoreError::DiskFull {
            path: dir,
            needed: snap.bytes,
            available,
        });
    }
    let created_at = now_secs();
    let dest = (0..1000)
        .map(|n| dir.join(format!("{created_at}-{n:03}.zip")))
        .find(|p| !p.exists())
        .ok_or_else(|| CoreError::io(&dir, io::ErrorKind::AlreadyExists.into()))?;
    let part = dest.with_extension("part");
    let meta = Meta {
        world: world.to_owned(),
        created_at,
        kind,
        world_bytes: snap.bytes,
        fingerprint: snap.fingerprint.clone(),
    };
    let written = (|| -> Result<()> {
        let err = zip_error(&part);
        let file = File::create(&part).map_err(|e| CoreError::io(&part, e))?;
        let mut zip = zip::ZipWriter::new(io::BufWriter::new(file));
        for (name, len) in &snap.files {
            if cancel.is_cancelled() {
                return Err(CoreError::Cancelled);
            }
            // Bölge dosyaları zaten sıkıştırılmış; hızlı düzey yeter.
            let options = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated)
                .compression_level(Some(1))
                .large_file(*len >= u64::from(u32::MAX) / 2);
            zip.start_file(format!("{PREFIX}{name}"), options)
                .map_err(&err)?;
            let path = source.join(name);
            let mut f = File::open(&path).map_err(|e| CoreError::io(&path, e))?;
            io::copy(&mut f, &mut zip).map_err(|e| CoreError::io(&path, e))?;
            if let Some(p) = progress {
                p.add_bytes(*len);
            }
        }
        let comment = serde_json::to_string(&meta).map_err(|source| CoreError::Json {
            path: part.clone(),
            source,
        })?;
        zip.set_comment(comment).map_err(&err)?;
        let file = zip
            .finish()
            .map_err(&err)?
            .into_inner()
            .map_err(|e| CoreError::io(&part, e.into_error()))?;
        file.sync_all().map_err(|e| CoreError::io(&part, e))?;
        drop(file);
        fs::rename(&part, &dest).map_err(|e| CoreError::io(&dest, e))
    })();
    if let Err(e) = written {
        let _ = fs::remove_file(&part);
        return Err(e);
    }
    let size = fs::metadata(&dest)
        .map_err(|e| CoreError::io(&dest, e))?
        .len();
    tracing::info!(%id, %world, ?kind, bytes = size, "world backed up");
    Ok(WorldBackup {
        id: dest
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned(),
        world: world.to_owned(),
        created_at,
        kind,
        size,
        world_bytes: snap.bytes,
    })
}

/// Oyuncunun istediği yedek.
pub fn create(store: &InstanceStore, id: &str, world: &str) -> Result<WorldBackup> {
    store.get(id)?;
    let path = folder_path(store, id, Folder::Saves)?.join(checked_name(world)?);
    ensure_closed(store, id, &path)?;
    write_backup(
        store,
        id,
        world,
        BackupKind::Manual,
        &snapshot(&path)?,
        None,
        &CancellationToken::new(),
    )
}

/// Dünyayı siler; istenirse önce yedekler. Yedek alınamazsa dünya silinmez.
pub fn delete_world(
    store: &InstanceStore,
    id: &str,
    world: &str,
    backup_first: bool,
) -> Result<()> {
    store.get(id)?;
    let path = folder_path(store, id, Folder::Saves)?.join(checked_name(world)?);
    ensure_closed(store, id, &path)?;
    if backup_first {
        create(store, id, world)?;
    }
    super::files::delete(store, id, Folder::Saves, world)
}

/// Dünyanın bu türdeki yedeklerinden yalnızca en yeni `keep` tanesini bırakır.
fn prune(
    store: &InstanceStore,
    id: &str,
    world: &str,
    kind: BackupKind,
    keep: usize,
    protect: Option<&str>,
) -> Result<()> {
    let dir = backup_dir(store, id)?;
    let old = read_all(store, id)?
        .into_iter()
        .map(|(b, _)| b)
        .filter(|b| b.world == world && b.kind == kind)
        .skip(keep.max(1))
        .filter(|b| protect != Some(b.id.as_str()));
    for b in old {
        let path = dir.join(&b.id);
        if let Err(e) = fs::remove_file(&path) {
            tracing::warn!(path = %path.display(), error = %e, "could not delete an old backup");
        }
    }
    Ok(())
}

/// Oyun açılmadan önce: son yedeğinden beri değişen her dünyayı yedekler.
/// Bir dünyanın hatası diğerlerini durdurmaz; yalnızca iptal hata döner.
/// Yeni yedek sayısını döndürür.
pub fn auto(
    store: &InstanceStore,
    id: &str,
    keep: u32,
    progress: &Progress,
    cancel: &CancellationToken,
) -> Result<usize> {
    recover(store, id)?;
    let saves = folder_path(store, id, Folder::Saves)?;
    let mut latest: HashMap<String, String> = HashMap::new();
    for (b, meta) in read_all(store, id)? {
        latest.entry(b.world).or_insert(meta.fingerprint);
    }
    let mut changed = Vec::new();
    for world in world_names(store, id)? {
        if in_use(&saves.join(&world)) {
            tracing::warn!(%id, %world, "world is open in another game, not backed up");
            continue;
        }
        match snapshot(&saves.join(&world)) {
            Ok(s) if s.files.is_empty() || latest.get(&world) == Some(&s.fingerprint) => {}
            Ok(s) if s.bytes > AUTO_MAX_BYTES => {
                tracing::info!(%id, %world, bytes = s.bytes, "world too big for automatic backup");
            }
            Ok(s) => changed.push((world, s)),
            Err(e) => {
                tracing::warn!(%id, %world, error = %e.detail(), "could not read the world")
            }
        }
    }
    if changed.is_empty() {
        return Ok(0);
    }
    progress.set_totals(
        changed.len() as u64,
        changed.iter().map(|w| w.1.bytes).sum(),
    );
    let mut made = 0;
    for (world, snap) in &changed {
        match write_backup(
            store,
            id,
            world,
            BackupKind::Auto,
            snap,
            Some(progress),
            cancel,
        ) {
            Ok(_) => {
                made += 1;
                prune(store, id, world, BackupKind::Auto, keep as usize, None)?;
            }
            Err(CoreError::Cancelled) => return Err(CoreError::Cancelled),
            Err(e) => tracing::warn!(%id, %world, error = %e.detail(), "world backup failed"),
        }
        progress.item_done();
    }
    progress.finish();
    Ok(made)
}

/// Yarıda kesilen (elektrik kesintisi gibi) bir geri yüklemeyi toparlar: eski
/// dünya kenara alınmış ama yenisi yerine konmamışsa eskisi geri gelir.
fn recover(store: &InstanceStore, id: &str) -> Result<()> {
    let saves = folder_path(store, id, Folder::Saves)?;
    let old = saves.join(TMP_OLD);
    if let Ok(rd) = fs::read_dir(&old) {
        for e in rd.flatten() {
            let home = saves.join(e.file_name());
            if home.exists() {
                // Geri yükleme bitmiş, yalnızca temizlik kalmış.
                let _ = fs::remove_dir_all(e.path());
            } else {
                fs::rename(e.path(), &home).map_err(|e| CoreError::io(&home, e))?;
                tracing::warn!(world = %home.display(), "interrupted restore rolled back");
            }
        }
        let _ = fs::remove_dir(&old);
    }
    let _ = fs::remove_dir_all(saves.join(TMP_NEW));
    Ok(())
}

/// Yedeği geri yükler; dünya duruyorsa önce şu anki hali yedeklenir. Yedek
/// önce kenarda açılır, dünya ancak o tamamlanınca değişir.
pub fn restore(store: &InstanceStore, id: &str, backup: &str, keep: u32) -> Result<()> {
    store.get(id)?;
    recover(store, id)?;
    let zip = backup_dir(store, id)?.join(checked_name(backup)?);
    let meta = read_meta(&zip)
        .ok_or_else(|| CoreError::io(&zip, io::Error::other("not a world backup")))?;
    let saves = folder_path(store, id, Folder::Saves)?;
    let world = saves.join(&meta.world);
    let new = saves.join(TMP_NEW);
    let old = saves.join(TMP_OLD);
    fs::create_dir_all(&saves).map_err(|e| CoreError::io(&saves, e))?;
    if let Ok(available) = fs4::available_space(&saves)
        && available < meta.world_bytes + DISK_RESERVE
    {
        return Err(CoreError::DiskFull {
            path: saves,
            needed: meta.world_bytes,
            available,
        });
    }
    let result = (|| -> Result<()> {
        archive::extract_zip_with(&zip, &new, true, |n| {
            n.strip_prefix(PREFIX).map(str::to_owned)
        })?;
        if world.exists() {
            ensure_closed(store, id, &world)?;
            let snap = snapshot(&world)?;
            write_backup(
                store,
                id,
                &meta.world,
                BackupKind::BeforeRestore,
                &snap,
                None,
                &CancellationToken::new(),
            )?;
            let kind = BackupKind::BeforeRestore;
            prune(store, id, &meta.world, kind, keep as usize, Some(backup))?;
            fs::create_dir_all(&old).map_err(|e| CoreError::io(&old, e))?;
            let aside = old.join(&meta.world);
            fs::rename(&world, &aside).map_err(|e| CoreError::io(&world, e))?;
        }
        fs::rename(&new, &world).map_err(|e| CoreError::io(&world, e))
    })();
    // Başarıda artıkları temizler, hatada eski dünyayı yerine koyar.
    recover(store, id)?;
    result?;
    tracing::info!(%id, world = %meta.world, %backup, "world restored");
    Ok(())
}

pub fn delete(store: &InstanceStore, id: &str, backup: &str) -> Result<()> {
    store.get(id)?;
    let path = backup_dir(store, id)?.join(checked_name(backup)?);
    if path.extension().is_none_or(|x| x != "zip") {
        return Err(CoreError::InvalidInstance(format!("backup {backup:?}")));
    }
    fs::remove_file(&path).map_err(|e| CoreError::io(&path, e))
}

/// Silinen profilin yedekleri de gider.
pub(super) fn forget(store: &InstanceStore, id: &str) {
    if let Ok(dir) = backup_dir(store, id)
        && dir.exists()
        && let Err(e) = fs::remove_dir_all(&dir)
    {
        tracing::warn!(dir = %dir.display(), error = %e, "could not delete the profile's backups");
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::super::tests::{new, store};
    use super::*;
    use crate::events::{NullSink, Stage};

    fn progress() -> Progress {
        Progress::new(Arc::new(NullSink), "t", Stage::Backup)
    }

    fn auto_backup(s: &InstanceStore, id: &str, keep: u32) -> usize {
        auto(s, id, keep, &progress(), &CancellationToken::new()).unwrap()
    }

    fn world(s: &InstanceStore, id: &str, name: &str, level: &[u8]) -> PathBuf {
        let dir = s.dir(id).unwrap().join("saves").join(name);
        fs::create_dir_all(dir.join("region")).unwrap();
        fs::write(dir.join("level.dat"), level).unwrap();
        fs::write(dir.join("region/r.0.0.mca"), vec![7u8; 5000]).unwrap();
        fs::write(dir.join(LOCK_FILE), b"lock").unwrap();
        dir
    }

    fn ids(s: &InstanceStore, id: &str, world: &str) -> Vec<String> {
        list(s, id)
            .unwrap()
            .into_iter()
            .find(|w| w.name == world)
            .map(|w| w.backups.into_iter().map(|b| b.id).collect())
            .unwrap_or_default()
    }

    #[test]
    fn deleted_world_comes_back() {
        let (_t, s) = store();
        let a = s.create(new("A")).unwrap();
        let dir = world(&s, &a.id, "Köyüm ★", b"level");
        let b = create(&s, &a.id, "Köyüm ★").unwrap();
        assert_eq!((b.kind, b.world_bytes), (BackupKind::Manual, 5005));

        fs::remove_dir_all(&dir).unwrap();
        let l = list(&s, &a.id).unwrap();
        assert_eq!(l.len(), 1);
        assert!(!l[0].exists && l[0].backups[0].id == b.id);

        restore(&s, &a.id, &b.id, 3).unwrap();
        assert_eq!(fs::read(dir.join("level.dat")).unwrap(), b"level");
        assert_eq!(fs::read(dir.join("region/r.0.0.mca")).unwrap().len(), 5000);
        assert!(!dir.join(LOCK_FILE).exists());
        let l = list(&s, &a.id).unwrap();
        assert!(l.len() == 1 && l[0].exists);
    }

    #[test]
    fn restoring_keeps_the_current_world_as_a_backup() {
        let (_t, s) = store();
        let a = s.create(new("A")).unwrap();
        let dir = world(&s, &a.id, "W", b"old");
        let b = create(&s, &a.id, "W").unwrap();
        fs::write(dir.join("level.dat"), b"newer").unwrap();
        fs::write(dir.join("extra.dat"), b"x").unwrap();

        restore(&s, &a.id, &b.id, 1).unwrap();
        assert_eq!(fs::read(dir.join("level.dat")).unwrap(), b"old");
        assert!(!dir.join("extra.dat").exists(), "files of the newer world");

        let safety = ids(&s, &a.id, "W").into_iter().find(|x| *x != b.id);
        restore(&s, &a.id, &safety.unwrap(), 1).unwrap();
        assert_eq!(fs::read(dir.join("level.dat")).unwrap(), b"newer");
        assert!(dir.join("extra.dat").exists());
        let saves = dir.parent().unwrap();
        assert!(!saves.join(TMP_NEW).exists() && !saves.join(TMP_OLD).exists());
    }

    #[test]
    fn restoring_does_not_use_up_the_automatic_backups() {
        let (_t, s) = store();
        let a = s.create(new("A")).unwrap();
        let dir = world(&s, &a.id, "W", b"0");
        for i in 1..=2usize {
            fs::write(dir.join("level.dat"), vec![b'x'; i * 10]).unwrap();
            assert_eq!(auto_backup(&s, &a.id, 2), 1);
        }
        let autos = ids(&s, &a.id, "W");
        for _ in 0..3 {
            restore(&s, &a.id, &autos[1], 2).unwrap();
        }
        let l = list(&s, &a.id).unwrap();
        let of = |k| l[0].backups.iter().filter(move |b| b.kind == k);
        assert_eq!(of(BackupKind::BeforeRestore).count(), 2);
        assert!(of(BackupKind::Auto).map(|b| &b.id).eq(&autos));
    }

    #[test]
    fn deleting_a_world_can_back_it_up_first() {
        let (_t, s) = store();
        let a = s.create(new("A")).unwrap();
        let kept = world(&s, &a.id, "Kept", b"0");
        let gone = world(&s, &a.id, "Gone", b"0");
        delete_world(&s, &a.id, "Kept", true).unwrap();
        delete_world(&s, &a.id, "Gone", false).unwrap();
        assert!(!kept.exists() && !gone.exists());
        let l = list(&s, &a.id).unwrap();
        assert_eq!(l.len(), 1);
        assert!(l[0].name == "Kept" && !l[0].exists && l[0].backups.len() == 1);

        // Yedek alınamıyorsa dünya yerinde kalır.
        let dir = world(&s, &a.id, "Safe", b"0");
        let backups = backup_dir(&s, &a.id).unwrap();
        fs::remove_dir_all(&backups).unwrap();
        fs::write(&backups, b"a file blocks the folder").unwrap();
        assert!(delete_world(&s, &a.id, "Safe", true).is_err());
        assert!(dir.join("level.dat").exists());
        for bad in ["..", "../mods", "a/b", ""] {
            assert!(delete_world(&s, &a.id, bad, false).is_err(), "{bad}");
        }
    }

    /// Kilidi göremeyen Linux'ta da `flock` ile denenebilir: iki taraf da Rust.
    #[test]
    fn a_world_open_in_a_game_is_left_alone() {
        let (_t, s) = store();
        let a = s.create(new("A")).unwrap();
        let dir = world(&s, &a.id, "W", b"0");
        let b = create(&s, &a.id, "W").unwrap();
        fs::write(dir.join("level.dat"), b"changed").unwrap();
        let lock = File::open(dir.join(LOCK_FILE)).unwrap();
        lock.lock().unwrap();
        for r in [
            create(&s, &a.id, "W").map(drop),
            restore(&s, &a.id, &b.id, 3),
            delete_world(&s, &a.id, "W", false),
        ] {
            assert!(matches!(r, Err(CoreError::InstanceBusy { .. })), "{r:?}");
        }
        assert_eq!(auto_backup(&s, &a.id, 3), 0);
        assert_eq!(fs::read(dir.join("level.dat")).unwrap(), b"changed");
        drop(lock);
        restore(&s, &a.id, &b.id, 3).unwrap();
    }

    #[test]
    fn automatic_backups_skip_unchanged_worlds_and_drop_old_ones() {
        let (_t, s) = store();
        let a = s.create(new("A")).unwrap();
        let dir = world(&s, &a.id, "W", b"0");
        world(&s, &a.id, "Quiet", b"q");
        let manual = create(&s, &a.id, "W").unwrap();
        assert_eq!(auto_backup(&s, &a.id, 2), 1, "only Quiet has no backup");
        assert_eq!(auto_backup(&s, &a.id, 2), 0);
        for i in 1..=4usize {
            fs::write(dir.join("level.dat"), vec![b'x'; i * 10]).unwrap();
            assert_eq!(auto_backup(&s, &a.id, 2), 1);
        }
        let left = ids(&s, &a.id, "W");
        assert_eq!(left.len(), 3, "2 automatic + the manual one");
        assert!(left.contains(&manual.id));
        assert_eq!(ids(&s, &a.id, "Quiet").len(), 1);
    }

    #[test]
    fn cancelled_or_broken_backups_leave_nothing_behind() {
        let (_t, s) = store();
        let a = s.create(new("A")).unwrap();
        world(&s, &a.id, "W", b"0");
        let cancel = CancellationToken::new();
        cancel.cancel();
        assert!(matches!(
            auto(&s, &a.id, 3, &progress(), &cancel),
            Err(CoreError::Cancelled)
        ));
        let dir = backup_dir(&s, &a.id).unwrap();
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 0);

        // Yarım kalmış bir dosya sonraki yedekte temizlenir.
        fs::write(dir.join("5-000.part"), b"half").unwrap();
        let b = create(&s, &a.id, "W").unwrap();
        assert!(!dir.join("5-000.part").exists());
        delete(&s, &a.id, &b.id).unwrap();

        // Bozuk ya da yabancı bir zip listede görünmez, dünyaya dokunmaz.
        fs::write(dir.join("1-000.zip"), b"not a zip").unwrap();
        assert!(ids(&s, &a.id, "W").is_empty());
        assert!(restore(&s, &a.id, "1-000.zip", 3).is_err());
        assert!(s.dir(&a.id).unwrap().join("saves/W/level.dat").exists());
        for bad in ["../x.zip", "..", "a/b.zip", ""] {
            assert!(restore(&s, &a.id, bad, 3).is_err(), "{bad}");
            assert!(delete(&s, &a.id, bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn interrupted_restore_is_rolled_back() {
        let (_t, s) = store();
        let a = s.create(new("A")).unwrap();
        let dir = world(&s, &a.id, "W", b"mine");
        let saves = dir.parent().unwrap().to_owned();
        fs::create_dir_all(saves.join(TMP_OLD)).unwrap();
        fs::create_dir_all(saves.join(TMP_NEW)).unwrap();
        fs::rename(&dir, saves.join(TMP_OLD).join("W")).unwrap();

        let l = list(&s, &a.id).unwrap();
        assert!(l.len() == 1 && l[0].exists);
        assert_eq!(fs::read(dir.join("level.dat")).unwrap(), b"mine");
        assert!(!saves.join(TMP_NEW).exists() && !saves.join(TMP_OLD).exists());
    }

    #[test]
    fn backups_go_with_their_profile() {
        let (_t, s) = store();
        let a = s.create(new("A")).unwrap();
        world(&s, &a.id, "W", b"0");
        let b = create(&s, &a.id, "W").unwrap();
        let c = create(&s, &a.id, "W").unwrap();
        assert_ne!(b.id, c.id);
        delete(&s, &a.id, &b.id).unwrap();
        assert_eq!(ids(&s, &a.id, "W"), [c.id]);
        let dir = backup_dir(&s, &a.id).unwrap();
        s.delete(&a.id).unwrap();
        assert!(!dir.exists());
    }
}
