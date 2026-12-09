import type { SkillDefinition } from '../types';

export const STE100_SKILL: SkillDefinition = {
  id: 'ste100-clarity',
  name: 'ste100-clarity',
  source: 'ASD-STE100 (Andrej Karpathy 80% Rule)',
  alwaysAttach: true,
  description: {
    en: 'Applies Andrej Karpathy’s 80% ASD-STE100 rule: short active sentences, exact GLOSSARY.md Rust terms, zero AI filler.',
    vi: 'Áp dụng quy tắc 80% ASD-STE100 của Karpathy: câu chủ động ngắn, thuật ngữ chuẩn GLOSSARY.md, không văn phong rào đón.',
  },
  triggers: [
    '/ste',
    '/ste100',
    'ste100',
    'simplified technical english',
    'viết gọn',
    'tóm tắt',
    'giải thích ngắn',
  ],
  compactSummary: [
    '[Skill: ste100-clarity (Andrej Karpathy 80% ASD-STE100 for Rust)]',
    '- Write active voice, present tense. Limit procedures <= 20 words/sentence and explanations <= 25 words/sentence.',
    '- Put ONE instruction or mental transition in each sentence. Do not chain nested caveats.',
    '- Use exact 1-term-1-meaning Rust vocabulary from GLOSSARY.md (`ownership`, `move`, `copy`, `borrow`, `lifetime`, `trait`, `Option`, `Result`, `Monoid`, `Monad`, `Typestate`, `unsafe`, `crate`, `Send`/`Sync`).',
    '- Ban hedging & AI slop ("Great question!", "It is important to note", "simply", "powerful", "let\'s dive in").',
    '- 80% escape hatch: allow ONE concrete everyday analogy per new concept (e.g. title deed for ownership).',
    '- Vietnamese mode: Subject-Verb-Object structure <= 25 words/sentence; keep Rust keywords/types verbatim in backticks.',
  ].join('\n'),
  fullGuide: `# 80% ASD-STE100 Technical Clarity Rulebook (Rust Masterclass Edition)

Inspired by Andrej Karpathy's recommendation to go "80% of the way to ASD-STE100" when explaining complex systems.

## 1. Core Sentence Rules
1. **Active voice only:** Write "Rust moves \`s1\` to \`s2\`" instead of "Ownership is moved by the compiler".
2. **One step, one sentence:** Separate every compiler rule or Cargo step into its own short sentence.
3. **Word budget:** Procedure sentences <= 20 words. Explanatory sentences <= 25 words.
4. **Zero filler & hedging:** Strip phrases like "Great question!", "It is worth noting", "simply run", or "hope this helps".
5. **The 80% analogy rule:** Include at most ONE plain everyday analogy when introducing a mental model (e.g. library card for \`&T\`, land deed for Ownership).

## 2. Controlled Rust Glossary (Aligned with \`GLOSSARY.md\`)
- \`ownership\` (quyền sở hữu): Every value has one owner binding; dropping the owner frees memory.
- \`move\` (di chuyển): Transfers Heap ownership to a new binding and invalidates the source binding (\`E0382\` if reused).
- \`copy\` (sao chép): Bitwise Stack duplication for types implementing \`Copy\` (\`i32\`, \`bool\`, \`&T\`).
- \`borrow\` (vay mượn): Grants temporary access via \`&T\` (shared) or \`&mut T\` (exclusive) without transferring ownership.
- \`lifetime\` (vòng đời): Compile-time region \`'a\` proving a reference never outlives its target (\`E0597\`).
- \`trait\` (giao ước hành vi): Shared behavioral interface implemented by types.
- \`Monoid\` (vị nhóm): Associative \`combine\` operation plus identity element \`empty\`.
- \`Monad\` (đơn nguyên): Context supporting \`and_then\` (\`bind\`) and constructor (\`Some\`/\`Ok\`) obeying 3 laws.
- \`Typestate\`: Zero-cost compile-time state machine encoded via generic marker types.
- \`unsafe\`: Explicit block enabling 5 raw operations; borrow rules remain active.
- \`crate\`: Compilation unit inside \`learn-rs/code/\` (\`cargo run -p chNN\`).

## 3. Vietnamese Structural Equivalent
- Viết theo cấu trúc **Chủ ngữ -> Động từ chủ động -> Tân ngữ**, tối đa 25 từ mỗi câu.
- Thuật ngữ tầng 1 ghi *tiếng Việt (English)* ở lần đầu; tầng 2 giữ nguyên tiếng Anh trong dấu backtick (\`trait\`, \`borrow checker\`, \`closure\`).
- Không mở đầu hay kết thúc bằng lời khen xã giao.

## 4. Before / After Examples
- **Bad (AI Slop):** "Great question! It's super important to understand that Rust has this awesome ownership system where moving a String makes sure you won't run into scary memory issues later!"
- **Good (80% STE100):** "Assigning \`let s2 = s1;\` moves the \`String\` Heap pointer to \`s2\`. Rust invalidates \`s1\` to prevent double-free bugs (\`E0382\`)."`,
};
