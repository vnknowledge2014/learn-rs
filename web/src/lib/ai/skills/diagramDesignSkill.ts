import type { SkillDefinition } from '../types';

export const DIAGRAM_DESIGN_SKILL: SkillDefinition = {
  id: 'diagram-design',
  name: 'diagram-design',
  source: 'cathrynlavery/diagram-design (MIT)',
  description: {
    en: 'Editorial SVG schematic rules: 4/10 density, max 9 nodes, max 2 Rust terracotta focal blocks, orthogonal connectors.',
    vi: 'Chuẩn vẽ sơ đồ kỹ thuật biên tập: mật độ 4/10, tối đa 9 khối, tối đa 2 điểm nhấn cam đất Rust, mũi tên vuông góc.',
  },
  triggers: [
    'diagram',
    'draw',
    'visualize',
    'visual',
    'chart',
    'flow',
    'architecture',
    'graph',
    'sơ đồ',
    'vẽ',
    'minh họa',
    'kiến trúc',
    'trực quan',
    '/diagram',
  ],
  compactSummary: [
    '[Skill: diagram-design (Editorial Rust Schematic Spec)]',
    'When the user asks for a diagram or visual explanation, call `render_diagram` with a clean DiagramSpec:',
    '- Density 4/10: max 9 nodes, max 12 edges, max 2 `focal` nodes (Rust terracotta accent).',
    '- Choose visualType: architecture | flowchart | layer-stack | dependency | steps | timeline.',
    '- Apply 80% STE100 conciseness: node labels <= 4 words, sublabels <= 5 words (type/path only), edge labels <= 3 active-verb words, callout <= 18 words.',
  ].join('\n'),
  fullGuide: `# Diagram Design Editorial Spec (Warm Iron Slate & Rust Terracotta)

## 1. Visual Budgets
- Maximum 9 nodes, maximum 12 edges, maximum 2 \`focal\` nodes.
- Merge tightly coupled concepts into one node.

## 2. Visual Types for Rust
- \`architecture\`: Pure Core \`step(S, E)\` + Imperative Shell boundaries, or Actor + mpsc topology.
- \`flowchart\`: Compiler Borrow Checker decisions (\`&T\` vs \`&mut T\`, Move vs Copy).
- \`layer-stack\`: Stack Frame -> Heap Allocation -> OS Virtual Memory.
- \`dependency\`: Crate DAG or Algebraic Fantasy Land hierarchy (Semigroup -> Monoid).
- \`steps\`: Cargo build pipeline (\`.rs\` -> HIR/MIR -> Borrow Check -> LLVM -> Binary).
- \`timeline\`: Lifetime \`'a\` vs \`'b\` scope boundaries or NLL borrow release points.

## 3. Label Hygiene (80% STE100)
- Active verb edge labels (\`moves\`, \`borrows\`, \`emits\`, \`drops\`).
- Accessible SVG with \`role="img"\`, \`<title>\`, \`<desc>\`.`,
};
