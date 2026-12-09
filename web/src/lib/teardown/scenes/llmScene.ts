import * as THREE from 'three';
import { addInkEdges, createSilkscreenPlate, makeBox } from '../meshHelpers';
import { evaluateLlmModel } from '../models/llmModel';
import type { Stage3dController } from '../stage3d';
import type { CutawayMode, TeardownParams, TeardownSceneHandle } from '../types';

export function buildLlmScene(stage: Stage3dController): TeardownSceneHandle {
  const root = new THREE.Group();
  stage.machineRoot.add(root);

  const chassis = makeBox(8.8, 0.22, 5.6, 0x161c24, 0.65, 0.2);
  chassis.position.set(0, -1.06, 0);
  addInkEdges(chassis, 0x0b0f14, 0.65);
  root.add(chassis);

  // Left Side: Transformer Attention Projection + 8 MoE Experts (2 active)
  const kvPrism = makeBox(1.8, 1.15, 3.2, 0x3b82f6, 0.48, 0.22);
  kvPrism.position.set(-2.95, -0.35, -0.35);
  addInkEdges(kvPrism, 0x10141a, 0.6);
  root.add(kvPrism);

  const expertBoxes: THREE.Mesh[] = [];
  for (let i = 0; i < 8; i++) {
    const col = i % 2;
    const row = Math.floor(i / 2);
    const m = makeBox(0.55, 0.85, 0.62, 0x334155, 0.5, 0.2);
    m.position.set(-1.35 + col * 0.72, -0.5, -1.45 + row * 0.86);
    addInkEdges(m, 0x10141a, 0.5);
    expertBoxes.push(m);
    root.add(m);
  }

  const lblMoe = createSilkscreenPlate('KV PROJ + 2/8 MOE EXPERTS', {
    bg: '#181e27',
    border: '#3b82f6',
    width: 580,
  });
  lblMoe.position.set(-2.05, -0.94, 2.25);
  lblMoe.scale.setScalar(0.88);
  root.add(lblMoe);

  // Right Side: 24 Physical VRAM Blocks (6 x 4)
  const vramGroup = new THREE.Group();
  vramGroup.position.set(2.1, -0.78, 0.0);
  root.add(vramGroup);

  const vramBlocks: THREE.Mesh[] = [];
  for (let i = 0; i < 24; i++) {
    const col = i % 6;
    const row = Math.floor(i / 6);
    const blk = makeBox(0.54, 0.52, 0.68, 0x229964, 0.48, 0.2);
    blk.position.set((col - 2.5) * 0.66, 0.28, (row - 1.5) * 0.86);
    addInkEdges(blk, 0x10141a, 0.55);
    vramBlocks.push(blk);
    vramGroup.add(blk);
  }

  const lblVram = createSilkscreenPlate('24GB VRAM BLOCK TABLE', {
    bg: '#181e27',
    border: '#d65a2a',
    width: 560,
  });
  lblVram.position.set(2.1, -0.94, 2.25);
  lblVram.scale.setScalar(0.88);
  root.add(lblVram);

  // Top translucent Paging MMU cover over VRAM table
  const mmuLidMat = new THREE.MeshStandardMaterial({
    color: 0xc8ccd4,
    roughness: 0.45,
    metalness: 0.3,
    transparent: true,
    opacity: 0.2,
  });
  const mmuLid = new THREE.Mesh(new THREE.BoxGeometry(4.2, 0.14, 3.6), mmuLidMat);
  mmuLid.position.set(2.1, 0.85, 0);
  addInkEdges(mmuLid, 0x94a3b8, 0.6);
  root.add(mmuLid);

  let phase = 0;

  function update(params: TeardownParams, cutaway: CutawayMode, _theme: 'light' | 'dark', dt: number) {
    const res = evaluateLlmModel(params);
    const st = res.state;
    phase += dt * 2.5;

    const alpha = 1 - Math.exp(-Math.min(0.1, dt) * 8);
    const targetLidY = cutaway === 'exploded' ? 1.85 : cutaway === 'glass' ? 0.92 : 0.48;
    const targetOp = cutaway === 'solid' ? 0.85 : 0.16;
    mmuLid.position.y += (targetLidY - mmuLid.position.y) * alpha;
    mmuLidMat.opacity += (targetOp - mmuLidMat.opacity) * alpha;
    mmuLidMat.depthWrite = targetOp > 0.65;

    // KV Attention width: MHA widest, GQA medium, MLA compact latent prism
    const targetKvScaleZ = st.kvMode === 'mha' ? 1.15 : st.kvMode === 'gqa' ? 0.72 : 0.42;
    kvPrism.scale.z += (targetKvScaleZ - kvPrism.scale.z) * alpha;
    const kvMat = kvPrism.material as THREE.MeshStandardMaterial;
    kvMat.color.setHex(st.kvMode === 'mla' ? 0x229964 : st.kvMode === 'gqa' ? 0x3b82f6 : 0xd97706);

    // 2 of 8 MoE Experts light up dynamically
    const e1 = Math.floor(phase * 0.4) % 8;
    const e2 = (e1 + 3) % 8;
    expertBoxes.forEach((eb, i) => {
      const active = i === e1 || i === e2;
      const mat = eb.material as THREE.MeshStandardMaterial;
      mat.color.setHex(active ? 0xd65a2a : 0x334155);
      mat.emissive.setHex(active ? 0x451605 : 0x000000);
      eb.scale.y = active ? 1.3 : 0.75;
      eb.position.y = -0.9 + (eb.scale.y * 0.85) * 0.5 + (cutaway === 'exploded' ? 0.25 : 0);
    });

    // Allocate 24 VRAM physical blocks accurately
    const sharedBlocks = st.allocator === 'paged' ? Math.round((st.prefixSharePct / 100) * 6) : 0;
    const activeBlocks = Math.min(24 - sharedBlocks, Math.max(2, Math.round(st.activeKvGb)));
    const wasteBlocks =
      st.allocator === 'contiguous'
        ? Math.min(24 - sharedBlocks - activeBlocks, Math.max(2, Math.round(st.wastedVramGb)))
        : 0;

    for (let i = 0; i < 24; i++) {
      const b = vramBlocks[i];
      const mat = b.material as THREE.MeshStandardMaterial;
      if (i < sharedBlocks) {
        // Amber Radix Shared Prefix blocks
        mat.color.setHex(0xf59e0b);
        mat.emissive.setHex(0x452703);
        mat.opacity = 1;
        mat.transparent = false;
        b.scale.y = 1.25;
      } else if (i < sharedBlocks + activeBlocks) {
        // Healthy Active KV blocks
        mat.color.setHex(0x229964);
        mat.emissive.setHex(0x092c1b);
        mat.opacity = 1;
        mat.transparent = false;
        b.scale.y = 1.0;
      } else if (i < sharedBlocks + activeBlocks + wasteBlocks) {
        // Fragmented Dead Reserved VRAM (Contiguous mode)
        mat.color.setHex(0xd93829);
        mat.emissive.setHex(0x52120c);
        mat.transparent = true;
        mat.opacity = 0.78;
        b.scale.y = 0.85;
      } else {
        // Free VRAM capacity
        mat.color.setHex(0x2d3748);
        mat.emissive.setHex(0x000000);
        mat.transparent = true;
        mat.opacity = 0.32;
        b.scale.y = 0.3;
      }
      b.position.y = (b.scale.y * 0.52) * 0.5 + (cutaway === 'exploded' ? 0.12 : 0);
    }
  }

  return {
    update,
    setCameraPreset: (p) => stage.setCameraPreset(p),
    dispose: () => {
      stage.machineRoot.remove(root);
    },
  };
}
