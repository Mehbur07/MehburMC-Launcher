//! What friends are playing (ARCHITECTURE K116). While a game runs its
//! version, loader and — only if the user allows it — server are kept on
//! the friends server. Entries older than 90 s and offline friends are
//! hidden there (`supabase/activity.sql`). Without that SQL on the server
//! everything works as before, silently.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, Instant};

use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::json;
use tokio::sync::Notify;
use ts_rs::TS;

use super::{FriendsClient, now_secs};
use crate::error::{CoreError, Result};
use crate::instance::LoaderKind;
use crate::launch::process::LineReader;
use crate::servers::ServerAddress;

/// Two refreshes fit into the 90 s after which the server hides an entry.
const REFRESH: Duration = Duration::from_secs(45);
/// Collects quick changes (a failed join, reconnect loops) into one call.
const SETTLE: Duration = Duration::from_secs(2);
/// Wait before asking again when the server lacks the functions.
const MISSING_RETRY_SECS: u64 = 600;
/// Sodium stops its worker threads when a world closes. They restart within
/// this time on a dimension change or reload; otherwise the player left.
const LEAVE_GRACE: Duration = Duration::from_secs(15);

/// What a friend is playing right now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FriendActivity {
    pub mc_version: String,
    pub loader: LoaderKind,
    /// Validated public address, if the friend shares it.
    pub server: Option<String>,
}

/// Row returned by `friend_activities()` (snake_case from SQL).
#[derive(Deserialize)]
struct Row {
    friend: String,
    mc_version: String,
    loader: String,
    #[serde(default)]
    server: Option<String>,
}

impl Row {
    /// Friends run their own client, so nothing here is trusted.
    fn check(self) -> Option<(String, FriendActivity)> {
        let loader = serde_json::from_value(json!(self.loader)).ok()?;
        valid_version(&self.mc_version).then(|| {
            (
                self.friend,
                FriendActivity {
                    server: self.server.as_deref().and_then(public_address),
                    mc_version: self.mc_version,
                    loader,
                },
            )
        })
    }
}

/// Matches the check on `activities.mc_version`.
fn valid_version(v: &str) -> bool {
    (1..=40).contains(&v.len())
        && v.as_bytes()[0].is_ascii_alphanumeric()
        && v.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b" ._+-".contains(&b))
}

/// The address in its short form, unless it only works in a local network.
fn public_address(address: &str) -> Option<String> {
    let mut a = ServerAddress::parse(address).ok()?;
    // Host names may be logged with the final dot of the DNS root.
    a.host = a.host.trim_end_matches('.').to_owned();
    is_public(&a.host).then(|| a.to_string())
}

fn is_public(host: &str) -> bool {
    match host.parse::<IpAddr>() {
        Ok(IpAddr::V4(ip)) => is_public_v4(ip),
        Ok(IpAddr::V6(ip)) => is_public_v6(ip),
        Err(_) => is_public_name(host),
    }
}

fn is_public_v4(ip: Ipv4Addr) -> bool {
    let [a, b, c, _] = ip.octets();
    !(ip.is_private()
        || ip.is_loopback()
        || ip.is_link_local()
        || ip.is_documentation()
        || a == 0
        || a >= 224 // multicast, reserved, broadcast
        || (a == 100 && (64..128).contains(&b)) // carrier NAT, Tailscale
        || (a == 192 && b == 0 && c == 0)
        || (a == 198 && (18..20).contains(&b)))
}

fn is_public_v6(ip: Ipv6Addr) -> bool {
    let s = ip.segments();
    // Only global unicast; without documentation, 6to4 and Teredo, which can
    // wrap a private IPv4 address.
    s[0] & 0xe000 == 0x2000 && s[0] != 0x2002 && !(s[0] == 0x2001 && matches!(s[1], 0 | 0xdb8))
}

