//! High-level launcher service used by the UI: instances, accounts, tasks
//! and the "play" flow (prepare → run → record play time).

use std::sync::Arc;

use tokio_util::sync::CancellationToken;

use crate::auth::avatar::{self, AvatarStore};
use crate::auth::store::AccountStore;
use crate::content::install::{self, InstallRequest, InstallResult, PerformanceModsResult};
use crate::content::installed::{self, InstalledItem};
use crate::content::missing::{self, MissingModResult};
use crate::content::modpack::{self, ImportResult, PackKind};
use crate::content::transfer::{self, TransferResult};
use crate::content::{modrinth, shaders};
use crate::crash;
use crate::ctx::Ctx;
use crate::error::{CoreError, Result};
use crate::events::{CoreEvent, EventSink};
use crate::events::{Progress, Stage};
use crate::friends::FriendsClient;
use crate::friends::activity::ActivityTracker;
use crate::friends::share::{FriendInstallResult, SharedList};
use crate::instance::backups;
use crate::instance::files::Folder;
use crate::instance::{Instance, InstancePatch, InstanceStore, LoaderSpec, Running, split_args};
use crate::launch::process::GameExit;
use crate::launch::{self, LaunchOptions, LaunchTarget, process};
use crate::loader;
use crate::net::download::Verify;
use crate::paths::Paths;
use crate::servers::{ServerAddress, ServerStore};
use crate::settings::{LaunchBehavior, Settings};
use crate::skin::{self, SkinStore};
use crate::tasks::{TaskKind, TaskRegistry, TaskStatus, TrackingSink};

/// Callbacks for UI side effects (window minimise/restore).
pub trait LaunchHooks: Send + Sync {
    fn game_started(&self, _instance: &Instance) {}
    /// The client reached the main menu.
    fn game_ready(&self, _instance: &Instance) {}
    fn game_exited(&self, _instance: &Instance, _exit: &GameExit) {}
    /// Phone (K104): hands the plan to the Android game engine, which runs
    /// the game in its own process, then the launcher polls
    /// [`LaunchHooks::engine_status`] until it ends (A3).
    fn start_engine(
        &self,
        _instance: &Instance,
        _plan: &crate::launch::android::AndroidLaunch,
    ) -> Result<()> {
        Err(CoreError::EngineStart(
            "no game engine on this platform".into(),
        ))
    }
    /// Phone (A3): is the engine process still running? `None` = cannot tell
    /// (no engine), then the launcher stops tracking the game. Blocking call.
    fn engine_status(&self, _since: std::time::SystemTime) -> Option<process::EngineStatus> {
        None
    }
    /// Phone (A3): ends the engine process (Stop button). Blocking call.
    fn stop_engine(&self) {}
}

pub struct NoHooks;
impl LaunchHooks for NoHooks {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartMode {
    Play,
    Repair,
}

/// Folders the running game reads (mods, resource and shader packs).
fn is_content(folder: Folder) -> bool {
    matches!(
        folder,
        Folder::Mods | Folder::ResourcePacks | Folder::ShaderPacks
    )
}

/// Faces of the launcher accounts for the UI (`account id → data: URI`).
#[derive(Debug, Clone, Default, serde::Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AccountFaces {
    /// Chosen profile photos.
    pub photos: std::collections::HashMap<String, String>,
    /// Game default skin of accounts that have no skin assigned.
    pub default_skins: std::collections::HashMap<String, String>,
    /// Accounts whose name another user holds (rename them).
    pub name_conflicts: Vec<String>,
}

pub struct Launcher {
    pub ctx: Ctx,
    pub instances: InstanceStore,
    pub accounts: AccountStore,
    pub skins: SkinStore,
    pub avatars: AvatarStore,
    pub friends: FriendsClient,
    pub servers: ServerStore,
    pub tasks: Arc<TaskRegistry>,
    pub running: Running,
    /// Running games and what friends may see of them (K116).
    pub activity: Arc<ActivityTracker>,
    /// One world backup or restore at a time.
    backup_io: std::sync::Mutex<()>,
    /// Accounts whose name another MehburMC user reserved first (K67).
    name_conflicts: std::sync::Mutex<std::collections::HashSet<String>>,
}

impl Launcher {
    pub fn new(paths: Paths, ui_sink: Arc<dyn EventSink>, concurrency: usize) -> Result<Arc<Self>> {
        let tasks = Arc::new(TaskRegistry::new(ui_sink.clone()));
        let sink = Arc::new(TrackingSink {
            tasks: tasks.clone(),
            inner: ui_sink,
        });
        let ctx = Ctx::new(paths.clone(), sink, concurrency)?;
        Ok(Arc::new(Self {
            friends: FriendsClient::new(ctx.clone()),
            ctx,
            instances: InstanceStore::new(paths.clone()),
            accounts: AccountStore::new(paths.clone()),
            avatars: AvatarStore::new(paths.clone()),
            servers: ServerStore::new(paths.clone()),
            skins: SkinStore::new(paths),
            tasks,
            running: Running::default(),
            activity: Default::default(),
            backup_io: Default::default(),
            name_conflicts: Default::default(),
        }))
    }

    /// Validates and starts a task in the background; returns its id.
    /// Errors that the user must fix (no account, busy) are returned directly.
    pub fn start(
        self: &Arc<Self>,
        instance_id: &str,
        settings: Settings,
        mode: StartMode,
        hooks: Arc<dyn LaunchHooks>,
    ) -> Result<String> {
        self.start_with(instance_id, settings, mode, hooks, None)
    }

