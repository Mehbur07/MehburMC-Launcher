import { AnimatePresence, MotionConfig, motion } from "motion/react";
import { lazy, Suspense, useEffect, useLayoutEffect, type ComponentType } from "react";
import { useTranslation } from "react-i18next";

import { Lock } from "lucide-react";

import { ErrorNotice } from "../components/ErrorNotice";
import { Logo } from "../components/Logo";
import { NeonBackground } from "../components/NeonBackground";
import { MobileNav, Sidebar } from "../components/Sidebar";
import { Button } from "../components/ui";
import { TitleBar } from "../components/TitleBar";
import { HomePage } from "../features/home/HomePage";
import { applyLanguage } from "../i18n";
import { applyAccent } from "../lib/accentColor";
import { ipc, subscribeDeepLink } from "../lib/ipc";
import type { TaskInfo } from "../lib/ipc/bindings/TaskInfo";
import { useAccounts } from "../stores/accounts";
import { canUse, isMember, LOCAL_LOCKED, useAuth } from "../stores/auth";
import { AuthScreen, BanScreen } from "../features/auth/AuthScreen";
import { useApp, type View } from "../stores/app";
import { useInstances } from "../stores/instances";
import { useFriends } from "../stores/friends";
import { useSchematics } from "../stores/schematics";
import { useSupport } from "../stores/support";
import { isActive, useTasks } from "../stores/tasks";
import { useSkins } from "../stores/skins";
import { useUpdate } from "../stores/update";
import { CallLayer } from "../features/calls/CallLayer";
import { CrashDialog } from "../features/crash/CrashDialog";
import { IS_MOBILE } from "../lib/platform";
import { connectEvents } from "./events";
import { useMobileHistory } from "./mobileHistory";

// Every screen except Home is loaded on first use (three.js for skins,
// dnd-kit, the virtualised console, …), keeping the startup bundle small.
const named = <K extends string>(load: () => Promise<Record<K, ComponentType>>, key: K) =>
  lazy(() => load().then((m) => ({ default: m[key] })));
const InstancesPage = named(() => import("../features/instances/InstancesPage"), "InstancesPage");
const InstanceDetail = named(
  () => import("../features/instance-detail/InstanceDetail"),
  "InstanceDetail",
);
const AccountsPage = named(() => import("../features/accounts/AccountsPage"), "AccountsPage");
const DownloadsPage = named(() => import("../features/downloads/DownloadsPage"), "DownloadsPage");
const ConsolePage = named(() => import("../features/console/ConsolePage"), "ConsolePage");
const SettingsPage = named(() => import("../features/settings/SettingsPage"), "SettingsPage");
const BrowsePage = named(() => import("../features/browse/BrowsePage"), "BrowsePage");
const CreateWizard = named(() => import("../features/instances/CreateWizard"), "CreateWizard");
const SkinsPage = lazy(() => import("../features/skins/SkinsPage"));
const FriendsPage = named(() => import("../features/friends/FriendsPage"), "FriendsPage");
const ModTogglePage = named(() => import("../features/modtoggle/ModTogglePage"), "ModTogglePage");
const SchematicsPage = named(
  () => import("../features/schematics/SchematicsPage"),
  "SchematicsPage",
);
const ServersPage = named(() => import("../features/servers/ServersPage"), "ServersPage");
const WhatsNewPage = named(() => import("../features/whatsnew/WhatsNewPage"), "WhatsNewPage");
const AdminPage = named(() => import("../features/admin/AdminPage"), "AdminPage");
const SupportPage = named(() => import("../features/support/SupportPanel"), "SupportPage");

/** In place of pages a local-only account cannot use (K82). */
function LocalLocked() {
  const { t } = useTranslation();
  const setView = useApp((s) => s.setView);
  return (
    <div className="mx-auto flex max-w-md flex-col items-center gap-3 py-16 text-center">
      <Lock size={30} className="text-muted" />
      <h1 className="font-display text-2xl font-bold">{t("auth.local.locked.title")}</h1>
      <p className="text-sm text-muted">{t("auth.local.locked.body")}</p>
      <Button size="sm" onClick={() => setView("settings")}>
        {t("auth.local.locked.settings")}
      </Button>
    </div>
  );
}

