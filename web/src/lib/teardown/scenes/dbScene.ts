import * as THREE from 'three';
import { addInkEdges, createSilkscreenPlate, makeBox } from '../meshHelpers';
import { evaluateDbModel } from '../models/dbModel';
import type { Stage3dController } from '../stage3d';
import type { CutawayMode, TeardownParams, TeardownSceneHandle } from '../types';

export function buildDbScene(stage: Stage3dController): TeardownSceneHandle {
  const root = new THREE.Group();
  stage.machineRoot.add(root);

  // Base disk chassis
  const basePlate = makeBox(8.4, 0.22, 5.4, 0x1b222c, 0.65, 0.2);
  basePlate.position.set(0, -1.08, 0);
  addInkEdges(basePlate, 0x0d1218, 0.6);
  root.add(basePlate);

  // Bottom tier: LSM-Tree L0 / L1 / L2 SSTable tiers
  const lsmGroup = new THREE.Group();
  lsmGroup.position.set(-0.6, -0.78, 1.35);
  root.add(lsmGroup);

  const lsmTiers: THREE.Mesh[] = [];
  const tierWidths = [3.6, 5.0, 6.2];
  for (let i = 0; i < 3; i++) {
    const m = makeBox(tierWidths[i], 0.28, 1.15, i === 0 ? 0xd97706 : 0x2a455e, 0.55, 0.18);
    m.position.set(0, (2 - i) * 0.34 - 0.1, 0);
    addInkEdges(m, 0x10141a, 0.55);
    lsmTiers.push(m);
    lsmGroup.add(m);
  }

  const lblLsm = createSilkscreenPlate('LSM-TREE L0/L1/L2 TIERS', { bg: '#181e27', border: '#d97706' });
  lblLsm.position.set(-0.6, -0.96, 2.32);
  lblLsm.scale.setScalar(0.95);
  root.add(lblLsm);

  // Middle tier: 4KB Slotted-Page Glass Enclosure
  const pageGroup = new THREE.Group();
  pageGroup.position.set(-0.6, 0.35, -0.35);
  root.add(pageGroup);

  const pageShellMat = new THREE.MeshStandardMaterial({
    color: 0x3b4859,
    roughness: 0.45,
    metalness: 0.2,
    transparent: true,
    opacity: 0.22,
  });
  const pageShell = new THREE.Mesh(new THREE.BoxGeometry(6.8, 0.74, 2.2), pageShellMat);
  addInkEdges(pageShell, 0x8ea1b5, 0.65);
  pageGroup.add(pageShell);

  // 24B Header slab on left edge
  const headerSlab = makeBox(0.36, 0.52, 1.85, 0x3b82f6, 0.48, 0.2);
  headerSlab.position.set(-3.08, -0.05, 0);
  addInkEdges(headerSlab, 0x10141a, 0.5);
  pageGroup.add(headerSlab);

  // Up to 24 Slot Directory pointers (left -> right)
  const slotMeshes: THREE.Mesh[] = [];
  for (let i = 0; i < 24; i++) {
    const s = makeBox(0.08, 0.38, 1.45, 0xd65a2a, 0.48, 0.2);
    s.position.set(-2.72 + i * 0.115, -0.08, 0);
    slotMeshes.push(s);
    pageGroup.add(s);
  }

  // Up to 24 Tuple Blocks (right -> left)
  const tupleMeshes: THREE.Mesh[] = [];
  for (let i = 0; i < 24; i++) {
    const t = makeBox(0.11, 0.46, 1.72, 0x229964, 0.48, 0.16);
    t.position.set(3.08 - i * 0.135, -0.04, 0);
    addInkEdges(t, 0x10141a, 0.45);
    tupleMeshes.push(t);
    pageGroup.add(t);
  }

  const lblPage = createSilkscreenPlate('4KB SLOTTED PAGE (SLOTS -> <- TUPLES)', {
    bg: '#181e27',
    border: '#1e6b4b',
    width: 600,
  });
  lblPage.position.set(-0.6, -0.96, -2.05);
  lblPage.scale.setScalar(1.0);
  root.add(lblPage);

  // Right Zone: WAL Cylinder (Append-only durability log)
  const walGroup = new THREE.Group();
  walGroup.position.set(3.35, -0.1, -0.15);
  root.add(walGroup);

  const walGeo = new THREE.CylinderGeometry(0.68, 0.68, 1.75, 24);
  const walMat = new THREE.MeshStandardMaterial({ color: 0x229964, roughness: 0.48, metalness: 0.25 });
  const walCyl = new THREE.Mesh(walGeo, walMat);
  walCyl.castShadow = true;
  walCyl.receiveShadow = true;
  addInkEdges(walCyl, 0x10141a, 0.5);
  walGroup.add(walCyl);

  const lblWal = createSilkscreenPlate('WAL LOG', { bg: '#181e27', border: '#229964', width: 280 });
  lblWal.position.set(3.35, -0.96, 1.15);
  lblWal.scale.setScalar(0.82);
  root.add(lblWal);

  // Top Buffer Pool Frames (4x2 cache frames)
  const bpGroup = new THREE.Group();
  bpGroup.position.set(-0.6, 1.45, -0.35);
  root.add(bpGroup);
  const bpFrames: THREE.Mesh[] = [];
  for (let i = 0; i < 8; i++) {
    const col = i % 4;
    const row = Math.floor(i / 4);
    const f = makeBox(1.15, 0.16, 0.78, 0x344254, 0.5, 0.2);
    f.position.set((col - 1.5) * 1.4, 0, (row - 0.5) * 0.96);
    addInkEdges(f, 0x10141a, 0.55);
    bpFrames.push(f);
    bpGroup.add(f);
  }

  let tClock = 0;

  function update(params: TeardownParams, cutaway: CutawayMode, _theme: 'light' | 'dark', dt: number) {
    const res = evaluateDbModel(params);
    const st = res.state;
    tClock += dt * 2.4;

    const alpha = 1 - Math.exp(-Math.min(0.1, dt) * 8);
    const targetPageY = cutaway === 'exploded' ? 0.55 : 0.22;
    const targetBpY = cutaway === 'exploded' ? 2.15 : cutaway === 'glass' ? 1.42 : 1.05;
    const targetShellOpacity = cutaway === 'solid' ? 0.78 : 0.16;

    pageGroup.position.y += (targetPageY - pageGroup.position.y) * alpha;
    bpGroup.position.y += (targetBpY - bpGroup.position.y) * alpha;
    pageShellMat.opacity += (targetShellOpacity - pageShellMat.opacity) * alpha;
    pageShellMat.depthWrite = targetShellOpacity > 0.65;

    const effectiveCount = st.compacted ? Math.max(1, st.tuples - st.deletedCount) : st.tuples;
    const liveLimit = st.tuples - st.deletedCount;

    for (let i = 0; i < 24; i++) {
      const visible = i < effectiveCount;
      const isDead = !st.compacted && i >= liveLimit && i < st.tuples;

      const sm = slotMeshes[i];
      sm.visible = visible;
      if (visible) {
        (sm.material as THREE.MeshStandardMaterial).color.setHex(isDead ? 0x6b7280 : 0xd65a2a);
      }

      const tm = tupleMeshes[i];
      tm.visible = visible;
      if (visible) {
        const tMat = tm.material as THREE.MeshStandardMaterial;
        tMat.color.setHex(isDead ? 0x6b7280 : 0x229964);
        tMat.emissive.setHex(isDead ? 0x000000 : 0x082a1a);
      }
    }

    // WAL cylinder color: green synced vs warning red pulse if fsync disabled
    if (st.walSynced) {
      walMat.color.setHex(0x229964);
      walMat.emissive.setHex(0x0a2e1d);
    } else {
      const warn = Math.sin(tClock * 2.5) > 0;
      walMat.color.setHex(warn ? 0xd93829 : 0xb45309);
      walMat.emissive.setHex(0x45120c);
    }

    // LSM tiers reflect compaction cleanly
    const l0 = lsmTiers[0];
    const l0Mat = l0.material as THREE.MeshStandardMaterial;
    l0.scale.x = st.compacted ? 0.55 : 1 + Math.min(0.45, st.deletedCount * 0.04);
    l0Mat.color.setHex(st.compacted ? 0x229964 : st.deletedCount >= 5 ? 0xd93829 : 0xd97706);

    // Buffer pool active frames
    bpFrames.forEach((f, i) => {
      const fMat = f.material as THREE.MeshStandardMaterial;
      const active = i < Math.ceil(effectiveCount / 3);
      fMat.color.setHex(active ? 0xd65a2a : 0x334155);
      fMat.emissive.setHex(active ? 0x240b02 : 0x000000);
    });
  }

  return {
    update,
    setCameraPreset: (p) => stage.setCameraPreset(p),
    dispose: () => {
      stage.machineRoot.remove(root);
    },
  };
}
