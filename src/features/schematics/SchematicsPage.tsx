import { Box, CircleHelp, FolderOpen } from "lucide-react";
import { useCallback, useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";

import { Button, EmptyState } from "../../components/ui";
import { ipc, toErrorPayload } from "../../lib/ipc";
import type { SchematicDetails } from "../../lib/ipc/bindings/SchematicDetails";
import type { SchematicEntry } from "../../lib/ipc/bindings/SchematicEntry";
import type { SchematicProfile } from "../../lib/ipc/bindings/SchematicProfile";
import { useApp } from "../../stores/app";
import { HowToDialog } from "./HowToDialog";
import { InfoTab } from "./InfoTab";
import { MaterialsTab } from "./MaterialsTab";
import { SchematicList } from "./SchematicList";
import { SchematicViewer } from "./SchematicViewer";

type Tab = "materials" | "info";

const notify = (e: unknown) => useApp.setState({ notice: toErrorPayload(e) });
const keyOf = (e: SchematicEntry) => `${e.instanceId}/${e.path}`;

/** Şematikler (K113): Litematica ile kaydedilen yapılar, 3D önizleme ve malzemeler. */
export function SchematicsPage() {
  const { t, i18n } = useTranslation();
  const [profiles, setProfiles] = useState<SchematicProfile[] | null>(null);
  const [filter, setFilter] = useState<string | null>(null);
  const [selectedKey, setSelectedKey] = useState<string | null>(null);
  const [details, setDetails] = useState<SchematicDetails | null>(null);
  const [tab, setTab] = useState<Tab>("materials");
  const [howTo, setHowTo] = useState(false);

  const load = useCallback(async () => {
    try {
      setProfiles(await ipc.listSchematics());
    } catch (e) {
      setProfiles((p) => p ?? []);
      notify(e);
    }
  }, []);

  // Oyunda yeni bir şematik kaydedip launcher'a dönünce liste tazelenir.
  useEffect(() => {
    void load();
    const onFocus = () => void load();
    window.addEventListener("focus", onFocus);
    return () => window.removeEventListener("focus", onFocus);
  }, [load]);

  const entries = useMemo(
    () =>
      (profiles ?? [])
        .filter((p) => filter === null || p.instanceId === filter)
        .flatMap((p) => p.schematics)
        .sort((a, b) => b.modifiedMs - a.modifiedMs),
    [profiles, filter],
  );
  const selected = entries.find((e) => keyOf(e) === selectedKey) ?? entries[0] ?? null;
  const profileName = (id: string) => profiles?.find((p) => p.instanceId === id)?.name ?? id;
  const lang = i18n.resolvedLanguage ?? i18n.language;

  const selInstance = selected?.instanceId ?? null;
  const selPath = selected?.path ?? null;
  const selBroken = selected?.error != null;
  useEffect(() => {
    setDetails(null);
    if (!selInstance || !selPath || selBroken) return;
    let cancelled = false;
    ipc
      .schematicDetails(selInstance, selPath, lang)
      .then((d) => !cancelled && setDetails(d))
      .catch((e) => !cancelled && notify(e));
    return () => {
      cancelled = true;
    };
  }, [selInstance, selPath, selBroken, lang]);

  const openFolder = () => {
    if (selInstance) ipc.openSchematicsFolder(selInstance).catch(notify);
  };

  return (
    <div className="flex h-full min-h-0 flex-col gap-4">
      <div className="flex flex-wrap items-end justify-between gap-3">
        <div>
          <h1 className="font-display text-3xl font-bold tracking-wide">{t("schematics.title")}</h1>
          <p className="mt-1 text-sm text-muted">{t("schematics.subtitle")}</p>
        </div>
        <Button onClick={() => setHowTo(true)}>
          <CircleHelp size={16} />
          {t("schematics.howTo")}
        </Button>
      </div>

      {profiles && profiles.length > 1 && (
        <div className="flex flex-wrap gap-2">
          {[null, ...profiles.map((p) => p.instanceId)].map((id) => (
            <button
              key={id ?? "all"}
              type="button"
              onClick={() => setFilter(id)}
              aria-pressed={filter === id}
              className={`rounded-full border px-3 py-1 text-xs font-semibold transition-colors ${
                filter === id
                  ? "border-accent/60 bg-accent/10 text-accent"
                  : "border-line bg-surface-2 text-muted hover:text-fg"
              }`}
            >
              {id === null ? t("schematics.allProfiles") : profileName(id)}
            </button>
          ))}
        </div>
      )}

      {profiles !== null && entries.length === 0 ? (
        <EmptyState icon={<Box size={36} />} title={t("schematics.empty")}>
          <p>{t("schematics.emptyHint")}</p>
          <Button className="mt-4" onClick={() => setHowTo(true)}>
            <CircleHelp size={16} />
            {t("schematics.howTo")}
          </Button>
        </EmptyState>
      ) : (
        <div className="flex min-h-0 flex-1 gap-4">
          <SchematicList
            entries={entries}
            selectedKey={selected ? keyOf(selected) : null}
            onSelect={(e) => setSelectedKey(keyOf(e))}
            profileName={profiles && profiles.length > 1 ? profileName : undefined}
          />
          {selected && (
            <div className="flex min-w-0 flex-1 flex-col gap-3">
              {selBroken ? (
                <div className="rounded-lg border border-warn/40 bg-warn/10 p-4 text-sm">
                  {t("schematics.unreadable")}
                </div>
              ) : (
                <SchematicViewer instanceId={selected.instanceId} path={selected.path} />
              )}
              <div className="flex items-center justify-between gap-2">
                <div role="tablist" className="flex gap-2">
                  {(["materials", "info"] as Tab[]).map((k) => (
                    <button
                      key={k}
                      type="button"
                      role="tab"
                      aria-selected={tab === k}
                      onClick={() => setTab(k)}
                      className={`rounded-full border px-3 py-1 text-xs font-semibold ${
                        tab === k
                          ? "border-accent/60 bg-accent/10 text-accent"
                          : "border-line bg-surface-2 text-muted hover:text-fg"
                      }`}
                    >
                      {t(`schematics.tabs.${k}`)}
                    </button>
                  ))}
                </div>
                <Button size="sm" onClick={openFolder}>
                  <FolderOpen size={14} />
                  {t("schematics.openFolder")}
                </Button>
              </div>
              <div className="min-h-0 flex-[2] basis-0 overflow-y-auto pr-1">
                {tab === "materials" ? (
                  !selBroken && <MaterialsTab details={details} />
                ) : (
                  <InfoTab
                    entry={details?.entry ?? selected}
                    profile={profileName(selected.instanceId)}
                  />
                )}
              </div>
            </div>
          )}
        </div>
      )}

      <HowToDialog open={howTo} onClose={() => setHowTo(false)} />
    </div>
  );
}