function Page({ view }: { view: View }) {
  switch (view) {
    case "home":
      return <HomePage />;
    case "instances":
      return <InstancesPage />;
    case "instance":
      return <InstanceDetail />;
    case "accounts":
      return <AccountsPage />;
    case "downloads":
      return <DownloadsPage />;
    case "console":
      return <ConsolePage />;
    case "settings":
      return <SettingsPage />;
    case "browse":
      return <BrowsePage />;
    case "skins":
      return <SkinsPage />;
    case "friends":
      return <FriendsPage />;
    case "modToggle":
      return <ModTogglePage />;
    case "schematics":
      return <SchematicsPage />;
    case "servers":
      return <ServersPage />;
    case "whatsNew":
      return <WhatsNewPage />;
    case "admin":
      return <AdminPage />;
    case "support":
      return <SupportPage />;
  }
}

const pageFallback = <Logo className="mx-auto mt-24 h-12 w-12 animate-pulse rounded-lg" />;

export function App() {
  const { t } = useTranslation();
  const { status, settings, view, notice, fatal, load, dismissNotice, wizardOpen } = useApp();
  const loadInstances = useInstances((s) => s.load);
  const loadAccounts = useAccounts((s) => s.load);
  const loadSkins = useSkins((s) => s.load);
  const checkUpdate = useUpdate((s) => s.check);
  useMobileHistory(IS_MOBILE);

  useEffect(() => {
    void load();
  }, [load]);

  // Once the backend is usable: subscribe to events, then load data.
  useEffect(() => {
    if (status !== "ready") return;
    let unlisten: (() => void) | undefined;
    let cancelled = false;
    void connectEvents().then((u) => {
      if (cancelled) u();
      else unlisten = u;
    });
    void loadInstances();
    void loadAccounts();
    void loadSkins();
    if (useApp.getState().settings?.checkUpdates) void checkUpdate();
    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, [status, loadInstances, loadAccounts, loadSkins, checkUpdate]);

  // mehburmc:// links from the library website (K112): the one the launcher
  // was started with, then each later one. Rust keeps it until taken, so it
  // also waits through the sign-in screen.
  useEffect(() => {
    if (status !== "ready") return;
    const take = () =>
      void ipc
        .takeDeepLink()
        .then((id) => id !== null && useApp.getState().openLibraryItem(id))
        .catch(() => {});
    let unlisten: (() => void) | undefined;
    let cancelled = false;
    void subscribeDeepLink(take).then((u) => {
      if (cancelled) u();
      else unlisten = u;
    });
    take();
    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, [status]);

  // MehburMC account (K73): saved state first (works offline), then the
  // server's view of rank and ban; re-checked every 5 minutes.
  const auth = useAuth((s) => s.status);
  const loadAuth = useAuth((s) => s.load);
  const usable = canUse(auth);
  const member = isMember(auth);
  const local = auth?.localAccount ?? false;
  useEffect(() => {
    if (status !== "ready") return;
    // Private MehburMC textures follow the server's grants (K74).
    const check = () =>
      loadAuth(true).then(async () => {
        if (!isMember(useAuth.getState().status)) return;
        if (await ipc.syncPrivateTextures().catch(() => false)) void loadSkins();
      });
    void loadAuth(false).then(check);
    const id = window.setInterval(() => void check(), 5 * 60_000);
    return () => window.clearInterval(id);
  }, [status, loadAuth, loadSkins]);

  // Friend list (unread badge) every 20 s once friends are on.
  const friendsStatus = useFriends((s) => s.status);
  const refreshFriends = useFriends((s) => s.refresh);
  useEffect(() => {
    if (status !== "ready" || !member) return;
    void friendsStatus();
    const id = window.setInterval(() => void refreshFriends(), 20_000);
    return () => window.clearInterval(id);
  }, [status, member, friendsStatus, refreshFriends]);

  // Şematikler menü öğesi (K113): açılışta, pencereye dönünce ve bir görev
  // (mod kurma/silme) bitince Litematica'lı profil var mı diye bakılır.
  const refreshSchematics = useSchematics((s) => s.refreshAvailable);
  useEffect(() => {
    if (status !== "ready") return;
    void refreshSchematics();
    const onFocus = () => void refreshSchematics();
    window.addEventListener("focus", onFocus);
    const finished = (tasks: Record<string, TaskInfo>) =>
      Object.values(tasks).filter((t) => !isActive(t)).length;
    const unsubscribe = useTasks.subscribe((s, prev) => {
      if (finished(s.tasks) > finished(prev.tasks)) void refreshSchematics();
    });
    return () => {
      window.removeEventListener("focus", onFocus);
      unsubscribe();
    };
  }, [status, refreshSchematics]);

  // Admine mesaj rozetleri (K101): cevaplar ve bekleyen konular dakikada bir.
  const refreshSupport = useSupport((s) => s.refreshUnread);
  useEffect(() => {
    if (status !== "ready" || !member) return;
    void refreshSupport();
    const id = window.setInterval(() => void refreshSupport(), 60_000);
    return () => window.clearInterval(id);
  }, [status, member, refreshSupport]);

  // Apply theme + language whenever settings change. A layout effect, so the
  // background (a child's effect) reads the new color.
  useLayoutEffect(() => {
    if (!settings) return;
    document.documentElement.dataset.accent = settings.accent;
    applyAccent(settings.accentColor);
    applyLanguage(settings.language);
  }, [settings]);

  return (
    <MotionConfig reducedMotion="user">
      <div
        className={`flex h-full flex-col overflow-hidden bg-bg ${IS_MOBILE ? "" : "border border-line"}`}
      >
        <TitleBar />

        {status === "loading" && (
          <div className="grid flex-1 place-items-center">
            <Logo className="h-20 w-20 animate-pulse rounded-xl" />
          </div>
        )}

        {status === "fatal" && fatal && (
          <div className="mx-auto flex max-w-2xl flex-1 flex-col justify-center gap-4 p-8">
            <h1 className="font-display text-3xl font-bold text-danger">{t("startup.title")}</h1>
            <p className="text-sm text-muted">{t("startup.hint")}</p>
            <ErrorNotice error={fatal} />
          </div>
        )}

        {status === "ready" && settings && !usable && (
          <div className="relative flex min-h-0 flex-1">
            {settings.backgroundEffects && (
              <NeonBackground accent={settings.accentColor ?? settings.accent} />
            )}
            {auth === null ? (
              <div className="grid flex-1 place-items-center">
                <Logo className="h-20 w-20 animate-pulse rounded-xl" />
              </div>
            ) : auth.signedIn ? (
              <BanScreen status={auth} />
            ) : (
              <AuthScreen status={auth} />
            )}
          </div>
        )}

        {status === "ready" && settings && usable && (
          <div className="relative flex min-h-0 flex-1">
            {settings.backgroundEffects && (
              <NeonBackground accent={settings.accentColor ?? settings.accent} />
            )}
            {!IS_MOBILE && <Sidebar />}
            <main
              className={`relative z-0 flex min-w-0 flex-1 flex-col overflow-y-auto ${IS_MOBILE ? "p-3" : "p-6"}`}
            >
              {notice && (
                <div className="mb-4">
                  <ErrorNotice error={notice} onDismiss={dismissNotice} />
                </div>
              )}
              <AnimatePresence mode="wait">
                <motion.div
                  key={view}
                  className="min-h-0 flex-1"
                  initial={{ opacity: 0, y: 8 }}
                  animate={{ opacity: 1, y: 0 }}
                  exit={{ opacity: 0, y: -8 }}
                  transition={{ duration: 0.16, ease: "easeOut" }}
                >
                  <Suspense fallback={pageFallback}>
                    {local && LOCAL_LOCKED.has(view) ? <LocalLocked /> : <Page view={view} />}
                  </Suspense>
                </motion.div>
              </AnimatePresence>
            </main>
            {wizardOpen && (
              <Suspense fallback={null}>
                <CreateWizard />
              </Suspense>
            )}
            <CrashDialog />
            {!local && <CallLayer />}
          </div>
        )}
        {status === "ready" && settings && usable && IS_MOBILE && <MobileNav />}
      </div>
    </MotionConfig>
  );
}
