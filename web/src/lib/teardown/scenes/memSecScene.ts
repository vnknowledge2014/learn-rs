import * as THREE from 'three';
import { addInkEdges, createSilkscreenPlate, makeBox } from '../meshHelpers';
import { evaluateMemSecModel } from '../models/memSecModel';
import type { Stage3dController } from '../stage3d';
import type { CutawayMode, TeardownParams, TeardownSceneHandle } from '../types';

export function buildMemSecScene(stage: Stage3dController): TeardownSceneHandle {
  const root = new THREE.Group();
  stage.machineRoot.add(root);

  const base = makeBox(8.6, 0.22, 5.4, 0x161c24, 0.65, 0.2);
  base.position.set(0, -1.06, 0);
  addInkEdges(base, 0x0b0f14, 0.65);
  root.add(base);

  // Left: Process Virtual Address Space Tower (.text -> Heap up -> Stack down)
  const vaTower = new THREE.Group();
  vaTower.position.set(-2.75, -0.05, 0);
  root.add(vaTower);

  const textSeg = makeBox(1.85, 0.48, 1.85, 0x3b82f6, 0.5, 0.2);
  textSeg.position.set(0, -0.66, 0);
  addInkEdges(textSeg, 0x10141a, 0.55);
  vaTower.add(textSeg);

  const heapSeg = makeBox(1.85, 0.65, 1.85, 0x229964, 0.5, 0.2);
  heapSeg.position.set(0, -0.02, 0);
  addInkEdges(heapSeg, 0x10141a, 0.55);
  vaTower.add(heapSeg);

  const stackSeg = makeBox(1.85, 0.72, 1.85, 0xd65a2a, 0.48, 0.22);
  stackSeg.position.set(0, 0.96, 0);
  addInkEdges(stackSeg, 0x10141a, 0.55);
  vaTower.add(stackSeg);

  const lblVa = createSilkscreenPlate('VIRTUAL ADDR SPACE', { bg: '#181e27', border: '#3b82f6' });
  lblVa.position.set(-2.75, -0.94, 1.9);
  lblVa.scale.setScalar(0.88);
  root.add(lblVa);

  // Right: Magnified Stack Frame Slabs (16 chunks x 4B = 64B)
  // 0..7 = buf[32], 8..9 = Canary, 10..11 = Saved RBP, 12..13 = RIP, 14..15 = Caller
  const frameGroup = new THREE.Group();
  frameGroup.position.set(1.25, -0.62, 0);
  root.add(frameGroup);

  const slotSlabs: THREE.Mesh[] = [];
  for (let i = 0; i < 16; i++) {
    const col = i % 8;
    const row = Math.floor(i / 8);
    const m = makeBox(0.55, 0.55, 1.3, 0x229964, 0.46, 0.18);
    m.position.set((col - 3.5) * 0.68, 0.28, (row - 0.5) * 1.65);
    addInkEdges(m, 0x10141a, 0.55);
    slotSlabs.push(m);
    frameGroup.add(m);
  }

  // Rust Bounds Guard Shield wall right at byte 32 (between row 0 buf[32] and row 1 Canary/RBP/RIP)
  const shieldMat = new THREE.MeshStandardMaterial({
    color: 0x10b981,
    emissive: 0x064e3b,
    roughness: 0.35,
    metalness: 0.25,
    transparent: true,
    opacity: 0.88,
  });
  const rustShield = new THREE.Mesh(new THREE.BoxGeometry(5.55, 1.15, 0.16), shieldMat);
  rustShield.position.set(1.25, -0.1, 0);
  addInkEdges(rustShield, 0x6ee7b7, 0.9);
  root.add(rustShield);

  const lblBuf = createSilkscreenPlate('ROW 1: buf[0..32B] · SAFE SLICE', {
    bg: '#181e27',
    border: '#229964',
    width: 600,
  });
  lblBuf.position.set(1.25, -0.94, -1.85);
  lblBuf.scale.setScalar(0.95);
  root.add(lblBuf);

  const lblRip = createSilkscreenPlate('ROW 2: CANARY · RBP · RETURN RIP', {
    bg: '#181e27',
    border: '#d93829',
    width: 600,
  });
  lblRip.position.set(1.25, -0.94, 1.92);
  lblRip.scale.setScalar(0.95);
  root.add(lblRip);

  let pulse = 0;

  function update(params: TeardownParams, cutaway: CutawayMode, _theme: 'light' | 'dark', dt: number) {
    const res = evaluateMemSecModel(params);
    const st = res.state;
    pulse += dt * 3;

    const alpha = 1 - Math.exp(-Math.min(0.1, dt) * 8);
    const shieldTargetY = st.rustBoundsCheck ? -0.15 : -1.55;
    rustShield.position.y += (shieldTargetY - rustShield.position.y) * alpha;
    rustShield.visible = rustShield.position.y > -1.3;

    const filledChunks = Math.ceil(
      (st.rustBoundsCheck && st.payloadBytes > 32 ? 32 : st.payloadBytes) / 4,
    );

    for (let i = 0; i < 16; i++) {
      const m = slotSlabs[i];
      const mat = m.material as THREE.MeshStandardMaterial;
      const isWritten = i < filledChunks;
      const isDangerZone = i >= 8;
      const isRip = i === 12 || i === 13;
      const isCanary = i === 8 || i === 9;

      if (i < 8) {
        mat.color.setHex(isWritten ? 0x229964 : 0x334155);
        mat.emissive.setHex(isWritten ? 0x0a2e1d : 0x000000);
        m.scale.y = isWritten ? 1.15 : 0.7;
      } else if (isDangerZone && isWritten) {
        const alertFlash = Math.sin(pulse) > 0;
        mat.color.setHex(isCanary && st.stackCanary ? 0xf59e0b : alertFlash ? 0xef4444 : 0xb91c1c);
        mat.emissive.setHex(isRip ? 0x7f1d1d : 0x45120c);
        m.scale.y = 1.45;
      } else if (isCanary) {
        mat.color.setHex(st.stackCanary ? 0x0ea5e9 : 0x3b4252);
        mat.emissive.setHex(st.stackCanary ? 0x082f49 : 0x000000);
        m.scale.y = st.stackCanary ? 1.1 : 0.75;
      } else if (isRip) {
        mat.color.setHex(st.nxEnabled ? 0x6366f1 : 0x475569);
        mat.emissive.setHex(0x000000);
        m.scale.y = 1.05;
      } else {
        mat.color.setHex(0x334155);
        mat.emissive.setHex(0x000000);
        m.scale.y = 0.75;
      }

      const expLift = cutaway === 'exploded' && i >= 8 ? 0.35 : 0;
      m.position.y = (m.scale.y * 0.55) * 0.5 + expLift;
    }

    const sMat = stackSeg.material as THREE.MeshStandardMaterial;
    sMat.color.setHex(st.ripCorrupted && !st.rustBoundsCheck ? 0xd93829 : 0xd65a2a);
  }

  return {
    update,
    setCameraPreset: (p) => stage.setCameraPreset(p),
    dispose: () => {
      stage.machineRoot.remove(root);
    },
  };
}