fn is_public_name(host: &str) -> bool {
    const LOCAL: &[&str] = &[
        "local",
        "localhost",
        "localdomain",
        "lan",
        "home",
        "internal",
        "intranet",
        "private",
        "corp",
        "arpa",
        "test",
        "invalid",
    ];
    // A name without a dot is a computer in the local network. A numeric last
    // label is an unusual spelling of an IP address (`127.1`, `0x7f000001`).
    let Some((_, last)) = host.rsplit_once('.') else {
        return false;
    };
    last.starts_with(|c: char| c.is_ascii_alphabetic()) && !LOCAL.contains(&last)
}

/// What a line of game output says about the server.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Signal {
    Joined(String),
    Left,
    /// World closed, or only reloaded: see [`LEAVE_GRACE`].
    MaybeLeft,
    WorldLoaded,
}

/// `[time] [thread/LEVEL]: (Logger) ` before the message.
static PREFIX: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(?:\[[^\]]*\] ?)+: (?:\([^)]*\) )?").unwrap());
static CONNECTING: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^Connecting to (\S+), (\d{1,5})$").unwrap());
static WORKERS_STARTED: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^Started \d+ worker threads$").unwrap());

/// `structured`: the line is the bare message of a log event. Plain output
/// needs a log prefix, so stray prints do not count. Chat starts with
/// `[CHAT]` in both cases and never matches.
fn read_line(line: &str, structured: bool) -> Option<Signal> {
    let msg = if structured {
        line
    } else {
        &line[PREFIX.find(line)?.end()..]
    };
    if let Some(c) = CONNECTING.captures(msg) {
        let host = c[1].trim_matches(['[', ']']);
        return Some(Signal::Joined(if host.contains(':') {
            format!("[{host}]:{}", &c[2])
        } else {
            format!("{host}:{}", &c[2])
        }));
    }
    if msg.starts_with("Client disconnected with reason")
        || msg.starts_with("Couldn't connect to server")
        || msg.starts_with("Starting integrated minecraft server")
    {
        return Some(Signal::Left);
    }
    if msg == "Stopping worker threads" {
        return Some(Signal::MaybeLeft);
    }
    WORKERS_STARTED.is_match(msg).then_some(Signal::WorldLoaded)
}

#[derive(Debug)]
struct Game {
    key: u64,
    mc_version: String,
    loader: LoaderKind,
    /// Public address of the current server.
    server: Option<String>,
    /// The world closed at this time and has not come back yet.
    closed_at: Option<Instant>,
}

impl Game {
    fn apply(&mut self, signal: Signal, now: Instant) {
        self.expire(now);
        match signal {
            Signal::Joined(address) => {
                self.server = public_address(&address);
                self.closed_at = None;
            }
            Signal::Left => {
                self.server = None;
                self.closed_at = None;
            }
            Signal::MaybeLeft => self.closed_at = self.server.is_some().then_some(now),
            Signal::WorldLoaded => self.closed_at = None,
        }
    }

    fn expire(&mut self, now: Instant) {
        if self
            .closed_at
            .is_some_and(|t| now.duration_since(t) >= LEAVE_GRACE)
        {
            self.server = None;
            self.closed_at = None;
        }
    }
}

#[derive(Debug, Default)]
struct State {
    share_game: bool,
    share_server: bool,
    /// Running games, the newest last (that one is shown).
    games: Vec<Game>,
    next_key: u64,
    /// The friends server may still hold an entry of ours.
    published: bool,
}

/// Running games and what the user agreed to share. Nothing is shared until
/// [`ActivityTracker::set_sharing`] is called.
#[derive(Debug, Default)]
pub struct ActivityTracker {
    state: Mutex<State>,
    changed: Notify,
    /// Something shared must go now, without waiting for [`SETTLE`].
    withdrawn: Notify,
}

