import type { SkillDefinition } from '../types';

export const GRILL_ME_SKILL: SkillDefinition = {
  id: 'grill-me',
  name: 'grill-me',
  source: 'Interactive Decision-Tree Roadmap Interview',
  description: {
    en: 'Interviews the learner 1 question at a time with clickable choice cards, then saves a Track A–H roadmap into SQLite.',
    vi: 'Phỏng vấn người học từng câu một kèm thẻ chọn nhanh, rồi lưu Lộ trình Nhánh A–H vào SQLite để tái cơ cấu giao diện.',
  },
  triggers: [
    '/grill-me',
    'grill-me',
    'grill me',
    'phỏng vấn',
    'interview',
    'thiết kế lộ trình',
    'tạo lộ trình',
    'design roadmap',
    'tái cơ cấu',
    'cá nhân hóa lộ trình',
  ],
  compactSummary: [
    '[Skill: grill-me (1-Question-at-a-Time Rust Roadmap Architect)]',
    'Goal: Interview the learner along a 4-branch decision tree to persist a Track A–H SQLite roadmap.',
    '- STRICT RULE: Ask ONLY ONE question per turn using `ask_learner_question` (2–4 crisp options, recommended first, `step_hint` like "1/4", <= 20 words).',
    '- Check `get_learner_context` and chat history first so you never re-ask answered branches.',
    '- Branches: (1) Coding background [absolute_beginner / other_lang / rust_basics], (2) Target Track [A Systems / B Quant-HFT / C Web3 / D Embedded-Perf / E AI Agents / F LLM-RLVR / G Offensive Security / H Functional AI Tools], (3) Priority [Sequential Ch 01–30 / FP & Types / Direct Track Capstone], (4) Daily study pace.',
    '- When resolved: call `update_learner_profile`, verify chapter IDs via `search_knowledge`, and call `create_or_update_roadmap` (8–14 steps).',
  ].join('\n'),
  fullGuide: `# /grill-me — Rust Decision-Tree Interview Protocol

Use \`/grill-me\` whenever the user asks to tailor a Rust roadmap or restructure the learning workspace.

## 4-Branch Decision Tree (Ask ONE question per turn)
1. **Step 1/4 — Background:** Never coded before (\`absolute_beginner\`), experienced in Python/JS/Go/C++ (\`other_lang\`), or already passed Rust ownership (\`rust_basics\`)?
2. **Step 2/4 — Target Track (A–H):**
   - A: Backend/Distributed/Database
   - B: Quant Finance & HFT
   - C: Blockchain & Web3
   - D: Hardware Perf (CPU/GPU/FPGA/Embedded)
   - E: Production AI Agent Harnesses
   - F: LLM Architecture & RLVR
   - G: Offensive Security & Pentest Agent (Clean-Room)
   - H: Functional AI Developer Tools & Studio (OpenCode/Pi/OpenDesign)
3. **Step 3/4 — Stage I Priority:** Full Stage I (Ch 01–30), Ownership + FP core (Ch 06–20), or Fast-track prerequisites directly into Track capstone?
4. **Step 4/4 — Pace:** 20-minute daily survival vs deep crate-by-crate engineering (\`cargo test -p chNN\`).

## Tool Contract
- Call \`ask_learner_question\` so UI renders one-click cards. Wait for reply before advancing.
- Verify every \`chapter_id\` via \`search_knowledge\` or \`get_sitemap\` before calling \`create_or_update_roadmap\`.`,
};
