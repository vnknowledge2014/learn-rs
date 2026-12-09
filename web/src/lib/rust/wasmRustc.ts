import { preparePlaygroundCode } from './playground';
import {
  concatChunks,
  type WasmRustcArtifactMeta,
  type WasmRustcJobKind,
  type WasmRustcManifest,
  type WasmRustcProgress,
  type WasmRustcWorkerResponse,
} from './wasmRustcHelpers';

const CACHE_NAME = 'learn-rs-wasm-rustc-v1';
const POOL_TARGET = 2;

export interface WasmRustcRunResult extends WasmRustcWorkerResponse {
  durationMs: number;
  engine: 'wasm';
  fromCache: boolean;
}

export interface WasmRustcCacheStatus {
  available: boolean;
  cached: boolean;
  totalGzMb: number;
  version: string | null;
}

interface WorkerSlot {
  worker: Worker;
}

interface ActiveJob {
  slot: WorkerSlot;
  id: number;
  resolve: (res: WasmRustcRunResult) => void;
  onStatus?: (text: string) => void;
  startedAt: number;
  fromCache: boolean;
  timer: ReturnType<typeof setTimeout>;
}

let cachedManifest: WasmRustcManifest | null = null;
let rustcModule: WebAssembly.Module | null = null;
let sysrootMemoryFallback: Uint8Array | null = null;
let sysrootCacheUrl: string | null = null;
let initPromise: Promise<boolean> | null = null;

const idleWorkers: WorkerSlot[] = [];
let warmingWorkers = 0;
let activeJob: ActiveJob | null = null;
let jobSeq = 0;

