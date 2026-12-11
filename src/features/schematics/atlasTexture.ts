import * as THREE from "three";

/**
 * Atlas PNG'sini three.js dokusuna çevirir (piksel görünümü, Y çevrilmez).
 *
 * `createImageBitmap` kullanılır: `<img src="blob:…">` uygulamanın güvenlik
 * kuralında (CSP `img-src`) izinli değil ve önizleme açılamıyordu.
 */
export async function atlasTexture(png: Uint8Array<ArrayBuffer>): Promise<THREE.Texture> {
  const bitmap = await createImageBitmap(new Blob([png], { type: "image/png" }), {
    premultiplyAlpha: "none",
    colorSpaceConversion: "none",
  });
  const tex = new THREE.Texture(bitmap);
  tex.flipY = false;
  tex.magFilter = THREE.NearestFilter;
  tex.minFilter = THREE.NearestFilter;
  tex.generateMipmaps = false;
  tex.colorSpace = THREE.SRGBColorSpace;
  tex.needsUpdate = true;
  return tex;
}
