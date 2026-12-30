import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

const ipcMock = vi.hoisted(() => ({
  saveSettings: vi.fn(async (s: unknown) => s),
  checkAppUpdate: vi.fn(),
  authSignOut: vi.fn(),
  authStatus: vi.fn(),
}));
vi.mock("../../lib/ipc", async (orig) => ({
  ...(await orig<typeof import("../../lib/ipc")>()),
  ipc: ipcMock,
}));

import "../../i18n";
import { applyLanguage } from "../../i18n";
import type { AuthStatus } from "../../lib/ipc/bindings/AuthStatus";
import type { Bootstrap } from "../../lib/ipc/bindings/Bootstrap";
import type { Settings } from "../../lib/ipc/bindings/Settings";
import { useApp } from "../../stores/app";
import { useAuth } from "../../stores/auth";
import { useUpdate } from "../../stores/update";
import { PhoneSection } from "./PhoneSection";
import { SettingsPage } from "./SettingsPage";

const settings: Settings = {
  schemaVersion: 1,
  language: "en",
  accent: "cyan",
  backgroundEffects: true,
  voiceHideIp: true,
  debugLogging: false,
  downloadConcurrency: 8,
  defaultMemoryMb: 4096,
  launchBehavior: "minimize",
  checkUpdates: true,
  autoBackup: true,
  backupKeep: 3,
  shareActivity: true,
  shareServer: false,
  phone: {
    renderer: "auto",
    resolutionPercent: 100,
    sensitivityPercent: 100,
    controlsSizePercent: 100,
    controlsOpacityPercent: 60,
  },
};

