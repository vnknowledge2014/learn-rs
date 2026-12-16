import { describe, expect, it } from 'vitest';
import { CHAPTER_INDEX } from '../curriculum/meta';
import { loadChapter } from '../curriculum/loader';
import type { ContentBlock } from '../curriculum/types';
import { parseAsciiDiagram, type AsciiTopology, type ParsedAsciiScene } from './asciiParser';

function assertSceneInvariants(scene: ParsedAsciiScene) {
  expect(scene.title.length).toBeGreaterThan(0);
  expect(scene.nodes.length).toBeGreaterThanOrEqual(1);
  expect(scene.totalSteps).toBeGreaterThanOrEqual(1);
  expect(scene.rawLineCount).toBeGreaterThanOrEqual(1);
  expect(scene.maxColWidth).toBeGreaterThanOrEqual(1);

  const ids = new Set<string>();
  for (const n of scene.nodes) {
    expect(n.id.length).toBeGreaterThan(0);
    expect(ids.has(n.id)).toBe(false);
    ids.add(n.id);
    expect(Number.isFinite(n.x)).toBe(true);
    expect(Number.isFinite(n.y)).toBe(true);
    expect(Number.isFinite(n.w)).toBe(true);
    expect(Number.isFinite(n.h)).toBe(true);
    expect(n.w).toBeGreaterThan(0);
    expect(n.h).toBeGreaterThan(0);
    expect(n.x).toBeGreaterThanOrEqual(0);
    expect(n.x).toBeLessThanOrEqual(100);
    expect(n.y).toBeGreaterThanOrEqual(0);
    expect(n.y).toBeLessThanOrEqual(100);
    expect(n.layer).toBeGreaterThanOrEqual(0);
    expect(n.stepOrder).toBeGreaterThanOrEqual(0);
  }

  for (const e of scene.edges) {
    expect(ids.has(e.from)).toBe(true);
    expect(ids.has(e.to)).toBe(true);
    expect(e.from).not.toBe(e.to);
    expect(Number.isFinite(e.stepOrder)).toBe(true);
  }
}

