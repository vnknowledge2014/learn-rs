<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import * as THREE from 'three';
  import type { AsciiNodeAccent, ParsedAsciiScene } from '../../diagrams/asciiParser';
  import { appStore } from '../../state/store.svelte';

  let {
    scene,
    activeStep = 0,
    playing = true,
    visible = true,
    selectedNodeId = null,
    onSelectNode,
  }: {
    scene: ParsedAsciiScene;
    activeStep?: number;
    playing?: boolean;
    visible?: boolean;
    selectedNodeId?: string | null;
    onSelectNode?: (id: string | null) => void;
  } = $props();

  let mountEl: HTMLDivElement | undefined = $state();
  let explodeFactor = $state(0.45);
  let camPreset = $state<'iso' | 'top' | 'front'>('iso');
  let webglError = $state('');

  const ACCENT_HEX: Record<AsciiNodeAccent, string> = {
    primary: '#c2410c',
    memory: '#0284c7',
    success: '#0d9488',
    warn: '#d97706',
    danger: '#dc2626',
    neutral: '#64748b',
  };

  interface DisposableStore {
    geometries: THREE.BufferGeometry[];
    materials: THREE.Material[];
    textures: THREE.Texture[];
  }

  interface NodeRig {
    id: string;
    stepOrder: number;
    layer: number;
    baseX: number;
    baseZ: number;
    group: THREE.Group;
    slabMat: THREE.MeshStandardMaterial;
    hitMesh: THREE.Mesh;
    accentHex: string;
  }

  interface EdgeRig {
    fromId: string;
    toId: string;
    stepOrder: number;
    fromLayer: number;
    toLayer: number;
    fromPos: THREE.Vector3;
    toPos: THREE.Vector3;
    tubeMesh: THREE.Mesh;
    tubeMat: THREE.MeshStandardMaterial;
    coneMesh: THREE.Mesh;
    packetMesh: THREE.Mesh;
    curve: THREE.QuadraticBezierCurve3;
  }

  let renderer: THREE.WebGLRenderer | null = null;
  let threeScene: THREE.Scene | null = null;
  let camera: THREE.PerspectiveCamera | null = null;
  let gridHelper: THREE.GridHelper | null = null;
  let diagramGroup: THREE.Group | null = null;
  let nodeRigs: NodeRig[] = [];
  let edgeRigs: EdgeRig[] = [];
  let disposables: DisposableStore = { geometries: [], materials: [], textures: [] };

  let azimuth = 0.62;
  let polar = 0.88;
  let distance = 17.5;
  let targetVec = new THREE.Vector3(0, 1.0, 0);

  let rafId = 0;
  let reducedMotion = false;
  let resizeObserver: ResizeObserver | null = null;
  let dragging = false;
  let dragMoved = false;
  let lastPointer = { x: 0, y: 0 };
  let packetClock = 0;
  let lastFrameMs = 0;

  function makePlateTexture(
    title: string,
    lines: string[],
    accent: AsciiNodeAccent,
    stepOrder: number,
    isDark: boolean,
  ): THREE.CanvasTexture {
    const canvas = document.createElement('canvas');
    canvas.width = 512;
    canvas.height = 256;
    const ctx = canvas.getContext('2d')!;

    ctx.fillStyle = isDark ? '#1a222c' : '#fcfaf6';
    ctx.fillRect(0, 0, canvas.width, canvas.height);

    // Top accent bar
    const hex = ACCENT_HEX[accent];
    ctx.fillStyle = hex;
    ctx.fillRect(0, 0, canvas.width, 16);

    // Subtle border
    ctx.strokeStyle = isDark ? '#334155' : '#dfd9ce';
    ctx.lineWidth = 4;
    ctx.strokeRect(2, 2, canvas.width - 4, canvas.height - 4);

    // Step pill
    ctx.fillStyle = hex;
    ctx.beginPath();
    ctx.roundRect(18, 28, 52, 30, 8);
    ctx.fill();
    ctx.fillStyle = '#ffffff';
    ctx.font = '700 18px ui-monospace, SFMono-Regular, Menlo, monospace';
    ctx.textBaseline = 'middle';
    ctx.fillText(`#${stepOrder + 1}`, 28, 43);

    // Node Title
    ctx.fillStyle = isDark ? '#f1f5f9' : '#18181b';
    ctx.font = '700 24px -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif';
    ctx.textBaseline = 'alphabetic';
    const maxTitleW = canvas.width - 104;
    let displayTitle = title;
    while (displayTitle.length > 3 && ctx.measureText(displayTitle).width > maxTitleW) {
      displayTitle = `${displayTitle.slice(0, -2)}…`;
    }
    ctx.fillText(displayTitle, 84, 51);

    // Detail lines
    ctx.fillStyle = isDark ? '#cbd5e1' : '#52525b';
    ctx.font = '500 19px ui-monospace, SFMono-Regular, Menlo, monospace';
    let y = 96;
    for (const rawLine of lines.slice(0, 4)) {
      let line = rawLine;
      while (line.length > 3 && ctx.measureText(line).width > canvas.width - 40) {
        line = `${line.slice(0, -2)}…`;
      }
      ctx.fillText(line, 20, y);
      y += 34;
    }

    const tex = new THREE.CanvasTexture(canvas);
    tex.colorSpace = THREE.SRGBColorSpace;
    tex.anisotropy = 4;
    tex.needsUpdate = true;
    return tex;
  }

  function clearDiagramObjects() {
    if (threeScene && diagramGroup) {
      threeScene.remove(diagramGroup);
    }
    for (const g of disposables.geometries) g.dispose();
    for (const m of disposables.materials) m.dispose();
    for (const t of disposables.textures) t.dispose();
    disposables = { geometries: [], materials: [], textures: [] };
    nodeRigs = [];
    edgeRigs = [];
    diagramGroup = null;
  }

  function applyCameraTransform() {
    if (!camera) return;
    const sinP = Math.sin(polar);
    camera.position.set(
      targetVec.x + distance * sinP * Math.sin(azimuth),
      targetVec.y + distance * Math.cos(polar),
      targetVec.z + distance * sinP * Math.cos(azimuth),
    );
    camera.lookAt(targetVec);
  }

  function setPreset(preset: 'iso' | 'top' | 'front') {
    camPreset = preset;
    if (preset === 'iso') {
      azimuth = 0.62;
      polar = 0.88;
      distance = 17.5;
    } else if (preset === 'top') {
      azimuth = 0;
      polar = 0.14;
      distance = 18.5;
    } else {
      azimuth = 0;
      polar = 1.24;
      distance = 16.5;
    }
    applyCameraTransform();
    renderFrame();
  }

  function buildDiagramGeometry(parsed: ParsedAsciiScene, themeMode: 'light' | 'dark') {
    if (!threeScene) return;
    clearDiagramObjects();

    const isDark = themeMode === 'dark';
    threeScene.background = new THREE.Color(isDark ? 0x0f141a : 0xf2efe9);
    if (gridHelper) {
      threeScene.remove(gridHelper);
      gridHelper.dispose();
    }
    gridHelper = new THREE.GridHelper(
      24,
      24,
      isDark ? 0x263242 : 0xd6cfc3,
      isDark ? 0x1a222c : 0xe8e2d7,
    );
    gridHelper.position.y = -0.05;
    threeScene.add(gridHelper);

    const group = new THREE.Group();
    const nodePosMap = new Map<string, { x: number; z: number; layer: number }>();

    for (const node of parsed.nodes) {
      const worldX = ((node.x - 50) / 100) * 14.5;
      const worldZ = ((node.y - 50) / 100) * 10.5;
      const slabW = Math.max(2.3, (node.w / 100) * 12.2);
      const slabD = Math.max(1.4, (node.h / 100) * 7.6);
      const slabH = 0.44;
      nodePosMap.set(node.id, { x: worldX, z: worldZ, layer: node.layer });

      const nodeGrp = new THREE.Group();
      const slabGeo = new THREE.BoxGeometry(slabW, slabH, slabD);
      const accentColor = new THREE.Color(ACCENT_HEX[node.accent]);
      const slabMat = new THREE.MeshStandardMaterial({
        color: isDark ? 0x1e293b : 0xffffff,
        roughness: 0.45,
        metalness: 0.08,
        emissive: accentColor,
        emissiveIntensity: 0.04,
      });
      const slabMesh = new THREE.Mesh(slabGeo, slabMat);
      slabMesh.castShadow = true;
      slabMesh.receiveShadow = true;
      slabMesh.userData.nodeId = node.id;
      nodeGrp.add(slabMesh);

      // Front glowing accent trim
      const barGeo = new THREE.BoxGeometry(slabW * 0.94, 0.08, 0.1);
      const barMat = new THREE.MeshStandardMaterial({
        color: accentColor,
        emissive: accentColor,
        emissiveIntensity: 0.38,
        roughness: 0.3,
      });
      const barMesh = new THREE.Mesh(barGeo, barMat);
      barMesh.position.set(0, slabH / 2 + 0.02, slabD / 2 - 0.08);
      nodeGrp.add(barMesh);

      // High-DPI face texture decal
      const tex = makePlateTexture(node.title, node.lines, node.accent, node.stepOrder, isDark);
      const plateGeo = new THREE.PlaneGeometry(slabW * 0.94, slabD * 0.88);
      const plateMat = new THREE.MeshBasicMaterial({ map: tex, toneMapped: false });
      const plateMesh = new THREE.Mesh(plateGeo, plateMat);
      plateMesh.rotation.x = -Math.PI / 2;
      plateMesh.position.y = slabH / 2 + 0.015;
      plateMesh.userData.nodeId = node.id;
      nodeGrp.add(plateMesh);

      const y = 0.3 + node.layer * explodeFactor * 2.2;
      nodeGrp.position.set(worldX, y, worldZ);
      group.add(nodeGrp);

      disposables.geometries.push(slabGeo, barGeo, plateGeo);
      disposables.materials.push(slabMat, barMat, plateMat);
      disposables.textures.push(tex);

      nodeRigs.push({
        id: node.id,
        stepOrder: node.stepOrder,
        layer: node.layer,
        baseX: worldX,
        baseZ: worldZ,
        group: nodeGrp,
        slabMat,
        hitMesh: slabMesh,
        accentHex: ACCENT_HEX[node.accent],
      });
    }

    // Build curved 3D conduits + packets
    for (const edge of parsed.edges) {
      const fromPos2 = nodePosMap.get(edge.from);
      const toPos2 = nodePosMap.get(edge.to);
      if (!fromPos2 || !toPos2) continue;

      const yA = 0.45 + fromPos2.layer * explodeFactor * 2.2;
      const yB = 0.45 + toPos2.layer * explodeFactor * 2.2;
      const pA = new THREE.Vector3(fromPos2.x, yA, fromPos2.z);
      const pB = new THREE.Vector3(toPos2.x, yB, toPos2.z);
      const mid = new THREE.Vector3(
        (pA.x + pB.x) / 2,
        Math.max(pA.y, pB.y) + 1.15,
        (pA.z + pB.z) / 2,
      );
      const curve = new THREE.QuadraticBezierCurve3(pA, mid, pB);

      const tubeGeo = new THREE.TubeGeometry(curve, 24, 0.055, 8, false);
      const tubeMat = new THREE.MeshStandardMaterial({
        color: isDark ? 0x38bdf8 : 0x0284c7,
        emissive: new THREE.Color(isDark ? 0x0284c7 : 0x0369a1),
        emissiveIntensity: 0.2,
        transparent: true,
        opacity: 0.72,
      });
      const tubeMesh = new THREE.Mesh(tubeGeo, tubeMat);
      group.add(tubeMesh);

      const coneGeo = new THREE.ConeGeometry(0.13, 0.34, 10);
      const coneMat = new THREE.MeshBasicMaterial({ color: isDark ? 0x7dd3fc : 0x0369a1 });
      const coneMesh = new THREE.Mesh(coneGeo, coneMat);
      const endPt = curve.getPoint(0.84);
      const endTan = curve.getTangent(0.84);
      coneMesh.position.copy(endPt);
      coneMesh.quaternion.setFromUnitVectors(new THREE.Vector3(0, 1, 0), endTan);
      group.add(coneMesh);

      const pktGeo = new THREE.SphereGeometry(0.16, 12, 12);
      const pktMat = new THREE.MeshBasicMaterial({ color: 0xf97316 });
      const packetMesh = new THREE.Mesh(pktGeo, pktMat);
      packetMesh.position.copy(curve.getPoint(0.2));
      group.add(packetMesh);

      disposables.geometries.push(tubeGeo, coneGeo, pktGeo);
      disposables.materials.push(tubeMat, coneMat, pktMat);

      edgeRigs.push({
        fromId: edge.from,
        toId: edge.to,
        stepOrder: edge.stepOrder,
        fromLayer: fromPos2.layer,
        toLayer: toPos2.layer,
        fromPos: pA,
        toPos: pB,
        tubeMesh,
        tubeMat,
        coneMesh,
        packetMesh,
        curve,
      });
    }

    const maxLayer = Math.max(0, ...parsed.nodes.map((n) => n.layer));
    targetVec.set(0, 0.4 + (maxLayer * explodeFactor * 2.2) * 0.45, 0);
    diagramGroup = group;
    threeScene.add(group);
    updateDynamicTransforms(0);
    applyCameraTransform();
  }

  function updateDynamicTransforms(dt: number) {
    packetClock = (packetClock + dt * 0.65) % 1;
    const nodeYMap = new Map<string, number>();

    for (const rig of nodeRigs) {
      const isStepActive = rig.stepOrder === activeStep;
      const isSelected = rig.id === selectedNodeId;
      const lift = isSelected ? 0.48 : isStepActive ? 0.32 : 0;
      const y = 0.3 + rig.layer * explodeFactor * 2.2 + lift;
      rig.group.position.set(rig.baseX, y, rig.baseZ);
      rig.slabMat.emissiveIntensity = isSelected ? 0.42 : isStepActive ? 0.26 : 0.04;
      nodeYMap.set(rig.id, y + 0.18);
    }

    for (const er of edgeRigs) {
      const yA = nodeYMap.get(er.fromId) ?? (0.45 + er.fromLayer * explodeFactor * 2.2);
      const yB = nodeYMap.get(er.toId) ?? (0.45 + er.toLayer * explodeFactor * 2.2);
      er.curve.v0.set(er.fromPos.x, yA, er.fromPos.z);
      er.curve.v2.set(er.toPos.x, yB, er.toPos.z);
      er.curve.v1.set(
        (er.fromPos.x + er.toPos.x) / 2,
        Math.max(yA, yB) + 1.15 + explodeFactor * 0.5,
        (er.fromPos.z + er.toPos.z) / 2,
      );
      // Rebuild tube path only if exploded factor shifted endpoints appreciably?
      // Fast lightweight update: update cone + flowing energy packet along live curve!
      const isActiveEdge = er.stepOrder === activeStep;
      er.tubeMat.emissiveIntensity = isActiveEdge ? 0.65 : 0.16;
      er.tubeMat.opacity = isActiveEdge ? 0.96 : 0.48;
      er.packetMesh.visible = isActiveEdge || playing;
      const t = isActiveEdge ? (packetClock * 1.4) % 1 : (packetClock + er.stepOrder * 0.25) % 1;
      er.packetMesh.position.copy(er.curve.getPoint(t));
      er.packetMesh.scale.setScalar(isActiveEdge ? 1.25 : 0.72);

      const tip = er.curve.getPoint(0.84);
      const tan = er.curve.getTangent(0.84);
      er.coneMesh.position.copy(tip);
      er.coneMesh.quaternion.setFromUnitVectors(new THREE.Vector3(0, 1, 0), tan);
    }
  }

  function renderFrame() {
    if (!renderer || !threeScene || !camera) return;
    updateDynamicTransforms(0);
    renderer.render(threeScene, camera);
  }

  function stopLoop() {
    if (rafId) {
      cancelAnimationFrame(rafId);
      rafId = 0;
    }
  }

  function syncLoop() {
    stopLoop();
    if (!renderer || !threeScene || !camera) return;
    if (!visible || document.hidden || !playing || reducedMotion) {
      renderFrame();
      return;
    }
    lastFrameMs = performance.now();
    const tick = (now: number) => {
      if (!visible || document.hidden || !playing || reducedMotion) {
        rafId = 0;
        return;
      }
      const dt = Math.min(0.05, Math.max(0, (now - lastFrameMs) / 1000));
      lastFrameMs = now;
      updateDynamicTransforms(dt);
      renderer?.render(threeScene!, camera!);
      rafId = requestAnimationFrame(tick);
    };
    rafId = requestAnimationFrame(tick);
  }

  function handlePointerDown(e: PointerEvent) {
    dragging = true;
    dragMoved = false;
    lastPointer = { x: e.clientX, y: e.clientY };
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
  }

  function handlePointerMove(e: PointerEvent) {
    if (!dragging) return;
    const dx = e.clientX - lastPointer.x;
    const dy = e.clientY - lastPointer.y;
    if (Math.abs(dx) > 2 || Math.abs(dy) > 2) dragMoved = true;
    lastPointer = { x: e.clientX, y: e.clientY };
    azimuth -= dx * 0.008;
    polar = Math.max(0.14, Math.min(1.48, polar - dy * 0.007));
    applyCameraTransform();
    renderFrame();
  }

  function handlePointerUp(e: PointerEvent) {
    if (!dragging) return;
    dragging = false;
    if (!dragMoved && camera && renderer && mountEl) {
      const rect = renderer.domElement.getBoundingClientRect();
      const ndc = new THREE.Vector2(
        ((e.clientX - rect.left) / rect.width) * 2 - 1,
        -((e.clientY - rect.top) / rect.height) * 2 + 1,
      );
      const raycaster = new THREE.Raycaster();
      raycaster.setFromCamera(ndc, camera);
      const hits = raycaster.intersectObjects(
        nodeRigs.map((r) => r.hitMesh),
        false,
      );
      if (hits.length > 0) {
        const hitId = hits[0].object.userData.nodeId as string | undefined;
        onSelectNode?.(hitId ?? null);
      }
    }
  }

  function handleWheel(e: WheelEvent) {
    e.preventDefault();
    distance = Math.max(8, Math.min(30, distance + e.deltaY * 0.015));
    applyCameraTransform();
    renderFrame();
  }

  function handleVisibilityChange() {
    syncLoop();
  }

  onMount(() => {
    if (!mountEl) return;
    const mql = window.matchMedia('(prefers-reduced-motion: reduce)');
    reducedMotion = mql.matches;
    const onMotionChange = () => {
      reducedMotion = mql.matches;
      syncLoop();
    };
    mql.addEventListener('change', onMotionChange);
    document.addEventListener('visibilitychange', handleVisibilityChange);

    try {
      const w = Math.max(320, mountEl.clientWidth);
      const h = Math.max(260, mountEl.clientHeight);
      renderer = new THREE.WebGLRenderer({
        antialias: true,
        alpha: false,
        powerPreference: 'high-performance',
      });
      renderer.setPixelRatio(Math.min(window.devicePixelRatio || 1, 2));
      renderer.setSize(w, h);
      renderer.toneMapping = THREE.ACESFilmicToneMapping;
      renderer.toneMappingExposure = 1.06;
      renderer.shadowMap.enabled = true;
      renderer.shadowMap.type = THREE.PCFSoftShadowMap;
      mountEl.innerHTML = '';
      mountEl.appendChild(renderer.domElement);

      threeScene = new THREE.Scene();
      camera = new THREE.PerspectiveCamera(42, w / h, 0.1, 120);

      const hemi = new THREE.HemisphereLight(0xfffbeb, 0x334155, 0.9);
      threeScene.add(hemi);
      const key = new THREE.DirectionalLight(0xfff7ed, 1.45);
      key.position.set(10, 18, 12);
      key.castShadow = true;
      threeScene.add(key);
      const rim = new THREE.DirectionalLight(0x38bdf8, 0.55);
      rim.position.set(-10, 8, -10);
      threeScene.add(rim);

      buildDiagramGeometry(scene, appStore.theme);
      syncLoop();

      resizeObserver = new ResizeObserver(() => {
        if (!mountEl || !renderer || !camera) return;
        const rw = Math.max(280, mountEl.clientWidth);
        const rh = Math.max(240, mountEl.clientHeight);
        camera.aspect = rw / rh;
        camera.updateProjectionMatrix();
        renderer.setSize(rw, rh);
        renderFrame();
      });
      resizeObserver.observe(mountEl);
    } catch (err) {
      webglError = err instanceof Error ? err.message : 'WebGL initialization failed';
    }

    return () => {
      mql.removeEventListener('change', onMotionChange);
      document.removeEventListener('visibilitychange', handleVisibilityChange);
    };
  });

  // React to scene / theme / explode factor changes cleanly in a single pass
  $effect(() => {
    const _s = scene;
    const _t = appStore.theme;
    const _exp = explodeFactor;
    void _exp;
    if (renderer && threeScene) {
      buildDiagramGeometry(_s, _t);
      syncLoop();
    }
  });

  // React to play/pause, visibility, activeStep, selection
  $effect(() => {
    void activeStep;
    void selectedNodeId;
    void playing;
    void visible;
    syncLoop();
  });

  onDestroy(() => {
    stopLoop();
    resizeObserver?.disconnect();
    clearDiagramObjects();
    gridHelper?.dispose();
    renderer?.dispose();
    renderer = null;
    threeScene = null;
    camera = null;
  });