describe("SettingsPage", () => {
  beforeEach(() => {
    applyLanguage("en");
    vi.clearAllMocks();
    useUpdate.setState({ info: null, checking: false, installing: null });
    useAuth.setState({ status: null });
    useApp.setState({
      settings,
      boot: {
        appName: "MehburMC Launcher",
        version: "0.1.0",
        paths: {
          mode: "standard",
          root: "R",
          mc: "R\\game\\mc",
          content: "R\\game\\mc",
          redirected: false,
        },
        settings,
        startupError: null,
        updatedFrom: null,
      } as Bootstrap,
    });
  });

  const saved = () => ipcMock.saveSettings.mock.calls.at(-1)?.[0] as Settings | undefined;

  it("signs out with a red button at the very bottom", async () => {
    const status = {
      signedIn: true,
      email: "a@b.co",
      anonymousIdentity: false,
      rank: 0,
      ban: null,
      offline: false,
      localAccount: false,
    };
    useAuth.setState({ status });
    ipcMock.authSignOut.mockResolvedValue(undefined);
    ipcMock.authStatus.mockResolvedValue({ ...status, signedIn: false, email: null });
    const { container } = render(<SettingsPage />);
    const button = screen.getByRole("button", { name: "Sign out" });
    expect(button.className).toMatch(/neon-danger/);
    // Last control on the page.
    const buttons = container.querySelectorAll("button");
    expect(buttons[buttons.length - 1]).toBe(button);

    fireEvent.click(button);
    const dialog = await screen.findByRole("dialog");
    await act(async () =>
      fireEvent.click(within(dialog).getByRole("button", { name: "Sign out" })),
    );
    expect(ipcMock.authSignOut).toHaveBeenCalledOnce();
    expect(useAuth.getState().status?.signedIn).toBe(false);
  });

  it("has no sign-out button when signed out", () => {
    render(<SettingsPage />);
    expect(screen.queryByRole("button", { name: "Sign out" })).toBeNull();
  });

  it("hides the phone settings on desktop", () => {
    render(<SettingsPage />);
    expect(screen.queryByText("Playing on the phone")).toBeNull();
    expect(screen.getByLabelText("Default RAM")).toBeTruthy();
  });

  it("saves phone settings without losing the other phone values", async () => {
    render(<PhoneSection />);
    await act(async () => {
      fireEvent.change(screen.getByLabelText("Look sensitivity"), { target: { value: "150" } });
    });
    expect(saved()?.phone).toEqual({ ...settings.phone, sensitivityPercent: 150 });
    await act(async () => {
      fireEvent.change(screen.getByLabelText("Graphics translator"), {
        target: { value: "gl4es" },
      });
    });
    expect(saved()?.phone.renderer).toBe("gl4es");
    expect(screen.getByText("Button visibility: 60%")).toBeTruthy();
  });

  it("has no CurseForge key field", () => {
    render(<SettingsPage />);
    expect(screen.queryByText(/CurseForge/)).toBeNull();
  });

  it("saves a custom accent color and a preset clears it", async () => {
    render(<SettingsPage />);
    fireEvent.click(screen.getByRole("radio", { name: "Custom color" }));
    const code = screen.getByLabelText("Color code");
    fireEvent.change(code, { target: { value: "#ff88" } });
    expect(saved()?.accentColor).toBeUndefined();
    fireEvent.change(code, { target: { value: "#FF8800" } });
    await vi.waitFor(() => expect(saved()?.accentColor).toBe("#ff8800"));
    expect(document.documentElement.style.getPropertyValue("--mc-accent")).toBe("#ff8800");
    expect(screen.getByRole("radio", { name: "Custom color" }).getAttribute("aria-checked")).toBe(
      "true",
    );
    expect(screen.queryByText(/very dark/)).toBeNull();

    fireEvent.change(code, { target: { value: "#000000" } });
    expect(await screen.findByText(/very dark/)).toBeTruthy();

    fireEvent.click(screen.getByRole("radio", { name: "Magenta" }));
    await vi.waitFor(() => expect(saved()?.accent).toBe("magenta"));
    expect(saved()?.accentColor).toBeUndefined();
    expect(screen.getByRole("radio", { name: "Magenta" }).getAttribute("aria-checked")).toBe(
      "true",
    );
    expect(screen.queryByLabelText("Color code")).toBeNull();
  });

  it("saves game settings", async () => {
    render(<SettingsPage />);
    fireEvent.change(screen.getByDisplayValue("Minimize"), { target: { value: "close" } });
    await vi.waitFor(() => expect(saved()?.launchBehavior).toBe("close"));

    expect(screen.getByRole("option", { name: "Close, reopen after the game" })).toBeTruthy();
    fireEvent.change(screen.getByDisplayValue("Close"), { target: { value: "closeReopen" } });
    await vi.waitFor(() => expect(saved()?.launchBehavior).toBe("closeReopen"));

    fireEvent.change(screen.getByLabelText("Default RAM"), { target: { value: "6144" } });
    await vi.waitFor(() => expect(saved()?.defaultMemoryMb).toBe(6144));

    const parallel = screen.getByLabelText("Parallel downloads");
    fireEvent.change(parallel, { target: { value: "99" } });
    fireEvent.change(parallel, { target: { value: "16" } });
    await vi.waitFor(() => expect(saved()?.downloadConcurrency).toBe(16));
    expect(
      ipcMock.saveSettings.mock.calls.some(([s]) => (s as Settings).downloadConcurrency === 99),
    ).toBe(false);
  });

  it("saves the world backup settings", async () => {
    render(<SettingsPage />);
    fireEvent.click(screen.getByRole("switch", { name: "Back up worlds automatically" }));
    await vi.waitFor(() => expect(saved()?.autoBackup).toBe(false));
    fireEvent.change(screen.getByLabelText("Automatic backups to keep"), {
      target: { value: "5" },
    });
    await vi.waitFor(() => expect(saved()?.backupKeep).toBe(5));
  });

  it("shares the game by default and the server only when asked", async () => {
    render(<SettingsPage />);
    const game = screen.getByRole("switch", { name: "Show what I play" });
    const server = screen.getByRole("switch", { name: "Show which server I am on" });
    expect(game).toBeChecked();
    expect(server).not.toBeChecked();

    fireEvent.click(server);
    await vi.waitFor(() => expect(saved()?.shareServer).toBe(true));
    // Turning the game off also forgets the server switch.
    fireEvent.click(game);
    await vi.waitFor(() =>
      expect(saved()).toMatchObject({ shareActivity: false, shareServer: false }),
    );
    expect(server).toBeDisabled();
    fireEvent.click(game);
    await vi.waitFor(() =>
      expect(saved()).toMatchObject({ shareActivity: true, shareServer: false }),
    );
    expect(server).not.toBeChecked();
  });

  it("hides the sharing switches for an offline account", () => {
    useAuth.setState({ status: { localAccount: true } as AuthStatus });
    render(<SettingsPage />);
    expect(screen.queryByRole("switch", { name: "Show what I play" })).not.toBeInTheDocument();
  });

  it("toggles update checks and checks on demand", async () => {
    ipcMock.checkAppUpdate.mockResolvedValue({
      status: "unavailable",
      current: "0.1.0",
      version: null,
      notes: null,
    });
    render(<SettingsPage />);
    fireEvent.click(screen.getByRole("switch", { name: "Check for updates" }));
    await vi.waitFor(() => expect(saved()?.checkUpdates).toBe(false));

    fireEvent.click(screen.getByRole("button", { name: /Check now/ }));
    expect(await screen.findByText(/Update channel unreachable/)).toBeInTheDocument();
  });

  it("rolls back a setting the backend rejects", async () => {
    ipcMock.saveSettings.mockRejectedValueOnce({
      code: "settings.invalid",
      params: {},
      detail: "x",
    });
    render(<SettingsPage />);
    fireEvent.change(screen.getByDisplayValue("Minimize"), { target: { value: "keepOpen" } });
    await vi.waitFor(() => expect(useApp.getState().notice?.code).toBe("settings.invalid"));
    expect(useApp.getState().settings?.launchBehavior).toBe("minimize");
  });
});