    /// [`Self::start`] that also joins `server` once the game is up.
    pub fn start_with(
        self: &Arc<Self>,
        instance_id: &str,
        settings: Settings,
        mode: StartMode,
        hooks: Arc<dyn LaunchHooks>,
        join_server: Option<ServerAddress>,
    ) -> Result<String> {
        let inst = self.instances.get(instance_id)?;
        // Local-only accounts (K82) play demo mode and join no servers.
        let demo = mode == StartMode::Play && self.friends.is_local();
        if demo && join_server.is_some() {
            return Err(CoreError::Friends("auth.localOnly"));
        }
        let account_id = self.accounts.view().selected;
        let account = match mode {
            StartMode::Play => self.accounts.launch_account()?,
            // Repair never starts the game; any identity will do.
            StartMode::Repair => crate::auth::LaunchAccount::offline("Player")?,
        };
        let claim = match mode {
            StartMode::Play => self
                .running
                .try_claim_play(&inst, &account.uuid, &account.name)?,
            StartMode::Repair => self.running.try_claim(&inst)?,
        };
        let kind = match mode {
            StartMode::Play => TaskKind::Launch,
            StartMode::Repair => TaskKind::Repair,
        };
        let (task_id, cancel) = self.tasks.create(kind, &inst.name, Some(&inst.id));
        if mode == StartMode::Play {
            self.tasks.set_account(&task_id, &account.name);
        }

        let mut opts = LaunchOptions {
            // Filled in once the loader is installed.
            version_id: String::new(),
            game_dir: self.instances.dir(&inst.id)?,
            account,
            max_memory_mb: inst.memory_mb.unwrap_or(settings.default_memory_mb),
            min_memory_mb: None,
            java_path: inst.java_path.clone().map(Into::into),
            auto_download_java: true,
            extra_jvm_args: split_args(&inst.jvm_args),
            extra_game_args: if inst.fullscreen {
                vec!["--fullscreen".into()]
            } else {
                vec![]
            },
            resolution: inst.resolution.map(|r| (r.width, r.height)),
            verify: match mode {
                StartMode::Play => Verify::Quick,
                StartMode::Repair => Verify::Full,
            },
            join_server,
            demo,
            target: LaunchTarget::current(),
        };

        // Another account already plays this instance: its worlds are in use.
        let backup = (mode == StartMode::Play
            && settings.auto_backup
            && self.running.holders(&inst.id) == 1)
            .then_some(settings.backup_keep);

        let this = self.clone();
        let tid = task_id.clone();
        tokio::spawn(async move {
            let _claim = claim;
            let result: Result<()> = async {
                if let Some(keep) = backup {
                    this.backup_worlds(&inst.id, keep, &tid, &cancel).await?;
                }
                let installed = loader::ensure_installed(
                    &this.ctx,
                    &inst.mc_version,
                    &inst.loader,
                    mode == StartMode::Repair,
                    &tid,
                    &cancel,
                )
                .await?;
                // Pin the automatically chosen loader version so the
                // instance does not silently change on the next update.
                if inst.loader.version.is_none() && installed.loader_version.is_some() {
                    let patch = InstancePatch {
                        loader: Some(LoaderSpec {
                            kind: inst.loader.kind,
                            version: installed.loader_version.clone(),
                        }),
                        ..Default::default()
                    };
                    if let Err(e) = this.instances.update(&inst.id, patch) {
                        tracing::warn!(error = %e.detail(), "could not pin loader version");
                    }
                }
                opts.version_id = installed.version_id;
                let prepared = launch::prepare(&this.ctx, &opts, &tid, &cancel).await?;
                if mode == StartMode::Repair {
                    return Ok(());
                }
                if let Some(id) = &account_id {
                    this.sync_skin(&opts.game_dir, id, &opts.account.name);
                }
                if let Some(plan) = &prepared.android {
                    let plan = plan.clone().with_phone_settings(&settings.phone);
                    // Önceki oyundan kalmış bir çıkış kodu bu oyuna karışmasın.
                    let _ = launch::android::take_exit_code(&opts.game_dir);
                    tracing::info!(command = %prepared.masked_command, renderer = %plan.renderer, "starting the Android game engine");
                    hooks.start_engine(&inst, &plan)?;
                    this.tasks.set_status(&tid, TaskStatus::Playing);
                    // Oyun ayrı süreçte: kapanana kadar durumu sorulur (A3).
                    let status = {
                        let h = hooks.clone();
                        move |since| {
                            let h = h.clone();
                            async move {
                                tokio::task::spawn_blocking(move || h.engine_status(since))
                                    .await
                                    .ok()
                                    .flatten()
                            }
                        }
                    };
                    let stop = {
                        let h = hooks.clone();
                        move || async move {
                            let _ = tokio::task::spawn_blocking(move || h.stop_engine()).await;
                        }
                    };
                    let exit = process::watch_engine(
                        status,
                        stop,
                        &opts.game_dir,
                        this.ctx.events.clone(),
                        &tid,
                        &cancel,
                        process::ENGINE_POLL,
                    )
                    .await;
                    if let Some(e) = &exit {
                        this.after_exit(&inst, &opts.game_dir, &tid, e);
                        hooks.game_exited(&inst, e);
                    }
                    return Ok(());
                }
                this.tasks.set_status(&tid, TaskStatus::Playing);
                hooks.game_started(&inst);
                let playing = this.activity.begin(&inst.mc_version, inst.loader.kind);
                // "Close on launch": the launcher quits while the game runs,
                // so the game must not write into launcher-owned pipes.
                let output_file = (settings.launch_behavior == LaunchBehavior::Close)
                    .then(|| opts.game_dir.join("logs").join("launcher-output.log"));
                let ready_hooks = || {
                    let (h, i) = (hooks.clone(), inst.clone());
                    process::RunHooks {
                        on_ready: Some(Box::new(move || h.game_ready(&i))),
                        output_file: output_file.clone(),
                        on_line: Some(playing.reader()),
                    }
                };
                let mut exit = process::run_with(
                    &prepared,
                    this.ctx.events.clone(),
                    &tid,
                    &cancel,
                    ready_hooks(),
                )
                .await;
                if let Ok(e) = &exit
                    && loader::early_window::looks_like_early_window_crash(inst.loader.kind, e)
                    && loader::early_window::disable(&opts.game_dir).unwrap_or(false)
                {
                    tracing::warn!(
                        code = ?e.code,
                        "native crash in the early loading window; retrying with earlyWindowControl=false"
                    );
                    // Argfiles were removed with the first run: prepare again (fast).
                    let again = launch::prepare(&this.ctx, &opts, &tid, &cancel).await?;
                    this.tasks.set_status(&tid, TaskStatus::Playing);
                    exit = process::run_with(
                        &again,
                        this.ctx.events.clone(),
                        &tid,
                        &cancel,
                        ready_hooks(),
                    )
                    .await;
                }
                drop(playing);
                if let Ok(e) = &exit {
                    this.after_exit(&inst, &opts.game_dir, &tid, e);
                    hooks.game_exited(&inst, e);
                }
                // A user-requested stop of a running game is a normal end.
                exit.map(|_| ())
            }
            .await;
            if let Err(e) = &result {
                tracing::warn!(task = %tid, error = %e.detail(), "task ended with error");
            }
            this.tasks.finish(&tid, &result);
        });
        Ok(task_id)
    }

