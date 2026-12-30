import { LogOut, RefreshCw, ShieldCheck } from "lucide-react";
import { useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";

import { Badge, Button, ConfirmDialog, Toggle } from "../../components/ui";
import type { Language } from "../../lib/ipc/bindings/Language";
import type { LaunchBehavior } from "../../lib/ipc/bindings/LaunchBehavior";
import { IS_MOBILE } from "../../lib/platform";
import { useApp } from "../../stores/app";
import { useAuth } from "../../stores/auth";
import { useUpdate } from "../../stores/update";
import { AccentSetting } from "./AccentSetting";
import { DataFolderSection } from "./DataFolderSection";
import { PhoneSection } from "./PhoneSection";
import { VoiceSection } from "./VoiceSection";

export function SettingsPage() {
  const { t } = useTranslation();
  const settings = useApp((s) => s.settings);
  const boot = useApp((s) => s.boot);
  const update = useApp((s) => s.updateSettings);
  const upd = useUpdate();
  const auth = useAuth((s) => s.status);

  if (!settings || !boot) return null;

  return (
    <div className="mx-auto flex max-w-3xl flex-col gap-6 pb-8">
      <h1 className="font-display text-3xl font-bold tracking-wide">{t("settings.title")}</h1>

      <AccountSection />

      <Section title={t("settings.appearance")}>
        <Row label={t("settings.language")}>
          <select
            value={settings.language}
            onChange={(e) => void update({ language: e.target.value as Language })}
            className="rounded-md border border-line bg-surface-2 px-3 py-2 text-sm focus:border-accent"
          >
            <option value="system">{t("settings.languageSystem")}</option>
            <option value="tr">Türkçe</option>
            <option value="en">English</option>
          </select>
        </Row>

        <AccentSetting />

        <Row label={t("settings.backgroundEffects")} hint={t("settings.backgroundEffectsHint")}>
          <Toggle
            checked={settings.backgroundEffects}
            onChange={(v) => void update({ backgroundEffects: v })}
            label={t("settings.backgroundEffects")}
          />
        </Row>
      </Section>

      <Section title={t("settings.game")}>
        {/* Telefonda launcher penceresi oyunla birlikte kalır; bu seçenek anlamsız. */}
        {!IS_MOBILE && (
          <Row label={t("settings.launchBehavior")} hint={t("settings.launchBehaviorHint")}>
            <select
              value={settings.launchBehavior}
              onChange={(e) => void update({ launchBehavior: e.target.value as LaunchBehavior })}
              className="rounded-md border border-line bg-surface-2 px-3 py-2 text-sm focus:border-accent"
            >
              {(["minimize", "close", "closeReopen", "keepOpen"] as const).map((b) => (
                <option key={b} value={b}>
                  {t(`settings.launch.${b}`)}
                </option>
              ))}
            </select>
          </Row>
        )}
        <Row
          label={t("settings.defaultMemory")}
          hint={t("settings.defaultMemoryHint", {
            gb: (settings.defaultMemoryMb / 1024).toFixed(1),
          })}
        >
          <input
            type="range"
            min={1024}
            max={16384}
            step={512}
            value={Math.min(settings.defaultMemoryMb, 16384)}
            onChange={(e) => void update({ defaultMemoryMb: Number(e.target.value) })}
            aria-label={t("settings.defaultMemory")}
            className="w-48 accent-[var(--mc-accent)]"
          />
        </Row>
        <Row label={t("settings.autoBackup")} hint={t("settings.autoBackupHint")}>
          <Toggle
            checked={settings.autoBackup}
            onChange={(v) => void update({ autoBackup: v })}
            label={t("settings.autoBackup")}
          />
        </Row>
        <Row label={t("settings.backupKeep")} hint={t("settings.backupKeepHint")}>
          <select
            value={settings.backupKeep}
            onChange={(e) => void update({ backupKeep: Number(e.target.value) })}
            aria-label={t("settings.backupKeep")}
            className="rounded-md border border-line bg-surface-2 px-3 py-2 text-sm focus:border-accent"
          >
            {Array.from({ length: 10 }, (_, i) => i + 1).map((n) => (
              <option key={n} value={n}>
                {n}
              </option>
            ))}
          </select>
        </Row>
        <Row label={t("settings.concurrency")} hint={t("settings.concurrencyHint")}>
          <input
            type="number"
            min={1}
            max={32}
            value={settings.downloadConcurrency}
            onChange={(e) => {
              const v = Math.round(Number(e.target.value));
              if (v >= 1 && v <= 32) void update({ downloadConcurrency: v });
            }}
            aria-label={t("settings.concurrency")}
            className="w-20 rounded-md border border-line bg-surface-2 px-3 py-2 text-sm focus:border-accent"
          />
        </Row>
      </Section>

      {IS_MOBILE && (
        <Section title={t("settings.phone.title")}>
          <PhoneSection />
        </Section>
      )}

      {!(auth?.localAccount ?? false) && (
        <Section title={t("settings.voice.title")}>
          <VoiceSection />
        </Section>
      )}

      {!(auth?.localAccount ?? false) && (
        <Section title={t("nav.friends")}>
          <Row label={t("settings.shareActivity")} hint={t("settings.shareActivityHint")}>
            <Toggle
              checked={settings.shareActivity}
              // Turning it back on later must not share the server again unasked.
              onChange={(v) =>
                void update(
                  v ? { shareActivity: true } : { shareActivity: false, shareServer: false },
                )
              }
              label={t("settings.shareActivity")}
            />
          </Row>
          <Row label={t("settings.shareServer")} hint={t("settings.shareServerHint")}>
            <Toggle
              checked={settings.shareActivity && settings.shareServer}
              disabled={!settings.shareActivity}
              onChange={(v) => void update({ shareServer: v })}
              label={t("settings.shareServer")}
            />
          </Row>
        </Section>
      )}

      <Section title={t("settings.dataFolder")}>
        <DataFolderSection />
      </Section>

      <Section title={t("settings.advanced")}>
        <Row label={t("settings.debugLogging")} hint={t("settings.debugLoggingHint")}>
          <Toggle
            checked={settings.debugLogging}
            onChange={(v) => void update({ debugLogging: v })}
            label={t("settings.debugLogging")}
          />
        </Row>
      </Section>

      <Section title={t("settings.about")}>
        <div className="flex flex-col gap-2 py-3 text-sm">
          <span>
            {boot.appName} · {t("settings.version", { version: boot.version })}
          </span>
          <span className="inline-flex items-center gap-2 text-muted">
            <ShieldCheck size={16} className="text-success" />
            {t("settings.telemetry")}
          </span>
        </div>
        <Row label={t("update.auto")} hint={t("update.autoHint")}>
          <Toggle
            checked={settings.checkUpdates}
            onChange={(v) => void update({ checkUpdates: v })}
            label={t("update.auto")}
          />
        </Row>
        <div className="flex flex-wrap items-center gap-3 py-3 text-sm">
          <Button size="sm" disabled={upd.checking} onClick={() => void upd.check()}>
            <RefreshCw size={13} className={upd.checking ? "animate-spin" : ""} />
            {t("update.checkNow")}
          </Button>
          {upd.info && (
            <span className={upd.info.status === "available" ? "text-accent" : "text-muted"}>
              {t(`update.status.${upd.info.status}`, { version: upd.info.version ?? "" })}
            </span>
          )}
          {upd.info?.status === "available" && (
            <Button
              size="sm"
              variant="primary"
              disabled={upd.installing !== null}
              onClick={() => void upd.install()}
            >
              {t("update.install")}
            </Button>
          )}
        </div>
      </Section>
      <SignOutButton />
    </div>
  );
}

function Section({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="rounded-lg border border-line bg-surface-1/80 px-5 py-3 backdrop-blur">
      <h2 className="border-b border-line pb-2 font-display text-sm font-semibold tracking-[0.15em] text-accent uppercase">
        {title}
      </h2>
      <div className="divide-y divide-line">{children}</div>
    </section>
  );
}

/** The MehburMC account the launcher is signed in with (K73). */
function AccountSection() {
  const { t } = useTranslation();
  const auth = useAuth((s) => s.status);
  if (auth?.localAccount) {
    return (
      <Section title={t("settings.account.title")}>
        <Row label={t("auth.local.name")} hint={t("auth.local.settingsHint")}>
          {null}
        </Row>
      </Section>
    );
  }
  if (!auth?.signedIn) return null;
  return (
    <Section title={t("settings.account.title")}>
      <Row label={auth.email ?? ""} hint={t("settings.account.hint")}>
        {auth.rank > 0 && <Badge tone="accent">{t(`admin.rank.${auth.rank}`)}</Badge>}
      </Row>
    </Section>
  );
}

/** Red "Sign out" at the very bottom of Settings (email or offline account). */
function SignOutButton() {
  const { t } = useTranslation();
  const auth = useAuth((s) => s.status);
  const signOut = useAuth((s) => s.signOut);
  const [confirm, setConfirm] = useState(false);
  if (!auth?.signedIn && !auth?.localAccount) return null;
  const local = auth.localAccount;
  return (
    <div className="flex justify-end border-t border-line pt-5">
      <Button variant="neonDanger" onClick={() => setConfirm(true)}>
        <LogOut size={14} />
        {t("auth.signOut")}
      </Button>
      <ConfirmDialog
        open={confirm}
        danger
        title={local ? t("auth.local.signOutTitle") : t("settings.account.signOutTitle")}
        message={local ? t("auth.local.signOutMessage") : t("settings.account.signOutMessage")}
        confirmLabel={t("auth.signOut")}
        onClose={() => setConfirm(false)}
        onConfirm={() => void signOut()}
      />
    </div>
  );
}

function Row({ label, hint, children }: { label: string; hint?: string; children: ReactNode }) {
  return (
    <div className="flex items-center justify-between gap-6 py-3 mobile:flex-wrap mobile:gap-x-4 mobile:gap-y-2 mobile:[&>*:last-child]:ml-auto">
      <div>
        <div className="text-sm font-medium">{label}</div>
        {hint && <div className="mt-0.5 text-xs text-muted">{hint}</div>}
      </div>
      {children}
    </div>
  );
}
