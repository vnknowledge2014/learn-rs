import type { AiConfig, ToolCallRecord } from './types';

export interface LlmChatMessage {
  role: 'system' | 'user' | 'assistant' | 'tool';
  content: string;
  tool_calls?: Array<{
    id?: string;
    type?: 'function';
    function: {
      name: string;
      arguments: Record<string, unknown> | string;
    };
  }>;
  tool_call_id?: string;
  name?: string;
}

export interface ChatCompletionResult {
  content: string;
  toolCalls: ToolCallRecord[];
}

export interface ConnectionTestResult {
  ok: boolean;
  latencyMs: number;
  models: string[];
  error?: string;
  corsHint?: string;
}

export const DEFAULT_OLLAMA_CLOUD_PROXY = '/api/ollama-cloud';

export function normalizeBaseUrl(cfg: Pick<AiConfig, 'providerMode' | 'baseUrl'>): string {
  let raw = cfg.baseUrl.trim().replace(/\/+$/, '');
  if (!raw) {
    raw =
      cfg.providerMode === 'ollama-cloud'
        ? typeof window !== 'undefined'
          ? DEFAULT_OLLAMA_CLOUD_PROXY
          : 'https://ollama.com'
        : cfg.providerMode === 'openai-compat'
          ? 'http://127.0.0.1:11434/v1'
          : 'http://127.0.0.1:11434';
  }
  if (cfg.providerMode !== 'openai-compat') {
    raw = raw.replace(/\/api$/, '');
  }
  return raw;
}

export function stripCloudModelSuffix(model: string): string {
  return model.trim().replace(/(?:-cloud|:cloud)$/, '');
}

export function matchesListedModel(configuredModel: string, availableModels: string[]): string | null {
  const trimmed = configuredModel.trim();
  if (!trimmed) return null;
  if (availableModels.includes(trimmed)) return trimmed;
  const stripped = stripCloudModelSuffix(trimmed);
  if (stripped !== trimmed && availableModels.includes(stripped)) {
    return trimmed;
  }
  return null;
}

export function buildCloudCorsHint(locale: 'vi' | 'en', isProxyRoute: boolean): string {
  if (locale === 'vi') {
    const header = isProxyRoute
      ? 'Route proxy /api/ollama-cloud không phản hồi JSON hợp lệ từ https://ollama.com (trình duyệt chặn gọi trực tiếp https://ollama.com do CORS: OPTIONS trả 405 thiếu Access-Control-Allow-Origin).'
      : 'Trình duyệt không thể gọi trực tiếp https://ollama.com do bị chặn CORS (OPTIONS trả 405 thiếu Access-Control-Allow-Origin).';
    return [
      header,
      '• Dùng Base URL `/api/ollama-cloud` khi chạy trên Vite dev/preview hoặc Vercel (cùng với Ollama Cloud API Key).',
      '• Trên static host như GitHub Pages (không có proxy), hãy chọn Ollama Local (http://127.0.0.1:11434, bật OLLAMA_ORIGINS="*") và dùng model `:cloud` / `-cloud` như `gemma4:31b-cloud`.',
    ].join('\n');
  }
  const header = isProxyRoute
    ? 'Same-origin proxy /api/ollama-cloud did not return a valid JSON response from https://ollama.com (direct browser calls to https://ollama.com fail CORS because OPTIONS returns 405 with no Access-Control-Allow-Origin).'
    : 'Direct browser requests to https://ollama.com fail CORS (OPTIONS returns 405 with no Access-Control-Allow-Origin).';
  return [
    header,
    '• `/api/ollama-cloud` works automatically on Vite dev/preview and Vercel.',
    '• On static hosts like GitHub Pages without a server proxy, select Ollama Local (http://127.0.0.1:11434 with OLLAMA_ORIGINS="*") and use cloud-backed models like `gemma4:31b-cloud`.',
  ].join('\n');
}

