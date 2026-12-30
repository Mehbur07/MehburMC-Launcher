import {
  Archive,
  ChevronDown,
  ChevronRight,
  FolderOpen,
  Globe,
  History,
  RefreshCw,
  Trash2,
} from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";

import { Badge, Button, ConfirmDialog, EmptyState, IconButton } from "../../components/ui";
import { openFolder } from "../../lib/actions";
import { formatBytes, formatDate } from "../../lib/format";
import { ipc, toErrorPayload } from "../../lib/ipc";
import type { Instance } from "../../lib/ipc/bindings/Instance";
import type { WorldBackup } from "../../lib/ipc/bindings/WorldBackup";
import type { WorldEntry } from "../../lib/ipc/bindings/WorldEntry";
import { useApp } from "../../stores/app";
import { activeTaskFor, useTasks } from "../../stores/tasks";

const notify = (e: unknown) => useApp.setState({ notice: toErrorPayload(e) });

type Pending =
  | { action: "deleteWorld"; world: WorldEntry }
  | { action: "restore"; world: WorldEntry; backup: WorldBackup }
  | { action: "deleteBackup"; world: WorldEntry; backup: WorldBackup };

/** Worlds of an instance and their backups (K114). */
export function WorldsTab({ inst }: { inst: Instance }) {
  const { t, i18n } = useTranslation();
  const autoBackup = useApp((s) => s.settings?.autoBackup ?? true);
  const playing = useTasks((s) => !!activeTaskFor(s.tasks, inst.id));
  const [worlds, setWorlds] = useState<WorldEntry[] | null>(null);
  const [expanded, setExpanded] = useState<Set<string>>(new Set());
  const [working, setWorking] = useState<{ world: string; text: string } | null>(null);
  const [done, setDone] = useState<string | null>(null);
  const [pending, setPending] = useState<Pending | null>(null);
  const [backupFirst, setBackupFirst] = useState(true);
  const request = useRef(0);

  const refresh = useCallback(async () => {
    const mine = ++request.current;
    try {
      const list = await ipc.listWorlds(inst.id);
      if (mine === request.current) setWorlds(list);
    } catch (e) {
      if (mine !== request.current) return;
      setWorlds((old) => old ?? []);
      notify(e);
    }
  }, [inst.id]);
  // Starting a game makes backups, playing changes the worlds.
  useEffect(() => void refresh(), [refresh, playing]);

  const run = async (world: string, text: string, job: () => Promise<unknown>, ok: string) => {
    setWorking({ world, text });
    setDone(null);
    try {
      await job();
      setDone(ok);
    } catch (e) {
      notify(e);
    }
    await refresh();
    setWorking(null);
  };

  const backup = (world: string) =>
    run(
      world,
      t("worlds.backingUp"),
      () => ipc.backupWorld(inst.id, world),
      t("worlds.backedUp", { name: world }),
    );

  const confirm = (p: Pending) => {
    const name = p.world.name;
    if (p.action === "restore") {
      return run(
        name,
        t("worlds.restoring"),
        () => ipc.restoreWorld(inst.id, p.backup.id),
        t("worlds.restored", { name }),
      );
    }
    if (p.action === "deleteBackup") {
      return run(
        name,
        t("worlds.deleting"),
        () => ipc.deleteBackup(inst.id, p.backup.id),
        t("worlds.backupDeleted"),
      );
    }
    return run(
      name,
      t(backupFirst ? "worlds.backingUp" : "worlds.deleting"),
      () => ipc.deleteWorld(inst.id, name, backupFirst),
      t(backupFirst ? "worlds.deletedWithBackup" : "worlds.deleted", { name }),
    );
  };

  const toggle = (name: string) =>
    setExpanded((s) => {
      const next = new Set(s);
      if (!next.delete(name)) next.add(name);
      return next;
    });

  const locked = playing || working !== null;
  const date = (secs: number) => formatDate(secs, i18n.language);

  return (
    <div className="flex flex-col gap-3">
      <div className="flex items-center justify-between gap-4">
        <span className="text-sm text-muted">
          {t("worlds.count", { count: worlds?.filter((w) => w.exists).length ?? 0 })}
        </span>
        <div className="flex gap-2">
          <Button size="sm" variant="ghost" onClick={() => void refresh()}>
            <RefreshCw size={14} />
            {t("common.refresh")}
          </Button>
          <Button size="sm" onClick={() => void openFolder(inst.id, "saves")}>
            <FolderOpen size={14} />
            {t("instances.openFolder")}
          </Button>
        </div>
      </div>

      <p className="text-xs text-muted">
        {t(playing ? "worlds.playing" : autoBackup ? "worlds.autoOn" : "worlds.autoOff")}
      </p>
      {done && (
        <p role="status" className="text-sm text-success">
          {done}
        </p>
      )}

      {worlds?.length === 0 && <EmptyState icon={<Globe size={30} />} title={t("worlds.empty")} />}

      {worlds && worlds.length > 0 && (
        <ul className="divide-y divide-line overflow-hidden rounded-md border border-line bg-surface-1/80">
          {worlds.map((w) => {
            const open = expanded.has(w.name);
            return (
              <li key={w.name} className="px-4 py-2.5">
                <div className="flex items-center gap-3">
                  <div className="min-w-0 flex-1">
                    <div className="flex items-center gap-2">
                      <span
                        className={`truncate text-sm font-medium ${w.exists ? "" : "text-muted"}`}
                        title={w.name}
                      >
                        {w.name}
                      </span>
                      {!w.exists && <Badge tone="warn">{t("worlds.gone")}</Badge>}
                      {w.tooBigForAuto && autoBackup && (
                        <span title={t("worlds.tooBigHint")}>
                          <Badge tone="warn">{t("worlds.tooBig")}</Badge>
                        </span>
                      )}
                    </div>
                    <div className="text-xs text-muted">
                      {working?.world === w.name
                        ? working.text
                        : `${formatBytes(w.size)} · ${date(w.modified)}`}
                    </div>
                  </div>
                  {w.backups.length > 0 ? (
                    <Button
                      size="sm"
                      variant="ghost"
                      aria-expanded={open}
                      onClick={() => toggle(w.name)}
                    >
                      {open ? <ChevronDown size={14} /> : <ChevronRight size={14} />}
                      {t("worlds.backups", { count: w.backups.length })}
                    </Button>
                  ) : (
                    <span className="text-xs text-muted">{t("worlds.noBackups")}</span>
                  )}
                  {w.exists && (
                    <>
                      <Button
                        size="sm"
                        disabled={locked}
                        aria-label={t("worlds.backupNamed", { name: w.name })}
                        onClick={() => void backup(w.name)}
                      >
                        <Archive size={14} />
                        {t("worlds.backup")}
                      </Button>
                      <IconButton
                        label={t("worlds.deleteNamed", { name: w.name })}
                        disabled={locked}
                        onClick={() => {
                          setBackupFirst(true);
                          setPending({ action: "deleteWorld", world: w });
                        }}
                        className="hover:text-danger"
                      >
                        <Trash2 size={15} />
                      </IconButton>
                    </>
                  )}
                </div>

                {open && w.backups.length > 0 && (
                  <ul className="mt-2 flex flex-col gap-1 border-l border-line pl-4">
                    {w.backups.map((b) => (
                      <li key={b.id} className="flex items-center gap-3 py-1">
                        <div className="flex min-w-0 flex-1 flex-wrap items-center gap-2 text-sm">
                          <span>{date(b.createdAt)}</span>
                          <Badge tone={b.kind === "manual" ? "accent" : "neutral"}>
                            {t(`worlds.kind.${b.kind}`)}
                          </Badge>
                          <span className="text-xs text-muted">{formatBytes(b.size)}</span>
                        </div>
                        <Button
                          size="sm"
                          disabled={locked}
                          onClick={() => setPending({ action: "restore", world: w, backup: b })}
                        >
                          <History size={14} />
                          {t("worlds.restore")}
                        </Button>
                        <IconButton
                          label={t("worlds.deleteBackup")}
                          disabled={working !== null}
                          onClick={() =>
                            setPending({ action: "deleteBackup", world: w, backup: b })
                          }
                          className="hover:text-danger"
                        >
                          <Trash2 size={15} />
                        </IconButton>
                      </li>
                    ))}
                  </ul>
                )}
              </li>
            );
          })}
        </ul>
      )}

      {pending && (
        <ConfirmDialog
          open
          title={t(`worlds.confirm.${pending.action}.title`)}
          message={
            <div className="flex flex-col gap-3">
              <p>
                {t(
                  pending.action === "restore" && !pending.world.exists
                    ? "worlds.confirm.restore.bodyGone"
                    : `worlds.confirm.${pending.action}.body`,
                  {
                    name: pending.world.name,
                    date: pending.action === "deleteWorld" ? "" : date(pending.backup.createdAt),
                  },
                )}
              </p>
              {pending.action === "deleteWorld" && (
                <>
                  <label className="flex items-center gap-2 text-fg">
                    <input
                      type="checkbox"
                      checked={backupFirst}
                      onChange={(e) => setBackupFirst(e.target.checked)}
                      className="accent-[var(--mc-accent)]"
                    />
                    {t("worlds.backupFirst", { size: formatBytes(pending.world.size) })}
                  </label>
                  {!backupFirst && (
                    <p className="text-danger">
                      {t(
                        pending.world.backups.length > 0
                          ? "worlds.deleteKeepsOld"
                          : "worlds.deleteForever",
                      )}
                    </p>
                  )}
                </>
              )}
            </div>
          }
          confirmLabel={t(pending.action === "restore" ? "worlds.restore" : "common.delete")}
          danger={pending.action !== "restore"}
          onConfirm={() => void confirm(pending)}
          onClose={() => setPending(null)}
        />
      )}
    </div>
  );
}
