import {
  ConsoleStdout,
  Directory,
  File,
  OpenFile,
  PreopenDirectory,
  WASI,
  type Inode,
} from '@bjorn3/browser_wasi_shim';
import {
  formatDiagnosticSummary,
  parseRiwb1Bundle,
  parseRiwlTimings,
  parseRustcJsonDiagnostics,
  type WasmRustcJobKind,
  type WasmRustcWorkerResponse,
} from './wasmRustcHelpers';

interface InitMessage {
  type: 'init';
  module: WebAssembly.Module;
  cacheName?: string;
  sysrootCacheUrl?: string;
  sysrootBytes?: ArrayBuffer;
}

interface JobMessage {
  type: 'job';
  id: number;
  kind: WasmRustcJobKind;
  source: string;
  edition: '2024' | '2021';
}

type WorkerInbound = InitMessage | JobMessage;

let rustcModule: WebAssembly.Module | null = null;
let sysrootFiles: Map<string, Uint8Array> | null = null;

function buildSysrootPreopen(files: Map<string, Uint8Array>): PreopenDirectory {
  type TreeMap = Map<string, TreeMap | File>;
  const root: TreeMap = new Map();

  for (const [relPath, bytes] of files) {
    const parts = relPath.split('/').filter(Boolean);
    const filename = parts.pop();
    if (!filename) continue;
    let cur = root;
    for (const seg of parts) {
      let next = cur.get(seg);
      if (!(next instanceof Map)) {
        next = new Map();
        cur.set(seg, next);
      }
      cur = next;
    }
    cur.set(filename, new File(bytes, { readonly: true }));
  }

  const toInodes = (tree: TreeMap): Map<string, Inode> => {
    const out = new Map<string, Inode>();
    for (const [name, entry] of tree) {
      if (entry instanceof Map) {
        out.set(name, new Directory(toInodes(entry)));
      } else {
        out.set(name, entry);
      }
    }
    return out;
  };

  return new PreopenDirectory('/sysroot', toInodes(root));
}

async function initWorker(msg: InitMessage) {
  rustcModule = msg.module;
  let rawBytes: Uint8Array | null = msg.sysrootBytes ? new Uint8Array(msg.sysrootBytes) : null;

  if (!rawBytes && msg.cacheName && msg.sysrootCacheUrl && typeof caches !== 'undefined') {
    const cache = await caches.open(msg.cacheName);
    const hit = await cache.match(msg.sysrootCacheUrl);
    if (hit) {
      rawBytes = new Uint8Array(await hit.arrayBuffer());
    }
  }

  if (!rawBytes) {
    throw new Error('Missing decompressed sysroot-wasip1 bundle in worker init');
  }
  sysrootFiles = parseRiwb1Bundle(rawBytes);
}

function createTextCapture() {
  const dec = new TextDecoder('utf-8', { fatal: false });
  let text = '';
  const fd = new ConsoleStdout((chunk) => {
    text += dec.decode(chunk, { stream: true });
  });
  return {
    fd,
    finish(): string {
      text += dec.decode();
      return text;
    },
  };
}

