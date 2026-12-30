import { Check, Download, Power, Undo2 } from "lucide-react";
import { useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";

import { Button } from "../../components/ui";
import { ipc, toErrorPayload } from "../../lib/ipc";
import type { CrashInfo } from "../../lib/ipc/bindings/CrashInfo";
import type { ErrorPayload } from "../../lib/ipc/bindings/ErrorPayload";
import type { MissingMod } from "../../lib/ipc/bindings/MissingMod";
import type { SuspectMod } from "../../lib/ipc/bindings/SuspectMod";

type RowState =
  | { step: "busy" }
  | { step: "done"; text: string; undo?: () => Promise<unknown> }
  | { step: "failed"; error: ErrorPayload };

/** One-click fixes for a crash (K115). Nothing changes without a click. */
export function CrashFixes({
  info,
  onFixed,
}: {
  info: CrashInfo;
  /** Whether any fix is in place now (undoing the only one clears it). */
  onFixed: (fixed: boolean) => void;
}) {
  const { t } = useTranslation();
  const [rows, setRows] = useState<Record<string, RowState | undefined>>({});
  const { missing, suspects } = info.fixes;
  if (missing.length + suspects.length === 0) return null;

  // The backend changes one thing at a time per instance.
  const busy = Object.values(rows).some((r) => r?.step === "busy");
  const set = (key: string, state: RowState | undefined) =>
    setRows((r) => ({ ...r, [key]: state }));

  const run = async (key: string, job: () => Promise<RowState | undefined>) => {
    const others = Object.entries(rows)
      .filter(([k]) => k !== key)
      .map(([, r]) => r);
    set(key, { step: "busy" });
    try {
      const state = await job();
      set(key, state);
      // One row changes at a time, so the other rows are still current.
      onFixed([state, ...others].some((r) => r?.step === "done"));
    } catch (e) {
      set(key, { step: "failed", error: toErrorPayload(e) });
    }
  };
  const mod = (file: string, enabled: boolean) =>
    ipc.setContentEnabled(info.instanceId, "mods", [file], enabled);

  const install = (m: MissingMod) =>
    run(m.id, async () => {
      if (m.disabledFile) {
        await mod(m.disabledFile, true);
        return { step: "done", text: t("crash.quick.enabled", { name: m.id }) };
      }
      const r = await ipc.installMissingMod(info.instanceId, m.id);
      return {
        step: "done",
        text:
          r.installed.length > 0
            ? t("crash.quick.installed", { name: r.title, files: r.installed.join(", ") })
            : t("crash.quick.present", { name: r.title }),
      };
    });

  const disable = (s: SuspectMod) =>
    run(s.file, async () => {
      await mod(s.file, false);
      return {
        step: "done",
        text: t("crash.quick.disabled", { name: s.name }),
        undo: () => mod(`${s.file}.disabled`, true),
      };
    });

  const row = (key: string, title: string, hint: ReactNode, action: ReactNode) => {
    const state = rows[key];
    return (
      <li key={key} className="flex items-center gap-3 py-2">
        <div className="min-w-0 flex-1">
          <div className="truncate text-sm font-medium" title={title}>
            {title}
          </div>
          {state?.step === "done" ? (
            <p role="status" className="flex items-center gap-1 text-xs text-success">
              <Check size={13} className="shrink-0" />
              <span className="min-w-0 break-words">{state.text}</span>
            </p>
          ) : state?.step === "failed" ? (
            <p role="alert" className="text-xs text-danger">
              {t(`errors.${state.error.code}`, {
                ...state.error.params,
                defaultValue: state.error.detail,
              })}
            </p>
          ) : (
            <div className="text-xs text-muted">{hint}</div>
          )}
        </div>
        {state?.step !== "done"
          ? action
          : state.undo && (
              <Button
                size="sm"
                variant="ghost"
                disabled={busy}
                onClick={() =>
                  void run(key, async () => {
                    await state.undo?.();
                    return undefined;
                  })
                }
              >
                <Undo2 size={14} />
                {t("crash.quick.undo")}
              </Button>
            )}
      </li>
    );
  };

  return (
    <section className="rounded-md border border-accent/40 bg-accent/5 px-4 py-2">
      <h3 className="pt-1 font-display text-sm font-semibold tracking-wide text-accent">
        {t("crash.quick.title")}
      </h3>
      <ul className="divide-y divide-line">
        {missing.map((m) =>
          row(
            m.id,
            t("crash.quick.missing", { id: m.id }),
            <>
              {m.neededBy && t("crash.quick.neededBy", { name: m.neededBy })}
              {m.disabledFile && ` ${t("crash.quick.isOff")}`}
            </>,
            <Button size="sm" disabled={busy} onClick={() => void install(m)}>
              {m.disabledFile ? <Power size={14} /> : <Download size={14} />}
              {rows[m.id]?.step === "busy"
                ? t(m.disabledFile ? "crash.quick.working" : "crash.quick.installing")
                : t(m.disabledFile ? "crash.quick.enable" : "crash.quick.install")}
            </Button>,
          ),
        )}
        {suspects.map((s) =>
          row(
            s.file,
            s.name,
            <>
              <span className="break-all">{s.file}</span>
              {s.neededBy.length > 0 && (
                <span className="block text-warn">
                  {t("crash.quick.breaks", { names: s.neededBy.join(", ") })}
                </span>
              )}
            </>,
            <Button size="sm" variant="danger" disabled={busy} onClick={() => void disable(s)}>
              <Power size={14} />
              {t("crash.quick.disable")}
            </Button>,
          ),
        )}
      </ul>
    </section>
  );
}
