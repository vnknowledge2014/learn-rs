#!/usr/bin/env node
import { createHash } from 'node:crypto';
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import zlib from 'node:zlib';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const WEB_DIR = path.resolve(__dirname, '..');
const LOCK_PATH = path.join(__dirname, 'rustc-wasm.lock.json');
const OUT_DIR = path.join(WEB_DIR, 'public', 'rustc');
const MANIFEST_PATH = path.join(OUT_DIR, 'manifest.json');

function sha256Hex(buf) {
  return createHash('sha256').update(buf).digest('hex');
}

function cacheDir() {
  if (process.env.LEARN_RS_RUSTC_CACHE) {
    return path.resolve(process.env.LEARN_RS_RUSTC_CACHE);
  }
  return path.join(os.homedir(), '.cache', 'learn-rs-rustc');
}

function isManifestFresh(lockHash, maxChunkBytes) {
  if (!fs.existsSync(MANIFEST_PATH)) return false;
  try {
    const manifest = JSON.parse(fs.readFileSync(MANIFEST_PATH, 'utf8'));
    if (manifest.lockHash !== lockHash) return false;
    for (const part of ['rustc', 'sysroot']) {
      const info = manifest[part];
      if (!info || !Array.isArray(info.chunks) || info.chunks.length === 0) return false;
      for (const ch of info.chunks) {
        const fp = path.join(OUT_DIR, ch.file);
        if (!fs.existsSync(fp)) return false;
        const st = fs.statSync(fp);
        if (st.size !== ch.bytes || st.size > maxChunkBytes) return false;
      }
    }
    return true;
  } catch {
    return false;
  }
}

async function downloadWithRetry(url) {
  let lastErr = null;
  for (let attempt = 1; attempt <= 3; attempt++) {
    try {
      const res = await fetch(url, {
        headers: { 'User-Agent': 'learn-rs-fetch-rustc/1.0' },
        redirect: 'follow',
      });
      if (!res.ok) {
        throw new Error(`HTTP ${res.status} ${res.statusText}`);
      }
      const arr = new Uint8Array(await res.arrayBuffer());
      return Buffer.from(arr);
    } catch (err) {
      lastErr = err;
      console.warn(`  attempt ${attempt}/3 failed for ${url}: ${err instanceof Error ? err.message : String(err)}`);
    }
  }
  throw lastErr ?? new Error(`Failed to fetch ${url}`);
}

async function fetchArchive(repo, tag, filename, expectedSha256) {
  const dir = cacheDir();
  fs.mkdirSync(dir, { recursive: true });
  const cached = path.join(dir, `${expectedSha256}-${filename}`);
  if (fs.existsSync(cached)) {
    const existing = fs.readFileSync(cached);
    if (sha256Hex(existing) === expectedSha256) {
      console.log(`[fetch:rustc] cache hit: ${filename} (${(existing.byteLength / 1048576).toFixed(2)} MiB)`);
      return cached;
    }
    fs.unlinkSync(cached);
  }

  const url = `https://github.com/${repo}/releases/download/${tag}/${filename}`;
  console.log(`[fetch:rustc] downloading ${url} ...`);
  const bytes = await downloadWithRetry(url);
  const actualSha = sha256Hex(bytes);
  if (actualSha !== expectedSha256) {
    throw new Error(`SHA-256 mismatch for ${filename}: expected ${expectedSha256}, got ${actualSha}`);
  }
  const tmp = `${cached}.tmp.${process.pid}`;
  fs.writeFileSync(tmp, bytes);
  fs.renameSync(tmp, cached);
  console.log(`[fetch:rustc] verified ${filename} (${(bytes.byteLength / 1048576).toFixed(2)} MiB)`);
  return cached;
}

async function decompressZstd(archivePath) {
  const zstdBin = spawnSync('zstd', ['-dc', archivePath], {
    maxBuffer: 512 * 1024 * 1024,
    stdio: ['ignore', 'pipe', 'pipe'],
  });
  if (!zstdBin.error && zstdBin.status === 0 && zstdBin.stdout?.length > 0) {
    return Buffer.from(zstdBin.stdout);
  }
  console.log('[fetch:rustc] zstd CLI unavailable or skipped, using pure-JS fzstd fallback...');
  const { decompress } = await import('fzstd');
  const compressed = new Uint8Array(fs.readFileSync(archivePath));
  return Buffer.from(decompress(compressed));
}