function resolveAssetUrl(relPath: string): string {
  const base = typeof document !== 'undefined' ? document.baseURI : self.location.href;
  return new URL(relPath.replace(/^\//, ''), base).href;
}

async function fetchManifest(): Promise<WasmRustcManifest> {
  if (cachedManifest) return cachedManifest;
  const res = await fetch(resolveAssetUrl('rustc/manifest.json'));
  if (!res.ok) {
    throw new Error(
      `Không tải được rustc/manifest.json (HTTP ${res.status}). Hãy chạy npm run fetch:rustc trước khi build.`,
    );
  }
  cachedManifest = (await res.json()) as WasmRustcManifest;
  return cachedManifest;
}

async function sha256Hex(bytes: Uint8Array): Promise<string | null> {
  if (typeof crypto === 'undefined' || !crypto.subtle) return null;
  const digest = await crypto.subtle.digest('SHA-256', bytes as BufferSource);
  return Array.from(new Uint8Array(digest))
    .map((b) => b.toString(16).padStart(2, '0'))
    .join('');
}

async function gunzipBytes(gzBytes: Uint8Array): Promise<Uint8Array> {
  if (typeof DecompressionStream === 'undefined') {
    throw new Error('Trình duyệt hiện tại chưa hỗ trợ DecompressionStream("gzip") để giải nén rustc.wasm.');
  }
  const copy = new Uint8Array(gzBytes.byteLength);
  copy.set(gzBytes);
  const stream = new Blob([copy.buffer]).stream().pipeThrough(new DecompressionStream('gzip'));
  return new Uint8Array(await new Response(stream).arrayBuffer());
}

async function downloadAndDecodeArtifact(
  meta: WasmRustcArtifactMeta,
  decodedCacheKey: string,
  onBytes: (delta: number) => void,
  onPhase?: (phase: 'decompress') => void,
): Promise<{ bytes: Uint8Array; fromCache: boolean }> {
  let cache: Cache | null = null;
  if (typeof caches !== 'undefined') {
    try {
      cache = await caches.open(CACHE_NAME);
      const hit = await cache.match(decodedCacheKey);
      if (hit) {
        const buf = new Uint8Array(await hit.arrayBuffer());
        if (buf.byteLength === meta.rawBytes) {
          onBytes(meta.gzBytes);
          return { bytes: buf, fromCache: true };
        }
      }
    } catch {
      cache = null;
    }
  }

  const chunkBuffers: Uint8Array[] = [];
  for (const ch of meta.chunks) {
    const res = await fetch(resolveAssetUrl(`rustc/${ch.file}`));
    if (!res.ok) {
      throw new Error(`Không tải được ${ch.file} (HTTP ${res.status})`);
    }
    if (!res.body) {
      const arr = new Uint8Array(await res.arrayBuffer());
      onBytes(arr.byteLength);
      chunkBuffers.push(arr);
      continue;
    }
    const reader = res.body.getReader();
    const parts: Uint8Array[] = [];
    while (true) {
      const { done, value } = await reader.read();
      if (done) break;
      onBytes(value.byteLength);
      parts.push(value);
    }
    chunkBuffers.push(concatChunks(parts));
  }

  onPhase?.('decompress');
  const rawBytes = await gunzipBytes(concatChunks(chunkBuffers));
  const actualSha = await sha256Hex(rawBytes);
  if (actualSha && actualSha !== meta.sha256) {
    throw new Error(`Kiểm tra SHA-256 thất bại cho ${decodedCacheKey}`);
  }

  if (cache) {
    try {
      const cacheCopy = new Uint8Array(rawBytes.byteLength);
      cacheCopy.set(rawBytes);
      await cache.put(
        decodedCacheKey,
        new Response(cacheCopy.buffer, {
          headers: { 'Content-Type': 'application/octet-stream' },
        }),
      );
    } catch {
      // Cache quota exceeded — fallback safely in RAM
    }
  }

  return { bytes: rawBytes, fromCache: false };
}

function spawnWorker() {
  if (!rustcModule) return;
  warmingWorkers++;
  const worker = new Worker(new URL('./rustc.worker.ts', import.meta.url), {
    type: 'module',
  });
  const slot: WorkerSlot = { worker };

  worker.onmessage = (ev: MessageEvent) => {
    const msg = ev.data as {
      type: 'ready' | 'init-error' | 'status' | 'result';
      id?: number;
      text?: string;
      error?: string;
      result?: WasmRustcWorkerResponse;
    };

    if (msg.type === 'ready') {
      warmingWorkers = Math.max(0, warmingWorkers - 1);
      idleWorkers.push(slot);
      return;
    }

    if (msg.type === 'init-error') {
      warmingWorkers = Math.max(0, warmingWorkers - 1);
      worker.terminate();
      return;
    }

    if (!activeJob || activeJob.slot !== slot || msg.id !== activeJob.id) {
      return;
    }

    if (msg.type === 'status' && msg.text) {
      activeJob.onStatus?.(msg.text);
      return;
    }

    if (msg.type === 'result' && msg.result) {
      clearTimeout(activeJob.timer);
      const job = activeJob;
      activeJob = null;
      idleWorkers.push(slot);
      ensureWorkerPool();
      job.resolve({
        ...msg.result,
        durationMs: Math.round(performance.now() - job.startedAt),
        engine: 'wasm',
        fromCache: job.fromCache,
      });
    }
  };

  worker.onerror = (ev) => {
    if (activeJob && activeJob.slot === slot) {
      clearTimeout(activeJob.timer);
      const job = activeJob;
      activeJob = null;
      worker.terminate();
      ensureWorkerPool();
      job.resolve({
        ok: false,
        kind: 'run',
        stdout: '',
        stderr: ev.message || 'Lỗi Web Worker rustc.wasm',
        exit: 1,
        diagnostics: [],
        compileMs: 0,
        linkMs: null,
        execMs: 0,
        durationMs: Math.round(performance.now() - job.startedAt),
        engine: 'wasm',
        fromCache: job.fromCache,
      });
      return;
    }
    warmingWorkers = Math.max(0, warmingWorkers - 1);
    worker.terminate();
  };

  if (sysrootCacheUrl && !sysrootMemoryFallback) {
    worker.postMessage({
      type: 'init',
      module: rustcModule,
      cacheName: CACHE_NAME,
      sysrootCacheUrl,
    });
  } else if (sysrootMemoryFallback) {
    const clone = sysrootMemoryFallback.slice().buffer;
    worker.postMessage(
      {
        type: 'init',
        module: rustcModule,
        sysrootBytes: clone,
      },
      [clone],
    );
  }
}

function ensureWorkerPool() {
  if (!rustcModule) return;
  while (idleWorkers.length + warmingWorkers + (activeJob ? 1 : 0) < POOL_TARGET) {
    spawnWorker();
  }
}

async function waitForIdleWorker(): Promise<WorkerSlot> {
  ensureWorkerPool();
  if (idleWorkers.length > 0) {
    return idleWorkers.pop()!;
  }
  const deadline = performance.now() + 25_000;
  return new Promise((resolve, reject) => {
    const poll = () => {
      if (idleWorkers.length > 0) {
        resolve(idleWorkers.pop()!);
        return;
      }
      if (performance.now() > deadline) {
        reject(new Error('Quá thời gian khởi tạo WASM worker cho rustc.wasm.'));
        return;
      }
      setTimeout(poll, 25);
    };
    poll();
  });
}

export async function preloadWasmRustc(
  onProgress?: (p: WasmRustcProgress) => void,
): Promise<boolean> {
  if (rustcModule && (sysrootCacheUrl || sysrootMemoryFallback)) {
    return true;
  }
  if (initPromise) return initPromise;

  initPromise = (async () => {
    onProgress?.({
      phase: 'manifest',
      loadedBytes: 0,
      totalBytes: 0,
      label: 'Đang kiểm tra WASM rustc manifest...',
    });

    const manifest = await fetchManifest();
    const totalGz = manifest.rustc.gzBytes + manifest.sysroot.gzBytes;
    let loadedGz = 0;

    const rustcKey = resolveAssetUrl(`rustc/__decoded__/rustc-${manifest.rustc.sha256}`);
    const sysrootKey = resolveAssetUrl(`rustc/__decoded__/sysroot-${manifest.sysroot.sha256}`);

    const reportBytes = (delta: number) => {
      loadedGz += delta;
      const clamped = Math.min(loadedGz, totalGz);
      onProgress?.({
        phase: 'download',
        loadedBytes: clamped,
        totalBytes: totalGz,
        label: `Đang tải toolchain (${(clamped / 1048576).toFixed(1)} / ${(totalGz / 1048576).toFixed(1)} MB)`,
      });
    };

    const [rustcRes, sysrootRes] = await Promise.all([
      downloadAndDecodeArtifact(manifest.rustc, rustcKey, reportBytes, () =>
        onProgress?.({
          phase: 'decompress',
          loadedBytes: totalGz,
          totalBytes: totalGz,
          label: 'Đang giải nén rustc.wasm & sysroot...',
        }),
      ),
      downloadAndDecodeArtifact(manifest.sysroot, sysrootKey, reportBytes),
    ]);

    onProgress?.({
      phase: 'compile-module',
      loadedBytes: totalGz,
      totalBytes: totalGz,
      label: 'Đang biên dịch WebAssembly module...',
    });

    const wasmBuf = new Uint8Array(rustcRes.bytes.byteLength);
    wasmBuf.set(rustcRes.bytes);
    rustcModule = await WebAssembly.compile(wasmBuf.buffer);

    if (typeof caches !== 'undefined') {
      try {
        const c = await caches.open(CACHE_NAME);
        const hit = await c.match(sysrootKey);
        if (hit) {
          sysrootCacheUrl = sysrootKey;
          sysrootMemoryFallback = null;
        } else {
          sysrootMemoryFallback = sysrootRes.bytes;
        }
      } catch {
        sysrootMemoryFallback = sysrootRes.bytes;
      }
    } else {
      sysrootMemoryFallback = sysrootRes.bytes;
    }

    ensureWorkerPool();
    onProgress?.({
      phase: 'ready',
      loadedBytes: totalGz,
      totalBytes: totalGz,
      label:
        rustcRes.fromCache && sysrootRes.fromCache
          ? 'Sẵn sàng (từ Cache offline)'
          : 'Đã tải & lưu Cache offline xong',
    });
    return rustcRes.fromCache && sysrootRes.fromCache;
  })();

  try {
    return await initPromise;
  } catch (err) {
    initPromise = null;
    throw err;
  }
}

export function cancelActiveWasmJob(): boolean {
  if (!activeJob) return false;
  clearTimeout(activeJob.timer);
  const job = activeJob;
  activeJob = null;
  job.slot.worker.terminate();
  ensureWorkerPool();
  job.resolve({
    ok: false,
    kind: 'run',
    stdout: '',
    stderr: 'Đã dừng tiến trình biên dịch/chạy WASM theo yêu cầu.',
    exit: null,
    cancelled: true,
    diagnostics: [],
    compileMs: 0,
    linkMs: null,
    execMs: 0,
    durationMs: Math.round(performance.now() - job.startedAt),
    engine: 'wasm',
    fromCache: job.fromCache,
  });
  return true;
}

export async function runWasmRustc(
  rawCode: string,
  opts?: {
    kind?: WasmRustcJobKind;
    edition?: '2024' | '2021';
    timeoutMs?: number;
    onProgress?: (p: WasmRustcProgress) => void;
    onStatus?: (text: string) => void;
  },
): Promise<WasmRustcRunResult> {
  const kind: WasmRustcJobKind = opts?.kind ?? 'run';
  const edition = opts?.edition ?? '2024';
  const timeoutMs = opts?.timeoutMs ?? 45_000;
  const startedAt = performance.now();

  if (activeJob) {
    cancelActiveWasmJob();
  }

  let fromCache = false;
  try {
    fromCache = await preloadWasmRustc(opts?.onProgress);
  } catch (err) {
    return {
      ok: false,
      kind,
      stdout: '',
      stderr: err instanceof Error ? err.message : String(err),
      exit: 1,
      diagnostics: [],
      compileMs: 0,
      linkMs: null,
      execMs: 0,
      durationMs: Math.round(performance.now() - startedAt),
      engine: 'wasm',
      fromCache: false,
    };
  }

  const slot = await waitForIdleWorker();
  const source = kind === 'run' ? preparePlaygroundCode(rawCode) : rawCode;
  const id = ++jobSeq;

  return new Promise<WasmRustcRunResult>((resolve) => {
    const timer = setTimeout(() => {
      if (activeJob && activeJob.id === id) {
        activeJob = null;
        slot.worker.terminate();
        ensureWorkerPool();
        resolve({
          ok: false,
          kind,
          stdout: '',
          stderr: `Quá thời gian chạy WASM (${Math.round(timeoutMs / 1000)}s). Đã tự động ngắt worker.`,
          exit: 124,
          diagnostics: [],
          compileMs: 0,
          linkMs: null,
          execMs: Math.round(timeoutMs),
          durationMs: Math.round(performance.now() - startedAt),
          engine: 'wasm',
          fromCache,
        });
      }
    }, timeoutMs);

    activeJob = {
      slot,
      id,
      resolve,
      onStatus: opts?.onStatus,
      startedAt,
      fromCache,
      timer,
    };

    slot.worker.postMessage({
      type: 'job',
      id,
      kind,
      source,
      edition,
    });
  });
}

export async function getWasmRustcCacheStatus(): Promise<WasmRustcCacheStatus> {
  try {
    const manifest = await fetchManifest();
    const totalGzMb = Number(
      ((manifest.rustc.gzBytes + manifest.sysroot.gzBytes) / 1048576).toFixed(1),
    );
    const version = `${manifest.tag} (Edition ${manifest.edition})`;
    if (typeof caches === 'undefined') {
      return {
        available: true,
        cached: Boolean(rustcModule && sysrootMemoryFallback),
        totalGzMb,
        version,
      };
    }
    const cache = await caches.open(CACHE_NAME);
    const rustcKey = resolveAssetUrl(`rustc/__decoded__/rustc-${manifest.rustc.sha256}`);
    const sysrootKey = resolveAssetUrl(`rustc/__decoded__/sysroot-${manifest.sysroot.sha256}`);
    const [rHit, sHit] = await Promise.all([cache.match(rustcKey), cache.match(sysrootKey)]);
    return {
      available: true,
      cached: Boolean(rHit && sHit),
      totalGzMb,
      version,
    };
  } catch {
    return { available: false, cached: false, totalGzMb: 0, version: null };
  }
}

export async function clearWasmRustcCache(): Promise<void> {
  cancelActiveWasmJob();
  for (const s of idleWorkers.splice(0, idleWorkers.length)) {
    s.worker.terminate();
  }
  rustcModule = null;
  sysrootMemoryFallback = null;
  sysrootCacheUrl = null;
  initPromise = null;
  if (typeof caches !== 'undefined') {
    await caches.delete(CACHE_NAME);
  }
}