export function buildCorsHint(locale: 'vi' | 'en'): string {
  if (locale === 'vi') {
    return [
      'Trình duyệt không thể kết nối Ollama Local nếu chưa bật CORS (`OLLAMA_ORIGINS`). Chạy một trong các lệnh sau rồi thử lại:',
      '• Tạm thời (macOS / Linux): `OLLAMA_ORIGINS="*" ollama serve`',
      '• macOS LaunchAgent: `launchctl setenv OLLAMA_ORIGINS "*"` rồi khởi động lại Ollama',
      '• Linux systemd: thêm `Environment="OLLAMA_ORIGINS=*"` trong `systemctl edit ollama`',
    ].join('\n');
  }
  return [
    'Browser calls to Local Ollama require CORS enabled via `OLLAMA_ORIGINS`. Run one of these and retry:',
    '• Quick CLI: `OLLAMA_ORIGINS="*" ollama serve`',
    '• macOS app: `launchctl setenv OLLAMA_ORIGINS "*"` then restart Ollama',
    '• Linux systemd: add `Environment="OLLAMA_ORIGINS=*"` via `systemctl edit ollama`',
  ].join('\n');
}

function buildHeaders(cfg: AiConfig): Record<string, string> {
  const headers: Record<string, string> = { 'Content-Type': 'application/json' };
  if (cfg.apiKey.trim()) {
    headers.Authorization = `Bearer ${cfg.apiKey.trim()}`;
  }
  return headers;
}

function parseToolCallArgs(raw: Record<string, unknown> | string | undefined): Record<string, unknown> {
  if (!raw) return {};
  if (typeof raw === 'string') {
    try {
      const parsed = JSON.parse(raw);
      return typeof parsed === 'object' && parsed !== null ? (parsed as Record<string, unknown>) : {};
    } catch {
      return {};
    }
  }
  return raw;
}

function isCloudEndpoint(cfg: Pick<AiConfig, 'providerMode' | 'baseUrl'>): boolean {
  const base = normalizeBaseUrl(cfg);
  return (
    cfg.providerMode === 'ollama-cloud' ||
    base.includes('ollama.com') ||
    base === DEFAULT_OLLAMA_CLOUD_PROXY ||
    base.includes(DEFAULT_OLLAMA_CLOUD_PROXY)
  );
}

export async function fetchAvailableModels(
  cfg: AiConfig,
  fetchImpl: typeof fetch = fetch,
): Promise<string[]> {
  const base = normalizeBaseUrl(cfg);
  const url = cfg.providerMode === 'openai-compat' ? `${base}/models` : `${base}/api/tags`;
  const headers: Record<string, string> = {};
  if (cfg.apiKey.trim()) {
    headers.Authorization = `Bearer ${cfg.apiKey.trim()}`;
  }

  const res = await fetchImpl(url, { method: 'GET', headers });
  if (!res.ok) {
    throw new Error(`HTTP ${res.status} ${res.statusText}`);
  }
  const contentType = res.headers?.get('content-type') ?? '';
  if (
    contentType.toLowerCase().includes('text/html') ||
    contentType.toLowerCase().includes('application/xhtml+xml')
  ) {
    throw new Error(
      `Received HTML (${contentType}) instead of JSON from ${url}. Same-origin proxy /api/ollama-cloud is unavailable on static hosting.`,
    );
  }
  const data = (await res.json()) as {
    models?: Array<{ name?: string; model?: string }>;
    data?: Array<{ id?: string }>;
  };
  if (Array.isArray(data.models)) {
    return data.models.map((m) => m.name || m.model || '').filter(Boolean);
  }
  if (Array.isArray(data.data)) {
    return data.data.map((m) => m.id || '').filter(Boolean);
  }
  return [];
}

export async function testConnection(
  cfg: AiConfig,
  locale: 'vi' | 'en',
  fetchImpl: typeof fetch = fetch,
): Promise<ConnectionTestResult> {
  const started = performance.now();
  try {
    const models = await fetchAvailableModels(cfg, fetchImpl);
    return {
      ok: true,
      latencyMs: Math.round(performance.now() - started),
      models,
    };
  } catch (err) {
    const message = err instanceof Error ? err.message : String(err);
    const base = normalizeBaseUrl(cfg);
    const isLocal = base.includes('127.0.0.1') || base.includes('localhost');
    const isProxyRoute =
      base === DEFAULT_OLLAMA_CLOUD_PROXY || base.includes(DEFAULT_OLLAMA_CLOUD_PROXY);
    const isCloud = isCloudEndpoint(cfg);
    return {
      ok: false,
      latencyMs: Math.round(performance.now() - started),
      models: [],
      error: message,
      corsHint: isLocal
        ? buildCorsHint(locale)
        : isCloud
          ? buildCloudCorsHint(locale, isProxyRoute)
          : undefined,
    };
  }
}