    /// Oyun bittikten sonra: oynama süresini kaydeder, hatayla bittiyse
    /// çökme analizini gönderir (masaüstü ve telefon ortak).
    fn after_exit(&self, inst: &Instance, game_dir: &std::path::Path, tid: &str, e: &GameExit) {
        let secs = e.duration.as_secs();
        if let Err(err) = self.instances.record_session(&inst.id, secs) {
            tracing::warn!(error = %err.detail(), "could not record play time");
        }
        if !e.killed && e.code != Some(0) {
            let info = crash::analyze(
                &inst.id,
                &inst.name,
                crash::Inputs {
                    game_dir,
                    exit_code: e.code,
                    crash_report: e.crash_report.as_deref(),
                    output: &e.output_tail,
                    started: e.started_at,
                },
            );
            tracing::info!(diagnoses = ?info.diagnoses, "crash analysed");
            self.ctx.events.emit(CoreEvent::GameCrashed {
                task: tid.to_owned(),
                info,
            });
        }
    }

    /// Backs up the changed worlds before the game starts (K114). Problems
    /// are only logged; cancelling the task cancels this too.
    async fn backup_worlds(
        self: &Arc<Self>,
        instance_id: &str,
        keep: u32,
        task: &str,
        cancel: &CancellationToken,
    ) -> Result<()> {
        let progress = Progress::new(self.ctx.events.clone(), task, Stage::Backup);
        let (this, id, token) = (self.clone(), instance_id.to_owned(), cancel.clone());
        let done = tokio::task::spawn_blocking(move || {
            backups::auto(&this.instances, &id, keep, &progress, &token)
        })
        .await;
        match done {
            Ok(Err(CoreError::Cancelled)) => Err(CoreError::Cancelled),
            Ok(Err(e)) => {
                tracing::warn!(error = %e.detail(), "automatic world backup failed");
                Ok(())
            }
            Ok(Ok(_)) => Ok(()),
            Err(e) => {
                tracing::warn!(error = %e, "automatic world backup stopped");
                Ok(())
            }
        }
    }

    /// Worlds of an instance with their backups.
    pub fn worlds(&self, id: &str) -> Result<Vec<backups::WorldEntry>> {
        // Tidying up an interrupted restore must not race with a running one.
        let _io = self.backup_io.lock().expect("backup lock");
        backups::list(&self.instances, id)
    }

    /// Backs up one world now. The instance is reserved meanwhile: a game
    /// writing to the world would leave a broken backup.
    pub fn backup_world(&self, id: &str, world: &str) -> Result<backups::WorldBackup> {
        let inst = self.instances.get(id)?;
        let _claim = self.running.try_claim(&inst)?;
        let _io = self.backup_io.lock().expect("backup lock");
        backups::create(&self.instances, &inst.id, world)
    }

    /// Puts a backup back in place (the current world is backed up first).
    pub fn restore_world(&self, id: &str, backup: &str, keep: u32) -> Result<()> {
        let inst = self.instances.get(id)?;
        let _claim = self.running.try_claim(&inst)?;
        let _io = self.backup_io.lock().expect("backup lock");
        backups::restore(&self.instances, &inst.id, backup, keep)
    }

    /// Deletes a world, by default after backing it up.
    pub fn delete_world(&self, id: &str, world: &str, backup_first: bool) -> Result<()> {
        let inst = self.instances.get(id)?;
        let _claim = self.running.try_claim(&inst)?;
        let _io = self.backup_io.lock().expect("backup lock");
        backups::delete_world(&self.instances, &inst.id, world, backup_first)
    }

    pub fn delete_backup(&self, id: &str, backup: &str) -> Result<()> {
        // A restore may be reading this very file.
        let _io = self.backup_io.lock().expect("backup lock");
        backups::delete(&self.instances, id, backup)
    }

    /// Hands the account's offline skin to CustomSkinLoader, if installed.
    /// Never blocks the launch: failures are only logged.
    fn sync_skin(&self, game_dir: &std::path::Path, account_id: &str, player: &str) {
        if !skin::csl::is_installed(game_dir) {
            return;
        }
        let textures = self.skins.textures_for(account_id);
        match skin::csl::sync(game_dir, player, &textures) {
            Ok(files) => tracing::info!(
                count = files.len(),
                "offline skin synced for CustomSkinLoader"
            ),
            Err(e) => tracing::warn!(error = %e.detail(), "could not sync offline skin"),
        }
    }

    /// Stops whatever runs for the instance (download or game).
    pub fn stop(&self, instance_id: &str) -> bool {
        self.tasks
            .active_for_instance(instance_id)
            .is_some_and(|t| self.tasks.cancel(&t, false))
    }

    /// Downloads Iris + Sodium (or Oculus + Embeddium) into the instance's
    /// `mods/` folder. The instance is reserved meanwhile so it cannot start.
    pub async fn install_shader_support(&self, instance_id: &str) -> Result<InstallResult> {
        let inst = self.instances.get(instance_id)?;
        let _claim = self.running.try_claim(&inst)?;
        let dir = self.instances.dir(&inst.id)?;
        shaders::install(&self.ctx, &inst, &dir, &CancellationToken::new()).await
    }

    /// Installs Modrinth projects (with dependencies) into an instance.
    pub async fn install_content(
        &self,
        instance_id: &str,
        requests: &[InstallRequest],
    ) -> Result<InstallResult> {
        let inst = self.instances.get(instance_id)?;
        let _claim = self.running.try_claim(&inst)?;
        let dir = self.instances.dir(&inst.id)?;
        install::install(
            &self.ctx,
            &inst,
            &dir,
            requests,
            &install::quiet_progress(),
            &CancellationToken::new(),
        )
        .await
    }

