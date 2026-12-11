import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

const ipcMock = vi.hoisted(() => ({
  listSchematics: vi.fn(),
  schematicDetails: vi.fn(),
  schematicMesh: vi.fn(),
  openSchematicsFolder: vi.fn(),
}));
vi.mock("../../lib/ipc", async (orig) => ({
  ...(await orig<typeof import("../../lib/ipc")>()),
  ipc: ipcMock,
}));
// WebGL jsdom'da yok: görüntüleyici yerine basit bir yer tutucu.
vi.mock("./SchematicViewer", () => ({
  SchematicViewer: ({ path }: { path: string }) => <div data-testid="viewer">{path}</div>,
}));

import "../../i18n";
import { applyLanguage } from "../../i18n";
import type { SchematicDetails } from "../../lib/ipc/bindings/SchematicDetails";
import type { SchematicEntry } from "../../lib/ipc/bindings/SchematicEntry";
import type { SchematicProfile } from "../../lib/ipc/bindings/SchematicProfile";
import { SchematicsPage } from "./SchematicsPage";

function entry(over: Partial<SchematicEntry> = {}): SchematicEntry {
  return {
    instanceId: "a",
    path: "ev.litematic",
    name: "House",
    author: "Mehbur",
    description: "A small house",
    size: [12, 9, 10],
    totalBlocks: 412,
    regionCount: 1,
    createdMs: Date.UTC(2026, 0, 2),
    modifiedMs: Date.UTC(2026, 0, 3),
    preview: null,
    error: null,
    ...over,
  };
}

function profile(over: Partial<SchematicProfile> = {}): SchematicProfile {
  return {
    instanceId: "a",
    name: "Builds",
    mcVersion: "26.3",
    hasLitematica: true,
    schematics: [entry()],
    ...over,
  };
}

function details(e: SchematicEntry): SchematicDetails {
  return {
    entry: e,
    hasTextures: true,
    materials: [
      { id: "minecraft:oak_planks", name: "Oak Planks", count: 214, liquid: false, icon: null },
      { id: "minecraft:glass", name: "Glass", count: 18, liquid: false, icon: null },
      { id: "minecraft:water", name: "Water", count: 3, liquid: true, icon: null },
    ],
  };
}

