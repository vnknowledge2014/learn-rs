import * as THREE from 'three';

export function addInkEdges(
  mesh: THREE.Mesh,
  color = 0x1e242d,
  opacity = 0.45,
): THREE.LineSegments {
  const geo = new THREE.EdgesGeometry(mesh.geometry);
  const mat = new THREE.LineBasicMaterial({
    color,
    transparent: opacity < 1,
    opacity,
  });
  const segs = new THREE.LineSegments(geo, mat);
  mesh.add(segs);
  return segs;
}

export function createSilkscreenPlate(
  text: string,
  opts?: {
    bg?: string;
    fg?: string;
    border?: string;
    width?: number;
    height?: number;
    fontPx?: number;
  },
): THREE.Mesh {
  const w = opts?.width ?? 512;
  const h = opts?.height ?? 112;
  const canvas = document.createElement('canvas');
  canvas.width = w;
  canvas.height = h;
  const ctx = canvas.getContext('2d');
  if (ctx) {
    ctx.fillStyle = opts?.bg ?? '#181e27';
    ctx.fillRect(0, 0, w, h);
    ctx.strokeStyle = opts?.border ?? '#d65a2a';
    ctx.lineWidth = 6;
    ctx.strokeRect(4, 4, w - 8, h - 8);
    ctx.fillStyle = opts?.fg ?? '#f4f6f8';
    ctx.font = `700 ${opts?.fontPx ?? 42}px ui-monospace, SFMono-Regular, Menlo, monospace`;
    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';
    ctx.fillText(text, w / 2, h / 2 + 2);
  }
  const tex = new THREE.CanvasTexture(canvas);
  tex.colorSpace = THREE.SRGBColorSpace;
  tex.anisotropy = 4;
  const worldW = (w / 512) * 2.1;
  const worldH = (h / 512) * 2.1;
  const mat = new THREE.MeshBasicMaterial({
    map: tex,
    side: THREE.DoubleSide,
  });
  const mesh = new THREE.Mesh(new THREE.PlaneGeometry(worldW, worldH), mat);
  mesh.rotation.x = -Math.PI / 2;
  return mesh;
}

export function makeBox(
  w: number,
  h: number,
  d: number,
  color: number,
  roughness = 0.55,
  metalness = 0.15,
): THREE.Mesh {
  const geo = new THREE.BoxGeometry(w, h, d);
  const mat = new THREE.MeshStandardMaterial({ color, roughness, metalness });
  const m = new THREE.Mesh(geo, mat);
  m.castShadow = true;
  m.receiveShadow = true;
  return m;
}
