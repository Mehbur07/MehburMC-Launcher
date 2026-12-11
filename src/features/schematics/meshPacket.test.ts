import { describe, expect, it } from "vitest";

import { decodeMeshPacket } from "./meshPacket";

/** Rust'taki `encode` biçimiyle küçük bir paket kurar. */
function packet(opts: {
  simplified?: boolean;
  png?: number[];
  layers?: { verts: number; indices: number[] }[];
}): ArrayBuffer {
  const bytes: number[] = [];
  const u32 = (v: number) => bytes.push(v & 255, (v >> 8) & 255, (v >> 16) & 255, (v >>> 24) & 255);
  const f32 = (v: number) => {
    const b = new Uint8Array(new Float32Array([v]).buffer);
    bytes.push(...b);
  };
  const pad = () => {
    while (bytes.length % 4 !== 0) bytes.push(0);
  };
  bytes.push(...[77, 83, 67, 72]); // "MSCH"
  u32(1);
  [0, 1, 2, 3, 4, 5].forEach(f32);
  u32(opts.simplified ? 1 : 0);
  const png = opts.png ?? [137, 80, 78];
  u32(png.length);
  bytes.push(...png);
  pad();
  const layers = opts.layers ?? [
    { verts: 0, indices: [] },
    { verts: 0, indices: [] },
    { verts: 0, indices: [] },
  ];
  for (const l of layers) {
    u32(l.verts);
    u32(l.indices.length);
    for (let i = 0; i < l.verts * 3; i++) f32(i);
    for (let i = 0; i < l.verts * 2; i++) f32(i / 10);
    for (let i = 0; i < l.verts * 4; i++) bytes.push(200);
    pad();
    l.indices.forEach(u32);
  }
  return new Uint8Array(bytes).buffer;
}

describe("decodeMeshPacket", () => {
  it("decodes header and three layers", () => {
    const p = decodeMeshPacket(
      packet({
        simplified: true,
        layers: [
          { verts: 4, indices: [0, 1, 2, 0, 2, 3] },
          { verts: 3, indices: [0, 1, 2] },
          { verts: 0, indices: [] },
        ],
      }),
    );
    expect(p.min).toEqual([0, 1, 2]);
    expect(p.max).toEqual([3, 4, 5]);
    expect(p.simplified).toBe(true);
    expect(Array.from(p.atlasPng)).toEqual([137, 80, 78]);
    expect(p.layers).toHaveLength(3);
    expect(p.layers[0]!.positions).toHaveLength(12);
    expect(p.layers[0]!.positions[11]).toBe(11);
    expect(p.layers[0]!.uvs[1]).toBeCloseTo(0.1);
    expect(p.layers[0]!.colors).toHaveLength(16);
    expect(Array.from(p.layers[0]!.indices)).toEqual([0, 1, 2, 0, 2, 3]);
    // 3 köşe × 4 renk baytı = 12, dolgusuz; indeksler yine doğru okunur.
    expect(Array.from(p.layers[1]!.indices)).toEqual([0, 1, 2]);
    expect(p.layers[2]!.indices).toHaveLength(0);
  });

  it("rejects wrong magic", () => {
    const buf = packet({});
    new Uint8Array(buf)[0] = 0;
    expect(() => decodeMeshPacket(buf)).toThrow();
  });

  it("rejects truncated buffer", () => {
    const buf = packet({
      layers: [
        { verts: 4, indices: [0, 1, 2] },
        { verts: 0, indices: [] },
        { verts: 0, indices: [] },
      ],
    });
    expect(() => decodeMeshPacket(buf.slice(0, buf.byteLength - 8))).toThrow();
  });

  it("rejects index beyond vertex count", () => {
    const buf = packet({
      layers: [
        { verts: 2, indices: [0, 1, 7] },
        { verts: 0, indices: [] },
        { verts: 0, indices: [] },
      ],
    });
    expect(() => decodeMeshPacket(buf)).toThrow();
  });
});
