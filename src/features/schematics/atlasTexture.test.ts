import { afterEach, describe, expect, it, vi } from "vitest";
import * as THREE from "three";

import { atlasTexture } from "./atlasTexture";

describe("atlasTexture", () => {
  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it("decodes the atlas without a blob: image URL (blocked by the app's CSP)", async () => {
    const bitmap = { width: 16, height: 16, close: vi.fn() };
    const createImageBitmap = vi.fn().mockResolvedValue(bitmap);
    vi.stubGlobal("createImageBitmap", createImageBitmap);
    const createObjectURL = vi.fn();
    vi.stubGlobal("URL", { ...URL, createObjectURL, revokeObjectURL: vi.fn() });

    const tex = await atlasTexture(new Uint8Array([137, 80, 78, 71]));

    expect(createObjectURL).not.toHaveBeenCalled();
    expect(createImageBitmap).toHaveBeenCalledOnce();
    const [blob, options] = createImageBitmap.mock.calls[0]!;
    expect(blob).toBeInstanceOf(Blob);
    expect((blob as Blob).type).toBe("image/png");
    // Atlas pikselleri olduğu gibi kalmalı (renk/alfa dönüşümü yok, ters çevirme yok).
    expect(options).toMatchObject({ premultiplyAlpha: "none", colorSpaceConversion: "none" });
    expect(tex.image).toBe(bitmap);
    expect(tex.flipY).toBe(false);
    expect(tex.magFilter).toBe(THREE.NearestFilter);
  });
});
