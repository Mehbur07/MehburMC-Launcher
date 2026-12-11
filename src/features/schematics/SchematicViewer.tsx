import { Loader2, RotateCcw } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import * as THREE from "three";
import { OrbitControls } from "three/examples/jsm/controls/OrbitControls.js";

import { IconButton } from "../../components/ui";
import { ipc, toErrorPayload } from "../../lib/ipc";
import { decodeMeshPacket, type MeshPacket } from "./meshPacket";

type Status = "loading" | "ready" | "noGame" | "tooLarge" | "failed";

/** Atlas PNG'sini three.js dokusuna çevirir (piksel görünümü, Y çevrilmez). */
async function atlasTexture(png: Uint8Array<ArrayBuffer>): Promise<THREE.Texture> {
  const url = URL.createObjectURL(new Blob([png], { type: "image/png" }));
  try {
    const img = new Image();
    img.src = url;
    await img.decode();
    const tex = new THREE.Texture(img);
    tex.flipY = false;
    tex.magFilter = THREE.NearestFilter;
    tex.minFilter = THREE.NearestFilter;
    tex.generateMipmaps = false;
    tex.colorSpace = THREE.SRGBColorSpace;
    tex.needsUpdate = true;
    return tex;
  } finally {
    URL.revokeObjectURL(url);
  }
}

function layerMesh(layer: MeshPacket["layers"][number], index: number, map: THREE.Texture) {
  const geo = new THREE.BufferGeometry();
  geo.setAttribute("position", new THREE.BufferAttribute(layer.positions, 3));
  geo.setAttribute("uv", new THREE.BufferAttribute(layer.uvs, 2));
  geo.setAttribute("color", new THREE.BufferAttribute(layer.colors, 4, true));
  geo.setIndex(new THREE.BufferAttribute(layer.indices, 1));
  // 0: opak, 1: kesik (yaprak, cam), 2: yarı saydam (su, renkli cam).
  const mat = new THREE.MeshBasicMaterial({
    map,
    vertexColors: true,
    side: THREE.DoubleSide,
    alphaTest: index === 1 ? 0.5 : 0,
    transparent: index === 2,
    depthWrite: index !== 2,
  });
  const mesh = new THREE.Mesh(geo, mat);
  mesh.renderOrder = index;
  return mesh;
}

/** Döndürülebilir 3D önizleme (K113): sürükle döndür, tekerlek yakınlaştır. */
export function SchematicViewer({ instanceId, path }: { instanceId: string; path: string }) {
  const { t } = useTranslation();
  const host = useRef<HTMLDivElement>(null);
  const reset = useRef<() => void>(() => {});
  const [status, setStatus] = useState<Status>("loading");
  const [simplified, setSimplified] = useState(false);

  useEffect(() => {
    const el = host.current;
    if (!el) return;
    let disposed = false;
    let cleanup = () => {};
    setStatus("loading");
    setSimplified(false);

    void (async () => {
      try {
        const buf = await ipc.schematicMesh(instanceId, path);
        if (disposed) return;
        if (buf.byteLength === 0) {
          setStatus("noGame");
          return;
        }
        const packet = decodeMeshPacket(buf);
        const map = await atlasTexture(packet.atlasPng);
        if (disposed) {
          map.dispose();
          return;
        }

        const renderer = new THREE.WebGLRenderer({ antialias: true, alpha: true });
        renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
        el.appendChild(renderer.domElement);
        const scene = new THREE.Scene();
        const meshes = packet.layers.flatMap((l, i) =>
          l.indices.length > 0 ? [layerMesh(l, i, map)] : [],
        );
        meshes.forEach((m) => scene.add(m));

        const center = new THREE.Vector3(
          (packet.min[0] + packet.max[0]) / 2,
          (packet.min[1] + packet.max[1]) / 2,
          (packet.min[2] + packet.max[2]) / 2,
        );
        const diag = Math.max(
          1,
          Math.hypot(
            packet.max[0] - packet.min[0],
            packet.max[1] - packet.min[1],
            packet.max[2] - packet.min[2],
          ),
        );
        const camera = new THREE.PerspectiveCamera(45, 1, 0.05, diag * 20);
        const controls = new OrbitControls(camera, renderer.domElement);
        controls.target.copy(center);
        controls.maxDistance = diag * 8;

        const render = () => renderer.render(scene, camera);
        reset.current = () => {
          // Kuzeydoğu-üstten, bütün yapıyı görecek uzaklıkta.
          const dir = new THREE.Vector3(1, 0.8, 1.2).normalize();
          camera.position.copy(center).addScaledVector(dir, diag * 1.1);
          controls.target.copy(center);
          controls.update();
          render();
        };
        const resize = () => {
          const w = Math.max(1, el.clientWidth);
          const h = Math.max(1, el.clientHeight);
          renderer.setSize(w, h);
          camera.aspect = w / h;
          camera.updateProjectionMatrix();
          render();
        };
        const observer = new ResizeObserver(resize);
        observer.observe(el);
        controls.addEventListener("change", render);
        resize();
        reset.current();
        setSimplified(packet.simplified);
        setStatus("ready");

        cleanup = () => {
          observer.disconnect();
          controls.removeEventListener("change", render);
          controls.dispose();
          for (const m of meshes) {
            m.geometry.dispose();
            m.material.dispose();
          }
          map.dispose();
          renderer.dispose();
          renderer.domElement.remove();
          reset.current = () => {};
        };
        if (disposed) cleanup();
      } catch (e) {
        if (disposed) return;
        // Çok fazla blok: bellek dolmasın diye Rust önizlemeyi reddeder.
        setStatus(toErrorPayload(e).code === "schematic.tooLarge" ? "tooLarge" : "failed");
      }
    })();

    return () => {
      disposed = true;
      cleanup();
    };
  }, [instanceId, path]);

  return (
    <div className="relative min-h-[260px] flex-[3] basis-0 overflow-hidden rounded-lg border border-line bg-[radial-gradient(circle_at_50%_40%,rgb(var(--mc-accent-rgb)/0.08),transparent_70%)]">
      <div ref={host} className="absolute inset-0" />
      {status === "loading" && (
        <div className="absolute inset-0 grid place-items-center text-sm text-muted">
          <span className="flex items-center gap-2">
            <Loader2 size={16} className="animate-spin" />
            {t("schematics.viewer.loading")}
          </span>
        </div>
      )}
      {(status === "noGame" || status === "tooLarge" || status === "failed") && (
        <div className="absolute inset-0 grid place-items-center p-6 text-center text-sm text-muted">
          {t(`schematics.viewer.${status}`)}
        </div>
      )}
      {status === "ready" && (
        <>
          <div className="absolute right-2 top-2">
            <IconButton label={t("schematics.viewer.reset")} onClick={() => reset.current()}>
              <RotateCcw size={16} />
            </IconButton>
          </div>
          <p className="pointer-events-none absolute bottom-2 left-3 text-[11px] text-muted">
            {t("schematics.viewer.hint")}
          </p>
          {simplified && (
            <p className="absolute left-3 top-2 rounded bg-warn/10 px-2 py-1 text-xs text-warn">
              {t("schematics.viewer.simplified")}
            </p>
          )}
        </>
      )}
    </div>
  );
}