async function doOllamaStreamRequest(
  url: string,
  cfg: AiConfig,
  messages: LlmChatMessage[],
  tools: unknown[] | undefined,
  onToken: (chunk: string) => void,
  signal: AbortSignal | undefined,
  fetchImpl: typeof fetch,
  onThinking?: (chunk: string) => void,
): Promise<ChatCompletionResult> {
  const body: Record<string, unknown> = {
    model: cfg.model.trim(),
    messages: messages.map((m) => ({
      role: m.role,
      content: m.content,
      ...(m.tool_calls
        ? {
            tool_calls: m.tool_calls.map((tc, idx) => ({
              ...(tc.id ? { id: tc.id } : {}),
              type: 'function',
              function: {
                index: idx,
                name: tc.function.name,
                arguments: parseToolCallArgs(tc.function.arguments),
              },
            })),
          }
        : {}),
      ...(m.role === 'tool'
        ? {
            ...(m.name !== undefined ? { tool_name: m.name } : {}),
            ...(m.tool_call_id !== undefined ? { tool_call_id: m.tool_call_id } : {}),
          }
        : {}),
    })),
    stream: true,
    options: {
      temperature: cfg.temperature,
    },
  };
  if (tools && tools.length > 0) {
    body.tools = tools;
  }

  const res = await fetchImpl(url, {
    method: 'POST',
    headers: buildHeaders(cfg),
    body: JSON.stringify(body),
    signal,
  });

  if (!res.ok) {
    const errText = await res.text().catch(() => res.statusText);
    const err = new Error(`Ollama API error (${res.status}): ${errText.slice(0, 260)}`);
    (err as Error & { status?: number }).status = res.status;
    throw err;
  }

  if (!res.body) {
    const json = (await res.json()) as {
      error?: string;
      message?: {
        content?: string;
        thinking?: string;
        tool_calls?: Array<{
          id?: string;
          function?: { name?: string; arguments?: Record<string, unknown> | string };
        }>;
      };
    };
    if (json.error) {
      throw new Error(`Ollama API error: ${json.error.slice(0, 260)}`);
    }
    if (json.message?.thinking && onThinking) {
      onThinking(json.message.thinking);
    }
    const content = json.message?.content ?? '';
    if (content) onToken(content);
    const toolCalls: ToolCallRecord[] = (json.message?.tool_calls ?? []).map((tc, idx) => ({
      id: tc.id || `tc_${idx}_${Date.now()}`,
      name: tc.function?.name || '',
      arguments: parseToolCallArgs(tc.function?.arguments),
    }));
    return { content, toolCalls };
  }

  const reader = res.body.getReader();
  const decoder = new TextDecoder();
  let buffer = '';
  let content = '';
  let streamError: string | null = null;
  const toolCalls: Array<ToolCallRecord & { _index?: number; _argStr?: string }> = [];

  const processLine = (line: string) => {
    const trimmed = line.trim();
    if (!trimmed) return;
    try {
      const chunk = JSON.parse(trimmed) as {
        error?: string;
        message?: {
          content?: string;
          thinking?: string;
          tool_calls?: Array<{
            id?: string;
            function?: {
              index?: number;
              name?: string;
              arguments?: Record<string, unknown> | string;
            };
          }>;
        };
      };
      if (chunk.error) {
        streamError = chunk.error;
        return;
      }
      const thinkingDelta = chunk.message?.thinking ?? '';
      if (thinkingDelta) {
        onThinking?.(thinkingDelta);
      }
      const delta = chunk.message?.content ?? '';
      if (delta) {
        content += delta;
        onToken(delta);
      }
      if (Array.isArray(chunk.message?.tool_calls)) {
        chunk.message!.tool_calls.forEach((tc, idx) => {
          const fnName = tc.function?.name?.trim() ?? '';
          const fnIndex = typeof tc.function?.index === 'number' ? tc.function.index : undefined;
          const existing =
            (tc.id ? toolCalls.find((c) => c.id === tc.id) : undefined) ??
            (fnIndex !== undefined
              ? toolCalls.find(
                  (c) =>
                    c._index === fnIndex &&
                    (!fnName || !c.name || c.name === fnName) &&
                    (!tc.id || c.id === tc.id || c.id.startsWith('tc_')),
                )
              : undefined);

          if (existing) {
            if (tc.id && existing.id.startsWith('tc_')) existing.id = tc.id;
            if (fnName && !existing.name) existing.name = fnName;
            const rawArgs = tc.function?.arguments;
            if (typeof rawArgs === 'string') {
              existing._argStr = (existing._argStr ?? '') + rawArgs;
              const parsed = parseToolCallArgs(existing._argStr);
              if (Object.keys(parsed).length > 0) {
                existing.arguments = { ...existing.arguments, ...parsed };
              }
            } else if (rawArgs && typeof rawArgs === 'object') {
              existing.arguments = { ...existing.arguments, ...rawArgs };
            }
          } else if (fnName) {
            const rawArgs = tc.function?.arguments;
            toolCalls.push({
              id: tc.id || `tc_${toolCalls.length + idx}`,
              name: fnName,
              arguments: parseToolCallArgs(rawArgs),
              _index: fnIndex,
              _argStr: typeof rawArgs === 'string' ? rawArgs : undefined,
            });
          }
        });
      }
    } catch {
      // ignore partial JSON frame
    }
  };

  while (true) {
    const { done, value } = await reader.read();
    if (done) break;
    buffer += decoder.decode(value, { stream: true });
    const lines = buffer.split('\n');
    buffer = lines.pop() ?? '';

    for (const line of lines) {
      processLine(line);
    }
  }

  buffer += decoder.decode();
  if (buffer.trim()) {
    processLine(buffer);
  }

  if (streamError) {
    throw new Error(`Ollama stream error: ${String(streamError).slice(0, 260)}`);
  }

  const normalizedToolCalls: ToolCallRecord[] = toolCalls.map(({ id, name, arguments: args }) => ({
    id,
    name,
    arguments: args,
  }));

  return { content, toolCalls: normalizedToolCalls };
}

