import { describe, expect, it, vi } from 'vitest';
import { preparePlaygroundCode, runOnRustPlayground } from './playground';

describe('Rust Playground runner', () => {
  it('wraps bare snippets into fn main() and preserves full programs', () => {
    const snippet = 'let x = 10;\nprintln!("{}", x);';
    const wrapped = preparePlaygroundCode(snippet);
    expect(wrapped).toContain('fn main() {');
    expect(wrapped).toContain('    let x = 10;');

    const full = 'fn main() {\n    println!("ok");\n}';
    expect(preparePlaygroundCode(full)).toBe(full);
  });

  it('blocks outbound network requests when offline gate is enforced', async () => {
    const fetchSpy = vi.fn();
    const res = await runOnRustPlayground('println!("blocked");', {
      forceAllow: false,
      fetchImpl: fetchSpy as unknown as typeof fetch,
    });
    expect(res.ok).toBe(false);
    expect(res.offlineBlocked).toBe(true);
    expect(fetchSpy).not.toHaveBeenCalled();
  });

  it('executes against Rust Playground Edition 2024 and parses success & compiler errors', async () => {
    const mockFetchOk = vi.fn(async (_url: string | URL | Request, init?: RequestInit) => {
      const payload = JSON.parse(String(init?.body ?? '{}')) as Record<string, unknown>;
      expect(payload.edition).toBe('2024');
      expect(payload.channel).toBe('stable');
      return new Response(JSON.stringify({ success: true, stdout: 'hello rust\n', stderr: '' }), {
        status: 200,
        headers: { 'Content-Type': 'application/json' },
      });
    });

    const okRes = await runOnRustPlayground('println!("hello rust");', {
      forceAllow: true,
      fetchImpl: mockFetchOk as unknown as typeof fetch,
    });
    expect(okRes.ok).toBe(true);
    expect(okRes.stdout).toBe('hello rust\n');

    const mockFetchErr = vi.fn(async () =>
      new Response(
        JSON.stringify({
          success: false,
          stdout: '',
          stderr: 'error[E0382]: borrow of moved value: `s1`',
        }),
        { status: 200, headers: { 'Content-Type': 'application/json' } },
      ),
    );

    const errRes = await runOnRustPlayground('let s1 = String::new(); let s2 = s1; println!("{s1}");', {
      forceAllow: true,
      fetchImpl: mockFetchErr as unknown as typeof fetch,
    });
    expect(errRes.ok).toBe(false);
    expect(errRes.stderr).toContain('E0382');
  });
});
