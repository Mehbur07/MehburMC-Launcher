import { create } from "zustand";

import { ipc } from "../lib/ipc";

/** Şematikler (K113): menü öğesi yalnız Litematica'lı bir profil varsa görünür. */
interface SchematicsStore {
  available: boolean;
  refreshAvailable: () => Promise<void>;
}

export const useSchematics = create<SchematicsStore>((set) => ({
  available: false,
  refreshAvailable: async () => {
    try {
      set({ available: await ipc.schematicsAvailable() });
    } catch {
      // Okunamazsa menü olduğu gibi kalır.
    }
  },
}));
