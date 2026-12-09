import * as THREE from 'three';
import { addInkEdges, createSilkscreenPlate, makeBox } from '../meshHelpers';
import { evaluateHwModel } from '../models/hwModel';
import type { Stage3dController } from '../stage3d';
import type { CutawayMode, TeardownParams, TeardownSceneHandle } from '../types';

export function buildHwScene(stage: Stage3dController): TeardownSceneHandle {
  const root = new THREE.Group();
  stage.machineRoot.add(root);

  // Carrier PCB board with gold pin pads
  const board = makeBox(8.2, 0.24, 5.6, 0x164234, 0.65, 0.15);
  board.position.set(0, -1.04, 0);
  addInkEdges(board, 0x0a1e17, 0.65);
  root.add(board);

  // Gold edge pins along top/bottom sides
  for (let i = 0; i < 10; i++) {
    const pinA = makeBox(0.32, 0.12, 0.45, 0xeab308, 0.45, 0.55);
    pinA.position.set(-2.7 + i * 0.6, -0.88, -2.55);
    root.add(pinA);
    const pinB = pinA.clone();
    pinB.position.z = 2.55;
    root.add(pinB);
  }

  // MCU group (shown when hwMode === 'mcu')
  const mcuGroup = new THREE.Group();
  root.add(mcuGroup);

  const flashBlock = makeBox(1.5, 1.3, 2.8, 0x3b82f6, 0.5, 0.2);
  flashBlock.position.set(-2.4, -0.25, 0);
  addInkEdges(flashBlock, 0x10141a, 0.55);
  mcuGroup.add(flashBlock);

  // 32 KB SRAM calibrated tower shell + growing Static & Stack slabs
  const sramCageMat = new THREE.MeshStandardMaterial({
    color: 0x64748b,
    roughness: 0.45,
    transparent: true,
    opacity: 0.2,
  });
  const sramCage = new THREE.Mesh(new THREE.BoxGeometry(1.8, 2.2, 2.4), sramCageMat);
  sramCage.position.set(0, 0.2, 0);
  addInkEdges(sramCage, 0x94a3b8, 0.7);
  mcuGroup.add(sramCage);

  const staticSlab = makeBox(1.5, 0.8, 2.0, 0x229964, 0.48, 0.18);
  staticSlab.position.set(0, -0.5, 0);
  addInkEdges(staticSlab, 0x10141a, 0.5);
  mcuGroup.add(staticSlab);

  const stackSlab = makeBox(1.5, 0.8, 2.0, 0xd65a2a, 0.48, 0.18);
  stackSlab.position.set(0, 0.8, 0);
  addInkEdges(stackSlab, 0x10141a, 0.5);
  mcuGroup.add(stackSlab);

  // MMIO Peripherals & DMA Highway on right
  const mmioBlock = makeBox(1.4, 0.9, 2.8, 0x334155, 0.5, 0.28);
  mmioBlock.position.set(2.5, -0.45, 0);
  addInkEdges(mmioBlock, 0x10141a, 0.55);
  mcuGroup.add(mmioBlock);

  const dmaPipe = makeBox(1.4, 0.18, 0.36, 0x229964, 0.42, 0.2);
  dmaPipe.position.set(1.25, -0.35, 0.55);
  mcuGroup.add(dmaPipe);

  const lblMcu = createSilkscreenPlate('FLASH · 32KB SRAM · DMA ↔ MMIO', {
    bg: '#181e27',
    border: '#229964',
    width: 600,
  });
  lblMcu.position.set(0, -0.90, 2.02);
  lblMcu.scale.setScalar(0.88);
  mcuGroup.add(lblMcu);

  // FPGA group (4x6 LUT4 / Flip-Flop fabric when hwMode === 'fpga')
  const fpgaGroup = new THREE.Group();
  root.add(fpgaGroup);

  const clbMeshes: THREE.Mesh[][] = [];
  for (let col = 0; col < 6; col++) {
    const colList: THREE.Mesh[] = [];
    for (let row = 0; row < 4; row++) {
      const m = makeBox(0.75, 0.45, 0.72, 0x229964, 0.46, 0.22);
      m.position.set((col - 2.5) * 1.1, -0.68, (row - 1.5) * 1.0);
      addInkEdges(m, 0x10141a, 0.55);
      fpgaGroup.add(m);
      colList.push(m);
    }
    clbMeshes.push(colList);
  }

  const lblFpga = createSilkscreenPlate('FPGA LUT4 + D-FLIP-FLOP FABRIC', {
    bg: '#181e27',
    border: '#d65a2a',
    width: 600,
  });
  lblFpga.position.set(0, -0.90, 2.09);
  lblFpga.scale.setScalar(0.88);
  fpgaGroup.add(lblFpga);

  // Removable IC Molded Lid (tilts/hinges back cleanly in exploded)
  const icLidMat = new THREE.MeshStandardMaterial({
    color: 0x262d38,
    roughness: 0.55,
    metalness: 0.25,
    transparent: true,
    opacity: 0.2,
  });
  const icLid = new THREE.Mesh(new THREE.BoxGeometry(6.9, 0.26, 4.3), icLidMat);
  icLid.position.set(0, 0.95, 0);
  addInkEdges(icLid, 0x6b7280, 0.6);
  root.add(icLid);

  let clk = 0;

  function update(params: TeardownParams, cutaway: CutawayMode, _theme: 'light' | 'dark', dt: number) {
    const evalRes = evaluateHwModel(params);
    const st = evalRes.state;
    clk += dt * (st.clkMhz / 45);

    const alpha = 1 - Math.exp(-Math.min(0.1, dt) * 8);
    const targetY = cutaway === 'exploded' ? 2.2 : cutaway === 'glass' ? 1.15 : 0.35;
    const targetZ = cutaway === 'exploded' ? -2.75 : 0;
    const targetRotX = cutaway === 'exploded' ? -0.58 : 0;
    const targetOp = cutaway === 'solid' ? 0.94 : cutaway === 'glass' ? 0.14 : 0.65;

    icLid.position.y += (targetY - icLid.position.y) * alpha;
    icLid.position.z += (targetZ - icLid.position.z) * alpha;
    icLid.rotation.x += (targetRotX - icLid.rotation.x) * alpha;
    icLidMat.opacity += (targetOp - icLidMat.opacity) * alpha;
    icLidMat.depthWrite = targetOp > 0.6;

    const isMcu = st.hwMode === 'mcu';
    mcuGroup.visible = isMcu;
    fpgaGroup.visible = !isMcu;

    if (isMcu) {
      const cageH = 2.2;
      const staticH = Math.min(2.1, (st.staticKb / 32) * cageH);
      const stackH = Math.min(2.1, (st.stackKb / 32) * cageH);

      staticSlab.scale.y = staticH / 0.8;
      staticSlab.position.y = -0.9 + staticH * 0.5;
      stackSlab.scale.y = stackH / 0.8;
      stackSlab.position.y = 1.3 - stackH * 0.5;

      const sMat = stackSlab.material as THREE.MeshStandardMaterial;
      if (st.sramOverflow) {
        const flash = Math.sin(clk * 3) > 0;
        sMat.color.setHex(flash ? 0xd93829 : 0xb91c1c);
        sMat.emissive.setHex(0x6b140c);
      } else {
        sMat.color.setHex(0xd65a2a);
        sMat.emissive.setHex(0x280c03);
      }

      dmaPipe.visible = st.dmaEnabled;
      const dmaPulse = (Math.sin(clk * 3) + 1) * 0.5;
      (dmaPipe.material as THREE.MeshStandardMaterial).emissive.setHex(0x0a3d24);
      (dmaPipe.material as THREE.MeshStandardMaterial).emissiveIntensity = 0.25 + dmaPulse * 0.65;
    } else {
      for (let col = 0; col < 6; col++) {
        const activeDepth = col < st.lutDepth;
        const isLastFail = !st.timingPass && col === st.lutDepth - 1;
        const wave = (Math.sin(clk * 2.2 - col * 0.7) + 1) * 0.5;
        for (let row = 0; row < 4; row++) {
          const cell = clbMeshes[col][row];
          const mat = cell.material as THREE.MeshStandardMaterial;
          if (!activeDepth) {
            mat.color.setHex(0x334155);
            mat.emissive.setHex(0x000000);
            cell.scale.y = 0.65;
          } else if (isLastFail) {
            mat.color.setHex(0xd93829);
            mat.emissive.setHex(0x6b140c);
            cell.scale.y = 1.35 + wave * 0.35;
          } else {
            mat.color.setHex(col % 2 === 0 ? 0xd65a2a : 0x229964);
            mat.emissive.setHex(col % 2 === 0 ? 0x3b1204 : 0x092c1b);
            cell.scale.y = 0.95 + wave * 0.4;
          }
          cell.position.y = -0.9 + (cell.scale.y * 0.45) * 0.5 + (cutaway === 'exploded' ? 0.25 : 0);
        }
      }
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
