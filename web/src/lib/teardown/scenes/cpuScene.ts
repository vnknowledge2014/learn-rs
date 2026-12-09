import * as THREE from 'three';
import { addInkEdges, createSilkscreenPlate, makeBox } from '../meshHelpers';
import { evaluateCpuModel } from '../models/cpuModel';
import type { Stage3dController } from '../stage3d';
import type { CutawayMode, TeardownParams, TeardownSceneHandle } from '../types';

export function buildCpuScene(stage: Stage3dController): TeardownSceneHandle {
  const root = new THREE.Group();
  stage.machineRoot.add(root);

  // Substrate green/slate PCB base
  const pcb = makeBox(8.6, 0.24, 5.4, 0x1d4d3e, 0.65, 0.1);
  pcb.position.set(0, -0.95, 0);
  addInkEdges(pcb, 0x0d1f18, 0.65);
  root.add(pcb);

  // Socket frame
  const socket = makeBox(5.6, 0.22, 4.4, 0x2c3440, 0.6, 0.35);
  socket.position.set(-1.1, -0.72, 0);
  addInkEdges(socket, 0x12161c, 0.6);
  root.add(socket);

  // Silicon interposer die base
  const dieBase = makeBox(5.1, 0.16, 3.9, 0x1a2029, 0.5, 0.3);
  dieBase.position.set(-1.1, -0.53, 0);
  addInkEdges(dieBase, 0x4b5563, 0.5);
  root.add(dieBase);

  // Zone silkscreen labels
  const lblPipe = createSilkscreenPlate('5-STAGE PIPELINE (IF→WB)', { bg: '#181e27', border: '#d65a2a' });
  lblPipe.position.set(-2.1, -0.44, -1.62);
  lblPipe.scale.setScalar(0.86);
  root.add(lblPipe);

  const lblCache = createSilkscreenPlate('L1 · L2 · L3 CACHE (64B)', { bg: '#181e27', border: '#1e6b4b' });
  lblCache.position.set(0.15, -0.44, -1.62);
  lblCache.scale.setScalar(0.82);
  root.add(lblCache);

  const lblDram = createSilkscreenPlate('DRAM DIMM', { bg: '#181e27', border: '#d65a2a', width: 300 });
  lblDram.position.set(2.55, -0.82, 2.18);
  lblDram.scale.setScalar(0.95);
  root.add(lblDram);

  // Pipeline 5 stages: IF, ID, EX, MEM, WB
  const pipeGroup = new THREE.Group();
  pipeGroup.position.set(-2.25, -0.22, -0.55);
  root.add(pipeGroup);

  const stageMeshes: THREE.Mesh[] = [];
  for (let i = 0; i < 5; i++) {
    const m = makeBox(0.5, 0.42, 0.85, 0xd65a2a, 0.45, 0.2);
    m.position.set((i - 2) * 0.62, 0, 0);
    addInkEdges(m, 0x171a1f, 0.5);
    stageMeshes.push(m);
    pipeGroup.add(m);
  }

  // SIMD 8 Vector Lanes behind pipeline
  const simdGroup = new THREE.Group();
  simdGroup.position.set(-2.25, -0.22, 0.85);
  root.add(simdGroup);

  const simdMeshes: THREE.Mesh[] = [];
  for (let i = 0; i < 8; i++) {
    const m = makeBox(0.26, 0.48, 0.72, 0xd65a2a, 0.48, 0.2);
    m.position.set((i - 3.5) * 0.36, 0, 0);
    addInkEdges(m, 0x171a1f, 0.45);
    simdMeshes.push(m);
    simdGroup.add(m);
  }

  // L1 / L2 / L3 Cache 4x4 grid (16 64B cache lines)
  const cacheGroup = new THREE.Group();
  cacheGroup.position.set(0.25, -0.24, 0.15);
  root.add(cacheGroup);

  const cacheMeshes: THREE.Mesh[] = [];
  for (let i = 0; i < 16; i++) {
    const col = i % 4;
    const row = Math.floor(i / 4);
    const m = makeBox(0.36, 0.34, 0.44, 0x229964, 0.5, 0.15);
    m.position.set((col - 1.5) * 0.48, 0, (row - 1.5) * 0.58);
    addInkEdges(m, 0x171a1f, 0.45);
    cacheMeshes.push(m);
    cacheGroup.add(m);
  }

  // DRAM DIMM Module on the right (tucked comfortably inside viewport)
  const dramStick = makeBox(0.65, 0.86, 3.6, 0x233044, 0.5, 0.3);
  dramStick.position.set(2.55, -0.42, 0.1);
  addInkEdges(dramStick, 0x10141a, 0.65);
  root.add(dramStick);

  for (let i = 0; i < 6; i++) {
    const chip = makeBox(0.72, 0.42, 0.42, 0x12161c, 0.6, 0.2);
    chip.position.set(2.55, -0.35, -1.25 + i * 0.54);
    addInkEdges(chip, 0x4b5563, 0.45);
    root.add(chip);
  }

  // Animated 64B cache packets flowing between DRAM <-> Cache
  const packetGroup = new THREE.Group();
  root.add(packetGroup);
  const packets: THREE.Mesh[] = [];
  for (let i = 0; i < 6; i++) {
    const pkt = makeBox(0.26, 0.14, 0.2, 0xf59e0b, 0.4, 0.25);
    pkt.position.set(1.5, -0.36, -0.8 + i * 0.32);
    packets.push(pkt);
    packetGroup.add(pkt);
  }

  // Copper/Nickel Heat Spreader Lid (IHS) — retracts & tilts back in exploded mode
  const lidMat = new THREE.MeshStandardMaterial({
    color: 0xc8ccd4,
    roughness: 0.48,
    metalness: 0.45,
    transparent: false,
    opacity: 1,
  });
  const lid = new THREE.Mesh(new THREE.BoxGeometry(5.2, 0.28, 3.9), lidMat);
  lid.position.set(-1.1, 0.34, 0);
  lid.castShadow = false;
  lid.receiveShadow = true;
  addInkEdges(lid, 0x1e242d, 0.55);
  root.add(lid);

  const lidPlate = createSilkscreenPlate('RUST CPU · 64B CACHE', {
    bg: '#b9bfca',
    fg: '#171a1f',
    border: '#b03d12',
  });
  lidPlate.position.set(0, 0.145, 0);
  lid.add(lidPlate);

  let phase = 0;
  let lastEval = evaluateCpuModel({});

  function update(params: TeardownParams, cutaway: CutawayMode, _theme: 'light' | 'dark', dt: number) {
    lastEval = evaluateCpuModel(params);
    const st = lastEval.state;
    phase += dt * (st.l1HitPct >= 75 ? 2.6 : 0.9);

    // Cutaway mode animation: retract/hinge lid back in exploded so silicon die is 100% clear
    const targetLidY = cutaway === 'exploded' ? 2.05 : cutaway === 'glass' ? 0.52 : 0.24;
    const targetLidZ = cutaway === 'exploded' ? -2.75 : 0;
    const targetRotX = cutaway === 'exploded' ? -0.62 : 0;
    const targetOpacity = cutaway === 'solid' ? 0.96 : cutaway === 'glass' ? 0.12 : 0.72;
    const lerpAlpha = 1 - Math.exp(-Math.min(0.1, dt) * 8);

    lid.position.y += (targetLidY - lid.position.y) * lerpAlpha;
    lid.position.z += (targetLidZ - lid.position.z) * lerpAlpha;
    lid.rotation.x += (targetRotX - lid.rotation.x) * lerpAlpha;
    lid.castShadow = cutaway === 'solid';
    lidMat.transparent = targetOpacity < 0.99;
    lidMat.opacity += (targetOpacity - lidMat.opacity) * lerpAlpha;
    lidMat.depthWrite = targetOpacity > 0.65;

    // Explode internal tiers upward clearly above PCB
    const tierLift = cutaway === 'exploded' ? 0.45 : cutaway === 'glass' ? 0.18 : 0;
    pipeGroup.position.y += (-0.22 + tierLift - pipeGroup.position.y) * lerpAlpha;
    simdGroup.position.y += (-0.22 + tierLift * 0.75 - simdGroup.position.y) * lerpAlpha;
    cacheGroup.position.y += (-0.24 + tierLift * 0.55 - cacheGroup.position.y) * lerpAlpha;

    // Pipeline stage colors: red flush pulse when random branch misprediction happens
    stageMeshes.forEach((m, i) => {
      const mat = m.material as THREE.MeshStandardMaterial;
      if (st.branchPattern === 'random') {
        const flush = Math.sin(phase * 2.2 - i * 0.7) > 0;
        mat.color.setHex(flush ? 0xd93829 : 0x5c3438);
        mat.emissive.setHex(flush ? 0x55120c : 0x000000);
        m.scale.y = flush ? 0.55 : 1.05;
      } else {
        const pulse = (Math.sin(phase * 2.4 - i * 0.8) + 1) * 0.5;
        mat.color.setHex(0xd65a2a);
        mat.emissive.setHex(0x3a1406);
        mat.emissiveIntensity = 0.25 + pulse * 0.4;
        m.scale.y = 0.9 + pulse * 0.22;
      }
    });

    // SIMD lane highlights (1, 4, or 8 active lanes)
    simdMeshes.forEach((m, i) => {
      const active = i < st.simdWidth;
      const mat = m.material as THREE.MeshStandardMaterial;
      mat.color.setHex(active ? 0xd65a2a : 0x3f4752);
      mat.emissive.setHex(active ? 0x2b0e04 : 0x000000);
      m.scale.y = active ? 1.05 + Math.sin(phase * 3 + i * 0.4) * 0.12 : 0.45;
    });

    // Cache lines: green = hit, red/amber = miss
    cacheMeshes.forEach((m, i) => {
      const mat = m.material as THREE.MeshStandardMaterial;
      const isHit = i < st.cacheLinesHit;
      mat.color.setHex(isHit ? 0x229964 : 0xd93829);
      mat.emissive.setHex(isHit ? 0x0a2e1d : 0x45120c);
      m.scale.y = isHit ? 1.0 + Math.sin(phase + i * 0.3) * 0.08 : 0.6;
    });

    // Animated 64B packets between cache & DRAM
    packets.forEach((pkt, i) => {
      const mat = pkt.material as THREE.MeshStandardMaterial;
      const t = (phase * 0.55 + i / packets.length) % 1;
      pkt.position.x = 1.15 + t * 1.45;
      pkt.position.y = -0.34 + Math.sin(t * Math.PI) * 0.22;
      mat.color.setHex(st.l1HitPct >= 75 ? 0x229964 : 0xf59e0b);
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