    /// Performans modlarını (K111) profile kurar.
    pub async fn install_performance_mods(
        &self,
        instance_id: &str,
    ) -> Result<PerformanceModsResult> {
        let inst = self.instances.get(instance_id)?;
        let _claim = self.running.try_claim(&inst)?;
        let dir = self.instances.dir(&inst.id)?;
        install::install_performance_mods(
            &self.ctx,
            &inst,
            &dir,
            &install::quiet_progress(),
            &CancellationToken::new(),
        )
        .await
    }

    /// Installs the mod a crash reported as missing (K115).
    pub async fn install_missing_mod(
        &self,
        instance_id: &str,
        mod_id: &str,
    ) -> Result<MissingModResult> {
        let inst = self.instances.get(instance_id)?;
        let _claim = self.running.try_claim(&inst)?;
        let dir = self.instances.dir(&inst.id)?;
        missing::install(
            &self.ctx,
            &inst,
            &dir,
            mod_id,
            &install::quiet_progress(),
            &CancellationToken::new(),
        )
        .await
    }

    /// Transfers all mods of `source_id` into `target_id` (K99). Runs as a
    /// task on the target: progress in Downloads, cancellable, no game start.
    pub async fn transfer_mods(&self, source_id: &str, target_id: &str) -> Result<TransferResult> {
        if source_id == target_id {
            return Err(CoreError::InvalidInstance(
                "a profile cannot transfer mods to itself".into(),
            ));
        }
        let source = self.instances.get(source_id)?;
        let target = self.instances.get(target_id)?;
        let _claim = self.running.try_claim(&target)?;
        let source_dir = self.instances.dir(&source.id)?;
        let target_dir = self.instances.dir(&target.id)?;
        let title = format!("{} → {}", source.name, target.name);
        let (task, cancel) = self
            .tasks
            .create(TaskKind::Install, &title, Some(&target.id));
        let progress = Progress::new(self.ctx.events.clone(), &task, Stage::Content);
        let result = transfer::transfer(
            &self.ctx,
            &source,
            &source_dir,
            &target,
            &target_dir,
            &progress,
            &cancel,
        )
        .await;
        self.tasks.finish_ref(&task, result.as_ref().map(|_| ()));
        result
    }

    /// Creates an account after reserving its name for all MehburMC users.
    pub async fn create_account(&self, name: &str) -> Result<crate::auth::store::Account> {
        let name = name.trim();
        crate::auth::offline::validate_name(name)?;
        let v = self.accounts.view();
        if v.accounts.iter().any(|a| a.name.eq_ignore_ascii_case(name)) {
            return Err(CoreError::AccountNameTaken(name.to_owned()));
        }
        self.friends.claim_name(name).await?;
        match self.accounts.add_offline(name) {
            Ok(acc) => Ok(acc),
            Err(e) => {
                self.friends.release_name(name).await;
                Err(e)
            }
        }
    }

    /// Renames an account; the reservation moves to the new name first.
    pub async fn rename_account(
        &self,
        id: &str,
        name: &str,
    ) -> Result<crate::auth::store::Account> {
        let name = name.trim();
        crate::auth::offline::validate_name(name)?;
        let v = self.accounts.view();
        let old = v
            .accounts
            .iter()
            .find(|a| a.id == id)
            .map(|a| a.name.clone())
            .ok_or_else(|| CoreError::AccountNotFound(id.to_owned()))?;
        if v.accounts
            .iter()
            .any(|a| a.id != id && a.name.eq_ignore_ascii_case(name))
        {
            return Err(CoreError::AccountNameTaken(name.to_owned()));
        }
        if old != name {
            self.friends.rename_name(&old, name).await?;
        }
        match self.accounts.rename(id, name) {
            Ok(acc) => {
                self.name_conflicts
                    .lock()
                    .expect("conflicts lock")
                    .remove(id);
                Ok(acc)
            }
            Err(e) => {
                if old != name
                    && let Err(back) = self.friends.rename_name(name, &old).await
                {
                    tracing::warn!(error = %back.detail(), "could not restore the old name");
                }
                Err(e)
            }
        }
    }

    /// Removes an account and lets its name go.
    pub async fn remove_account(&self, id: &str) -> Result<crate::auth::store::AccountsView> {
        let name = self
            .accounts
            .view()
            .accounts
            .into_iter()
            .find(|a| a.id == id)
            .map(|a| a.name);
        let view = self.accounts.remove(id)?;
        if let Err(e) = self.skins.forget_account(id) {
            tracing::warn!(error = %e.detail(), "could not clear skin assignment");
        }
        let conflicted = self
            .name_conflicts
            .lock()
            .expect("conflicts lock")
            .remove(id);
        // Someone else's name was never ours to release.
        if let Some(name) = name
            && !conflicted
        {
            self.friends.release_name(&name).await;
        }
        Ok(view)
    }

    /// Startup: reserves the names of existing accounts and remembers the
    /// ones another user already has. Offline is not an error (next start).
    pub async fn sync_account_names(&self) {
        let accounts = self.accounts.view().accounts;
        let names: Vec<String> = accounts.iter().map(|a| a.name.clone()).collect();
        match self.friends.sync_names(&names).await {
            Ok(results) => {
                let conflicts = accounts
                    .iter()
                    .filter(|a| {
                        results
                            .get(&a.name)
                            .is_some_and(|r| *r != crate::friends::names::ClaimResult::Ok)
                    })
                    .map(|a| a.id.clone())
                    .collect();
                *self.name_conflicts.lock().expect("conflicts lock") = conflicts;
            }
            Err(e) => tracing::debug!(error = %e.detail(), "account name sync skipped"),
        }
    }