async function doOpenAiStreamRequest(
  url: string,
  cfg: AiConfig,
  messages: LlmChatMessage[],
  tools: unknown[] | undefined,
  onToken: (chunk: string) => void,
  signal: AbortSignal | undefined,
  fetchImpl: typeof fetch,
  onThinking?: (chunk: string) => void,
): Promise<ChatCompletionResult> {
  const formattedMessages = messages.map((m) => {
    if (m.role === 'tool') {
      return {
        role: 'tool',
        tool_call_id: m.tool_call_id || 'call_0',
        content: m.content,
      };
    }
    if (m.tool_calls && m.tool_calls.length > 0) {
      return {
        role: m.role,
        content: m.content || null,
        tool_calls: m.tool_calls.map((tc, idx) => ({
          id: tc.id || `call_${idx}`,
          type: 'function',
          function: {
            name: tc.function.name,
            arguments:
              typeof tc.function.arguments === 'string'
                ? tc.function.arguments
                : JSON.stringify(tc.function.arguments),
          },
        })),
      };
    }
    return { role: m.role, content: m.content };
  }) as unknown[];

  const body: Record<string, unknown> = {
    model: cfg.model.trim(),
    messages: formattedMessages,
    stream: true,
    temperature: cfg.temperature,
  };
  if (tools && tools.length > 0) {
    body.tools = tools;
  }

  const res = await fetchImpl(url, {
    method: 'POST',
    headers: buildHeaders(cfg),
    body: JSON.stringify(body),
    signal,
  });

  if (!res.ok) {
    const errText = await res.text().catch(() => res.statusText);
    const err = new Error(`OpenAI-compat API error (${res.status}): ${errText.slice(0, 260)}`);
    (err as Error & { status?: number }).status = res.status;
    throw err;
  }

  if (!res.body) {
    const json = (await res.json()) as {
      choices?: Array<{
        message?: {
          content?: string;
          reasoning_content?: string;
          thinking?: string;
          tool_calls?: Array<{ id?: string; function?: { name?: string; arguments?: string } }>;
        };
      }>;
    };
    const msg = json.choices?.[0]?.message;
    const thinkingText = msg?.reasoning_content ?? msg?.thinking ?? '';
    if (thinkingText) onThinking?.(thinkingText);
    const content = msg?.content ?? '';
    if (content) onToken(content);
    const toolCalls: ToolCallRecord[] = (msg?.tool_calls ?? []).map((tc, idx) => ({
      id: tc.id || `call_${idx}`,
      name: tc.function?.name || '',
      arguments: parseToolCallArgs(tc.function?.arguments),
    }));
    return { content, toolCalls };
  }

  const reader = res.body.getReader();
  const decoder = new TextDecoder();
  let buffer = '';
  let content = '';
  const pendingCalls = new Map<number, { id: string; name: string; argStr: string }>();

  const processLine = (line: string) => {
    const trimmed = line.trim();
    if (!trimmed.startsWith('data:')) return;
    const payload = trimmed.slice(5).trim();
    if (payload === '[DONE]') return;
    try {
      const parsed = JSON.parse(payload) as {
        choices?: Array<{
          delta?: {
            content?: string;
            reasoning_content?: string;
            thinking?: string;
            tool_calls?: Array<{
              index?: number;
              id?: string;
              function?: { name?: string; arguments?: string };
            }>;
          };
        }>;
      };
      const delta = parsed.choices?.[0]?.delta;
      const thinkingDelta = delta?.reasoning_content ?? delta?.thinking ?? '';
      if (thinkingDelta) {
        onThinking?.(thinkingDelta);
      }
      if (delta?.content) {
        content += delta.content;
        onToken(delta.content);
      }
      if (Array.isArray(delta?.tool_calls)) {
        for (const part of delta.tool_calls) {
          const idx = part.index ?? 0;
          const cur = pendingCalls.get(idx) ?? {
            id: part.id || `call_${idx}`,
            name: '',
            argStr: '',
          };
          if (part.id) cur.id = part.id;
          if (part.function?.name) cur.name += part.function.name;
          if (part.function?.arguments) cur.argStr += part.function.arguments;
          pendingCalls.set(idx, cur);
        }
      }
    } catch {
      // ignore malformed chunk
    }
  };

  while (true) {
    const { done, value } = await reader.read();
    if (done) break;
    buffer += decoder.decode(value, { stream: true });
    const lines = buffer.split('\n');
    buffer = lines.pop() ?? '';

    for (const line of lines) {
      processLine(line);
    }
  }

  buffer += decoder.decode();
  if (buffer.trim()) {
    processLine(buffer);
  }

  const toolCalls: ToolCallRecord[] = Array.from(pendingCalls.values()).map((tc) => ({
    id: tc.id,
    name: tc.name,
    arguments: parseToolCallArgs(tc.argStr),
  }));
  return { content, toolCalls };
}