impl ActivityTracker {
    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().expect("activity lock")
    }

    /// Applies the settings; takes effect at once, also for running games.
    pub fn set_sharing(&self, game: bool, server: bool) {
        let mut s = self.state();
        if (s.share_game, s.share_server) != (game, server) {
            let less = (s.share_game && !game) || (s.share_server && !server);
            (s.share_game, s.share_server) = (game, server);
            drop(s);
            if less {
                self.withdrawn.notify_one();
            }
            self.changed.notify_one();
        }
    }

    /// Registers a running game until the returned guard is dropped.
    pub fn begin(self: &Arc<Self>, mc_version: &str, loader: LoaderKind) -> PlayingGuard {
        let mut s = self.state();
        s.next_key += 1;
        let key = s.next_key;
        s.games.push(Game {
            key,
            mc_version: mc_version.to_owned(),
            loader,
            server: None,
            closed_at: None,
        });
        drop(s);
        self.changed.notify_one();
        PlayingGuard {
            tracker: self.clone(),
            key,
        }
    }

    fn read(&self, key: u64, line: &str, structured: bool) {
        let Some(signal) = read_line(line, structured) else {
            return;
        };
        if let Some(g) = self.state().games.iter_mut().find(|g| g.key == key) {
            g.apply(signal, Instant::now());
        }
        self.changed.notify_one();
    }

    /// What friends may see now, and when to look again at the latest.
    fn current(&self, now: Instant) -> (Option<FriendActivity>, Duration) {
        let mut s = self.state();
        let (share_game, share_server) = (s.share_game, s.share_server);
        let Some(g) = s.games.last_mut() else {
            return (None, REFRESH);
        };
        g.expire(now);
        let wait = g.closed_at.map_or(REFRESH, |t| {
            (t + LEAVE_GRACE).saturating_duration_since(now)
        });
        let activity = (share_game && valid_version(&g.mc_version)).then(|| FriendActivity {
            mc_version: g.mc_version.clone(),
            loader: g.loader,
            server: g.server.clone().filter(|_| share_server),
        });
        (activity, wait.min(REFRESH))
    }
}

/// Keeps a game listed as running; see [`ActivityTracker::begin`].
pub struct PlayingGuard {
    tracker: Arc<ActivityTracker>,
    key: u64,
}

impl PlayingGuard {
    /// Reads the game's output lines (`RunHooks::on_line`).
    pub fn reader(&self) -> LineReader {
        let (tracker, key) = (self.tracker.clone(), self.key);
        Box::new(move |line, structured| tracker.read(key, line, structured))
    }
}

impl Drop for PlayingGuard {
    fn drop(&mut self) {
        self.tracker.state().games.retain(|g| g.key != self.key);
        self.tracker.changed.notify_one();
    }
}

/// Remembers that the server has no activity functions (SQL not run yet).
#[derive(Debug, Default)]
pub(super) struct MissingSql(AtomicU64);

impl MissingSql {
    fn skip(&self) -> bool {
        now_secs() < self.0.load(Ordering::Relaxed)
    }

    fn note<T>(&self, r: Result<T>) -> Result<Option<T>> {
        match r {
            Ok(v) => Ok(Some(v)),
            Err(CoreError::FriendsServer { status: 404, .. }) => {
                self.0
                    .store(now_secs() + MISSING_RETRY_SECS, Ordering::Relaxed);
                Ok(None)
            }
            Err(e) => Err(e),
        }
    }
}

impl FriendsClient {
    /// What accepted, online friends play, by friend id. Problems only hide
    /// the extra line, never the friend list.
    pub(super) async fn activities(&self) -> std::collections::HashMap<String, FriendActivity> {
        if self.missing_activity.skip() {
            return Default::default();
        }
        let rows = self.rpc::<Vec<Row>>("friend_activities", json!({})).await;
        match self.missing_activity.note(rows) {
            Ok(rows) => rows
                .unwrap_or_default()
                .into_iter()
                .filter_map(Row::check)
                .collect(),
            Err(e) => {
                tracing::debug!(error = %e.detail(), "could not load what friends play");
                Default::default()
            }
        }
    }

    async fn set_activity(&self, a: &FriendActivity) -> Result<()> {
        if self.missing_activity.skip() {
            return Ok(());
        }
        let args = json!({
            "p_version": a.mc_version, "p_loader": a.loader, "p_server": a.server,
        });
        let r = self.rpc_void("set_activity", args).await;
        self.missing_activity.note(r).map(drop)
    }