    /// Skin texture shown for an account: its own, else the game default
    /// for its UUID (from an installed client jar, if any).
    fn account_skin_png(
        &self,
        acc: &crate::auth::store::Account,
        defaults: &[skin::defaults::DefaultSkin],
    ) -> Option<Vec<u8>> {
        if let Some((png, _)) = self.skins.textures_for(&acc.id).skin {
            return Some(png);
        }
        let uri = &skin::defaults::for_uuid(defaults, &acc.uuid)?.data_uri;
        use base64::Engine;
        base64::engine::general_purpose::STANDARD
            .decode(uri.split_once(',')?.1)
            .ok()
    }

    /// Photos of all accounts, plus the default skin of accounts without a
    /// skin of their own (so the UI can draw its head).
    pub fn account_faces(&self) -> AccountFaces {
        let v = self.accounts.view();
        let defaults = skin::defaults::list(&self.ctx.paths);
        let default_skins = v
            .accounts
            .iter()
            .filter(|a| self.skins.textures_for(&a.id).skin.is_none())
            .filter_map(|a| {
                let d = skin::defaults::for_uuid(&defaults, &a.uuid)?;
                Some((a.id.clone(), d.data_uri.clone()))
            })
            .collect();
        let mut name_conflicts: Vec<String> = self
            .name_conflicts
            .lock()
            .expect("conflicts lock")
            .iter()
            .filter(|id| v.accounts.iter().any(|a| a.id == **id))
            .cloned()
            .collect();
        name_conflicts.sort();
        AccountFaces {
            photos: self
                .avatars
                .data_uris(v.accounts.iter().map(|a| a.id.as_str())),
            default_skins,
            name_conflicts,
        }
    }

    /// What friends see: the selected account's name (or "Player") and its
    /// photo, or the head of its skin, as a small PNG.
    pub fn friend_identity(&self) -> (String, Option<Vec<u8>>) {
        let v = self.accounts.view();
        let Some(acc) = v
            .selected
            .and_then(|id| v.accounts.into_iter().find(|a| a.id == id))
        else {
            return ("Player".into(), None);
        };
        if let Some(animation) = self.avatars.public_animation(&acc.id) {
            return (acc.name, Some(animation));
        }
        let size = crate::friends::avatar::PUBLIC_SIZE;
        let image = match self.avatars.bytes(&acc.id) {
            Some(png) => skin::image::decode_limited(&png, avatar::MAX_FILE_BYTES, 4096)
                .ok()
                .map(|img| avatar::square_downscale(&img, size)),
            None => self
                .account_skin_png(&acc, &skin::defaults::list(&self.ctx.paths))
                .and_then(|png| skin::image::decode(&png).ok())
                .map(|img| skin::image::head(&img, size)),
        };
        (
            acc.name,
            image.and_then(|img| skin::image::encode(&img).ok()),
        )
    }

    /// Re-sends name and photo to the friends service, if friends are on.
    /// Errors are logged: this runs after unrelated changes (photo, skin,
    /// account selection) that must not fail because of the network.
    pub async fn refresh_friend_profile(&self) {
        if !self.friends.is_enabled().await {
            return;
        }
        let (name, png) = self.friend_identity();
        if let Err(e) = self.friends.sync_profile(&name, png.as_deref()).await {
            tracing::debug!(error = %e.detail(), "friend profile refresh failed");
        }
    }

    /// Shares an instance's mods with friends.
    pub async fn share_instance(&self, instance_id: &str) -> Result<SharedList> {
        let inst = self.instances.get(instance_id)?;
        let dir = self.instances.dir(&inst.id)?;
        self.friends.share_instance(&inst, &dir).await
    }

    /// Installs mods from a friend's shared list; the instance is reserved
    /// meanwhile so it cannot start.
    pub async fn install_friend_mods(
        &self,
        list_id: i64,
        instance_id: &str,
        files: &[String],
    ) -> Result<FriendInstallResult> {
        let inst = self.instances.get(instance_id)?;
        let _claim = self.running.try_claim(&inst)?;
        let dir = self.instances.dir(&inst.id)?;
        self.friends.install_from_list(list_id, &dir, files).await
    }

    /// Lists a content folder with Modrinth metadata (and updates).
    pub async fn scan_content(
        &self,
        instance_id: &str,
        folder: Folder,
        check_updates: bool,
    ) -> Result<Vec<InstalledItem>> {
        let inst = self.instances.get(instance_id)?;
        let dir = self.instances.dir(&inst.id)?;
        installed::scan(&self.ctx, &inst, &dir, folder, check_updates).await
    }

    pub async fn update_content(
        &self,
        instance_id: &str,
        folder: Folder,
        files: &[String],
    ) -> Result<Vec<String>> {
        let inst = self.instances.get(instance_id)?;
        let _claim = self.running.try_claim(&inst)?;
        let dir = self.instances.dir(&inst.id)?;
        installed::update(
            &self.ctx,
            &inst,
            &dir,
            folder,
            files,
            &CancellationToken::new(),
        )
        .await
    }