describe("SchematicsPage", () => {
  beforeEach(() => {
    applyLanguage("en");
    vi.clearAllMocks();
    ipcMock.schematicDetails.mockImplementation((_id: string, path: string) =>
      Promise.resolve(details(entry({ path, name: path === "ev.litematic" ? "House" : "Tower" }))),
    );
  });

  it("lists schematics newest first with size", async () => {
    ipcMock.listSchematics.mockResolvedValue([
      profile({
        schematics: [
          entry({ path: "ev.litematic", name: "House", modifiedMs: 2 }),
          entry({ path: "kule.litematic", name: "Tower", modifiedMs: 5, size: [7, 40, 7] }),
        ],
      }),
    ]);
    render(<SchematicsPage />);
    const list = await screen.findByRole("list", { name: "Schematics" });
    const rows = within(list).getAllByRole("button");
    expect(rows[0]).toHaveTextContent("Tower");
    expect(rows[0]).toHaveTextContent("7×40×7");
    expect(rows[1]).toHaveTextContent("House");
  });

  it("profile filter narrows the list", async () => {
    ipcMock.listSchematics.mockResolvedValue([
      profile(),
      profile({
        instanceId: "b",
        name: "Survival",
        schematics: [entry({ instanceId: "b", path: "kule.litematic", name: "Tower" })],
      }),
    ]);
    render(<SchematicsPage />);
    const list = await screen.findByRole("list", { name: "Schematics" });
    expect(within(list).getAllByRole("button")).toHaveLength(2);
    fireEvent.click(screen.getByRole("button", { name: "Survival" }));
    expect(within(list).getAllByRole("button")).toHaveLength(1);
    expect(within(list).getByRole("button")).toHaveTextContent("Tower");
  });

  it("materials tab shows counts and a liquids row", async () => {
    ipcMock.listSchematics.mockResolvedValue([profile()]);
    render(<SchematicsPage />);
    expect(await screen.findByText("Oak Planks")).toBeInTheDocument();
    expect(screen.getByText("214")).toBeInTheDocument();
    expect(screen.getByText("Liquids")).toBeInTheDocument();
    expect(screen.getByTestId("viewer")).toHaveTextContent("ev.litematic");
    expect(ipcMock.schematicDetails).toHaveBeenCalledWith("a", "ev.litematic", "en");
  });

  it("total uses thousands separators", async () => {
    ipcMock.listSchematics.mockResolvedValue([profile()]);
    ipcMock.schematicDetails.mockResolvedValue({
      ...details(entry()),
      materials: [
        { id: "minecraft:oak_planks", name: "Oak Planks", count: 1134, liquid: false, icon: null },
      ],
    });
    render(<SchematicsPage />);
    expect(await screen.findByText("1,134 blocks · 1 kinds")).toBeInTheDocument();
  });

  it("info tab shows author and dates", async () => {
    ipcMock.listSchematics.mockResolvedValue([profile()]);
    render(<SchematicsPage />);
    await screen.findByText("Oak Planks");
    fireEvent.click(screen.getByRole("tab", { name: "Info" }));
    expect(screen.getByText("Mehbur")).toBeInTheDocument();
    expect(screen.getByText("A small house")).toBeInTheDocument();
    expect(screen.getByText("12 × 9 × 10")).toBeInTheDocument();
  });

  it("corrupt entry shows a warning but others open", async () => {
    ipcMock.listSchematics.mockResolvedValue([
      profile({
        schematics: [
          entry({
            path: "bozuk.litematic",
            name: "bozuk",
            error: "schematic.invalid",
            modifiedMs: 9,
            size: [0, 0, 0],
            totalBlocks: 0,
            regionCount: 0,
          }),
          entry({ modifiedMs: 1 }),
        ],
      }),
    ]);
    render(<SchematicsPage />);
    expect(await screen.findByText(/could not be read/i)).toBeInTheDocument();
    expect(ipcMock.schematicDetails).not.toHaveBeenCalledWith("a", "bozuk.litematic", "en");
    fireEvent.click(screen.getByRole("tab", { name: "Info" }));
    expect(screen.queryByText("0 × 0 × 0")).toBeNull();
    fireEvent.click(screen.getByRole("tab", { name: "Materials" }));
    fireEvent.click(screen.getByRole("button", { name: /House/ }));
    expect(await screen.findByText("Oak Planks")).toBeInTheDocument();
  });

  it("empty state links to how-to", async () => {
    ipcMock.listSchematics.mockResolvedValue([profile({ schematics: [] })]);
    render(<SchematicsPage />);
    expect(await screen.findByText("No schematics yet")).toBeInTheDocument();
    fireEvent.click(screen.getAllByRole("button", { name: /How it works/ }).at(-1)!);
    expect(screen.getByRole("dialog")).toBeInTheDocument();
  });

  it("how-to dialog has three steps", async () => {
    applyLanguage("tr");
    ipcMock.listSchematics.mockResolvedValue([profile()]);
    render(<SchematicsPage />);
    fireEvent.click(await screen.findByRole("button", { name: /Nasıl kullanılır/ }));
    const dialog = screen.getByRole("dialog");
    for (const step of ["Alanı seç", "Kaydet", "Başka dünyada yükle"]) {
      expect(within(dialog).getByText(new RegExp(step))).toBeInTheDocument();
    }
  });

  it("opens the schematics folder of the selected profile", async () => {
    ipcMock.listSchematics.mockResolvedValue([profile()]);
    ipcMock.openSchematicsFolder.mockResolvedValue(undefined);
    render(<SchematicsPage />);
    await screen.findByText("Oak Planks");
    fireEvent.click(screen.getByRole("button", { name: /Open folder/ }));
    await waitFor(() => expect(ipcMock.openSchematicsFolder).toHaveBeenCalledWith("a"));
  });
});