    async fn clear_activity(&self) -> Result<()> {
        if self.missing_activity.skip() {
            return Ok(());
        }
        let r = self.rpc_void("clear_activity", json!({})).await;
        self.missing_activity.note(r).map(drop)
    }

    /// Brings the server in line with `tracker` once; returns how long that
    /// stays valid without a change.
    pub async fn publish_activity(&self, tracker: &ActivityTracker) -> Duration {
        let (activity, wait) = tracker.current(Instant::now());
        if !self.is_enabled().await {
            // Turning friends off or signing out removed or hid the entry.
            tracker.state().published = false;
            return wait;
        }
        let sent = match &activity {
            Some(a) => {
                // Set first: a request that timed out may still have arrived.
                tracker.state().published = true;
                self.set_activity(a).await
            }
            None if tracker.state().published => self.clear_activity().await.inspect(|()| {
                tracker.state().published = false;
            }),
            None => Ok(()),
        };
        if let Err(e) = sent {
            tracing::debug!(error = %e.detail(), "could not update what we play");
        }
        wait
    }

    /// Publishes changes while the launcher runs.
    pub async fn activity_loop(&self, tracker: &ActivityTracker) {
        loop {
            let wait = self.publish_activity(tracker).await;
            let _ = tokio::time::timeout(wait, tracker.changed.notified()).await;
            let _ = tokio::time::timeout(SETTLE, tracker.withdrawn.notified()).await;
        }
    }

    /// Removes our entry when the launcher closes.
    pub async fn withdraw_activity(&self, tracker: &ActivityTracker) {
        tracker.set_sharing(false, false);
        self.publish_activity(tracker).await;
    }
}

