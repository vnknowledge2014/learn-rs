import { describe, expect, it } from 'vitest';
import lockConfig from '../../../scripts/rustc-wasm.lock.json';
import {
  concatChunks,
  formatDiagnosticSummary,
  parseRiwb1Bundle,
  parseRiwlTimings,
  parseRustcJsonDiagnostics,
  type WasmRustcManifest,
} from './wasmRustcHelpers';

function buildRiwb1Fixture(entries: Array<{ path: string; bytes: Uint8Array }>): Uint8Array {
  const indexFiles: Array<{ p: string; o: number; l: number }> = [];
  let offset = 0;
  for (const item of entries) {
    indexFiles.push({ p: item.path, o: offset, l: item.bytes.byteLength });
    offset += item.bytes.byteLength;
  }
  const enc = new TextEncoder();
  const headerJson = enc.encode(JSON.stringify({ files: indexFiles, total: offset }));
  const out = new Uint8Array(6 + 4 + headerJson.byteLength + offset);
  out.set(enc.encode('RIWB1\n'), 0);
  new DataView(out.buffer).setUint32(6, headerJson.byteLength, true);
  out.set(headerJson, 10);
  let writePos = 10 + headerJson.byteLength;
  for (const item of entries) {
    out.set(item.bytes, writePos);
    writePos += item.bytes.byteLength;
  }
  return out;
}

describe('wasmRustc pure helpers & bundle constraints', () => {
  it('parses valid RIWB1 bundles, skips manifest.json, and rejects corrupted headers', () => {
    const enc = new TextEncoder();
    const rlibPayload = new Uint8Array([0x21, 0x3c, 0x61, 0x72, 0x63, 0x68, 0x3e, 0x0a]);
    const bundle = buildRiwb1Fixture([
      { path: 'manifest.json', bytes: enc.encode('{"files":[]}') },
      { path: 'lib/rustlib/wasm32-wasip1/lib/libstd.rlib', bytes: rlibPayload },
    ]);

    const files = parseRiwb1Bundle(bundle);
    expect(files.has('manifest.json')).toBe(false);
    expect(files.get('lib/rustlib/wasm32-wasip1/lib/libstd.rlib')).toEqual(rlibPayload);

    expect(() => parseRiwb1Bundle(enc.encode('NOTRIWB12345'))).toThrow(/Invalid sysroot bundle/);
  });

  it('extracts structured JSON diagnostics, strips ANSI escapes, and remaps virtual paths', () => {
    const rawDiag = JSON.stringify({
      $message_type: 'diagnostic',
      level: 'error',
      message: 'borrow of moved value: `s1` in /work/prog.rs',
      code: { code: 'E0382' },
      spans: [{ is_primary: true, line_start: 3, column_start: 20, line_end: 3, column_end: 24 }],
      rendered:
        '\u001b[1;31merror[E0382]\u001b[0m: borrow of moved value: `s1`\n --> /work/prog.rs:3:20\n',
    });

    const diags = parseRustcJsonDiagnostics(`random stderr line\n${rawDiag}\n`);
    expect(diags).toHaveLength(1);
    expect(diags[0].level).toBe('error');
    expect(diags[0].code).toBe('E0382');
    expect(diags[0].line).toBe(3);
    expect(diags[0].col).toBe(20);
    expect(diags[0].rendered).toContain('error[E0382]');
    expect(diags[0].rendered).toContain('--> main.rs:3:20');
    expect(diags[0].rendered).not.toContain('\u001b[');
    expect(formatDiagnosticSummary(diags, '')).toContain('E0382');
  });

  it('parses and strips RIWL linker timing lines cleanly', () => {
    const { cleanLog, linkMs } = parseRiwlTimings(
      '{"$message_type":"diagnostic"}\nriwl-timing: total_ms=138 load_ms=42 emit_ms=19\n',
    );
    expect(linkMs).toBe(138);
    expect(cleanLog).not.toContain('riwl-timing:');
    expect(cleanLog).toContain('$message_type');
  });

  it('reassembles split binary chunks accurately', () => {
    const a = new Uint8Array([1, 2, 3]);
    const b = new Uint8Array([4, 5]);
    const c = new Uint8Array([6, 7, 8, 9]);
    expect(concatChunks([a, b, c])).toEqual(new Uint8Array([1, 2, 3, 4, 5, 6, 7, 8, 9]));
  });

  it('verifies lockfile & staged public/rustc chunks stay strictly <= 16 MiB (Cloudflare/GitHub/Vercel safe)', async () => {
    expect(lockConfig.edition).toBe('2024');
    expect(lockConfig.target).toBe('wasm32-wasip1');
    expect(lockConfig.maxChunkBytes).toBeLessThanOrEqual(16 * 1024 * 1024);

    const fs = (await import(/* @vite-ignore */ ('node:' + 'fs'))) as {
      existsSync(p: string): boolean;
      readFileSync(p: string, enc: 'utf8'): string;
      statSync(p: string): { size: number };
    };
    const rustcDir = decodeURIComponent(new URL('../../../public/rustc', import.meta.url).pathname);
    const manifestPath = `${rustcDir}/manifest.json`;
    if (!fs.existsSync(manifestPath)) {
      return;
    }
    const manifest = JSON.parse(fs.readFileSync(manifestPath, 'utf8')) as WasmRustcManifest;
    expect(manifest.edition).toBe('2024');
    expect(manifest.target).toBe('wasm32-wasip1');
    expect(manifest.maxChunkBytes).toBeLessThanOrEqual(16 * 1024 * 1024);

    for (const part of [manifest.rustc, manifest.sysroot]) {
      expect(part.chunks.length).toBeGreaterThan(0);
      let sum = 0;
      for (const ch of part.chunks) {
        const fp = `${rustcDir}/${ch.file}`;
        expect(fs.existsSync(fp)).toBe(true);
        const stat = fs.statSync(fp);
        expect(stat.size).toBe(ch.bytes);
        expect(stat.size).toBeLessThanOrEqual(manifest.maxChunkBytes);
        expect(stat.size).toBeLessThan(25 * 1024 * 1024);
        sum += stat.size;
      }
      expect(sum).toBe(part.gzBytes);
    }
  });
});
