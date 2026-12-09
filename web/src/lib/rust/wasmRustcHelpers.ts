export type WasmRustcJobKind = 'run' | 'check' | 'tests';

export interface WasmRustcChunk {
  file: string;
  bytes: number;
}

export interface WasmRustcArtifactMeta {
  rawBytes: number;
  gzBytes: number;
  sha256: string;
  chunks: WasmRustcChunk[];
}

export interface WasmRustcManifest {
  lockHash: string;
  repo: string;
  tag: string;
  edition: '2024' | '2021';
  target: string;
  maxChunkBytes: number;
  rustc: WasmRustcArtifactMeta;
  sysroot: WasmRustcArtifactMeta;
}

export interface WasmRustcDiagnostic {
  level: 'error' | 'warning';
  message: string;
  code: string | null;
  line: number | null;
  col: number | null;
  endLine: number | null;
  endCol: number | null;
  rendered: string;
}

export interface WasmRustcProgress {
  phase: 'manifest' | 'download' | 'decompress' | 'compile-module' | 'ready';
  loadedBytes: number;
  totalBytes: number;
  label: string;
}

export interface WasmRustcWorkerResponse {
  ok: boolean;
  kind: WasmRustcJobKind;
  stdout: string;
  stderr: string;
  exit: number | null;
  compileFailed?: boolean;
  runtimeError?: string | null;
  diagnostics: WasmRustcDiagnostic[];
  compileMs: number;
  linkMs: number | null;
  execMs: number;
  passed?: number;
  failed?: number;
  unsupported?: 'threads';
  cancelled?: boolean;
}

const ANSI_ESCAPE_RE = /\x1b\[[0-9;]*m/g;
const RIWL_TIMING_RE = /riwl-timing:\s*([^\n]+)/;

export function concatChunks(chunks: Uint8Array[]): Uint8Array {
  let total = 0;
  for (const c of chunks) total += c.byteLength;
  const out = new Uint8Array(total);
  let offset = 0;
  for (const c of chunks) {
    out.set(c, offset);
    offset += c.byteLength;
  }
  return out;
}

/**
 * Parse RIWB1 packed sysroot container:
 *   "RIWB1\n" (6 bytes) + u32le jsonHeaderLen + JSON({ files: [{ p, o, l }] }) + payload
 */
export function parseRiwb1Bundle(bytes: Uint8Array): Map<string, Uint8Array> {
  if (bytes.byteLength < 10) {
    throw new Error('RIWB1 bundle is truncated');
  }
  const magic = new TextDecoder().decode(bytes.subarray(0, 6));
  if (magic !== 'RIWB1\n') {
    throw new Error(`Invalid sysroot bundle header: ${JSON.stringify(magic)}`);
  }
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const indexLen = view.getUint32(6, true);
  const dataBase = 10 + indexLen;
  if (dataBase > bytes.byteLength) {
    throw new Error('RIWB1 bundle header exceeds buffer length');
  }

  const indexJson = new TextDecoder().decode(bytes.subarray(10, dataBase));
  const parsed = JSON.parse(indexJson) as {
    files?: Array<{ p: string; o: number; l: number }>;
  };
  if (!Array.isArray(parsed.files)) {
    throw new Error('RIWB1 manifest missing files array');
  }

  const files = new Map<string, Uint8Array>();
  for (const entry of parsed.files) {
    if (!entry.p || entry.p === 'manifest.json') continue;
    const start = dataBase + entry.o;
    const end = start + entry.l;
    if (start < dataBase || end > bytes.byteLength) {
      throw new Error(`RIWB1 entry out of bounds: ${entry.p}`);
    }
    files.set(entry.p, bytes.subarray(start, end));
  }
  return files;
}

export function stripAnsiCodes(text: string): string {
  return text.replace(ANSI_ESCAPE_RE, '');
}

export function parseRiwlTimings(log: string): {
  cleanLog: string;
  linkMs: number | null;
} {
  const match = log.match(RIWL_TIMING_RE);
  if (!match) {
    return { cleanLog: log, linkMs: null };
  }
  let linkMs: number | null = null;
  for (const pair of match[1].trim().split(/\s+/)) {
    const [k, v] = pair.split('=');
    if (k === 'total_ms') {
      const n = Number(v);
      if (Number.isFinite(n)) linkMs = n;
    }
  }
  const cleanLog = log.replace(/^.*riwl-timing:[^\n]*\n?/m, '');
  return { cleanLog, linkMs };
}

interface RawRustcJson {
  $message_type?: string;
  level?: string;
  message?: string;
  code?: { code?: string | null } | null;
  spans?: Array<{
    is_primary?: boolean;
    line_start?: number;
    column_start?: number;
    line_end?: number;
    column_end?: number;
  }>;
  rendered?: string;
}

export function parseRustcJsonDiagnostics(
  log: string,
  virtualFile = '/work/prog.rs',
  displayFile = 'main.rs',
): WasmRustcDiagnostic[] {
  const diags: WasmRustcDiagnostic[] = [];
  for (const rawLine of log.split('\n')) {
    const line = rawLine.trim();
    if (!line.startsWith('{')) continue;
    let parsed: RawRustcJson;
    try {
      parsed = JSON.parse(line) as RawRustcJson;
    } catch {
      continue;
    }
    if (parsed.$message_type !== 'diagnostic') continue;
    if (parsed.level !== 'error' && parsed.level !== 'warning') continue;

    const spans = parsed.spans ?? [];
    const primary = spans.find((s) => s.is_primary) ?? spans[0] ?? null;
    const rawRendered = (parsed.rendered ?? parsed.message ?? '').trimEnd();
    const cleaned = stripAnsiCodes(rawRendered).replaceAll(virtualFile, displayFile);

    diags.push({
      level: parsed.level,
      message: (parsed.message ?? '').replaceAll(virtualFile, displayFile),
      code: parsed.code?.code ?? null,
      line: primary?.line_start ?? null,
      col: primary?.column_start ?? null,
      endLine: primary?.line_end ?? null,
      endCol: primary?.column_end ?? null,
      rendered: cleaned,
    });
  }
  return diags;
}

export function formatDiagnosticSummary(
  diags: WasmRustcDiagnostic[],
  fallbackStderr: string,
): string {
  if (diags.length === 0) {
    return fallbackStderr.trim();
  }
  const sorted = [...diags].sort((a, b) =>
    a.level === b.level ? 0 : a.level === 'error' ? -1 : 1,
  );
  return sorted.map((d) => d.rendered).join('\n\n');
}