export async function chatCompletion(
  cfg: AiConfig,
  messages: LlmChatMessage[],
  tools: unknown[],
  onToken: (chunk: string) => void,
  signal?: AbortSignal,
  fetchImpl: typeof fetch = fetch,
  onThinking?: (chunk: string) => void,
): Promise<ChatCompletionResult> {
  const base = normalizeBaseUrl(cfg);
  const useOpenAi = cfg.providerMode === 'openai-compat';
  const url = useOpenAi ? `${base}/chat/completions` : `${base}/api/chat`;
  const run = useOpenAi ? doOpenAiStreamRequest : doOllamaStreamRequest;

  const executeWithToolFallback = async (activeCfg: AiConfig): Promise<ChatCompletionResult> => {
    try {
      return await run(url, activeCfg, messages, tools, onToken, signal, fetchImpl, onThinking);
    } catch (err) {
      const status = (err as Error & { status?: number })?.status;
      if (status === 400 && tools.length > 0 && !signal?.aborted) {
        return await run(
          url,
          activeCfg,
          messages,
          undefined,
          onToken,
          signal,
          fetchImpl,
          onThinking,
        );
      }
      throw err;
    }
  };

  try {
    return await executeWithToolFallback(cfg);
  } catch (err) {
    const status = (err as Error & { status?: number })?.status;
    const stripped = stripCloudModelSuffix(cfg.model);
    // If an Ollama Cloud endpoint rejects a local "-cloud"/":cloud" tag with 404, retry with the base model name.
    if (
      status === 404 &&
      !signal?.aborted &&
      isCloudEndpoint(cfg) &&
      stripped &&
      stripped !== cfg.model.trim()
    ) {
      return await executeWithToolFallback({ ...cfg, model: stripped });
    }
    throw err;
  }
}
