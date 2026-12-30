//! `launcher/settings.json` — versioned, forward-compatible launcher settings.
//!
//! Unknown fields are ignored and missing fields fall back to defaults, so old
//! and new launcher versions can share a file. A corrupt file is backed up and
//! replaced by defaults instead of blocking startup.

use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::error::{CoreError, Result};
use crate::fsutil::write_json_atomic;
use crate::paths::Paths;

pub const SCHEMA_VERSION: u32 = 2;

/// Eşzamanlı indirme sayısının varsayılanı. 8 → 32 (K111): bir sürümün ilk
/// açılışında inen ~4.000 küçük dosya ölçümde ortalama %28 daha hızlı indi.
pub const DEFAULT_DOWNLOAD_CONCURRENCY: u32 = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Language {
    /// Follow the OS language (Turkish if the system is Turkish, else English).
    #[default]
    System,
    Tr,
    En,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Accent {
    #[default]
    Cyan,
    Magenta,
    Green,
    Purple,
}

/// What the launcher window does once the game has started.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum LaunchBehavior {
    #[default]
    Minimize,
    Close,
    KeepOpen,
    /// Close the window once the game is in the main menu and open it again
    /// when the game exits; the launcher keeps running without a window (K93).
    CloseReopen,
}

/// Telefonda grafik çevirmeni (A3, K105): masaüstü OpenGL'i telefonun GLES'ine
/// çeviren katman. `Auto` sürüme göre seçer (yeni sürümler MobileGlues).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum PhoneRenderer {
    #[default]
    Auto,
    MobileGlues,
    Gl4es,
}

/// Yalnız telefonda kullanılan oyun ayarları (A3, K105). Yüzdeler; sınırlar
/// aşağıdaki `PHONE_*_RANGE` sabitlerinde.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct PhoneSettings {
    pub renderer: PhoneRenderer,
    /// Oyunun çizim çözünürlüğü (100 = cihaza göre seçilen en iyi boyut).
    pub resolution_percent: u32,
    /// Ekranda sürükleyerek etrafa bakma hızı.
    pub sensitivity_percent: u32,
    /// Dokunmatik düğmelerin boyutu.
    pub controls_size_percent: u32,
    /// Dokunmatik düğmelerin görünürlüğü (100 = tamamen opak).
    pub controls_opacity_percent: u32,
}

pub const PHONE_RESOLUTION_RANGE: std::ops::RangeInclusive<u32> = 25..=100;
pub const PHONE_SENSITIVITY_RANGE: std::ops::RangeInclusive<u32> = 25..=300;
pub const PHONE_CONTROLS_SIZE_RANGE: std::ops::RangeInclusive<u32> = 50..=200;
pub const PHONE_CONTROLS_OPACITY_RANGE: std::ops::RangeInclusive<u32> = 10..=100;

impl Default for PhoneSettings {
    fn default() -> Self {
        Self {
            renderer: PhoneRenderer::Auto,
            resolution_percent: 100,
            sensitivity_percent: 100,
            controls_size_percent: 100,
            controls_opacity_percent: 60,
        }
    }
}

