import { AlertTriangle, Gamepad2, Play, Server } from "lucide-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";

import { Button, Field, Modal } from "../../components/ui";
import type { Friend } from "../../lib/ipc/bindings/Friend";
import type { FriendActivity } from "../../lib/ipc/bindings/FriendActivity";
import type { Instance } from "../../lib/ipc/bindings/Instance";
import { selectedAccount, useAccounts } from "../../stores/accounts";
import { useApp } from "../../stores/app";
import { friendName } from "../../stores/friends";
import { selectedInstance, useInstances } from "../../stores/instances";
import { useServers } from "../../stores/servers";
import { playBlocked, useTasks } from "../../stores/tasks";
import { loaderLabel } from "../instances/loaderLabels";

/** `1.21.1 · Fabric`; vanilla needs no loader name. */
const gameLabel = (version: string, loader: FriendActivity["loader"]) =>
  loader === "vanilla" ? version : `${version} · ${loaderLabel(loader)}`;

/** Second line under a friend's name: what they play and where (K116). */
export function ActivityLine({ activity }: { activity: FriendActivity }) {
  const { t } = useTranslation();
  const game = t("friends.activity.playing", {
    game: gameLabel(activity.mcVersion, activity.loader),
  });
  return (
    <span className="flex min-w-0 flex-col text-[11px] font-normal text-muted">
      <span className="flex items-center gap-1" title={game}>
        <Gamepad2 size={11} className="shrink-0 text-success" aria-hidden />
        <span className="truncate">{game}</span>
      </span>
      {activity.server && (
        <span className="flex items-center gap-1" title={activity.server}>
          <Server size={11} className="shrink-0" aria-hidden />
          <span className="truncate font-mono">{activity.server}</span>
        </span>
      )}
    </span>
  );
}

/** The profile most likely to get in: same version and loader, then version. */
function bestProfile(instances: Instance[], a: FriendActivity, selected: Instance | null) {
  const sameVersion = instances.filter((i) => i.mcVersion === a.mcVersion);
  return (
    sameVersion.find((i) => i.loader.kind === a.loader) ??
    sameVersion[0] ??
    selected ??
    instances[0] ??
    null
  );
}

/**
 * "Join": shows the address and asks before connecting. `activity` is what
 * the friend played when the dialog opened, so a refresh in the background
 * cannot swap the address the user is looking at.
 */
export function JoinFriendDialog({
  friend,
  activity,
  onClose,
}: {
  friend: Friend;
  activity: FriendActivity & { server: string };
  onClose: () => void;
}) {
  const { t } = useTranslation();
  const instances = useInstances((s) => s.instances);
  const selected = useInstances(selectedInstance);
  const join = useServers((s) => s.join);
  const setView = useApp((s) => s.setView);
  const account = useAccounts(selectedAccount);
  const [picked, setPicked] = useState(() => bestProfile(instances, activity, selected)?.id ?? "");
  const [starting, setStarting] = useState(false);
  const inst = instances.find((i) => i.id === picked) ?? null;
  const busy = useTasks((s) => playBlocked(s.tasks, inst?.id ?? null, account?.name ?? null));

  const theirs = gameLabel(activity.mcVersion, activity.loader);
  const mine = inst ? gameLabel(inst.mcVersion, inst.loader.kind) : "";
  const warning = !inst
    ? null
    : inst.mcVersion !== activity.mcVersion
      ? "versionDiffers"
      : inst.loader.kind !== activity.loader
        ? "loaderDiffers"
        : null;

  const go = async () => {
    if (!inst) return;
    setStarting(true);
    const ok = await join(inst.id, activity.server);
    setStarting(false);
    onClose();
    if (ok) setView("home");
  };

  return (
    <Modal
      open
      onClose={onClose}
      title={t("friends.activity.joinTitle", { name: friendName(friend) })}
      footer={
        <>
          <Button variant="ghost" onClick={onClose}>
            {t("common.cancel")}
          </Button>
          <Button variant="primary" disabled={!inst || busy || starting} onClick={() => void go()}>
            <Play size={14} />
            {busy ? t("servers.running") : t("friends.activity.joinConfirm")}
          </Button>
        </>
      }
    >
      <div className="flex flex-col gap-4 text-sm">
        <div>
          <div className="mb-1 text-xs text-muted">{t("friends.activity.address")}</div>
          <div
            data-selectable
            className="rounded-md border border-line bg-surface-2 px-3 py-2 font-mono break-all"
          >
            {activity.server}
          </div>
          <p className="mt-1.5 text-xs text-muted">{t("friends.activity.trust")}</p>
        </div>
        {instances.length === 0 ? (
          <p className="text-warn">{t("servers.noInstances")}</p>
        ) : (
          <Field label={t("friends.activity.profile")}>
            <select
              value={picked}
              onChange={(e) => setPicked(e.target.value)}
              className="w-full rounded-md border border-line bg-surface-2 px-3 py-2 text-sm focus:border-accent focus:outline-none"
            >
              {instances.map((i) => (
                <option key={i.id} value={i.id}>
                  {i.name} ({gameLabel(i.mcVersion, i.loader.kind)})
                </option>
              ))}
            </select>
          </Field>
        )}
        {warning && (
          <p role="status" className="flex items-start gap-2 text-xs text-warn">
            <AlertTriangle size={14} className="mt-0.5 shrink-0" aria-hidden />
            {t(`friends.activity.${warning}`, { theirs, mine })}
          </p>
        )}
      </div>
    </Modal>
  );
}
