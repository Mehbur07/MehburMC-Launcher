import { useTranslation } from "react-i18next";

import { Modal } from "../../components/ui";

const STEPS = ["select", "save", "load"] as const;

/** "Nasıl kullanılır?": Litematica'yla şematik kaydetme ve yükleme, 3 adım. */
export function HowToDialog({ open, onClose }: { open: boolean; onClose: () => void }) {
  const { t } = useTranslation();
  return (
    <Modal open={open} onClose={onClose} title={t("schematics.howTo")}>
      <div className="flex flex-col gap-3 p-5 text-sm">
        <p className="text-muted">{t("schematics.steps.intro")}</p>
        {STEPS.map((s) => (
          <div key={s} className="rounded-md border border-line bg-surface-2 p-3">
            <p className="font-semibold">{t(`schematics.steps.${s}Title`)}</p>
            <p className="mt-1 text-muted">{t(`schematics.steps.${s}`)}</p>
          </div>
        ))}
      </div>
    </Modal>
  );
}