function readOctal(buf, off, len) {
  let s = '';
  for (let i = off; i < off + len; i++) {
    const b = buf[i];
    if (b === 0) break;
    s += String.fromCharCode(b);
  }
  const trimmed = s.trim();
  return trimmed ? Number.parseInt(trimmed, 8) : 0;
}

function extractEntryFromTar(tarBuf, targetBasename) {
  let offset = 0;
  let pendingLongName = null;
  let pendingPaxPath = null;

  while (offset + 512 <= tarBuf.length) {
    const hdr = tarBuf.subarray(offset, offset + 512);
    let allZero = true;
    for (let i = 0; i < 512; i++) {
      if (hdr[i] !== 0) {
        allZero = false;
        break;
      }
    }
    if (allZero) break;

    const rawName = hdr.subarray(0, 100).toString('utf8').replace(/\0.*$/, '');
    const prefix = hdr.subarray(345, 500).toString('utf8').replace(/\0.*$/, '');
    const typeFlag = String.fromCharCode(hdr[156] || 48);
    // Support GNU base-256 size encoding if high bit is set, otherwise octal
    let size;
    if ((hdr[124] & 0x80) !== 0) {
      size = 0;
      for (let i = 124; i < 136; i++) {
        size = size * 256 + (i === 124 ? hdr[i] & 0x7f : hdr[i]);
      }
    } else {
      size = readOctal(hdr, 124, 12);
    }

    const dataStart = offset + 512;
    const dataEnd = dataStart + size;
    const paddedBlocks = Math.ceil(size / 512) * 512;

    let entryPath = pendingPaxPath ?? pendingLongName ?? (prefix ? `${prefix}/${rawName}` : rawName);
    pendingLongName = null;
    pendingPaxPath = null;

    if (typeFlag === 'L') {
      pendingLongName = tarBuf.subarray(dataStart, dataEnd).toString('utf8').replace(/\0.*$/, '');
    } else if (typeFlag === 'x') {
      const paxText = tarBuf.subarray(dataStart, dataEnd).toString('utf8');
      for (const line of paxText.split('\n')) {
        const sp = line.indexOf(' ');
        if (sp !== -1 && line.slice(sp + 1).startsWith('path=')) {
          pendingPaxPath = line.slice(sp + 6);
        }
      }
    } else if ((typeFlag === '0' || typeFlag === '\0') && path.posix.basename(entryPath) === targetBasename) {
      const out = Buffer.from(tarBuf.subarray(dataStart, dataEnd));
      if (out.length < 1_000_000) {
        throw new Error(`Extracted ${targetBasename} looks truncated (${out.length} bytes)`);
      }
      return out;
    }

    offset = dataStart + paddedBlocks;
  }

  throw new Error(`Entry ${targetBasename} not found in tar archive`);
}

function readUleb128(buf, offset) {
  let result = 0;
  let shift = 0;
  let pos = offset;
  while (pos < buf.length) {
    const byte = buf[pos++];
    result |= (byte & 0x7f) << shift;
    if ((byte & 0x80) === 0) {
      return [result >>> 0, pos];
    }
    shift += 7;
  }
  throw new Error(`Truncated ULEB128 at ${offset}`);
}

function stripWasmDebugSections(input) {
  if (input.length < 8 || input.subarray(0, 4).toString('binary') !== '\0asm') {
    throw new Error('Invalid WASM magic header');
  }
  const kept = [input.subarray(0, 8)];
  let i = 8;
  let droppedBytes = 0;

  while (i < input.length) {
    const sectionId = input[i];
    const [sectionSize, payloadStart] = readUleb128(input, i + 1);
    const sectionEnd = payloadStart + sectionSize;
    if (sectionEnd > input.length) {
      throw new Error(`Truncated WASM section at byte ${i}`);
    }

    let drop = false;
    if (sectionId === 0) {
      const [nameLen, nameStart] = readUleb128(input, payloadStart);
      const secName = input.subarray(nameStart, nameStart + nameLen).toString('utf8');
      if (secName === 'name' || secName === 'producers' || secName.startsWith('.debug_')) {
        drop = true;
      }
    }

    if (drop) {
      droppedBytes += sectionEnd - i;
    } else {
      kept.push(input.subarray(i, sectionEnd));
    }
    i = sectionEnd;
  }

  const out = Buffer.concat(kept);
  return { stripped: out, droppedBytes };
}

