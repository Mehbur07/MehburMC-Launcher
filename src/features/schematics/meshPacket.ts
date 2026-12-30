/** Rust'taki `schematic::mesh::encode` paketini çözer (little endian, 4 bayt hizalı). */

export interface MeshLayer {
  positions: Float32Array;
  uvs: Float32Array;
  colors: Uint8Array;
  indices: Uint32Array;
}

export interface MeshPacket {
  min: [number, number, number];
  max: [number, number, number];
  /** Çok büyük olduğu için yalnız dış kabuk var. */
  simplified: boolean;
  atlasPng: Uint8Array<ArrayBuffer>;
  /** Opak, kesik (alfa testi), yarı saydam. */
  layers: MeshLayer[];
}

const MAGIC = "MSCH";

export function decodeMeshPacket(buf: ArrayBuffer): MeshPacket {
  const view = new DataView(buf);
  let o = 0;
  const need = (n: number) => {
    if (o + n > buf.byteLength) throw new Error("schematic mesh is truncated");
  };
  const u32 = () => {
    need(4);
    const v = view.getUint32(o, true);
    o += 4;
    return v;
  };
  const f32 = () => {
    need(4);
    const v = view.getFloat32(o, true);
    o += 4;
    return v;
  };
  const align = () => {
    o = Math.ceil(o / 4) * 4;
  };
  // Float32Array/Uint32Array kopyalanır: kaynak tampon hizalı olmayabilir.
  const floats = (n: number) => {
    need(n * 4);
    const out = new Float32Array(n);
    for (let i = 0; i < n; i++) out[i] = view.getFloat32(o + i * 4, true);
    o += n * 4;
    return out;
  };

  need(4);
  const magic = String.fromCharCode(...new Uint8Array(buf, 0, 4));
  o = 4;
  if (magic !== MAGIC) throw new Error("not a schematic mesh");
  if (u32() !== 1) throw new Error("unsupported schematic mesh version");
  const min: [number, number, number] = [f32(), f32(), f32()];
  const max: [number, number, number] = [f32(), f32(), f32()];
  const simplified = u32() === 1;
  const atlasLen = u32();
  need(atlasLen);
  const atlasPng = new Uint8Array(buf.slice(o, o + atlasLen));
  o += atlasLen;
  align();

  const layers: MeshLayer[] = [];
  for (let l = 0; l < 3; l++) {
    const verts = u32();
    const count = u32();
    const positions = floats(verts * 3);
    const uvs = floats(verts * 2);
    need(verts * 4);
    const colors = new Uint8Array(buf.slice(o, o + verts * 4));
    o += verts * 4;
    align();
    need(count * 4);
    const indices = new Uint32Array(count);
    for (let i = 0; i < count; i++) {
      const v = view.getUint32(o + i * 4, true);
      if (v >= verts) throw new Error("schematic mesh index out of range");
      indices[i] = v;
    }
    o += count * 4;
    layers.push({ positions, uvs, colors, indices });
  }
  return { min, max, simplified, atlasPng, layers };
}
