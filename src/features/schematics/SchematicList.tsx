import { Box, TriangleAlert } from "lucide-react";
import { useTranslation } from "react-i18next";

import type { SchematicEntry } from "../../lib/ipc/bindings/SchematicEntry";

/** Sol taraftaki şematik listesi (yerleşim A). */
export function SchematicList({
  entries,
  selectedKey,
  onSelect,
  profileName,
}: {
  entries: SchematicEntry[];
  selectedKey: string | null;
  onSelect: (e: SchematicEntry) => void;
  /** Birden fazla profil varsa satırda profil adı da yazar. */
  profileName?: (instanceId: string) => string;
}) {
  const { t } = useTranslation();
  return (
    <ul
      aria-label={t("schematics.list")}
      className="flex w-64 shrink-0 flex-col gap-1 overflow-y-auto pr-1"
    >
      {entries.map((e) => {
        const key = `${e.instanceId}/${e.path}`;
        const active = key === selectedKey;
        const folder = e.path.includes("/") ? e.path.slice(0, e.path.lastIndexOf("/")) : null;
        return (
          <li key={key}>
            <button
              type="button"
              onClick={() => onSelect(e)}
              aria-current={active ? "true" : undefined}
              className={`flex w-full items-center gap-3 rounded-md border px-2 py-2 text-left transition-colors ${
                active ? "border-accent/40 bg-accent/10" : "border-transparent hover:bg-surface-2"
              }`}
            >
              <span className="grid h-10 w-10 shrink-0 place-items-center overflow-hidden rounded bg-surface-2">
                {e.preview ? (
                  <img
                    src={e.preview}
                    alt=""
                    className="h-full w-full object-cover [image-rendering:pixelated]"
                  />
                ) : e.error ? (
                  <TriangleAlert size={18} className="text-warn" />
                ) : (
                  <Box size={18} className="text-muted" />
                )}
              </span>
              <span className="min-w-0 flex-1">
                <span className="block truncate font-semibold">{e.name}</span>
                <span className="block truncate text-xs text-muted">
                  {e.error
                    ? "—"
                    : t("schematics.size", { x: e.size[0], y: e.size[1], z: e.size[2] })}
                  {folder && ` · ${folder}`}
                  {profileName && ` · ${profileName(e.instanceId)}`}
                </span>
              </span>
            </button>
          </li>
        );
      })}
    </ul>
  );
}
