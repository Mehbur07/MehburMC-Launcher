import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

const ipcMock = vi.hoisted(() => ({
  openDataFile: vi.fn(async () => {}),
  repairInstance: vi.fn(async () => "task-1"),
  installMissingMod: vi.fn(),
  setContentEnabled: vi.fn(async () => 1),
  launchInstance: vi.fn(async () => "task-2"),
}));
vi.mock("../../lib/ipc", async (orig) => ({
  ...(await orig<typeof import("../../lib/ipc")>()),
  ipc: ipcMock,
}));

import "../../i18n";
import { applyLanguage } from "../../i18n";
import type { CrashInfo } from "../../lib/ipc/bindings/CrashInfo";
import { useApp } from "../../stores/app";
import { useCrash } from "../../stores/crash";
import { CrashDialog } from "./CrashDialog";

const base: CrashInfo = {
  instanceId: "pack-1",
  instanceName: "My Pack",
  exitCode: 1,
  diagnoses: [],
  summary: null,
  crashReport: null,
  hsErr: null,
  logFile: null,
  fixes: { missing: [], suspects: [] },
};

describe("CrashDialog", () => {
  beforeEach(() => {
    applyLanguage("en");
    useCrash.setState({ info: null });
    useApp.setState({ view: "home", detailId: null, detailTab: null });
    vi.clearAllMocks();
  });

  it("renders nothing without a crash", () => {
    const { container } = render(<CrashDialog />);
    expect(container).toBeEmptyDOMElement();
  });

  it("shows diagnoses with details and opens the mods tab", () => {
    useCrash.getState().show({
      ...base,
      summary: "java.lang.RuntimeException: boom",
      crashReport: "C:\\data\\crash-reports\\crash.txt",
      diagnoses: [
        { kind: "missingDependency", detail: "Mod 'Iris' requires 'sodium'" },
        { kind: "mixinFailure", detail: "iris.mixins.json" },
      ],
    });
    render(<CrashDialog />);
    expect(screen.getByText("My Pack crashed")).toBeInTheDocument();
    expect(screen.getByText("java.lang.RuntimeException: boom")).toBeInTheDocument();
    expect(screen.getByText("Missing dependency")).toBeInTheDocument();
    expect(screen.getByText("Mod 'Iris' requires 'sodium'")).toBeInTheDocument();

    fireEvent.click(screen.getByText("Open crash report"));
    expect(ipcMock.openDataFile).toHaveBeenCalledWith("C:\\data\\crash-reports\\crash.txt");

    fireEvent.click(screen.getByText("Open mods"));
    expect(useApp.getState()).toMatchObject({
      view: "instance",
      detailId: "pack-1",
      detailTab: "mods",
    });
    expect(useCrash.getState().info).toBeNull();
  });

  it("installs a missing mod, then offers to play again (K115)", async () => {
    ipcMock.installMissingMod
      .mockRejectedValueOnce({
        code: "loader.addonUnavailable",
        params: { project: "fabric-api", loader: "Fabric", mc: "1.20.1" },
        detail: "x",
      })
      .mockResolvedValue({ title: "Fabric API", installed: ["fabric-api-0.92.jar"] });
    useCrash.getState().show({
      ...base,
      diagnoses: [{ kind: "missingDependency" }],
      fixes: {
        missing: [{ id: "fabric-api", neededBy: "Sodium Extra", disabledFile: null }],
        suspects: [],
      },
    });
    render(<CrashDialog />);
    expect(screen.getByText("Sodium Extra needs this mod.")).toBeInTheDocument();
    fireEvent.click(screen.getByText("Install missing mod"));
    expect((await screen.findByRole("alert")).textContent).toMatch(/fabric-api/);
    expect(screen.queryByText("Play again")).toBeNull();

    fireEvent.click(screen.getByText("Install missing mod"));
    expect(await screen.findByText(/Fabric API installed/)).toBeInTheDocument();
    expect(ipcMock.installMissingMod).toHaveBeenLastCalledWith("pack-1", "fabric-api");
    fireEvent.click(screen.getByText("Play again"));
    await waitFor(() => expect(ipcMock.launchInstance).toHaveBeenCalled());
    expect(useCrash.getState().info).toBeNull();
  });

  it("turns a suspect off and back on, and turns a disabled dependency on", async () => {
    useCrash.getState().show({
      ...base,
      diagnoses: [{ kind: "mixinFailure" }],
      fixes: {
        missing: [{ id: "indium", neededBy: null, disabledFile: "indium.jar.disabled" }],
        suspects: [{ file: "sodium.jar", name: "Sodium", neededBy: ["Iris"] }],
      },
    });
    render(<CrashDialog />);
    expect(screen.getByText(/will not work either: Iris/)).toBeInTheDocument();
    fireEvent.click(screen.getByText("Turn off this mod"));
    const undo = await screen.findByText("Undo");
    expect(screen.getByText("Play again")).toBeInTheDocument();
    fireEvent.click(undo);
    expect(ipcMock.setContentEnabled).toHaveBeenNthCalledWith(
      1,
      "pack-1",
      "mods",
      ["sodium.jar"],
      false,
    );
    expect(await screen.findByText("Turn off this mod")).toBeInTheDocument();
    expect(screen.queryByText("Play again")).toBeNull();
    expect(ipcMock.setContentEnabled).toHaveBeenNthCalledWith(
      2,
      "pack-1",
      "mods",
      ["sodium.jar.disabled"],
      true,
    );
    fireEvent.click(screen.getByText("Turn mod on"));
    expect(await screen.findByText("indium is on.")).toBeInTheDocument();
    expect(ipcMock.installMissingMod).not.toHaveBeenCalled();
  });

  it("offers repair for corrupt files and a generic hint for unknown crashes", () => {
    useCrash.getState().show({ ...base, diagnoses: [{ kind: "corruptFile" }] });
    const { unmount } = render(<CrashDialog />);
    fireEvent.click(screen.getByText("Repair"));
    expect(ipcMock.repairInstance).toHaveBeenCalledWith("pack-1");
    unmount();

    useCrash.getState().show({ ...base, exitCode: -1073741819 });
    render(<CrashDialog />);
    expect(screen.getByText("No known cause found")).toBeInTheDocument();
    expect(screen.getByText(/exit code -1073741819/)).toBeInTheDocument();
  });
});
