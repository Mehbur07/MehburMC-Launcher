//! Process-wide state built before the window opens.

use std::collections::HashMap;
#[cfg(desktop)]
use std::path::Path;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use launcher_core::events::CoreEvent;
use launcher_core::session::Launcher;
use launcher_core::{CoreError, ErrorPayload, Paths, Settings, logging};
use tokio::sync::mpsc;
use tracing_appender::non_blocking::WorkerGuard;

use crate::bridge;
use crate::commands::dialogs::PickPurpose;

pub struct AppState {
    /// `None` only if the platform data directory could not be determined.
    pub paths: Option<Paths>,
    pub settings: Mutex<Settings>,
    /// Fatal startup problem (e.g. data folder not writable) shown by the UI
    /// instead of the normal shell.
    pub startup_error: Option<ErrorPayload>,
    /// Previous launcher version when this is the first start after an
    /// update (`""` if it predates version tracking).
    pub updated_from: Option<String>,
    pub launcher: Option<Arc<Launcher>>,
    /// Taken once by `setup` to start the event forwarder.
    pub events_rx: Mutex<Option<mpsc::UnboundedReceiver<CoreEvent>>>,
    /// Result of the last successful update check, installed on request.
    #[cfg(desktop)]
    pub pending_update: Mutex<Option<tauri_plugin_updater::Update>>,
    /// Paths chosen in native dialogs, waiting for the command that uses
    /// them (see `commands::dialogs`).
    pub picks: Mutex<HashMap<PickPurpose, PathBuf>>,
    /// Library upload whose scan report the user is looking at:
    /// `(path, sha1, kind)`, consumed by `library_submit`.
    pub library_upload: Mutex<Option<(PathBuf, String, launcher_core::content::scan::LibraryKind)>>,
    _log_guard: Option<WorkerGuard>,
}

impl AppState {
    #[cfg(desktop)]
    pub fn init(exe_dir: Option<&Path>) -> Self {
        Self::init_with(Paths::resolve(exe_dir))
    }

    /// Android/iOS: veriler uygulamanın kendi klasöründe durur (`app_data_dir`),
    /// çünkü telefonda ortak bir AppData klasörü yoktur.
    #[cfg(mobile)]
    pub fn init_mobile(app_data: Option<PathBuf>) -> Self {
        Self::init_with(match app_data {
            Some(dir) => Paths::resolve_under(&dir),
            None => Err(CoreError::NoDataDir),
        })
    }

    fn init_with(paths: launcher_core::Result<Paths>) -> Self {
        let paths = match paths {
            Ok(p) => p,
            Err(e) => return Self::failed(None, e),
        };
        if let Err(e) = paths.ensure_layout() {
            return Self::failed(Some(paths), e);
        }

        let updated_from =
            launcher_core::settings::note_launcher_version(&paths, launcher_core::LAUNCHER_VERSION);
        let (settings, settings_err) = match Settings::load(&paths) {
            Ok(s) => (s, None),
            Err(e) => (Settings::default(), Some(e)),
        };
        let log_guard = logging::init(&paths.logs(), settings.debug_logging)
            .inspect_err(|e| eprintln!("logging disabled: {e}"))
            .ok();

        tracing::info!(
            version = launcher_core::LAUNCHER_VERSION,
            mode = ?paths.mode(),
            data = %paths.mc().display(),
            "{} starting",
            launcher_core::LAUNCHER_NAME
        );
        if let Some(e) = settings_err {
            tracing::warn!(error = %e.detail(), "could not read settings, using defaults");
        }

        let (sink, rx) = bridge::channel();
        let launcher = match Launcher::new(
            paths.clone(),
            Arc::new(sink),
            settings.download_concurrency as usize,
        ) {
            Ok(l) => l,
            Err(e) => return Self::failed(Some(paths), e),
        };
        launcher
            .activity
            .set_sharing(settings.share_activity, settings.share_server);

        Self {
            paths: Some(paths),
            settings: Mutex::new(settings),
            startup_error: None,
            updated_from,
            launcher: Some(launcher),
            events_rx: Mutex::new(Some(rx)),
            #[cfg(desktop)]
            pending_update: Mutex::new(None),
            picks: Mutex::new(HashMap::new()),
            library_upload: Mutex::new(None),
            _log_guard: log_guard,
        }
    }

    fn failed(paths: Option<Paths>, err: CoreError) -> Self {
        eprintln!("startup failed: {}", err.detail());
        Self {
            paths,
            settings: Mutex::new(Settings::default()),
            startup_error: Some(err.to_payload()),
            updated_from: None,
            launcher: None,
            events_rx: Mutex::new(None),
            #[cfg(desktop)]
            pending_update: Mutex::new(None),
            picks: Mutex::new(HashMap::new()),
            library_upload: Mutex::new(None),
            _log_guard: None,
        }
    }

    /// Paths, or the startup error if the data folder is unusable.
    pub fn usable_paths(&self) -> Result<&Paths, ErrorPayload> {
        match (&self.startup_error, &self.paths) {
            (None, Some(p)) => Ok(p),
            (Some(e), _) => Err(e.clone()),
            (None, None) => Err(CoreError::NoDataDir.to_payload()),
        }
    }

    pub fn launcher(&self) -> Result<&Arc<Launcher>, ErrorPayload> {
        self.usable_paths()?;
        self.launcher
            .as_ref()
            .ok_or_else(|| CoreError::NoDataDir.to_payload())
    }

    pub fn settings(&self) -> Settings {
        self.settings.lock().expect("settings lock").clone()
    }
}
