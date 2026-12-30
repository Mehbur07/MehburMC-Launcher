import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

const ipcMock = vi.hoisted(() => ({
  listWorlds: vi.fn(),
  backupWorld: vi.fn(),
  restoreWorld: vi.fn(),
  deleteWorld: vi.fn(),
  deleteBackup: vi.fn(),
}));
vi.mock("../../lib/ipc", async (orig) => ({
  ...(await orig<typeof import("../../lib/ipc")>()),
  ipc: ipcMock,
}));

import "../../i18n";
import { applyLanguage } from "../../i18n";
import type { WorldBackup } from "../../lib/ipc/bindings/WorldBackup";
import type { WorldEntry } from "../../lib/ipc/bindings/WorldEntry";
import { useApp } from "../../stores/app";
import { useTasks } from "../../stores/tasks";
import { instance, task } from "../../test/fixtures";
import { WorldsTab } from "./WorldsTab";

const backup = (over: Partial<WorldBackup> = {}): WorldBackup => ({
  id: "100-000.zip",
  world: "Village",
  createdAt: 100,
  kind: "auto",
  size: 1024,
  worldBytes: 2048,
  ...over,
});
const world = (over: Partial<WorldEntry> = {}): WorldEntry => ({
  name: "Village",
  size: 2048,
  modified: 200,
  exists: true,
  tooBigForAuto: false,
  backups: [],
  ...over,
});

const button = (name: string | RegExp) => screen.findByRole("button", { name });

describe("WorldsTab (K114)", () => {
  beforeEach(() => {
    applyLanguage("en");
    vi.resetAllMocks();
    useTasks.setState({ tasks: {} });
    useApp.setState({ notice: null });
  });

  it("backs up a world and shows the new backup", async () => {
    ipcMock.listWorlds
      .mockResolvedValueOnce([world()])
      .mockResolvedValue([world({ backups: [backup({ kind: "manual" })] })]);
    ipcMock.backupWorld.mockResolvedValue(backup({ kind: "manual" }));
    render(<WorldsTab inst={instance()} />);
    fireEvent.click(await button("Back up: Village"));
    expect(await screen.findByText('"Village" is backed up.')).toBeInTheDocument();
    expect(ipcMock.backupWorld).toHaveBeenCalledWith("pack-1", "Village");
    fireEvent.click(await button("Backups (1)"));
    expect(screen.getByText("Manual")).toBeInTheDocument();
  });

  it("restores a deleted world only after a confirmation", async () => {
    ipcMock.listWorlds.mockResolvedValue([world({ exists: false, backups: [backup()] })]);
    render(<WorldsTab inst={instance()} />);
    expect(await screen.findByText("Deleted")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Back up: Village" })).toBeNull();
    fireEvent.click(await button("Backups (1)"));
    fireEvent.click(await button("Restore"));
    expect(ipcMock.restoreWorld).not.toHaveBeenCalled();
    const dialog = await screen.findByRole("dialog");
    expect(within(dialog).getByText(/comes back as it was/)).toBeInTheDocument();
    fireEvent.click(within(dialog).getByRole("button", { name: "Restore" }));
    await waitFor(() => expect(ipcMock.restoreWorld).toHaveBeenCalledWith("pack-1", "100-000.zip"));
  });

  it("backs up before deleting unless the box is cleared", async () => {
    ipcMock.listWorlds.mockResolvedValue([world()]);
    render(<WorldsTab inst={instance()} />);
    const ask = async () => {
      const trash = await button("Delete world: Village");
      await waitFor(() => expect(trash).toBeEnabled());
      fireEvent.click(trash);
      return screen.findByRole("dialog");
    };
    let dialog = await ask();
    fireEvent.click(within(dialog).getByRole("button", { name: "Delete" }));
    await waitFor(() =>
      expect(ipcMock.deleteWorld).toHaveBeenLastCalledWith("pack-1", "Village", true),
    );

    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
    dialog = await ask();
    fireEvent.click(within(dialog).getByRole("checkbox"));
    expect(within(dialog).getByText(/no backups/)).toBeInTheDocument();
    fireEvent.click(within(dialog).getByRole("button", { name: "Delete" }));
    await waitFor(() =>
      expect(ipcMock.deleteWorld).toHaveBeenLastCalledWith("pack-1", "Village", false),
    );
    // The next delete starts with the box ticked again.
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
    dialog = await ask();
    expect(within(dialog).getByRole("checkbox")).toBeChecked();
  });

  it("is locked while the game runs", async () => {
    useTasks.setState({ tasks: { "task-1": task({ status: "playing" }) } });
    ipcMock.listWorlds.mockResolvedValue([world({ backups: [backup()] })]);
    render(<WorldsTab inst={instance()} />);
    expect(await button("Back up: Village")).toBeDisabled();
    expect(await button("Delete world: Village")).toBeDisabled();
    fireEvent.click(await button("Backups (1)"));
    expect(await button("Restore")).toBeDisabled();
  });

  it("marks big worlds and reports errors", async () => {
    ipcMock.listWorlds.mockResolvedValue([world({ tooBigForAuto: true })]);
    ipcMock.backupWorld.mockRejectedValue({ code: "disk.full", params: {}, detail: "x" });
    render(<WorldsTab inst={instance()} />);
    expect(await screen.findByText("No automatic backup")).toBeInTheDocument();
    fireEvent.click(await button("Back up: Village"));
    await waitFor(() => expect(useApp.getState().notice?.code).toBe("disk.full"));
    expect(screen.queryByRole("status")).toBeNull();
    await waitFor(async () => expect(await button("Back up: Village")).toBeEnabled());
  });
});