describe('parseAsciiDiagram', () => {
  it('parses multi-column comparison-grid diagrams cleanly', () => {
    const sample = `┌───────────────────────────────────────────────────────────────────┐
│        BA TẦNG LƯU TRỮ: TỪ BÀN LÀM VIỆC TỚI KÉT SẮT               │
├──────────────────────┬──────────────────────┬─────────────────────┤
│ [1] KHAY NHÁP RAM    │ [2] OS PAGE CACHE    │ [3] NVME SSD        │
│ BufWriter 8 KB       │ Mất điện -> bay sạch │ sync_data / fsync   │
└──────────────────────┴──────────────────────┴─────────────────────┘`;

    const scene = parseAsciiDiagram(sample);
    assertSceneInvariants(scene);
    expect(scene.topology).toBe('comparison-grid');
    expect(scene.columns?.length).toBe(3);
    expect(scene.nodes.length).toBe(3);
    expect(scene.columns?.[0].title).toContain('KHAY NHÁP');
  });

  it('parses flow-graph with directional arrows and memory accents', () => {
    const sample = `TRÊN STACK                                    TRÊN HEAP
┌────────────────────────────┐              ┌───────────────────────────┐
│ String ("Rust", cap=16)    │              │ [ R u s t | _ _ _ _ ]     │
│  ptr: 0x6000_01a0  (8B) ───┼─────────────►│   9 byte dùng, 7 dự phòng │
└────────────────────────────┘              └───────────────────────────┘`;

    const scene = parseAsciiDiagram(sample);
    assertSceneInvariants(scene);
    expect(scene.topology).toBe('flow-graph');
    expect(scene.nodes.length).toBe(2);
    expect(scene.edges.length).toBeGreaterThanOrEqual(1);
    expect(scene.edges[0].from).toBe(scene.nodes[0].id);
    expect(scene.edges[0].to).toBe(scene.nodes[1].id);
    expect(scene.nodes[0].accent).toBe('memory');
  });

  it('parses tree hierarchies with nested indentation', () => {
    const sample = `WorktreeSandbox (RAII)
├── sandbox_id: String
├── active_leases: Vec<PathLease>
│   ├── lease[0]: src/*.rs
│   └── lease[1]: Cargo.toml
└── drop(): release all locks`;

    const scene = parseAsciiDiagram(sample);
    assertSceneInvariants(scene);
    expect(scene.topology).toBe('tree');
    expect(scene.nodes.length).toBeGreaterThanOrEqual(5);
    expect(scene.edges.length).toBeGreaterThanOrEqual(4);
  });

  it('parses inline arrow pipelines cleanly', () => {
    const sample = `[Kho nguyên liệu] ──► [Cọ phết bơ] ──► [Rây lọc] ──► [Thùng đích]`;
    const scene = parseAsciiDiagram(sample);
    assertSceneInvariants(scene);
    expect(scene.topology).toBe('pipeline');
    expect(scene.nodes.map((n) => n.title)).toEqual([
      'Kho nguyên liệu',
      'Cọ phết bơ',
      'Rây lọc',
      'Thùng đích',
    ]);
    expect(scene.edges.length).toBe(3);
  });

  it('parses layered architectural cards divided by horizontal rules', () => {
    const sample = `┌──────────────────────────────────────────┐
│ MÓNG SỔ CÁI: MiniEngine                  │
├──────────────────────────────────────────┤
│ Tầng 1: WAL & Replay Log (fsync)         │
│ Tầng 2: MemTable BTreeMap                │
└──────────────────────────────────────────┘`;

    const scene = parseAsciiDiagram(sample);
    assertSceneInvariants(scene);
    expect(scene.topology).toBe('layered-card');
    expect(scene.nodes.length).toBeGreaterThanOrEqual(1);
    expect(scene.title).toContain('MiniEngine');
  });

  it('handles empty and malformed strings without throwing', () => {
    assertSceneInvariants(parseAsciiDiagram(''));
    assertSceneInvariants(parseAsciiDiagram('   \n\t  '));
    assertSceneInvariants(parseAsciiDiagram('┌──── broken unclosed box'));
  });

  it('successfully parses every isAsciiDiagram block across all 125 built chapter JSONs', async () => {
    expect(CHAPTER_INDEX.length).toBeGreaterThanOrEqual(125);
    const chapters = await Promise.all(CHAPTER_INDEX.map((m) => loadChapter(m.id)));

    const topoCounts: Record<AsciiTopology, number> = {
      'comparison-grid': 0,
      'flow-graph': 0,
      tree: 0,
      pipeline: 0,
      'layered-card': 0,
    };

    const collectDiagrams = (blocks: ContentBlock[]): string[] => {
      const out: string[] = [];
      for (const b of blocks) {
        if (b.kind === 'code' && b.isAsciiDiagram) out.push(b.code);
        else if (b.kind === 'list') {
          for (const it of b.items) out.push(...collectDiagrams(it.blocks));
        } else if (b.kind === 'blockquote' || b.kind === 'details') {
          out.push(...collectDiagrams(b.blocks));
        }
      }
      return out;
    };

    let total = 0;
    for (const ch of chapters) {
      expect(ch).not.toBeNull();
      for (const sec of ch?.sections ?? []) {
        for (const code of collectDiagrams(sec.blocks ?? [])) {
          total++;
          const scene = parseAsciiDiagram(code);
          assertSceneInvariants(scene);
          topoCounts[scene.topology]++;
        }
      }
    }

    expect(total).toBeGreaterThanOrEqual(550);
    for (const key of Object.keys(topoCounts) as AsciiTopology[]) {
      expect(topoCounts[key]).toBeGreaterThan(0);
    }
  }, 20_000);
});
