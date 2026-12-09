export default {
  async fetch(request, env) {
    const url = new URL(request.url);

    // Reverse proxy for Ollama Cloud AI Tutor (/api/ollama-cloud -> https://ollama.com)
    if (url.pathname.startsWith('/api/ollama-cloud/')) {
      const upstreamPath = url.pathname.replace(/^\/api\/ollama-cloud/, '') || '/';
      const upstreamUrl = new URL(`${upstreamPath}${url.search}`, 'https://ollama.com');
      const headers = new Headers();
      for (const key of ['accept', 'authorization', 'content-type']) {
        const val = request.headers.get(key);
        if (val) headers.set(key, val);
      }
      return fetch(upstreamUrl.toString(), {
        method: request.method,
        headers,
        body: request.method === 'GET' || request.method === 'HEAD' ? undefined : request.body,
      });
    }

    const assetResponse = await env.ASSETS.fetch(request);

    if (url.pathname.startsWith('/rustc/') && assetResponse.ok) {
      const headers = new Headers(assetResponse.headers);
      if (url.pathname.endsWith('/manifest.json')) {
        headers.set('Cache-Control', 'public, max-age=300');
      } else {
        headers.set('Cache-Control', 'public, max-age=31536000, immutable');
      }
      return new Response(assetResponse.body, {
        status: assetResponse.status,
        statusText: assetResponse.statusText,
        headers,
      });
    }

    return assetResponse;
  },
};
