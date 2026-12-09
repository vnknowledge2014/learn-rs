import type {
  WasmRustcDiagnostic,
  WasmRustcJobKind,
  WasmRustcProgress,
} from './wasmRustcHelpers';

const ONLINE_PREF_KEY = 'rust-lab-playground-online';
const ENGINE_PREF_KEY = 'rust-lab-exec-engine';
const PLAYGROUND_ENDPOINT = 'https://play.rust-lang.org/execute';

export type ExecutionEngine = 'wasm' | 'cloud' | 'offline';

export interface PlaygroundResult {
  ok: boolean;
  stdout: string;
  stderr: string;
  offlineBlocked?: boolean;
  durationMs: number;
  engine?: ExecutionEngine;
  kind?: WasmRustcJobKind;
  compileMs?: number;
  linkMs?: number | null;
  execMs?: number;
  passed?: number;
  failed?: number;
  fromCache?: boolean;
  unsupported?: string;
  cancelled?: boolean;
  diagnostics?: WasmRustcDiagnostic[];
}

export function getSavedExecutionEngine(): ExecutionEngine {
  try {
    const raw = localStorage.getItem(ENGINE_PREF_KEY);
    if (raw === 'wasm' || raw === 'cloud' || raw === 'offline') {
      return raw;
    }
    const legacy = localStorage.getItem(ONLINE_PREF_KEY);
    if (legacy === 'false') return 'offline';
  } catch {
    // ignore storage errors
  }
  return 'wasm';
}

export function setSavedExecutionEngine(engine: ExecutionEngine): void {
  try {
    localStorage.setItem(ENGINE_PREF_KEY, engine);
    localStorage.setItem(ONLINE_PREF_KEY, engine === 'offline' ? 'false' : 'true');
  } catch {
    // ignore storage quota errors
  }
}

export function isPlaygroundOnline(): boolean {
  try {
    const raw = localStorage.getItem(ONLINE_PREF_KEY);
    return raw !== 'false';
  } catch {
    return true;
  }
}

export function setPlaygroundOnline(enabled: boolean): void {
  try {
    localStorage.setItem(ONLINE_PREF_KEY, enabled ? 'true' : 'false');
  } catch {
    // ignore storage quota errors
  }
}

export function preparePlaygroundCode(raw: string): string {
  const trimmed = raw.trim();
  if (!trimmed) {
    return 'fn main() {\n    println!("Hello, Rust 2024!");\n}\n';
  }
  if (/\bfn\s+main\s*\(/.test(trimmed)) {
    return trimmed;
  }
  const indented = trimmed
    .split('\n')
    .map((line) => `    ${line}`)
    .join('\n');
  return `fn main() {\n${indented}\n}\n`;
}

export async function runOnRustPlayground(
  rawCode: string,
  opts?: {
    forceAllow?: boolean;
    signal?: AbortSignal;
    fetchImpl?: typeof fetch;
    edition?: '2024' | '2021';
  },
): Promise<PlaygroundResult> {
  const started = typeof performance !== 'undefined' ? performance.now() : Date.now();
  const online = opts?.forceAllow ?? isPlaygroundOnline();

  if (!online) {
    return {
      ok: false,
      stdout: '',
      stderr:
        'Offline mode active. Enable "Playground API" toggle or run `cargo run` locally in `code/`.',
      offlineBlocked: true,
      durationMs: 0,
    };
  }

  const code = preparePlaygroundCode(rawCode);
  const fetchFn = opts?.fetchImpl ?? fetch;
  const controller = new AbortController();
  const timeout = setTimeout(() => controller.abort(), 15_000);

  if (opts?.signal) {
    if (opts.signal.aborted) {
      clearTimeout(timeout);
      throw new DOMException('Aborted', 'AbortError');
    }
    opts.signal.addEventListener('abort', () => controller.abort(), { once: true });
  }

  try {
    const res = await fetchFn(PLAYGROUND_ENDPOINT, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({
        channel: 'stable',
        mode: 'debug',
        edition: opts?.edition ?? '2024',
        crateType: 'bin',
        tests: false,
        code,
        backtrace: false,
      }),
      signal: controller.signal,
    });

    if (!res.ok) {
      return {
        ok: false,
        stdout: '',
        stderr: `Rust Playground returned HTTP ${res.status} ${res.statusText}.`,
        durationMs: Math.round((typeof performance !== 'undefined' ? performance.now() : Date.now()) - started),
      };
    }

    const json = (await res.json()) as {
      success?: boolean;
      stdout?: string;
      stderr?: string;
    };

    return {
      ok: Boolean(json.success),
      stdout: json.stdout ?? '',
      stderr: json.stderr ?? '',
      durationMs: Math.round((typeof performance !== 'undefined' ? performance.now() : Date.now()) - started),
      engine: 'cloud',
    };
  } catch (err) {
    const msg = err instanceof Error ? err.message : String(err);
    return {
      ok: false,
      stdout: '',
      stderr: `Network error calling Rust Playground (${msg}). Switch to WASM Local (rustc) or Offline Lab.`,
      durationMs: Math.round((typeof performance !== 'undefined' ? performance.now() : Date.now()) - started),
      engine: 'cloud',
    };
  } finally {
    clearTimeout(timeout);
  }
}

export async function runRustCode(
  rawCode: string,
  opts?: {
    engine?: ExecutionEngine;
    kind?: WasmRustcJobKind;
    edition?: '2024' | '2021';
    signal?: AbortSignal;
    onProgress?: (p: WasmRustcProgress) => void;
    onStatus?: (text: string) => void;
  },
): Promise<PlaygroundResult> {
  const engine = opts?.engine ?? getSavedExecutionEngine();
  if (engine === 'offline') {
    return {
      ok: false,
      stdout: '',
      stderr:
        'Chế độ Offline Simulator đang bật. Chuyển sang "WASM Local (rustc 2024)" để biên dịch 100% trong trình duyệt hoặc "Play.rust-lang.org".',
      offlineBlocked: true,
      durationMs: 0,
      engine: 'offline',
    };
  }

  if (engine === 'cloud') {
    if (opts?.kind === 'tests') {
      const res = await runOnRustPlayground(rawCode, {
        forceAllow: true,
        signal: opts.signal,
        edition: opts.edition,
      });
      return { ...res, engine: 'cloud', kind: 'run' };
    }
    const res = await runOnRustPlayground(rawCode, {
      forceAllow: true,
      signal: opts?.signal,
      edition: opts?.edition,
    });
    return { ...res, engine: 'cloud', kind: opts?.kind ?? 'run' };
  }

  const { runWasmRustc } = await import('./wasmRustc');
  return runWasmRustc(rawCode, {
    kind: opts?.kind ?? 'run',
    edition: opts?.edition ?? '2024',
    onProgress: opts?.onProgress,
    onStatus: opts?.onStatus,
  });
}