#[cfg(test)]
mod tests {
    use wiremock::matchers::{body_json, method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    use super::super::tests::{FRIEND, ctx, signed_in};
    use super::*;

    fn tracker() -> Arc<ActivityTracker> {
        let t = Arc::new(ActivityTracker::default());
        t.set_sharing(true, true);
        t
    }

    fn server_of(t: &ActivityTracker) -> Option<String> {
        t.current(Instant::now()).0.unwrap().server
    }

    #[test]
    fn only_public_addresses_are_shared() {
        for (given, shown) in [
            ("mc.hypixel.net", "mc.hypixel.net"),
            ("Play.Example.org.:25565", "play.example.org"),
            ("play.example.org:25570", "play.example.org:25570"),
            ("8.8.8.8:25565", "8.8.8.8"),
            ("172.32.0.1", "172.32.0.1"),
            ("[2606:4700::1111]:25570", "[2606:4700::1111]:25570"),
        ] {
            assert_eq!(public_address(given).as_deref(), Some(shown), "{given}");
        }
        for local in [
            "localhost",
            "my-pc",
            "my-pc.local",
            "nas.lan.",
            "box.home.arpa",
            "127.0.0.1",
            "127.1",
            "2130706433",
            "0x7f000001",
            "a.0x7f",
            "10.0.0.4:25565",
            "172.16.0.1",
            "172.31.255.255",
            "192.168.1.20:25570",
            "169.254.3.4",
            "100.64.0.1",
            "100.127.1.1",
            "0.0.0.0",
            "255.255.255.255",
            "224.0.0.1",
            "[::1]:25565",
            "[fe80::1]",
            "[fd00::5]",
            "[::ffff:192.168.1.5]",
            "[2002:c0a8:0101::1]",
            "",
            "-x.org",
            "x.org/path",
            "a b.org",
        ] {
            assert_eq!(public_address(local), None, "{local}");
        }
    }

    #[test]
    fn reads_the_server_from_the_log_but_not_from_chat() {
        let joined = |a: &str| Some(Signal::Joined(a.into()));
        // Bare messages of structured events.
        assert_eq!(
            read_line("Connecting to mc.example.org, 25565", true),
            joined("mc.example.org:25565")
        );
        assert_eq!(
            read_line("Connecting to 2606:4700::1111, 25565", true),
            joined("[2606:4700::1111]:25565")
        );
        // Plain output of vanilla, NeoForge-style loggers and old versions.
        for line in [
            "[12:00:01] [Render thread/INFO]: Connecting to a.org, 25566",
            "[12:00:01] [Render thread/INFO]: (Minecraft) Connecting to a.org, 25566",
            "[30Dec2026 12:00:01.123] [Render thread/INFO] [net.minecraft.Conn/]: Connecting to a.org, 25566",
        ] {
            assert_eq!(read_line(line, false), joined("a.org:25566"), "{line}");
        }
        for (line, structured) in [
            ("[CHAT] Connecting to evil.org, 25565", true),
            ("[CHAT] <Ali> Connecting to evil.org, 25565", true),
            ("[System] [CHAT] Connecting to evil.org, 25565", true),
            (
                "[12:00:01] [Render thread/INFO]: [CHAT] Connecting to evil.org, 25565",
                false,
            ),
            (
                "[12:00:01] [Render thread/INFO]: [System] [CHAT] Connecting to evil.org, 25565",
                false,
            ),
            (
                "[12:00:01] [Render thread/INFO]: [CHAT] Client disconnected with reason",
                false,
            ),
            // Second line of a message, stray prints, other text.
            ("Connecting to evil.org, 25565", false),
            ("Connecting to evil.org, 25565 now", true),
            ("Connecting to voice chat server: 'x', 25565", true),
        ] {
            assert_eq!(read_line(line, structured), None, "{line}");
        }
        for line in [
            "Client disconnected with reason: Timed out",
            "Couldn't connect to server\njava.net.ConnectException: refused",
            "Starting integrated minecraft server version 1.21.1",
        ] {
            assert_eq!(read_line(line, true), Some(Signal::Left), "{line}");
        }
    }

    #[test]
    fn follows_the_server_of_the_newest_game() {
        let t = tracker();
        assert_eq!(t.current(Instant::now()).0, None);
        let first = t.begin("1.21.1", LoaderKind::Fabric);
        let read = first.reader();
        read("Connecting to a.example.org, 25565", true);
        assert_eq!(server_of(&t).as_deref(), Some("a.example.org"));
        // A local server replaces the public one with nothing.
        read("Connecting to 192.168.1.5, 25565", true);
        assert_eq!(server_of(&t), None);
        read("Connecting to a.example.org, 25565", true);
        read("Client disconnected with reason: Disconnected", true);
        assert_eq!(server_of(&t), None);
        read("Connecting to a.example.org, 25565", true);

        let second = t.begin("26.3", LoaderKind::Vanilla);
        assert_eq!(t.current(Instant::now()).0.unwrap().mc_version, "26.3");
        assert_eq!(server_of(&t), None);
        drop(second);
        assert_eq!(server_of(&t).as_deref(), Some("a.example.org"));
        drop(first);
        assert_eq!(t.current(Instant::now()).0, None);
        // Output that arrives after the end changes nothing.
        read("Connecting to a.example.org, 25565", true);
        assert_eq!(t.current(Instant::now()).0, None);
    }

    #[test]
    fn a_closed_world_that_stays_closed_means_the_player_left() {
        let mut g = Game {
            key: 1,
            mc_version: "1.21.1".into(),
            loader: LoaderKind::Fabric,
            server: None,
            closed_at: None,
        };
        let start = Instant::now();
        let at = |secs| start + Duration::from_secs(secs);
        let signal = |line| read_line(line, true).unwrap();
        g.apply(signal("Connecting to a.org, 25565"), at(0));
        g.apply(signal("Started 6 worker threads"), at(3));
        // Dimension change: back after two seconds.
        g.apply(signal("Stopping worker threads"), at(60));
        g.apply(signal("Started 6 worker threads"), at(62));
        g.expire(at(100));
        assert!(g.server.is_some());
        // Left the server; a world opened much later does not bring it back.
        g.apply(signal("Stopping worker threads"), at(200));
        g.expire(at(214));
        assert!(g.server.is_some());
        g.apply(signal("Started 6 worker threads"), at(216));
        assert_eq!(g.server, None);
    }

    #[test]
    fn switches_decide_what_is_shared() {
        let t = Arc::new(ActivityTracker::default());
        let game = t.begin("1.21.1", LoaderKind::Fabric);
        game.reader()("Connecting to a.example.org, 25565", true);
        // Nothing before the settings are known.
        assert_eq!(t.current(Instant::now()).0, None);
        t.set_sharing(true, false);
        assert_eq!(server_of(&t), None);
        t.set_sharing(true, true);
        assert!(server_of(&t).is_some());
        t.set_sharing(false, true);
        assert_eq!(t.current(Instant::now()).0, None);
    }

    async fn rpc(
        server: &MockServer,
        name: &str,
        status: u16,
        body: serde_json::Value,
        times: u64,
    ) {
        Mock::given(method("POST"))
            .and(path(format!("/rest/v1/rpc/{name}")))
            .respond_with(ResponseTemplate::new(status).set_body_json(body))
            .expect(times)
            .mount(server)
            .await;
    }

    #[tokio::test]
    async fn publishes_and_clears_once() {
        let server = MockServer::builder().start().await;
        Mock::given(method("POST"))
            .and(path("/rest/v1/rpc/set_activity"))
            .and(body_json(json!({
                "p_version": "1.21.1", "p_loader": "neoForge", "p_server": null
            })))
            .respond_with(ResponseTemplate::new(204))
            .expect(1)
            .mount(&server)
            .await;
        rpc(&server, "clear_activity", 204, json!(null), 1).await;
        let tmp = tempfile::tempdir().unwrap();
        let c = signed_in(&tmp, &server).await;
        let t = Arc::new(ActivityTracker::default());
        t.set_sharing(true, false);
        // No game: nothing to say.
        c.publish_activity(&t).await;
        let game = t.begin("1.21.1", LoaderKind::NeoForge);
        game.reader()("Connecting to a.example.org, 25565", true);
        c.publish_activity(&t).await;
        // Switched off while playing: removed, and only once.
        t.set_sharing(false, false);
        c.publish_activity(&t).await;
        c.publish_activity(&t).await;
    }

    #[tokio::test]
    async fn switching_off_does_not_wait_for_more_changes() {
        let server = MockServer::builder().start().await;
        for name in ["set_activity", "clear_activity"] {
            Mock::given(method("POST"))
                .and(path(format!("/rest/v1/rpc/{name}")))
                .respond_with(ResponseTemplate::new(204))
                .mount(&server)
                .await;
        }
        let tmp = tempfile::tempdir().unwrap();
        let c = signed_in(&tmp, &server).await;
        let t = tracker();
        let game = t.begin("1.21.1", LoaderKind::Fabric);
        // Calls so far, without the prefix of the path.
        let calls = || async {
            let all = server.received_requests().await.unwrap();
            let name = |r: &wiremock::Request| r.url.path().rsplit('/').next().unwrap().to_owned();
            all.iter().map(name).collect::<Vec<_>>()
        };
        // Well below SETTLE.
        let soon = |count: usize| {
            let calls = &calls;
            async move {
                let end = Instant::now() + SETTLE / 2;
                while calls().await.len() < count && Instant::now() < end {
                    tokio::time::sleep(Duration::from_millis(10)).await;
                }
                calls().await
            }
        };
        let steps = async {
            assert_eq!(soon(1).await, ["set_activity"]);
            // Off while the loop only waits.
            t.set_sharing(false, false);
            assert_eq!(soon(2).await, ["set_activity", "clear_activity"]);
            // Back on: collected as usual.
            tokio::time::sleep(SETTLE + SETTLE / 4).await;
            t.set_sharing(true, true);
            tokio::time::sleep(SETTLE + SETTLE / 4).await;
            assert_eq!(calls().await.len(), 3);
            // Off while the loop already collects another change.
            game.reader()("Connecting to a.example.org, 25565", true);
            tokio::time::sleep(SETTLE / 4).await;
            t.set_sharing(true, false);
            assert_eq!(soon(4).await.len(), 4);
        };
        tokio::select! {
            () = c.activity_loop(&t) => unreachable!(),
            () = steps => {}
        }
        let last = server.received_requests().await.unwrap().pop().unwrap();
        let body: serde_json::Value = serde_json::from_slice(&last.body).unwrap();
        assert_eq!(body["p_server"], json!(null));
    }

    #[tokio::test]
    async fn a_failed_clear_is_tried_again() {
        let server = MockServer::builder().start().await;
        rpc(&server, "set_activity", 204, json!(null), 1).await;
        rpc(
            &server,
            "clear_activity",
            500,
            json!({"message": "down"}),
            2,
        )
        .await;
        let tmp = tempfile::tempdir().unwrap();
        let c = signed_in(&tmp, &server).await;
        let t = tracker();
        let game = t.begin("26.3", LoaderKind::Vanilla);
        c.publish_activity(&t).await;
        drop(game);
        c.publish_activity(&t).await;
        c.publish_activity(&t).await;
    }

    #[tokio::test]
    async fn friends_disabled_sends_nothing() {
        let server = MockServer::builder().start().await;
        let tmp = tempfile::tempdir().unwrap();
        let c = FriendsClient::new(ctx(&tmp, &server));
        let t = tracker();
        let _game = t.begin("26.3", LoaderKind::Vanilla);
        c.publish_activity(&t).await;
        c.withdraw_activity(&t).await;
        assert!(server.received_requests().await.unwrap().is_empty());
    }

    fn friend_row(online: bool) -> serde_json::Value {
        json!([{
            "id": FRIEND, "friend_code": "MEHBUR-AAAA", "display_name": "Ali",
            "status": "accepted", "incoming": true, "request_id": 7, "unread": 0,
            "blocked_by_me": false, "online": online
        }])
    }

    #[tokio::test]
    async fn without_the_sql_friends_load_as_before() {
        let server = MockServer::builder().start().await;
        rpc(&server, "my_friends", 200, friend_row(true), 2).await;
        // Asked once, then left alone for a while (also when publishing).
        let missing = json!({"code": "PGRST202", "message": "Could not find the function"});
        rpc(&server, "friend_activities", 404, missing, 1).await;
        rpc(&server, "set_activity", 404, json!({}), 0).await;
        let tmp = tempfile::tempdir().unwrap();
        let c = signed_in(&tmp, &server).await;
        for _ in 0..2 {
            let f = c.friends().await.unwrap();
            assert_eq!((f.len(), f[0].activity.clone()), (1, None));
        }
        let t = tracker();
        let _game = t.begin("26.3", LoaderKind::Vanilla);
        c.publish_activity(&t).await;
    }

    #[tokio::test]
    async fn received_activities_are_checked() {
        for (row, online, expected) in [
            (
                json!({"mc_version": "1.21.1", "loader": "fabric", "server": "play.example.org"}),
                true,
                Some(Some("play.example.org")),
            ),
            (
                json!({"mc_version": "1.21.1", "loader": "fabric", "server": "192.168.1.1"}),
                true,
                Some(None),
            ),
            (
                json!({"mc_version": "1.21.1", "loader": "fabric", "server": "x.org --evil"}),
                true,
                Some(None),
            ),
            (
                json!({"mc_version": "1.21\n1", "loader": "fabric"}),
                true,
                None,
            ),
            (
                json!({"mc_version": "1.21.1", "loader": "virus"}),
                true,
                None,
            ),
            (
                json!({"mc_version": "1.21.1", "loader": "fabric"}),
                false,
                None,
            ),
        ] {
            let server = MockServer::builder().start().await;
            rpc(&server, "my_friends", 200, friend_row(online), 1).await;
            let mut full = row.clone();
            full["friend"] = json!(FRIEND);
            rpc(&server, "friend_activities", 200, json!([full]), 1).await;
            let tmp = tempfile::tempdir().unwrap();
            let c = signed_in(&tmp, &server).await;
            let got = c.friends().await.unwrap().remove(0).activity;
            assert_eq!(got.as_ref().map(|a| a.server.as_deref()), expected, "{row}");
        }
    }
}