    /// Imports a `.mrpack` or CurseForge `.zip` as a new instance. Runs as a
    /// task (progress in Downloads, cancellable) but returns the result.
    pub async fn import_modpack(
        &self,
        pack: &std::path::Path,
        curseforge_key: Option<&str>,
    ) -> Result<ImportResult> {
        let kind = modpack::detect(pack)?;
        let title = pack
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "modpack".into());
        let (task, cancel) = self.tasks.create(TaskKind::Install, &title, None);
        let progress = Progress::new(self.ctx.events.clone(), &task, Stage::Content);
        let result = match kind {
            PackKind::Modrinth => {
                modpack::import_mrpack(&self.ctx, &self.instances, pack, &progress, &cancel).await
            }
            PackKind::CurseForge => {
                modpack::import_curseforge(
                    &self.ctx,
                    &self.instances,
                    pack,
                    curseforge_key,
                    &progress,
                    &cancel,
                )
                .await
            }
        };
        self.tasks.finish_ref(&task, result.as_ref().map(|_| ()));
        result
    }

    /// Downloads a Modrinth modpack version (`.mrpack`) and imports it.
    pub async fn install_modrinth_modpack(&self, version_id: &str) -> Result<ImportResult> {
        let version = modrinth::version(&self.ctx, version_id).await?;
        let file = version
            .files
            .iter()
            .find(|f| f.primary && f.filename.ends_with(".mrpack"))
            .or_else(|| {
                version
                    .files
                    .iter()
                    .find(|f| f.filename.ends_with(".mrpack"))
            })
            .ok_or_else(|| CoreError::ModpackInvalid("no .mrpack file".into()))?;
        let name = crate::instance::files::checked_name(&file.filename)?.to_owned();
        let dest = self.ctx.paths.modpacks().join(name);
        self.ctx
            .downloader()
            .run(
                vec![install::download_item(&dest, file)],
                Verify::Full,
                &install::quiet_progress(),
                &CancellationToken::new(),
            )
            .await?;
        self.import_modpack(&dest, None).await
    }

    /// Shares a library skin/cape under the selected account's name (its
    /// name is reserved for this installation, K67). Returns the share id.
    pub async fn share_texture(
        &self,
        kind: skin::TextureKind,
        id: &str,
        name: &str,
        visibility: crate::friends::textures::Visibility,
    ) -> Result<i64> {
        let author = self.accounts.launch_account()?.name;
        let view = self.skins.view();
        let model = match kind {
            skin::TextureKind::Skin => view
                .skins
                .iter()
                .find(|s| s.entry.id == id)
                .map(|s| s.entry.model)
                .ok_or_else(|| CoreError::SkinNotFound(id.to_owned()))?,
            skin::TextureKind::Cape => {
                if !view.capes.iter().any(|c| c.entry.id == id) {
                    return Err(CoreError::SkinNotFound(id.to_owned()));
                }
                skin::SkinModel::Classic
            }
        };
        let path = self.skins.texture_path(id)?;
        let png = std::fs::read(&path).map_err(|e| CoreError::io(&path, e))?;
        self.friends
            .share_texture(kind, model, name, &author, &png, visibility)
            .await
    }

    /// Brings privately granted MehburMC textures in line with the server
    /// (K74): new grants are downloaded into the skin library, revoked ones
    /// removed (with their assignments). Offline or signed out nothing
    /// changes. Returns whether the library changed.
    pub async fn sync_private_textures(&self) -> Result<bool> {
        if !self.friends.is_member().await {
            return Ok(false);
        }
        let grants = self.friends.my_private_textures().await?;
        let local = self.skins.private_ids();
        let revoked: Vec<String> = local
            .iter()
            .filter(|id| !grants.iter().any(|g| &g.sha1 == *id))
            .cloned()
            .collect();
        let mut changed = !self.skins.remove_ids(&revoked)?.is_empty();
        for g in grants {
            // Deleting one by hand removes its file; the grant brings it back.
            if local.contains(&g.sha1) && self.skins.texture_path(&g.sha1)?.is_file() {
                continue;
            }
            match self.friends.private_texture_png(&g.sha1, g.kind).await {
                Ok(png) => {
                    self.skins.add_private(g.kind, &png, &g.name, g.model)?;
                    changed = true;
                }
                Err(e) => {
                    tracing::warn!(error = %e.detail(), sha1 = %g.sha1, "private texture not available")
                }
            }
        }
        Ok(changed)
    }

    /// Packs an instance as a Modrinth `.mrpack` for a library upload (K90);
    /// returns the file, named after the instance, in the cache.
    pub async fn pack_instance_for_library(
        &self,
        instance_id: &str,
    ) -> Result<crate::content::pack_export::PackExport> {
        let inst = self.instances.get(instance_id)?;
        let dir = self.instances.dir(&inst.id)?;
        let name: String = inst
            .name
            .chars()
            .map(|c| {
                if c.is_alphanumeric() || " -_().+".contains(c) {
                    c
                } else {
                    '_'
                }
            })
            .take(60)
            .collect();
        let name = match name.trim() {
            "" => "modpack".to_owned(),
            n => n.to_owned(),
        };
        let out = self.ctx.paths.cache().join("library-upload").join(&inst.id);
        // Only the newest pack of this instance is kept.
        let _ = std::fs::remove_dir_all(&out);
        crate::content::pack_export::export_mrpack(
            &self.ctx,
            &inst,
            &dir,
            &out.join(format!("{name}.mrpack")),
            crate::friends::library::LibraryKind::Modpack.max_bytes() as u64,
        )
        .await
    }

    /// Submits the picked file as `kind` to the MehburMC Library; the file
    /// must still be the one that was scanned.
    pub async fn submit_library_mod(
        &self,
        path: &std::path::Path,
        expected_sha1: &str,
        kind: crate::friends::library::LibraryKind,
        name: &str,
        description: &str,
    ) -> Result<(i64, crate::content::scan::ScanReport)> {
        let author = self.accounts.launch_account()?.name;
        let bytes = crate::content::scan::read_limited(path, kind.max_bytes())?;
        if crate::friends::avatar::sha1_hex(&bytes) != expected_sha1 {
            return Err(CoreError::Friends("library.changed"));
        }
        let file_name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        self.friends
            .submit_library_mod(&bytes, kind, &file_name, name, description, &author)
            .await
    }

    /// Installs a MehburMC Library item (K88): a mod, resource pack or
    /// shader into `instance_id` (reserved meanwhile so it cannot start), or
    /// a modpack (`instance_id` = `None`) as a new instance.
    pub async fn install_library_mod(
        &self,
        library_id: i64,
        instance_id: Option<&str>,
        accept_warnings: bool,
    ) -> Result<crate::friends::library::LibraryInstall> {
        use crate::friends::library::LibraryInstall;
        let Some(instance_id) = instance_id else {
            let (m, path) = match self
                .friends
                .download_library_modpack(library_id, accept_warnings)
                .await?
            {
                Ok(ready) => ready,
                Err(findings) => return Ok(LibraryInstall::NeedsConfirm { findings }),
            };
            let result = self.import_modpack(&path, None).await;
            let _ = std::fs::remove_file(&path);
            let imported = result?;
            return Ok(LibraryInstall::Imported {
                instance_id: imported.instance.id,
                name: if imported.instance.name.is_empty() {
                    m.name
                } else {
                    imported.instance.name
                },
            });
        };
        let inst = self.instances.get(instance_id)?;
        let _claim = self.running.try_claim(&inst)?;
        let dir = self.instances.dir(&inst.id)?;
        self.friends
            .install_library_mod(library_id, &dir, inst.loader.kind, accept_warnings)
            .await
    }

    /// Switches a file on/off (`.disabled`). Content is in use while the
    /// game runs, so that is refused then.
    pub fn toggle_instance_file(
        &self,
        id: &str,
        folder: Folder,
        name: &str,
    ) -> Result<crate::instance::files::FileEntry> {
        let inst = self.instances.get(id)?;
        if is_content(folder) {
            self.running.ensure_idle(&inst)?;
        }
        crate::instance::files::toggle(&self.instances, &inst.id, folder, name)
    }

    /// Mod groups of an instance (K91).
    pub fn mod_groups(&self, id: &str) -> Result<Vec<crate::instance::mod_groups::ModGroup>> {
        let inst = self.instances.get(id)?;
        Ok(crate::instance::mod_groups::load(
            &self.instances.dir(&inst.id)?,
        ))
    }

    /// Replaces the mod groups of an instance; returns them as saved.
    pub fn save_mod_groups(
        &self,
        id: &str,
        groups: Vec<crate::instance::mod_groups::ModGroup>,
    ) -> Result<Vec<crate::instance::mod_groups::ModGroup>> {
        let inst = self.instances.get(id)?;
        crate::instance::mod_groups::save(&self.instances.dir(&inst.id)?, groups)
    }

    /// Turns the given files of a content folder on or off; files already
    /// in that state are left alone. Returns how many were switched.
    pub fn set_content_enabled(
        &self,
        id: &str,
        folder: Folder,
        names: &[String],
        enabled: bool,
    ) -> Result<u32> {
        if !is_content(folder) {
            return Err(CoreError::InvalidInstance(format!(
                "{folder:?} has no managed content"
            )));
        }
        let inst = self.instances.get(id)?;
        self.running.ensure_idle(&inst)?;
        let mut switched = 0;
        let mut first_err = None;
        for name in names {
            let disabled = name.ends_with(crate::instance::files::DISABLED_SUFFIX);
            if disabled == enabled {
                // One bad file (e.g. both copies exist) must not leave the
                // rest untouched; report the first failure at the end.
                match crate::instance::files::toggle(&self.instances, &inst.id, folder, name) {
                    Ok(_) => switched += 1,
                    Err(e) => {
                        first_err.get_or_insert(e);
                    }
                }
            }
        }
        match first_err {
            Some(e) => Err(e),
            None => Ok(switched),
        }
    }

    /// Deletes a file from an instance folder. Content (mods, resource and
    /// shader packs) is in use while the game runs, so it is refused then.
    pub fn delete_instance_file(&self, id: &str, folder: Folder, name: &str) -> Result<()> {
        let inst = self.instances.get(id)?;
        if is_content(folder) {
            self.running.ensure_idle(&inst)?;
        }
        crate::instance::files::delete(&self.instances, &inst.id, folder, name)
    }

    /// Deletes an instance unless it is in use.
    pub fn delete_instance(&self, id: &str) -> Result<()> {
        let inst = self.instances.get(id)?;
        self.running.ensure_idle(&inst)?;
        self.instances.delete(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::events::NullSink;
    use crate::instance::tests::new;

    fn launcher() -> (tempfile::TempDir, Arc<Launcher>) {
        let tmp = tempfile::tempdir().unwrap();
        let paths = Paths::at(tmp.path().join("MehburMC"));
        paths.ensure_layout().unwrap();
        (tmp, Launcher::new(paths, Arc::new(NullSink), 2).unwrap())
    }

    #[tokio::test]
    async fn local_account_cannot_join_a_server() {
        let (_tmp, l) = launcher();
        let inst = l.instances.create(new("A")).unwrap();
        l.friends.create_local_account().await.unwrap();
        // Game accounts still work: no name is reserved on the server.
        l.create_account("Steve").await.unwrap();
        let addr = crate::servers::ServerAddress::parse("play.example.com").unwrap();
        let err = l
            .start_with(
                &inst.id,
                Settings::default(),
                StartMode::Play,
                Arc::new(NoHooks),
                Some(addr),
            )
            .unwrap_err();
        assert_eq!(err.code(), "auth.localOnly");
        assert!(l.tasks.list().is_empty());
    }

    #[tokio::test]
    async fn start_reports_user_fixable_errors_directly() {
        let (_tmp, l) = launcher();
        let inst = l.instances.create(new("A")).unwrap();
        let play = |id: &str| l.start(id, Settings::default(), StartMode::Play, Arc::new(NoHooks));

        assert_eq!(play(&inst.id).unwrap_err().code(), "account.none");
        l.accounts.add_offline("Steve").unwrap();
        assert_eq!(play("missing").unwrap_err().code(), "instance.notFound");

        // An instance that is already claimed (running or preparing) is busy.
        let _claim = l.running.try_claim(&inst).unwrap();
        assert_eq!(play(&inst.id).unwrap_err().code(), "instance.busy");
        assert_eq!(
            l.delete_instance(&inst.id).unwrap_err().code(),
            "instance.busy"
        );
        assert!(
            l.tasks.list().is_empty(),
            "no task is created for rejected starts"
        );
    }

    #[tokio::test]
    async fn sharing_needs_an_account_and_a_library_texture() {
        use crate::friends::textures::Visibility;
        let (_tmp, l) = launcher();
        let share = |id: &'static str| {
            let l = l.clone();
            async move {
                l.share_texture(skin::TextureKind::Skin, id, "n", Visibility::Public)
                    .await
                    .unwrap_err()
                    .code()
            }
        };
        assert_eq!(
            share("0000000000000000000000000000000000000000").await,
            "account.none"
        );
        l.accounts.add_offline("Steve").unwrap();
        assert_eq!(
            share("0000000000000000000000000000000000000000").await,
            "skin.notFound"
        );
    }

    #[test]
    fn bulk_toggle_switches_only_what_differs_and_respects_running() {
        let (_tmp, l) = launcher();
        let inst = l.instances.create(new("A")).unwrap();
        let mods = l.instances.dir(&inst.id).unwrap().join("mods");
        std::fs::write(mods.join("a.jar"), b"a").unwrap();
        std::fs::write(mods.join("b.jar.disabled"), b"b").unwrap();
        let names = vec!["a.jar".to_owned(), "b.jar.disabled".to_owned()];

        assert_eq!(
            l.set_content_enabled(&inst.id, Folder::Mods, &names, false)
                .unwrap(),
            1
        );
        assert!(mods.join("a.jar.disabled").exists() && mods.join("b.jar.disabled").exists());

        let names = vec!["a.jar.disabled".to_owned(), "b.jar.disabled".to_owned()];
        let claim = l.running.try_claim(&inst).unwrap();
        assert_eq!(
            l.set_content_enabled(&inst.id, Folder::Mods, &names, true)
                .unwrap_err()
                .code(),
            "instance.busy"
        );
        assert_eq!(
            l.toggle_instance_file(&inst.id, Folder::Mods, "a.jar.disabled")
                .unwrap_err()
                .code(),
            "instance.busy"
        );
        drop(claim);
        assert_eq!(
            l.set_content_enabled(&inst.id, Folder::Mods, &names, true)
                .unwrap(),
            2
        );
        assert!(mods.join("a.jar").exists() && mods.join("b.jar").exists());
        assert!(
            l.set_content_enabled(&inst.id, Folder::Saves, &names, true)
                .is_err()
        );
    }

    #[test]
    fn bulk_toggle_keeps_going_past_a_failing_file() {
        let (_tmp, l) = launcher();
        let inst = l.instances.create(new("A")).unwrap();
        let mods = l.instances.dir(&inst.id).unwrap().join("mods");
        // `a` has both copies, so switching it fails; `b` must still switch.
        for f in ["a.jar", "a.jar.disabled", "b.jar"] {
            std::fs::write(mods.join(f), b"x").unwrap();
        }
        let names = vec!["a.jar".to_owned(), "b.jar".to_owned()];
        assert!(
            l.set_content_enabled(&inst.id, Folder::Mods, &names, false)
                .is_err()
        );
        assert!(mods.join("b.jar.disabled").exists());
        assert!(mods.join("a.jar").exists() && mods.join("a.jar.disabled").exists());
    }

    #[test]
    fn toggling_never_overwrites_the_twin_file() {
        let (_tmp, l) = launcher();
        let inst = l.instances.create(new("A")).unwrap();
        let mods = l.instances.dir(&inst.id).unwrap().join("mods");
        std::fs::write(mods.join("a.jar"), b"new").unwrap();
        std::fs::write(mods.join("a.jar.disabled"), b"old").unwrap();
        assert!(
            l.toggle_instance_file(&inst.id, Folder::Mods, "a.jar")
                .is_err()
        );
        assert_eq!(std::fs::read(mods.join("a.jar.disabled")).unwrap(), b"old");
        assert_eq!(std::fs::read(mods.join("a.jar")).unwrap(), b"new");
    }

    #[test]
    fn content_is_not_deleted_while_the_game_runs() {
        let (_tmp, l) = launcher();
        let inst = l.instances.create(new("A")).unwrap();
        let dir = l.instances.dir(&inst.id).unwrap();
        std::fs::write(dir.join("mods/a.jar"), b"").unwrap();
        std::fs::write(dir.join("screenshots/s.png"), b"").unwrap();

        let claim = l.running.try_claim(&inst).unwrap();
        assert_eq!(
            l.delete_instance_file(&inst.id, Folder::Mods, "a.jar")
                .unwrap_err()
                .code(),
            "instance.busy"
        );
        // Screenshots are not in use by the game.
        l.delete_instance_file(&inst.id, Folder::Screenshots, "s.png")
            .unwrap();
        drop(claim);

        l.delete_instance_file(&inst.id, Folder::Mods, "a.jar")
            .unwrap();
        assert!(!dir.join("mods/a.jar").exists());
    }

    #[tokio::test]
    async fn mods_are_not_transferred_to_itself_or_a_running_profile() {
        let (_tmp, l) = launcher();
        let a = l.instances.create(new("A")).unwrap();
        let b = l.instances.create(new("B")).unwrap();
        let from = l.instances.dir(&a.id).unwrap().join("mods/a.jar");
        std::fs::write(&from, b"mod").unwrap();
        let to = l.instances.dir(&b.id).unwrap().join("mods/a.jar");

        assert!(l.transfer_mods(&a.id, &a.id).await.is_err());
        let claim = l.running.try_claim(&b).unwrap();
        assert_eq!(
            l.transfer_mods(&a.id, &b.id).await.unwrap_err().code(),
            "instance.busy"
        );
        assert!(!to.exists());
        drop(claim);

        // The source may run: its files are only read.
        let running = l.running.try_claim(&a).unwrap();
        let r = l.transfer_mods(&a.id, &b.id).await;
        drop(running);
        // `new` makes vanilla profiles, which cannot hold mods.
        assert_eq!(r.unwrap_err().code(), "loader.addonUnavailable");
    }

    #[test]
    fn skin_sync_only_touches_instances_with_customskinloader() {
        let (tmp, l) = launcher();
        let acc = l.accounts.add_offline("Steve").unwrap();
        let png = crate::skin::image::tests::png(64, 64, |_, _| false);
        let skin = l.skins.add_skin(&png, "s", None).unwrap();
        l.skins
            .assign(&acc.id, crate::skin::TextureKind::Skin, Some(&skin.id))
            .unwrap();

        let game = tmp.path().join("game");
        std::fs::create_dir_all(game.join("mods")).unwrap();
        l.sync_skin(&game, &acc.id, "Steve");
        assert!(!game.join("CustomSkinLoader").exists());

        std::fs::write(game.join("mods/CustomSkinLoader_Fabric-14.28.jar"), b"").unwrap();
        l.sync_skin(&game, &acc.id, "Steve");
        assert_eq!(
            std::fs::read(game.join("CustomSkinLoader/MehburMC/classic/Steve.png")).unwrap(),
            png
        );
    }
}
