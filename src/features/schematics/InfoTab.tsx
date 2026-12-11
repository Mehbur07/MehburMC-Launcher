import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";

import type { SchematicEntry } from "../../lib/ipc/bindings/SchematicEntry";

/** Şematiğin üst bilgileri. */
export function InfoTab({ entry, profile }: { entry: SchematicEntry; profile: string }) {
  const { t, i18n } = useTranslation();
  const date = (ms: number) =>
    ms > 0
      ? new Date(ms).toLocaleString(i18n.language, { dateStyle: "medium", timeStyle: "short" })
      : "—";
  // Okunamayan dosyada boyut/blok bilinmez: "0" yerine "—".
  const known = entry.error === null;
  const rows: [string, ReactNode][] = [
    [t("schematics.info.author"), entry.author || "—"],
    [t("schematics.info.description"), entry.description || "—"],
    [
      t("schematics.info.size"),
      known
        ? t("schematics.info.sizeValue", { x: entry.size[0], y: entry.size[1], z: entry.size[2] })
        : "—",
    ],
    [t("schematics.info.blocks"), known ? entry.totalBlocks.toLocaleString(i18n.language) : "—"],
    [t("schematics.info.regions"), known ? entry.regionCount : "—"],
    [t("schematics.info.created"), date(entry.createdMs)],
    [t("schematics.info.modified"), date(entry.modifiedMs)],
    [t("schematics.info.profile"), profile],
    [t("schematics.info.file"), entry.path],
  ];
  return (
    <dl className="grid grid-cols-[max-content_1fr] gap-x-6 gap-y-1.5 text-sm">
      {rows.map(([k, v]) => (
        <div key={k} className="contents">
          <dt className="text-muted">{k}</dt>
          <dd className="min-w-0 break-words">{v}</dd>
        </div>
      ))}
    </dl>
  );
}