async function executeJob(
  msg: JobMessage,
  status: (text: string) => void,
): Promise<WasmRustcWorkerResponse> {
  if (!rustcModule || !sysrootFiles) {
    throw new Error('WASM rustc worker is not initialized');
  }

  const enc = new TextEncoder();
  const workMap = new Map<string, Inode>([
    ['prog.rs', new File(enc.encode(msg.source))],
  ]);
  const workDir = new PreopenDirectory('/work', workMap);
  const tmpDir = new PreopenDirectory('/tmp', new Map<string, Inode>());
  const sysrootDir = buildSysrootPreopen(sysrootFiles);

  const compileCap = createTextCapture();
  const compilerFds = [
    new OpenFile(new File(new Uint8Array())),
    compileCap.fd,
    compileCap.fd,
    tmpDir,
    sysrootDir,
    workDir,
  ];

  const edition = msg.edition || '2024';
  let args: string[];
  let env: string[];
  let outArtifact: string | null = null;

  if (msg.kind === 'check') {
    status('Đang kiểm tra kiểu với rustc.wasm...');
    args = [
      'rustc',
      '/work/prog.rs',
      '--sysroot',
      '/sysroot',
      '--target',
      'wasm32-wasip1',
      '--edition',
      edition,
      '--emit',
      'metadata',
      '-o',
      '/work/libprog.rmeta',
      '--error-format=json',
      '--json=diagnostic-rendered-ansi',
    ];
    env = [];
  } else if (msg.kind === 'tests') {
    status('Đang biên dịch #[test] với rustc.wasm...');
    outArtifact = 'tests.wasm';
    args = [
      'rustc',
      '/work/prog.rs',
      '--sysroot',
      '/sysroot',
      '-Zunstable-options',
      '--target',
      'wasm32-wasip1',
      '--edition',
      edition,
      '--test',
      '-O',
      '-Cpanic=abort',
      '--error-format=json',
      '--json=diagnostic-rendered-ansi',
      '-o',
      '/work/tests.wasm',
    ];
    env = ['CLIF2WASM_OBJECT=1', 'RIWL_TIMINGS=1'];
  } else {
    status('Đang biên dịch & liên kết bằng rustc.wasm...');
    outArtifact = 'prog.wasm';
    args = [
      'rustc',
      '/work/prog.rs',
      '--sysroot',
      '/sysroot',
      '-Zunstable-options',
      '--target',
      'wasm32-wasip1',
      '--edition',
      edition,
      '-O',
      '-Cpanic=abort',
      '--error-format=json',
      '--json=diagnostic-rendered-ansi',
      '-o',
      '/work/prog.wasm',
    ];
    env = ['CLIF2WASM_OBJECT=1', 'RIWL_TIMINGS=1'];
  }

  const wasi = new WASI(args, env, compilerFds, { debug: false });
  const inst = await WebAssembly.instantiate(rustcModule, {
    wasi_snapshot_preview1: wasi.wasiImport,
  });

  const tCompile0 = performance.now();
  let compileExit = 0;
  try {
    compileExit = wasi.start(inst as unknown as Parameters<WASI['start']>[0]);
  } catch (err) {
    compileExit = 1;
    const rawMsg = err instanceof Error ? err.message : String(err);
    const rawLogSoFar = compileCap.finish();
    if (!rawLogSoFar.trim()) {
      return {
        ok: false,
        kind: msg.kind,
        stdout: '',
        stderr: rawMsg,
        exit: 1,
        compileFailed: true,
        diagnostics: [],
        compileMs: Math.round(performance.now() - tCompile0),
        linkMs: null,
        execMs: 0,
      };
    }
    const { cleanLog, linkMs } = parseRiwlTimings(rawLogSoFar);
    const diags = parseRustcJsonDiagnostics(cleanLog);
    const totalCompileMs = Math.round(performance.now() - tCompile0);
    const compileMs = linkMs !== null ? Math.max(0, totalCompileMs - linkMs) : totalCompileMs;
    return {
      ok: false,
      kind: msg.kind,
      stdout: '',
      stderr: formatDiagnosticSummary(diags, cleanLog.replaceAll('/work/prog.rs', 'main.rs') || rawMsg),
      exit: 1,
      compileFailed: true,
      diagnostics: diags,
      compileMs,
      linkMs,
      execMs: 0,
    };
  }

  const totalCompileMs = Math.round(performance.now() - tCompile0);
  const rawCompileLog = compileCap.finish();
  const { cleanLog, linkMs } = parseRiwlTimings(rawCompileLog);
  const diagnostics = parseRustcJsonDiagnostics(cleanLog);
  const compileMs = linkMs !== null ? Math.max(0, totalCompileMs - linkMs) : totalCompileMs;
  const errCount = diagnostics.filter((d) => d.level === 'error').length;

  if (msg.kind === 'check') {
    const ok = compileExit === 0 && errCount === 0;
    const warnText = formatDiagnosticSummary(diagnostics, cleanLog.replaceAll('/work/prog.rs', 'main.rs'));
    return {
      ok,
      kind: 'check',
      stdout: ok
        ? warnText
          ? `✓ Type-check thành công (Rust ${edition}, 0 lỗi)\n\n${warnText}`
          : `✓ Type-check thành công (Rust ${edition}, 0 lỗi, 0 cảnh báo)`
        : '',
      stderr: ok ? '' : warnText || `rustc --emit=metadata thoát mã ${compileExit}`,
      exit: compileExit,
      compileFailed: !ok,
      diagnostics,
      compileMs,
      linkMs: null,
      execMs: 0,
    };
  }

  const outEntry = outArtifact ? workDir.dir.contents.get(outArtifact) : undefined;
  if (!(outEntry instanceof File) || outEntry.data.byteLength === 0 || compileExit !== 0 || errCount > 0) {
    return {
      ok: false,
      kind: msg.kind,
      stdout: '',
      stderr:
        formatDiagnosticSummary(diagnostics, cleanLog.replaceAll('/work/prog.rs', 'main.rs')) ||
        `rustc thoát mã ${compileExit} và không tạo được ${outArtifact}`,
      exit: compileExit || 1,
      compileFailed: true,
      diagnostics,
      compileMs,
      linkMs,
      execMs: 0,
    };
  }

  status(msg.kind === 'tests' ? 'Đang chạy libtest (wasm32-wasip1)...' : 'Đang thực thi WASM...');
  const outCap = createTextCapture();
  const errCap = createTextCapture();
  const progFds = [
    new OpenFile(new File(new Uint8Array())),
    outCap.fd,
    errCap.fd,
    new PreopenDirectory('/sandbox', new Map<string, Inode>()),
  ];
  const progArgs =
    msg.kind === 'tests' ? ['tests', '--test-threads=1', '--nocapture'] : ['prog'];
  const progWasi = new WASI(progArgs, [], progFds, { debug: false });

  const wasmBytes = outEntry.data.slice().buffer;
  const tRun0 = performance.now();
  let exitCode: number | null = 0;
  let runtimeError: string | null = null;
  try {
    const { instance } = await WebAssembly.instantiate(wasmBytes, {
      wasi_snapshot_preview1: progWasi.wasiImport,
    });
    exitCode = progWasi.start(instance as unknown as Parameters<WASI['start']>[0]);
  } catch (err) {
    exitCode = 101;
    runtimeError = err instanceof Error ? err.message : String(err);
  }
  const execMs = Math.round(performance.now() - tRun0);
  const progOut = outCap.finish().trimEnd();
  const progErrRaw = errCap.finish().replaceAll('/work/prog.rs', 'main.rs').trim();
  const diagWarnings = formatDiagnosticSummary(diagnostics, '');
  const combinedErr = [
    progErrRaw,
    runtimeError && !progErrRaw.includes(runtimeError) ? runtimeError : '',
    diagWarnings,
  ]
    .filter(Boolean)
    .join('\n\n');

  if (msg.kind === 'tests') {
    const fullTestText = [progOut, progErrRaw].filter(Boolean).join('\n').trim();
    if (/failed to spawn thread|operation not supported/i.test(fullTestText)) {
      return {
        ok: false,
        kind: 'tests',
        stdout: progOut,
        stderr: combinedErr,
        exit: exitCode,
        runtimeError,
        unsupported: 'threads',
        diagnostics,
        compileMs,
        linkMs,
        execMs,
      };
    }
    const summary = fullTestText.match(/test result:\s*(ok|FAILED)\.\s*(\d+)\s*passed;\s*(\d+)\s*failed/);
    if (summary) {
      return {
        ok: exitCode === 0 && summary[1] === 'ok',
        kind: 'tests',
        passed: Number(summary[2]),
        failed: Number(summary[3]),
        stdout: progOut,
        stderr: combinedErr,
        exit: exitCode,
        runtimeError,
        diagnostics,
        compileMs,
        linkMs,
        execMs,
      };
    }
    return {
      ok: false,
      kind: 'tests',
      stdout: progOut,
      stderr: combinedErr || 'Test harness aborted (panic=abort).',
      exit: exitCode,
      runtimeError,
      diagnostics,
      compileMs,
      linkMs,
      execMs,
    };
  }

  return {
    ok: exitCode === 0 && !runtimeError,
    kind: 'run',
    stdout: progOut,
    stderr: combinedErr,
    exit: exitCode,
    runtimeError,
    diagnostics,
    compileMs,
    linkMs,
    execMs,
  };
}

self.onmessage = async (ev: MessageEvent<WorkerInbound>) => {
  const msg = ev.data;
  if (msg.type === 'init') {
    try {
      await initWorker(msg);
      self.postMessage({ type: 'ready' });
    } catch (err) {
      self.postMessage({
        type: 'init-error',
        error: err instanceof Error ? err.message : String(err),
      });
    }
    return;
  }

  if (msg.type === 'job') {
    const status = (text: string) => self.postMessage({ type: 'status', id: msg.id, text });
    try {
      const result = await executeJob(msg, status);
      self.postMessage({ type: 'result', id: msg.id, result });
    } catch (err) {
      self.postMessage({
        type: 'result',
        id: msg.id,
        result: {
          ok: false,
          kind: msg.kind,
          stdout: '',
          stderr: err instanceof Error ? err.message : String(err),
          exit: 1,
          diagnostics: [],
          compileMs: 0,
          linkMs: null,
          execMs: 0,
        } satisfies WasmRustcWorkerResponse,
      });
    }
  }
};