function writeGzipChunks(baseFilename, rawBuf, maxChunkBytes) {
  const gz = zlib.gzipSync(rawBuf, { level: 9 });
  const chunks = [];
  let partIdx = 0;
  for (let off = 0; off < gz.length; off += maxChunkBytes) {
    const end = Math.min(gz.length, off + maxChunkBytes);
    const slice = gz.subarray(off, end);
    const file = `${baseFilename}.gz.part${String(partIdx).padStart(2, '0')}`;
    const dest = path.join(OUT_DIR, file);
    if (slice.length > maxChunkBytes) {
      throw new Error(`Chunk ${file} exceeded maxChunkBytes (${slice.length} > ${maxChunkBytes})`);
    }
    fs.writeFileSync(dest, slice);
    chunks.push({ file, bytes: slice.length });
    partIdx++;
  }
  return {
    rawBytes: rawBuf.length,
    gzBytes: gz.length,
    sha256: sha256Hex(rawBuf),
    chunks,
  };
}

async function main() {
  const lockRaw = fs.readFileSync(LOCK_PATH, 'utf8');
  const lock = JSON.parse(lockRaw);
  const lockHash = sha256Hex(lockRaw);

  if (isManifestFresh(lockHash, lock.maxChunkBytes)) {
    console.log(`[fetch:rustc] ${OUT_DIR} already up to date (lock=${lockHash.slice(0, 12)})`);
    return;
  }

  fs.mkdirSync(OUT_DIR, { recursive: true });
  for (const name of fs.readdirSync(OUT_DIR)) {
    fs.rmSync(path.join(OUT_DIR, name), { recursive: true, force: true });
  }

  const results = {};
  for (const [archiveName, spec] of Object.entries(lock.assets)) {
    const archivePath = await fetchArchive(lock.repo, lock.tag, archiveName, spec.sha256);
    console.log(`[fetch:rustc] extracting ${spec.extractBasename} from ${archiveName}...`);
    const tarBuf = await decompressZstd(archivePath);
    let rawBuf = extractEntryFromTar(tarBuf, spec.extractBasename);
    if (spec.stripWasm) {
      const { stripped, droppedBytes } = stripWasmDebugSections(rawBuf);
      rawBuf = stripped;
      console.log(
        `[fetch:rustc] stripped ${spec.extractBasename}: ${(rawBuf.length / 1048576).toFixed(2)} MiB (dropped ${(droppedBytes / 1048576).toFixed(2)} MiB debug sections)`,
      );
    }
    const meta = writeGzipChunks(spec.extractBasename, rawBuf, lock.maxChunkBytes);
    console.log(
      `[fetch:rustc] chunked ${spec.extractBasename}: raw=${(meta.rawBytes / 1048576).toFixed(2)} MiB -> gz=${(meta.gzBytes / 1048576).toFixed(2)} MiB across ${meta.chunks.length} chunk(s)`,
    );
    results[spec.key] = meta;
  }

  const manifest = {
    lockHash,
    repo: lock.repo,
    tag: lock.tag,
    edition: lock.edition,
    target: lock.target,
    maxChunkBytes: lock.maxChunkBytes,
    rustc: results.rustc,
    sysroot: results.sysroot,
  };
  fs.writeFileSync(MANIFEST_PATH, JSON.stringify(manifest, null, 2));
  console.log('[fetch:rustc] wrote manifest.json cleanly.');
}

main().catch((err) => {
  console.error('[fetch:rustc] FATAL:', err);
  process.exit(1);
});
