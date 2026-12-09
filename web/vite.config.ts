import { defineConfig } from 'vite';
import { svelte } from '@sveltejs/vite-plugin-svelte';

const ollamaCloudProxy = {
  '/api/ollama-cloud': {
    target: 'https://ollama.com',
    changeOrigin: true,
    secure: true,
    rewrite: (p: string) => p.replace(/^\/api\/ollama-cloud/, ''),
  },
};

export default defineConfig({
  base: './',
  plugins: [svelte()],
  server: {
    proxy: ollamaCloudProxy,
  },
  preview: {
    proxy: ollamaCloudProxy,
  },
  build: {
    target: 'es2022',
    cssMinify: true,
    rollupOptions: {
      output: {
        manualChunks(id) {
          if (id.includes('/curriculum/generated/glossary')) return 'curriculum-glossary';
          if (id.includes('/curriculum/quizzes')) return 'curriculum-quizzes';
          if (id.includes('/curriculum/rustResources')) return 'curriculum-resources';
        },
      },
    },
  },
});