impl PhoneSettings {
    fn ranges(&mut self) -> [(&mut u32, std::ops::RangeInclusive<u32>, &'static str); 4] {
        [
            (
                &mut self.resolution_percent,
                PHONE_RESOLUTION_RANGE,
                "phone.resolutionPercent",
            ),
            (
                &mut self.sensitivity_percent,
                PHONE_SENSITIVITY_RANGE,
                "phone.sensitivityPercent",
            ),
            (
                &mut self.controls_size_percent,
                PHONE_CONTROLS_SIZE_RANGE,
                "phone.controlsSizePercent",
            ),
            (
                &mut self.controls_opacity_percent,
                PHONE_CONTROLS_OPACITY_RANGE,
                "phone.controlsOpacityPercent",
            ),
        ]
    }

    fn validate(&self) -> Result<()> {
        let mut copy = *self;
        for (v, range, name) in copy.ranges() {
            if !range.contains(&*v) {
                return Err(CoreError::InvalidSetting(name.into()));
            }
        }
        Ok(())
    }

    fn clamp(&mut self) {
        for (v, range, _) in self.ranges() {
            *v = (*v).clamp(*range.start(), *range.end());
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct Settings {
    pub schema_version: u32,
    pub language: Language,
    pub accent: Accent,
    /// A color of the user's own (`#rrggbb`) used instead of `accent` (K94).
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accent_color: Option<String>,
    /// Animated grid/particle background.
    pub background_effects: bool,
    /// Verbose (debug-level) launcher logging.
    pub debug_logging: bool,
    pub download_concurrency: u32,
    pub default_memory_mb: u32,
    pub launch_behavior: LaunchBehavior,
    /// Look for a new launcher version at startup.
    pub check_updates: bool,
    /// The user's own CurseForge API key (needed for CurseForge modpacks).
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub curseforge_api_key: Option<String>,
    /// Microphone for voice calls (a WebRTC device id); `None` = system default.
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub voice_input_device: Option<String>,
    /// Send call audio through the TURN relay so others never see our IP (K86).
    pub voice_hide_ip: bool,
    /// Back up changed worlds before the game starts (K114).
    pub auto_backup: bool,
    /// Automatic backups kept per world.
    pub backup_keep: u32,
    /// Friends see the version and loader being played (K116).
    pub share_activity: bool,
    /// Friends also see the server; needs `share_activity`.
    pub share_server: bool,
    /// Telefon oyun ayarları (A3, K105); masaüstünde kullanılmaz.
    pub phone: PhoneSettings,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            language: Language::System,
            accent: Accent::Cyan,
            accent_color: None,
            background_effects: true,
            debug_logging: false,
            download_concurrency: DEFAULT_DOWNLOAD_CONCURRENCY,
            default_memory_mb: 4096,
            launch_behavior: LaunchBehavior::Minimize,
            check_updates: true,
            curseforge_api_key: None,
            voice_input_device: None,
            voice_hide_ip: true,
            auto_backup: true,
            backup_keep: 3,
            share_activity: true,
            share_server: false,
            phone: PhoneSettings::default(),
        }
    }
}

pub const DOWNLOAD_CONCURRENCY_RANGE: std::ops::RangeInclusive<u32> = 1..=32;
pub const BACKUP_KEEP_RANGE: std::ops::RangeInclusive<u32> = 1..=10;
pub const MEMORY_MB_RANGE: std::ops::RangeInclusive<u32> = 512..=65536;

impl Settings {
    /// Loads settings; a missing file yields defaults, a corrupt one is
    /// renamed to `settings.json.corrupt-<unix>` and defaults are used.
    pub fn load(paths: &Paths) -> Result<Self> {
        let path = paths.settings_file();
        let raw = match fs::read(&path) {
            Ok(raw) => raw,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(CoreError::io(&path, e)),
        };
        match serde_json::from_slice::<Self>(&raw) {
            Ok(mut s) => {
                s.migrate();
                s.clamp();
                Ok(s)
            }
            Err(err) => {
                let stamp = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map(|d| d.as_secs())
                    .unwrap_or_default();
                let backup = path.with_file_name(format!("settings.json.corrupt-{stamp}"));
                tracing::warn!(%err, backup = %backup.display(), "settings file is corrupt, using defaults");
                fs::rename(&path, &backup).map_err(|e| CoreError::io(&path, e))?;
                Ok(Self::default())
            }
        }
    }

    pub fn save(&self, paths: &Paths) -> Result<()> {
        self.validate()?;
        write_json_atomic(&paths.settings_file(), self)
    }

    /// Rejects values the UI should never send.
    pub fn validate(&self) -> Result<()> {
        if !DOWNLOAD_CONCURRENCY_RANGE.contains(&self.download_concurrency) {
            return Err(CoreError::InvalidSetting("downloadConcurrency".into()));
        }
        if !MEMORY_MB_RANGE.contains(&self.default_memory_mb) {
            return Err(CoreError::InvalidSetting("defaultMemoryMb".into()));
        }
        if !BACKUP_KEEP_RANGE.contains(&self.backup_keep) {
            return Err(CoreError::InvalidSetting("backupKeep".into()));
        }
        if self
            .accent_color
            .as_deref()
            .is_some_and(|c| !is_hex_color(c))
        {
            return Err(CoreError::InvalidSetting("accentColor".into()));
        }
        if self
            .voice_input_device
            .as_deref()
            .is_some_and(|d| d.len() > 256 || d.chars().any(char::is_control))
        {
            return Err(CoreError::InvalidSetting("voiceInputDevice".into()));
        }
        self.phone.validate()
    }

    fn migrate(&mut self) {
        // Future schema migrations go here, keyed on `schema_version`.
        // 1 → 2: eski varsayılan (8) kaydedilmişse yenisine geç; elle seçilmiş
        // başka bir değere dokunma.
        if self.schema_version < 2 && self.download_concurrency == 8 {
            self.download_concurrency = DEFAULT_DOWNLOAD_CONCURRENCY;
        }
        self.schema_version = SCHEMA_VERSION;
    }

    fn clamp(&mut self) {
        self.download_concurrency = self.download_concurrency.clamp(
            *DOWNLOAD_CONCURRENCY_RANGE.start(),
            *DOWNLOAD_CONCURRENCY_RANGE.end(),
        );
        self.default_memory_mb = self
            .default_memory_mb
            .clamp(*MEMORY_MB_RANGE.start(), *MEMORY_MB_RANGE.end());
        self.backup_keep = self
            .backup_keep
            .clamp(*BACKUP_KEEP_RANGE.start(), *BACKUP_KEEP_RANGE.end());
        // A bad hand-edited color must not block saving other settings.
        self.accent_color = self.accent_color.take().filter(|c| is_hex_color(c));
        self.phone.clamp();
    }
}

fn is_hex_color(s: &str) -> bool {
    s.len() == 7 && s.starts_with('#') && s[1..].bytes().all(|b| b.is_ascii_hexdigit())
}

/// Records the running launcher version in `launcher/last-version` and
/// returns the previous one if it differs: `Some("")` for an install that
/// predates the marker (settings exist, no marker), `None` on a fresh
/// install or a normal start. Used to show "What's new" once per update.
pub fn note_launcher_version(paths: &Paths, current: &str) -> Option<String> {
    let marker = paths.launcher_dir().join("last-version");
    let previous = match fs::read_to_string(&marker) {
        Ok(v) => Some(v.trim().to_owned()),
        Err(_) if paths.settings_file().is_file() => Some(String::new()),
        Err(_) => None,
    };
    if previous.as_deref() != Some(current)
        && let Err(e) = crate::fsutil::write_atomic(&marker, current.as_bytes())
    {
        tracing::warn!(error = %e.detail(), "could not record the launcher version");
    }
    previous.filter(|p| p != current)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_version_changes_once() {
        let tmp = tempfile::tempdir().unwrap();
        let paths = Paths::at(tmp.path().join("MehburMC"));
        paths.ensure_layout().unwrap();
        // Fresh install: nothing to announce.
        assert_eq!(note_launcher_version(&paths, "0.2.0"), None);
        assert_eq!(note_launcher_version(&paths, "0.2.0"), None);
        // Update: announced exactly once.
        assert_eq!(
            note_launcher_version(&paths, "0.3.0").as_deref(),
            Some("0.2.0")
        );
        assert_eq!(note_launcher_version(&paths, "0.3.0"), None);
        // Install from before the marker existed.
        std::fs::remove_file(paths.launcher_dir().join("last-version")).unwrap();
        Settings::default().save(&paths).unwrap();
        assert_eq!(note_launcher_version(&paths, "0.3.0").as_deref(), Some(""));
    }

    fn temp_paths() -> (tempfile::TempDir, Paths) {
        let tmp = tempfile::tempdir().unwrap();
        let paths = Paths::at(tmp.path().join("MehburMC"));
        paths.ensure_layout().unwrap();
        (tmp, paths)
    }

    #[test]
    fn missing_file_gives_defaults() {
        let (_t, paths) = temp_paths();
        assert_eq!(Settings::load(&paths).unwrap(), Settings::default());
    }

    #[test]
    fn roundtrip() {
        let (_t, paths) = temp_paths();
        let s = Settings {
            accent: Accent::Purple,
            language: Language::Tr,
            ..Settings::default()
        };
        s.save(&paths).unwrap();
        assert_eq!(Settings::load(&paths).unwrap(), s);
    }

    #[test]
    fn old_default_concurrency_moves_to_the_new_one() {
        let (_t, paths) = temp_paths();
        // Eski sürümün kaydettiği varsayılan (8) yükseltilir...
        fs::write(
            paths.settings_file(),
            br#"{"schemaVersion":1,"downloadConcurrency":8}"#,
        )
        .unwrap();
        let s = Settings::load(&paths).unwrap();
        assert_eq!(s.download_concurrency, DEFAULT_DOWNLOAD_CONCURRENCY);
        assert_eq!(s.schema_version, SCHEMA_VERSION);
        // ...elle seçilmiş değer ve yeni şemadaki 8 olduğu gibi kalır.
        for raw in [
            r#"{"schemaVersion":1,"downloadConcurrency":4}"#,
            r#"{"schemaVersion":2,"downloadConcurrency":8}"#,
        ] {
            fs::write(paths.settings_file(), raw).unwrap();
            let s = Settings::load(&paths).unwrap();
            assert!(matches!(s.download_concurrency, 4 | 8), "{raw}");
        }
    }

    #[test]
    fn partial_and_unknown_fields_are_tolerated() {
        let (_t, paths) = temp_paths();
        fs::write(
            paths.settings_file(),
            br#"{"accent":"green","someFutureField":42}"#,
        )
        .unwrap();
        let s = Settings::load(&paths).unwrap();
        assert_eq!(s.accent, Accent::Green);
        assert_eq!(s.download_concurrency, 32);
        // Settings from before K86 hide the IP in calls by default.
        assert!(s.voice_hide_ip);
        assert_eq!(s.voice_input_device, None);
        // Settings from before K116 never share the server by themselves.
        assert!(s.share_activity && !s.share_server);
    }

    #[test]
    fn keeps_a_custom_color_and_drops_a_bad_one() {
        let (_t, paths) = temp_paths();
        let s = Settings {
            accent_color: Some("#ff8800".into()),
            ..Settings::default()
        };
        s.save(&paths).unwrap();
        assert_eq!(Settings::load(&paths).unwrap(), s);

        for bad in ["red", "#ff880", "#ff88000", "#ff88zz", "#ff88é"] {
            let s = Settings {
                accent_color: Some(bad.into()),
                ..Settings::default()
            };
            assert!(s.validate().is_err(), "{bad}");
        }
        fs::write(paths.settings_file(), br#"{"accentColor":"url(x)"}"#).unwrap();
        assert_eq!(Settings::load(&paths).unwrap().accent_color, None);
    }

    #[test]
    fn phone_settings_default_clamp_and_validate() {
        let (_t, paths) = temp_paths();
        // Eski dosya (telefon alanı yok) varsayılanlarla açılır.
        fs::write(paths.settings_file(), br#"{"accent":"green"}"#).unwrap();
        assert_eq!(
            Settings::load(&paths).unwrap().phone,
            PhoneSettings::default()
        );
        // Elle bozulmuş değerler sınırlara çekilir, eksik alanlar varsayılan kalır.
        fs::write(
            paths.settings_file(),
            br#"{"phone":{"renderer":"gl4es","resolutionPercent":5,"sensitivityPercent":999}}"#,
        )
        .unwrap();
        let p = Settings::load(&paths).unwrap().phone;
        assert_eq!(p.renderer, PhoneRenderer::Gl4es);
        assert_eq!(p.resolution_percent, 25);
        assert_eq!(p.sensitivity_percent, 300);
        assert_eq!(p.controls_opacity_percent, 60);
        // Arayüzden sınır dışı değer gelirse kaydedilmez.
        let bad = Settings {
            phone: PhoneSettings {
                controls_size_percent: 10,
                ..PhoneSettings::default()
            },
            ..Settings::default()
        };
        assert!(bad.validate().is_err());
        assert!(Settings::default().validate().is_ok());
    }

    #[test]
    fn rejects_odd_microphone_ids() {
        let ok = Settings {
            voice_input_device: Some("a1b2c3".into()),
            ..Settings::default()
        };
        assert!(ok.validate().is_ok());
        for bad in ["x".repeat(257), "a\nb".to_owned()] {
            let s = Settings {
                voice_input_device: Some(bad),
                ..Settings::default()
            };
            assert_eq!(s.validate().unwrap_err().code(), "settings.invalid");
        }
    }

    #[test]
    fn corrupt_file_is_backed_up() {
        let (_t, paths) = temp_paths();
        fs::write(paths.settings_file(), b"{not json").unwrap();
        assert_eq!(Settings::load(&paths).unwrap(), Settings::default());
        assert!(!paths.settings_file().exists());
        let backups = fs::read_dir(paths.launcher_dir())
            .unwrap()
            .filter(|e| {
                e.as_ref()
                    .unwrap()
                    .file_name()
                    .to_string_lossy()
                    .starts_with("settings.json.corrupt-")
            })
            .count();
        assert_eq!(backups, 1);
    }

    #[test]
    fn out_of_range_values_are_rejected_on_save_and_clamped_on_load() {
        let (_t, paths) = temp_paths();
        let bad = Settings {
            download_concurrency: 0,
            ..Settings::default()
        };
        assert_eq!(bad.save(&paths).unwrap_err().code(), "settings.invalid");

        fs::write(paths.settings_file(), br#"{"defaultMemoryMb":1}"#).unwrap();
        assert_eq!(Settings::load(&paths).unwrap().default_memory_mb, 512);
    }
}
