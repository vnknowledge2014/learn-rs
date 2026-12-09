import * as THREE from 'three';
import type { CameraPreset, QualityTier } from './types';

export interface Stage3dController {
  scene: THREE.Scene;
  camera: THREE.PerspectiveCamera;
  renderer: THREE.WebGLRenderer;
  machineRoot: THREE.Group;
  setTheme: (theme: 'light' | 'dark') => void;
  setQuality: (quality: QualityTier) => void;
  setCameraPreset: (preset: CameraPreset) => void;
  setAutoDrift: (enabled: boolean) => void;
  stepCamera: (dt: number) => void;
  renderFrame: () => void;
  dispose: () => void;
}

const PRESET_SPHERICAL: Record<CameraPreset, { theta: number; phi: number; radius: number; targetY: number }> = {
  iso: { theta: 0.68, phi: 0.96, radius: 11.2, targetY: 0.35 },
  front: { theta: 0.04, phi: 1.32, radius: 10.6, targetY: 0.4 },
  top: { theta: 0.02, phi: 0.24, radius: 11.8, targetY: 0.1 },
  inside: { theta: 0.42, phi: 1.08, radius: 7.4, targetY: 0.45 },
};

export function createStage3d(
  canvas: HTMLCanvasElement,
  opts: {
    theme: 'light' | 'dark';
    quality: QualityTier;
    onUserInteract?: () => void;
  },
): Stage3dController | null {
  let renderer: THREE.WebGLRenderer;
  try {
    renderer = new THREE.WebGLRenderer({
      canvas,
      antialias: opts.quality === 'high',
      alpha: false,
      powerPreference: 'high-performance',
    });
  } catch {
    return null;
  }

  renderer.localClippingEnabled = true;
  renderer.shadowMap.enabled = true;
  renderer.shadowMap.type = THREE.PCFSoftShadowMap;
  renderer.toneMapping = THREE.ACESFilmicToneMapping;
  renderer.toneMappingExposure = 1.05;

  const scene = new THREE.Scene();
  const camera = new THREE.PerspectiveCamera(40, 16 / 10, 0.1, 100);
  const machineRoot = new THREE.Group();
  scene.add(machineRoot);

  // Studio lighting rig
  const hemi = new THREE.HemisphereLight(0xfffaf0, 0x394454, 1.05);
  scene.add(hemi);

  const keyLight = new THREE.DirectionalLight(0xfff6eb, 2.0);
  keyLight.position.set(7.5, 11.5, 8.0);
  keyLight.castShadow = true;
  keyLight.shadow.mapSize.set(opts.quality === 'high' ? 1024 : 512, opts.quality === 'high' ? 1024 : 512);
  keyLight.shadow.camera.near = 1;
  keyLight.shadow.camera.far = 32;
  const d = 8;
  keyLight.shadow.camera.left = -d;
  keyLight.shadow.camera.right = d;
  keyLight.shadow.camera.top = d;
  keyLight.shadow.camera.bottom = -d;
  keyLight.shadow.bias = -0.0005;
  scene.add(keyLight);

  const rimLight = new THREE.DirectionalLight(0x9bc4ff, 0.65);
  rimLight.position.set(-8, 6, -6);
  scene.add(rimLight);

  // Subtle floor plane + calibrated grid
  const floorGeo = new THREE.PlaneGeometry(36, 36);
  const floorMat = new THREE.MeshStandardMaterial({
    color: 0xf0eee8,
    roughness: 0.92,
    metalness: 0.04,
  });
  const floor = new THREE.Mesh(floorGeo, floorMat);
  floor.rotation.x = -Math.PI / 2;
  floor.position.y = -1.35;
  floor.receiveShadow = true;
  scene.add(floor);

  let gridHelper = new THREE.GridHelper(22, 22, 0xcac3b8, 0xe2ddd4);
  gridHelper.position.y = -1.34;
  scene.add(gridHelper);

  function setTheme(theme: 'light' | 'dark') {
    if (theme === 'dark') {
      scene.background = new THREE.Color(0x0f141a);
      floorMat.color.setHex(0x131921);
      hemi.color.setHex(0xdde8f5);
      hemi.groundColor.setHex(0x121820);
      hemi.intensity = 1.0;
      keyLight.intensity = 2.15;
      scene.remove(gridHelper);
      gridHelper.dispose();
      gridHelper = new THREE.GridHelper(22, 22, 0x2b3646, 0x1b232e);
      gridHelper.position.y = -1.34;
      scene.add(gridHelper);
    } else {
      scene.background = new THREE.Color(0xf2efe9);
      floorMat.color.setHex(0xebe7df);
      hemi.color.setHex(0xffffff);
      hemi.groundColor.setHex(0x887f74);
      hemi.intensity = 1.15;
      keyLight.intensity = 1.9;
      scene.remove(gridHelper);
      gridHelper.dispose();
      gridHelper = new THREE.GridHelper(22, 22, 0xc4bdb2, 0xdfdbd2);
      gridHelper.position.y = -1.34;
      scene.add(gridHelper);
    }
  }

  function applySize() {
    const parent = canvas.parentElement;
    const w = Math.max(320, parent?.clientWidth || canvas.clientWidth || 720);
    const h = Math.max(240, parent?.clientHeight || canvas.clientHeight || 420);
    renderer.setSize(w, h, false);
    camera.aspect = w / h;
    camera.updateProjectionMatrix();
  }

  function setQuality(quality: QualityTier) {
    const dpr = typeof window !== 'undefined' ? window.devicePixelRatio || 1 : 1;
    renderer.setPixelRatio(quality === 'high' ? Math.min(dpr, 2) : Math.min(dpr, 1));
    renderer.shadowMap.enabled = true;
    applySize();
  }

  setTheme(opts.theme);
  setQuality(opts.quality);

  // Spherical orbit camera with damped preset transitions
  let curTheta = PRESET_SPHERICAL.iso.theta;
  let curPhi = PRESET_SPHERICAL.iso.phi;
  let curRadius = PRESET_SPHERICAL.iso.radius;
  let curTargetY = PRESET_SPHERICAL.iso.targetY;

  let goalTheta = curTheta;
  let goalPhi = curPhi;
  let goalRadius = curRadius;
  let goalTargetY = curTargetY;

  let autoDrift = false;
  let dragging = false;
  let lastX = 0;
  let lastY = 0;

  function updateCameraTransform() {
    const sinPhi = Math.sin(curPhi);
    camera.position.set(
      curRadius * sinPhi * Math.sin(curTheta),
      curTargetY + curRadius * Math.cos(curPhi),
      curRadius * sinPhi * Math.cos(curTheta),
    );
    camera.lookAt(0, curTargetY, 0);
  }
  updateCameraTransform();

  const onPointerDown = (e: PointerEvent) => {
    dragging = true;
    lastX = e.clientX;
    lastY = e.clientY;
    autoDrift = false;
    opts.onUserInteract?.();
    canvas.setPointerCapture?.(e.pointerId);
  };

  const onPointerMove = (e: PointerEvent) => {
    if (!dragging) return;
    const dx = e.clientX - lastX;
    const dy = e.clientY - lastY;
    lastX = e.clientX;
    lastY = e.clientY;
    goalTheta -= dx * 0.0085;
    goalPhi = Math.max(0.18, Math.min(1.48, goalPhi - dy * 0.007));
  };

  const onPointerUp = (e: PointerEvent) => {
    dragging = false;
    canvas.releasePointerCapture?.(e.pointerId);
  };

  const onWheel = (e: WheelEvent) => {
    e.preventDefault();
    autoDrift = false;
    opts.onUserInteract?.();
    goalRadius = Math.max(4.6, Math.min(20, goalRadius + e.deltaY * 0.006));
  };

  canvas.addEventListener('pointerdown', onPointerDown);
  canvas.addEventListener('pointermove', onPointerMove);
  canvas.addEventListener('pointerup', onPointerUp);
  canvas.addEventListener('pointercancel', onPointerUp);
  canvas.addEventListener('wheel', onWheel, { passive: false });

  const resizeTarget = canvas.parentElement ?? canvas;
  const ro = typeof ResizeObserver !== 'undefined' ? new ResizeObserver(() => applySize()) : null;
  ro?.observe(resizeTarget);

  function setCameraPreset(preset: CameraPreset) {
    const p = PRESET_SPHERICAL[preset] ?? PRESET_SPHERICAL.iso;
    goalTheta = p.theta;
    goalPhi = p.phi;
    goalRadius = p.radius;
    goalTargetY = p.targetY;
  }

  function stepCamera(dt: number) {
    if (autoDrift && !dragging) {
      goalTheta += dt * 0.22;
    }
    const alpha = 1 - Math.exp(-Math.min(0.1, dt) * 8.5);
    curTheta += (goalTheta - curTheta) * alpha;
    curPhi += (goalPhi - curPhi) * alpha;
    curRadius += (goalRadius - curRadius) * alpha;
    curTargetY += (goalTargetY - curTargetY) * alpha;
    updateCameraTransform();
  }

  function renderFrame() {
    renderer.render(scene, camera);
  }

  function dispose() {
    ro?.disconnect();
    canvas.removeEventListener('pointerdown', onPointerDown);
    canvas.removeEventListener('pointermove', onPointerMove);
    canvas.removeEventListener('pointerup', onPointerUp);
    canvas.removeEventListener('pointercancel', onPointerUp);
    canvas.removeEventListener('wheel', onWheel);

    scene.traverse((obj) => {
      const mesh = obj as THREE.Mesh;
      if (mesh.geometry) mesh.geometry.dispose();
      if (mesh.material) {
        const mats = Array.isArray(mesh.material) ? mesh.material : [mesh.material];
        mats.forEach((m) => m.dispose());
      }
    });
    renderer.dispose();
  }

  return {
    scene,
    camera,
    renderer,
    machineRoot,
    setTheme,
    setQuality,
    setCameraPreset,
    setAutoDrift: (enabled: boolean) => {
      autoDrift = enabled;
    },
    stepCamera,
    renderFrame,
    dispose,
  };
}
