import * as THREE from 'three';
import { addInkEdges, createSilkscreenPlate, makeBox } from '../meshHelpers';
import { evaluateGpuModel } from '../models/gpuModel';
import type { Stage3dController } from '../stage3d';
import type { CutawayMode, TeardownParams, TeardownSceneHandle } from '../types';

export function buildGpuScene(stage: Stage3dController): TeardownSceneHandle {
  const root = new THREE.Group();
  stage.machineRoot.add(root);

  // GPU SM PCB base
  const pcb = makeBox(8.6, 0.24, 5.8, 0x1b2430, 0.65, 0.2);
  pcb.position.set(0, -1.05, 0);
  addInkEdges(pcb, 0x0d1218, 0.65);
  root.add(pcb);

  // Global HBM memory bank bar at back
  const hbmBase = makeBox(7.8, 0.34, 0.9, 0x283548, 0.55, 0.3);
  hbmBase.position.set(0, -0.78, -2.15);
  addInkEdges(hbmBase, 0x0f141a, 0.6);
  root.add(hbmBase);

  const lblWarp = createSilkscreenPlate('SM WARP (32 THREADS)', { bg: '#181e27', border: '#d65a2a' });
  lblWarp.position.set(-2.2, -0.92, 2.38);
  lblWarp.scale.setScalar(0.9);
  root.add(lblWarp);

  const lblBanks = createSilkscreenPlate('32 SHARED MEM BANKS', { bg: '#181e27', border: '#1e6b4b' });
  lblBanks.position.set(2.1, -0.92, 2.38);
  lblBanks.scale.setScalar(0.9);
  root.add(lblBanks);

  // 32 Shared Memory Bank columns arranged 8 cols x 4 rows (banks 0..31)
  const bankGroup = new THREE.Group();
  bankGroup.position.set(0, -0.82, 0.25);
  root.add(bankGroup);

  const bankMeshes: THREE.Mesh[] = [];
  for (let b = 0; b < 32; b++) {
    const col = b % 8;
    const row = Math.floor(b / 8);
    const m = makeBox(0.68, 0.4, 0.68, 0x229964, 0.48, 0.15);
    m.position.set((col - 3.5) * 0.92, 0.2, (row - 1.5) * 0.95);
    addInkEdges(m, 0x14181e, 0.5);
    bankMeshes.push(m);
    bankGroup.add(m);
  }

  // Top Floating Deck: 32 Warp Thread Units
  const warpDeck = new THREE.Group();
  warpDeck.position.set(0, 1.35, 0.25);
  root.add(warpDeck);

  const deckFrame = makeBox(7.8, 0.14, 4.1, 0x2a3342, 0.55, 0.35);
  (deckFrame.material as THREE.MeshStandardMaterial).transparent = true;
  (deckFrame.material as THREE.MeshStandardMaterial).opacity = 0.28;
  addInkEdges(deckFrame, 0x6b7280, 0.55);
  warpDeck.add(deckFrame);

  const threadMeshes: THREE.Mesh[] = [];
  for (let t = 0; t < 32; t++) {
    const col = t % 8;
    const row = Math.floor(t / 8);
    const m = makeBox(0.46, 0.24, 0.46, 0xd65a2a, 0.45, 0.25);
    m.position.set((col - 3.5) * 0.92, 0.16, (row - 1.5) * 0.95);
    addInkEdges(m, 0x171a1f, 0.45);
    threadMeshes.push(m);
    warpDeck.add(m);
  }

  // Vertical connection lines from active warp threads -> target Shared Memory banks
  const beamGeo = new THREE.BufferGeometry();
  const beamPositions = new Float32Array(32 * 6);
  beamGeo.setAttribute('position', new THREE.BufferAttribute(beamPositions, 3));
  const beamMat = new THREE.LineBasicMaterial({ color: 0xf59e0b, transparent: true, opacity: 0.72 });
  const beamLines = new THREE.LineSegments(beamGeo, beamMat);
  root.add(beamLines);

  // Global HBM burst pulses along back row
  const hbmPulses: THREE.Mesh[] = [];
  for (let i = 0; i < 8; i++) {
    const p = makeBox(0.55, 0.26, 0.32, 0x229964, 0.45, 0.2);
    p.position.set((i - 3.5) * 0.92, -0.45, -2.15);
    addInkEdges(p, 0x10141a, 0.4);
    hbmPulses.push(p);
    root.add(p);
  }

  let clockTime = 0;

  function update(params: TeardownParams, cutaway: CutawayMode, _theme: 'light' | 'dark', dt: number) {
    const evalRes = evaluateGpuModel(params);
    const st = evalRes.state;
    clockTime += dt * 2.5;

    const deckMat = deckFrame.material as THREE.MeshStandardMaterial;
    const targetDeckY = cutaway === 'exploded' ? 2.25 : cutaway === 'glass' ? 1.45 : 1.05;
    const targetDeckOpacity = cutaway === 'solid' ? 0.82 : 0.2;
    const alpha = 1 - Math.exp(-Math.min(0.1, dt) * 8);

    warpDeck.position.y += (targetDeckY - warpDeck.position.y) * alpha;
    deckMat.opacity += (targetDeckOpacity - deckMat.opacity) * alpha;

    // Color & elevate each of 32 Shared Memory Bank columns strictly from st.bankCounts[b]
    for (let b = 0; b < 32; b++) {
      const count = st.bankCounts[b];
      const m = bankMeshes[b];
      const mat = m.material as THREE.MeshStandardMaterial;

      const targetH = count === 0 ? 0.14 : Math.min(2.1, 0.32 + (count - 1) * 0.11);
      m.scale.y = targetH / 0.4;
      m.position.y = (m.scale.y * 0.4) * 0.5;

      if (count === 0) {
        mat.color.setHex(0x3a4350);
        mat.emissive.setHex(0x000000);
      } else if (count === 1) {
        mat.color.setHex(0x229964);
        mat.emissive.setHex(0x0b3622);
      } else if (count <= 4) {
        mat.color.setHex(0xd97706);
        mat.emissive.setHex(0x4a2404);
      } else {
        const pulse = (Math.sin(clockTime * 2.2) + 1) * 0.5;
        mat.color.setHex(0xd93829);
        mat.emissive.setHex(0x6b140c);
        mat.emissiveIntensity = 0.35 + pulse * 0.45;
      }
    }

    // Update 32 Warp Thread boxes & exact thread -> bank beam rays
    const attr = beamGeo.getAttribute('position') as THREE.BufferAttribute;
    for (let t = 0; t < 32; t++) {
      const maskedOff = st.divergent && t >= 16;
      const tm = threadMeshes[t];
      const tMat = tm.material as THREE.MeshStandardMaterial;
      tMat.color.setHex(maskedOff ? 0x3b424d : 0xd65a2a);
      tMat.emissive.setHex(maskedOff ? 0x000000 : 0x3a1204);
      tm.scale.y = maskedOff ? 0.55 : 1.05;

      const targetBank = st.bankByThread[t];
      const srcWorldY = warpDeck.position.y + 0.05;
      const dstMesh = bankMeshes[targetBank];
      const dstX = dstMesh.position.x;
      const dstY = bankGroup.position.y + dstMesh.scale.y * 0.4;
      const dstZ = bankGroup.position.z + dstMesh.position.z;

      if (maskedOff) {
        attr.setXYZ(t * 2, tm.position.x, srcWorldY, warpDeck.position.z + tm.position.z);
        attr.setXYZ(t * 2 + 1, tm.position.x, srcWorldY, warpDeck.position.z + tm.position.z);
      } else {
        attr.setXYZ(t * 2, tm.position.x, srcWorldY, warpDeck.position.z + tm.position.z);
        attr.setXYZ(t * 2 + 1, dstX, dstY, dstZ);
      }
    }
    attr.needsUpdate = true;
    beamMat.color.setHex(st.bankConflictWays > 2 ? 0xd93829 : 0x229964);

    // HBM global memory coalesced vs scattered indicator
    hbmPulses.forEach((p, i) => {
      const pMat = p.material as THREE.MeshStandardMaterial;
      if (st.coalesced) {
        pMat.color.setHex(0x229964);
        p.scale.y = 1.0 + Math.sin(clockTime) * 0.12;
      } else {
        const odd = i % 2 === 1;
        pMat.color.setHex(odd ? 0xd93829 : 0xd97706);
        p.scale.y = odd ? 1.8 : 0.6;
      }
    });
  }

  return {
    update,
    setCameraPreset: (preset) => stage.setCameraPreset(preset),
    dispose: () => {
      stage.machineRoot.remove(root);
    },
  };
}