</script>

<div class="ascii-3d-shell">
  <div class="ascii-3d-bar">
    <div class="ascii-3d-presets" role="group" aria-label="Camera presets">
      {#each [
        { id: 'iso', label: 'Iso' },
        { id: 'top', label: 'Top' },
        { id: 'front', label: 'Front' },
      ] as preset (preset.id)}
        <button
          type="button"
          class="ascii-3d-btn"
          class:active={camPreset === preset.id}
          onclick={() => setPreset(preset.id as 'iso' | 'top' | 'front')}
        >
          {preset.label}
        </button>
      {/each}
    </div>

    <label class="ascii-3d-slider">
      <span>{appStore.locale === 'vi' ? 'Tách tầng 3D' : 'Explode 3D'}</span>
      <input
        type="range"
        min="0"
        max="1"
        step="0.05"
        bind:value={explodeFactor}
      />
    </label>

    <span class="ascii-3d-hint">
      {appStore.locale === 'vi' ? 'Kéo xoay · Cuộn zoom · Bấm khối chọn' : 'Drag orbit · Scroll zoom · Click slab'}
    </span>
  </div>

  {#if webglError}
    <div class="ascii-3d-err">{webglError}</div>
  {:else}
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div
      class="ascii-3d-canvas"
      bind:this={mountEl}
      onpointerdown={handlePointerDown}
      onpointermove={handlePointerMove}
      onpointerup={handlePointerUp}
      onpointercancel={handlePointerUp}
      onwheel={handleWheel}
    ></div>
  {/if}
</div>

<style>
  .ascii-3d-shell {
    display: flex;
    flex-direction: column;
    gap: 0.5rem;
  }
  .ascii-3d-bar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 0.6rem;
    padding: 0.45rem 0.65rem;
    border-radius: 8px;
    border: 1px solid var(--rule);
    background: var(--paper-elevated);
    font-size: 0.78rem;
  }
  .ascii-3d-presets {
    display: inline-flex;
    gap: 0.25rem;
  }
  .ascii-3d-btn {
    border: 1px solid var(--rule);
    background: var(--paper-card);
    color: var(--muted);
    padding: 0.22rem 0.55rem;
    border-radius: 6px;
    font-size: 0.75rem;
    font-weight: 600;
    cursor: pointer;
  }
  .ascii-3d-btn.active {
    background: var(--accent);
    border-color: var(--accent);
    color: #fff;
  }
  .ascii-3d-slider {
    display: inline-flex;
    align-items: center;
    gap: 0.45rem;
    color: var(--ink);
    font-weight: 500;
  }
  .ascii-3d-slider input {
    accent-color: var(--accent);
    width: 96px;
    cursor: pointer;
  }
  .ascii-3d-hint {
    color: var(--muted);
    font-size: 0.74rem;
  }
  .ascii-3d-canvas {
    width: 100%;
    height: 360px;
    border-radius: 10px;
    border: 1px solid var(--rule);
    overflow: hidden;
    touch-action: none;
    cursor: grab;
  }
  .ascii-3d-canvas:active {
    cursor: grabbing;
  }
  .ascii-3d-err {
    padding: 1rem;
    border-radius: 8px;
    border: 1px solid var(--danger);
    color: var(--danger);
    font-size: 0.85rem;
  }
</style>
