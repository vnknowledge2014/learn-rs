import { describe, expect, it, vi } from 'vitest';
import { createInMemoryTestDb } from '../db/sqlite';
import { ensureKnowledgeSeeded } from '../db/seed';
import { DEFAULT_AI_CONFIG, getChatMessages, createChatSession } from '../db/repository';
import { extractInlineToolCalls, runTutorTurn } from './harness';
import { parseMarkdownBlocks } from './markdown';
import {
  buildCloudCorsHint,
  chatCompletion,
  DEFAULT_OLLAMA_CLOUD_PROXY,
  fetchAvailableModels,
  matchesListedModel,
  normalizeBaseUrl,
  stripCloudModelSuffix,
  testConnection,
} from './ollamaClient';
import { generateSmartRoadmap } from './roadmapGenerator';
import { selectSkillsForPrompt } from './skills/registry';
import { executeHarnessTool, validateDiagramSpec, validateQuestionSpec } from './tools';
import type { AiConfig, HarnessEvent, RuntimeTutorContext } from './types';

describe('AI Tutor harness, skills, markdown security, and smart roadmap generator', () => {
  it('selects always-attached STE100 + site skills and activates trigger-matched skills', () => {
    const enabled = DEFAULT_AI_CONFIG.enabledSkills;
    const base = selectSkillsForPrompt('What is ownership in ch06?', enabled).map((s) => s.id);
    expect(base).toContain('site-curriculum');
    expect(base).toContain('ste100-clarity');

    const grill = selectSkillsForPrompt('/grill-me plan my Rust backend', enabled).map((s) => s.id);
    expect(grill).toContain('grill-me');

    const diag = selectSkillsForPrompt('Draw a diagram of Tokio actor queues', enabled).map(
      (s) => s.id,
    );
    expect(diag).toContain('diagram-design');

    const arch = selectSkillsForPrompt('/tech-me compare Rc vs Arc', enabled).map((s) => s.id);
    expect(arch).toContain('tech-me');
  });

  it('caps EditorialDiagram specs to <= 9 nodes, <= 12 edges, <= 2 focal, and drops invalid edges', () => {
    const nodes = Array.from({ length: 12 }, (_, i) => ({
      id: `n${i}`,
      label: `Node ${i}`,
      role: i < 4 ? 'focal' : 'default',
    }));
    const edges = [
      { from: 'n0', to: 'n0', label: 'self' },
      { from: 'n0', to: 'missing', label: 'dangling' },
      ...Array.from({ length: 14 }, (_, i) => ({
        from: 'n0',
        to: `n${(i % 8) + 1}`,
        label: `e${i}`,
      })),
    ];

    const spec = validateDiagramSpec({
      title: 'Stress Spec',
      desc: 'Test caps',
      visualType: 'architecture',
      nodes,
      edges,
    });
    expect(spec.nodes).toHaveLength(9);
    expect(spec.nodes.filter((n) => n.role === 'focal').length).toBeLessThanOrEqual(2);
    expect(spec.edges.length).toBeLessThanOrEqual(12);
    expect(spec.edges.every((e) => e.from !== e.to && e.to !== 'missing')).toBe(true);
  });

  it('sanitizes unsafe javascript: links in markdown while keeping https and internal links', () => {
    const blocks = parseMarkdownBlocks(
      'Read [Rust](https://www.rust-lang.org), [Ch06](#/chapter/ch06/1), and [XSS](javascript:alert(1)).',
    );
    expect(blocks[0].kind).toBe('paragraph');
    const spans = blocks[0].kind === 'paragraph' ? blocks[0].spans : [];
    const links = spans.filter((s) => s.kind === 'link');
    expect(links.map((l) => (l.kind === 'link' ? l.href : ''))).toEqual([
      'https://www.rust-lang.org',
      '#/chapter/ch06/1',
    ]);
    expect(spans.some((s) => s.kind === 'text' && s.text === 'XSS')).toBe(true);
  });

  it('generates prerequisite-checked roadmaps across all 8 career tracks (A-H)', () => {
    const tracks = ['A', 'B', 'C', 'D', 'E', 'F', 'G', 'H'] as const;
    for (const track of tracks) {
      const rm = generateSmartRoadmap({
        targetTrack: track,
        experienceLevel: 'other_lang',
        goals: `Master Track ${track}`,
        completedChapters: ['ch01', 'ch06'],
        locale: 'vi',
      });
      expect(rm.targetTrack).toBe(track);
      expect(rm.steps.length).toBeGreaterThanOrEqual(4);
      const ch06Step = rm.steps.find((s) => s.chapterId === 'ch06');
      if (ch06Step) expect(ch06Step.status).toBe('done');
    }
  });

  it('extracts inline <tool_call> tags cleanly', () => {
    const parsed = extractInlineToolCalls(
      'Checking lab now:\n<tool_call>{"name":"run_rust_lab","arguments":{"command":"move s1 s2"}}</tool_call>',
    );
    expect(parsed.cleanedText).toBe('Checking lab now:');
    expect(parsed.calls).toHaveLength(1);
    expect(parsed.calls[0].name).toBe('run_rust_lab');
    expect(parsed.calls[0].arguments).toEqual({ command: 'move s1 s2' });
  });

  it('runs multi-round tool calls and pauses cleanly on /grill-me ask_learner_question', async () => {
    const db = await createInMemoryTestDb();
    await ensureKnowledgeSeeded(db);
    const session = await createChatSession('Harness Test', db);

    const labCalls: string[] = [];
    const runtime: RuntimeTutorContext = {
      locale: 'en',
      activeTab: 'chapter',
      activeChapterId: 'ch06',
      activeSectionIndex: 0,
      completedChapters: ['ch01'],
      quizScores: {},
      onRunLabCommand: (cmd) => {
        labCalls.push(cmd);
        return { output: `Simulated: ${cmd}`, error: null };
      },
    };

    let round = 0;
    const mockFetchMulti = vi.fn(async () => {
      round++;
      if (round === 1) {
        return {
          ok: true,
          status: 200,
          statusText: 'OK',
          body: null,
          json: async () => ({
            message: {
              content: '',
              tool_calls: [
                {
                  id: 'tc_1',
                  function: { name: 'search_knowledge', arguments: { query: 'E0382', limit: 3 } },
                },
                {
                  id: 'tc_2',
                  function: {
                    name: 'run_rust_lab',
                    arguments: { command: 'move s1 s2' },
                  },
                },
              ],
            },
          }),
        } as unknown as Response;
      }
      return {
        ok: true,
        status: 200,
        statusText: 'OK',
        body: null,
        json: async () => ({
          message: { content: 's1 moved ownership to s2. Reuse triggers E0382.', tool_calls: [] },
        }),
      } as unknown as Response;
    });

    const events: HarnessEvent[] = [];
    const msg = await runTutorTurn({
      config: DEFAULT_AI_CONFIG,
      sessionId: session.id,
      userMessage: 'Show me E0382 move in Rust Lab',
      runtime,
      onEvent: (ev) => events.push(ev),
      db,
      fetchImpl: mockFetchMulti as unknown as typeof fetch,
    });

    expect(labCalls).toEqual(['move s1 s2']);
    expect(msg.toolCalls).toHaveLength(2);
    expect(msg.toolResults?.every((r) => r.ok)).toBe(true);
    expect(msg.content).toContain('E0382');
    expect(events.some((e) => e.type === 'done')).toBe(true);

    // /grill-me interview question pauses immediately after 1 LLM call
    const mockFetchGrill = vi.fn(async () => ({
      ok: true,
      status: 200,
      statusText: 'OK',
      body: null,
      json: async () => ({
        message: {
          content: '',
          tool_calls: [
            {
              id: 'tc_q1',
              function: {
                name: 'ask_learner_question',
                arguments: {
                  question: 'Which Rust track matches your main goal?',
                  context: 'Helps tailor Track A-H chapters.',
                  step_hint: '1/3',
                  options: [
                    { label: 'Track A: Systems & Databases', recommended: true },
                    { label: 'Track H: Functional AI Tools' },
                  ],
                },
              },
            },
          ],
        },
      }),
    }));

    const grillMsg = await runTutorTurn({
      config: DEFAULT_AI_CONFIG,
      sessionId: session.id,
      userMessage: '/grill-me plan my study roadmap',
      runtime,
      onEvent: () => {},
      db,
      fetchImpl: mockFetchGrill as unknown as typeof fetch,
    });

    expect(mockFetchGrill).toHaveBeenCalledTimes(1);
    expect(grillMsg.questionSpec?.options).toHaveLength(2);
    expect(grillMsg.questionSpec?.stepHint).toBe('1/3');

    const stored = await getChatMessages(session.id, db);
    expect(stored).toHaveLength(4);
    db.close();
  });

  it('normalizes Ollama Cloud proxy URLs for browser vs server and strips trailing /api', () => {
    expect(DEFAULT_OLLAMA_CLOUD_PROXY).toBe('/api/ollama-cloud');
    expect(normalizeBaseUrl({ providerMode: 'ollama-cloud', baseUrl: '' })).toBe('https://ollama.com');
    expect(normalizeBaseUrl({ providerMode: 'ollama-cloud', baseUrl: '/api/ollama-cloud/' })).toBe(
      '/api/ollama-cloud',
    );
    expect(normalizeBaseUrl({ providerMode: 'ollama-cloud', baseUrl: '/api/ollama-cloud/api/' })).toBe(
      '/api/ollama-cloud',
    );
    expect(normalizeBaseUrl({ providerMode: 'ollama-local', baseUrl: 'http://127.0.0.1:11434/api' })).toBe(
      'http://127.0.0.1:11434',
    );

    vi.stubGlobal('window', {});
    try {
      expect(normalizeBaseUrl({ providerMode: 'ollama-cloud', baseUrl: '' })).toBe('/api/ollama-cloud');
    } finally {
      vi.unstubAllGlobals();
    }
  });

  it('matches exact and -cloud/:cloud suffixed models against listed tags', () => {
    const listed = ['gemma4:31b', 'qwen3:32b'];
    expect(stripCloudModelSuffix('gemma4:31b-cloud')).toBe('gemma4:31b');
    expect(stripCloudModelSuffix('gemma4:31b:cloud')).toBe('gemma4:31b');
    expect(matchesListedModel('gemma4:31b', listed)).toBe('gemma4:31b');
    expect(matchesListedModel('gemma4:31b-cloud', listed)).toBe('gemma4:31b-cloud');
    expect(matchesListedModel('gemma4:31b:cloud', listed)).toBe('gemma4:31b:cloud');
    expect(matchesListedModel('unknown:7b', listed)).toBeNull();
    expect(matchesListedModel('   ', listed)).toBeNull();
  });

  it('detects HTML SPA fallback and returns Cloud CORS hint on proxy or direct failures', async () => {
    expect(buildCloudCorsHint('vi', true)).toContain('/api/ollama-cloud');
    expect(buildCloudCorsHint('vi', true)).toContain('gemma4:31b-cloud');
    expect(buildCloudCorsHint('en', false)).toContain('https://ollama.com');
    expect(buildCloudCorsHint('en', false)).toContain('GitHub Pages');

    const cfg: AiConfig = {
      ...DEFAULT_AI_CONFIG,
      providerMode: 'ollama-cloud',
      baseUrl: '/api/ollama-cloud',
      model: 'gemma4:31b-cloud',
      apiKey: '',
    };

    const htmlFetch: typeof fetch = async () =>
      new Response('<!doctype html><html><body>SPA</body></html>', {
        status: 200,
        headers: { 'Content-Type': 'text/html; charset=utf-8' },
      });

    await expect(fetchAvailableModels(cfg, htmlFetch)).rejects.toThrow(/HTML/i);

    const proxyConn = await testConnection(cfg, 'en', htmlFetch);
    expect(proxyConn.ok).toBe(false);
    expect(proxyConn.corsHint).toContain('/api/ollama-cloud');
    expect(proxyConn.corsHint).toContain('gemma4:31b-cloud');

    const directFailureFetch: typeof fetch = async () => {
      throw new TypeError('Failed to fetch');
    };
    const directConn = await testConnection(
      { ...cfg, baseUrl: 'https://ollama.com' },
      'vi',
      directFailureFetch,
    );
    expect(directConn.ok).toBe(false);
    expect(directConn.corsHint).toContain('CORS');
  });

  it('retries Cloud 404 with stripped base model name when -cloud/:cloud tag is rejected', async () => {
    const requestedModels: string[] = [];
    const mockFetch: typeof fetch = async (_input, init) => {
      const body = JSON.parse(String(init?.body ?? '{}')) as { model?: string };
      requestedModels.push(body.model ?? '');
      if (body.model === 'gemma4:31b-cloud') {
        return new Response('model not found', { status: 404, statusText: 'Not Found' });
      }
      return new Response(
        JSON.stringify({ message: { content: 'OK from base model' } }) + '\n',
        { status: 200, headers: { 'Content-Type': 'application/x-ndjson' } },
      );
    };

    const cfg: AiConfig = {
      ...DEFAULT_AI_CONFIG,
      providerMode: 'ollama-cloud',
      baseUrl: '/api/ollama-cloud',
      model: 'gemma4:31b-cloud',
      apiKey: 'test-token',
    };

    const tokens: string[] = [];
    const res = await chatCompletion(
      cfg,
      [{ role: 'user', content: 'ping' }],
      [],
      (t) => tokens.push(t),
      undefined,
      mockFetch,
    );
    expect(requestedModels).toEqual(['gemma4:31b-cloud', 'gemma4:31b']);
    expect(res.content).toBe('OK from base model');
    expect(tokens).toEqual(['OK from base model']);
  });

  it('serializes tool_name on tool messages, parses string/object tool args, flushes unterminated NDJSON, and emits thinking/round_reset', async () => {
    const db = await createInMemoryTestDb();
    await ensureKnowledgeSeeded(db);
    const session = await createChatSession('Thinking & NDJSON Session', db);

    let capturedRound2Body: {
      messages?: Array<{ role: string; tool_name?: string; tool_call_id?: string }>;
    } = {};
    let callCount = 0;

    const mockFetch: typeof fetch = async (_input, init) => {
      callCount++;
      if (callCount === 1) {
        // Round 1: thinking chunk + stringified tool arguments + no trailing newline
        const payload =
          JSON.stringify({ message: { thinking: 'Reasoning about E0382...' } }) +
          '\n' +
          JSON.stringify({
            message: {
              content: '',
              tool_calls: [
                {
                  id: 'tc_str_1',
                  function: {
                    name: 'search_knowledge',
                    arguments: '{"query":"E0382","limit":2}',
                  },
                },
              ],
            },
          });
        return new Response(payload, {
          status: 200,
          headers: { 'Content-Type': 'application/x-ndjson' },
        });
      }

      capturedRound2Body = JSON.parse(String(init?.body ?? '{}')) as typeof capturedRound2Body;
      const finalPayload =
        JSON.stringify({ message: { thinking: 'Composing STE100 answer...' } }) +
        '\n' +
        JSON.stringify({ message: { content: 'Move transfers ownership and invalidates s1.' } });
      return new Response(finalPayload, {
        status: 200,
        headers: { 'Content-Type': 'application/x-ndjson' },
      });
    };

    const events: HarnessEvent[] = [];
    const cfg: AiConfig = {
      ...DEFAULT_AI_CONFIG,
      providerMode: 'ollama-cloud',
      baseUrl: '/api/ollama-cloud',
      model: 'gemma4:31b-cloud',
    };

    const reply = await runTutorTurn({
      config: cfg,
      sessionId: session.id,
      userMessage: 'Explain E0382',
      runtime: {
        locale: 'en',
        activeTab: 'chapter',
        activeChapterId: 'ch06',
        activeSectionIndex: 0,
        completedChapters: [],
        quizScores: {},
      },
      onEvent: (ev) => events.push(ev),
      db,
      fetchImpl: mockFetch,
    });

    expect(callCount).toBe(2);
    expect(reply.content).toBe('Move transfers ownership and invalidates s1.');
    const toolMsg = capturedRound2Body.messages?.find((m) => m.role === 'tool');
    expect(toolMsg?.tool_name).toBe('search_knowledge');
    expect(toolMsg?.tool_call_id).toBe('tc_str_1');

    expect(events.some((e) => e.type === 'round_reset')).toBe(true);
    expect(events.some((e) => e.type === 'thinking' && e.active === true)).toBe(true);
    expect(events.some((e) => e.type === 'thinking' && e.active === false)).toBe(true);

    const thinkingChunks: string[] = [];
    const direct = await chatCompletion(
      cfg,
      [{ role: 'user', content: 'hi' }],
      [],
      () => {},
      undefined,
      async () =>
        new Response(
          JSON.stringify({ message: { thinking: 'plan step 1' } }) +
            '\n' +
            JSON.stringify({ message: { content: 'hello' } }),
        ),
      (th) => thinkingChunks.push(th),
    );
    expect(thinkingChunks).toEqual(['plan step 1']);
    expect(direct.content).toBe('hello');
    db.close();
  });

  it('normalizes displaced edge objects and source/target aliases in validateDiagramSpec, and honors recommended_index in validateQuestionSpec', () => {
    const spec = validateDiagramSpec({
      title: 'Borrow Flow',
      desc: 'Displaced edges normalized',
      visualType: 'flowchart',
      nodes: [
        { id: 'owner', label: 'Owner s1', role: 'focal' },
        { id: 'shared', label: '&T Reader' },
        { id: 'e_inline', type: 'edge', source: 'owner', target: 'shared', label: 'borrows' },
      ],
      edges: [{ source: 'shared', target: 'owner', style: 'dashed', label: 'NLL release' }],
    });
    expect(spec.nodes.map((n) => n.id)).toEqual(['owner', 'shared']);
    expect(spec.edges).toEqual([
      { from: 'shared', to: 'owner', label: 'NLL release', style: 'dashed' },
      { from: 'owner', to: 'shared', label: 'borrows', style: 'solid' },
    ]);

    const qSpec = validateQuestionSpec({
      question: 'Where do you stand in Rust?',
      recommended_index: 1,
      options: [
        { label: 'Complete beginner' },
        { label: 'Experienced in another language' },
        { label: 'Rust basics done' },
      ],
    });
    expect(qSpec.options.map((o) => o.recommended)).toEqual([false, true, false]);
  });

  it('executes chained run_rust_lab DSL commands sequentially, supports cmd/code/commands aliases, and drives active lab on matching diagram_kind', async () => {
    const res = await executeHarnessTool(
      'run_rust_lab',
      { command: '$ move s1 s2 && use s1', diagram_kind: 'ownership-move' },
      {
        callId: 'tc_lab_chain',
        runtime: {
          locale: 'en',
          activeTab: 'chapter',
          activeChapterId: 'ch06',
          activeSectionIndex: 0,
          completedChapters: [],
          quizScores: {},
        },
      },
    );
    expect(res.ok).toBe(false);
    expect(res.summary).toContain('move s1 s2 && use s1');
    expect(res.summary).toContain('E0382');
    expect(res.summary).not.toContain('Error: error[');
    const data = res.data as { output?: string; errorCode?: string; commands?: string[] };
    expect(data.commands).toEqual(['move s1 s2', 'use s1']);
    expect(data.output).toContain('Moved Heap');
    expect(data.errorCode).toBe('E0382');

    // Aliases: cmd, code, commands array + active lab passthrough when diagram_kind matches ch06
    const seen: string[] = [];
    const activeRuntime: RuntimeTutorContext = {
      locale: 'vi',
      activeTab: 'learn',
      activeChapterId: 'ch06',
      activeSectionIndex: 0,
      completedChapters: [],
      quizScores: {},
      onRunLabCommand: (cmd) => {
        seen.push(cmd);
        return { output: `OK:${cmd}`, error: null };
      },
    };
    const byCmd = await executeHarnessTool(
      'run_rust_lab',
      { cmd: 'move s1 s2; use s1', diagram_kind: 'ownership-move' },
      { callId: 'tc_alias_cmd', runtime: activeRuntime },
    );
    expect(byCmd.ok).toBe(true);
    expect(seen).toEqual(['move s1 s2', 'use s1']);

    seen.length = 0;
    const byCode = await executeHarnessTool(
      'run_rust_lab',
      { code: 'clone s1 s2' },
      { callId: 'tc_alias_code', runtime: activeRuntime },
    );
    expect(byCode.ok).toBe(true);
    expect(seen).toEqual(['clone s1 s2']);

    seen.length = 0;
    const byArray = await executeHarnessTool(
      'run_rust_lab',
      { commands: ['move s1 s2', 'use s1'] },
      { callId: 'tc_alias_arr', runtime: activeRuntime },
    );
    expect(byArray.ok).toBe(true);
    expect(seen).toEqual(['move s1 s2', 'use s1']);
  });

  it('merges streamed Ollama NDJSON tool_call chunks sharing id or index without emitting empty duplicates', async () => {
    const payload = [
      JSON.stringify({
        message: {
          content: '',
          tool_calls: [{ id: 'call_m1', function: { index: 0, name: 'run_rust_lab', arguments: {} } }],
        },
      }),
      JSON.stringify({
        message: {
          content: '',
          tool_calls: [
            {
              id: 'call_m1',
              function: { index: 0, name: 'run_rust_lab', arguments: { command: 'move s1 s2 && use s1' } },
            },
          ],
        },
      }),
      JSON.stringify({
        message: {
          content: '',
          tool_calls: [{ id: 'call_m2', function: { index: 1, name: 'search_knowledge', arguments: '{"query":' } }],
        },
      }),
      JSON.stringify({
        message: {
          content: '',
          tool_calls: [{ id: 'call_m2', function: { index: 1, name: 'search_knowledge', arguments: '"E0382"}' } }],
        },
      }),
    ].join('\n');

    const res = await chatCompletion(
      DEFAULT_AI_CONFIG,
      [{ role: 'user', content: 'test merge' }],
      [],
      () => {},
      undefined,
      async () => new Response(payload, { status: 200, headers: { 'Content-Type': 'application/x-ndjson' } }),
    );
    expect(res.toolCalls).toEqual([
      { id: 'call_m1', name: 'run_rust_lab', arguments: { command: 'move s1 s2 && use s1' } },
      { id: 'call_m2', name: 'search_knowledge', arguments: { query: 'E0382' } },
    ]);
  });

  it('parses GFM Markdown tables (preserving backticked pipes) and normalizes inline LaTeX arrows outside code', () => {
    const md = [
      'So sánh nhanh:',
      '| Tiêu chí | Nhánh E | Nhánh H |',
      '| :--- | :---: | ---: |',
      '| **Mục tiêu** | `Agent` Harness (`|x|`) | Pure Core `step(S, E)` |',
      '| Chương | `ch70` $\\rightarrow$ `ch91` | `ch113` $\\rightarrow$ `ch120` |',
      '',
      '- Đọc `ch114` $\\rightarrow$ `ch120`, giữ nguyên `$\\rightarrow$` trong code.',
      '',
      '```tex',
      'a $\\rightarrow$ b',
      '```',
    ].join('\n');

    const blocks = parseMarkdownBlocks(md);
    expect(blocks[0].kind).toBe('paragraph');
    expect(blocks[1].kind).toBe('table');
    if (blocks[1].kind === 'table') {
      expect(blocks[1].alignments).toEqual(['left', 'center', 'right']);
      expect(blocks[1].headers).toHaveLength(3);
      expect(blocks[1].rows).toHaveLength(2);
      // Backticked `|x|` stays inside cell 1 rather than splitting columns
      expect(blocks[1].rows[0][1].some((s) => s.kind === 'code' && s.text === '|x|')).toBe(true);
      // Inline LaTeX arrow normalized to Unicode → inside table cell
      const chCellText = blocks[1].rows[1][2]
        .filter((s) => s.kind === 'text')
        .map((s) => s.text)
        .join('');
      expect(chCellText).toContain('→');
      expect(chCellText).not.toContain('\\rightarrow');
    }

    expect(blocks[2].kind).toBe('list');
    if (blocks[2].kind === 'list') {
      const itemSpans = blocks[2].items[0];
      expect(itemSpans.some((s) => s.kind === 'text' && s.text.includes('→'))).toBe(true);
      expect(itemSpans.some((s) => s.kind === 'code' && s.text === '$\\rightarrow$')).toBe(true);
    }

    expect(blocks[3]).toEqual({ kind: 'code', lang: 'tex', code: 'a $\\rightarrow$ b' });
  });
});
