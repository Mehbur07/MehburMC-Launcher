import { Loader2 } from "lucide-react";
import { useTranslation } from "react-i18next";

import type { MaterialEntry } from "../../lib/ipc/bindings/MaterialEntry";
import type { SchematicDetails } from "../../lib/ipc/bindings/SchematicDetails";

function Row({ m }: { m: MaterialEntry }) {
  const { i18n } = useTranslation();
  return (
    <li className="flex items-center gap-3 border-b border-line py-1.5 text-sm">
      <span className="grid h-5 w-5 shrink-0 place-items-center">
        {m.icon && <img src={m.icon} alt="" className="h-5 w-5 [image-rendering:pixelated]" />}
      </span>
      <span className="min-w-0 flex-1 truncate">{m.name}</span>
      <span className="font-semibold tabular-nums">{m.count.toLocaleString(i18n.language)}</span>
    </li>
  );
}

/** Kurmak için gereken bloklar; sıvılar ayrı başlık altında. */
export function MaterialsTab({ details }: { details: SchematicDetails | null }) {
  const { t, i18n } = useTranslation();
  if (!details) {
    return <Loader2 size={18} className="animate-spin text-muted" />;
  }
  const blocks = details.materials.filter((m) => !m.liquid);
  const liquids = details.materials.filter((m) => m.liquid);
  if (details.materials.length === 0) {
    return <p className="text-sm text-muted">{t("schematics.materials.none")}</p>;
  }
  const total = blocks.reduce((n, m) => n + m.count, 0);
  return (
    <div className="flex flex-col gap-3">
      <p className="text-xs text-muted">
        {t("schematics.materials.total", {
          count: total,
          kinds: blocks.length,
          formatParams: { count: { lng: i18n.language } },
        })}
      </p>
      <ul>
        {blocks.map((m) => (
          <Row key={m.id} m={m} />
        ))}
      </ul>
      {liquids.length > 0 && (
        <>
          <h3 className="text-xs font-semibold uppercase tracking-wide text-muted">
            {t("schematics.materials.liquids")}
          </h3>
          <ul>
            {liquids.map((m) => (
              <Row key={m.id} m={m} />
            ))}
          </ul>
        </>
      )}
    </div>
  );
}
