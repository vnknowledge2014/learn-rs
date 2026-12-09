#!/usr/bin/env node
// Local Lighthouse PageSpeed audit runner modeled after renew-linux-survival
import { execFileSync } from 'node:child_process';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

const args = process.argv.slice(2);
const url = args.find((a) => !a.startsWith('--')) || 'http://127.0.0.1:4173';
const opt = (k, d) => (args.find((a) => a.startsWith(`--${k}=`)) || '').split('=')[1] || d;
const strategy = opt('strategy', 'both');
const outDir = opt('out', '.pagespeed');
mkdirSync(outDir, { recursive: true });

const CATS = ['performance', 'accessibility', 'best-practices', 'seo'];
const METRICS = {
  'first-contentful-paint': ['FCP', 1800, 3000],
  'largest-contentful-paint': ['LCP', 2500, 4000],
  'total-blocking-time': ['TBT', 200, 600],
  'cumulative-layout-shift': ['CLS', 0.1, 0.25],
  'speed-index': ['SI', 3400, 5800],
};

function runStrategy(strat) {
  const f = join(outDir, `raw-${strat}.json`);
  const lhArgs = [
    '--yes',
    'lighthouse',
    url,
    '--output=json',
    `--output-path=${f}`,
    '--quiet',
    '--chrome-flags=--headless=new --no-sandbox',
    `--only-categories=${CATS.join(',')}`,
  ];
  if (strat === 'desktop') lhArgs.push('--preset=desktop');
  execFileSync('npx', lhArgs, { stdio: 'inherit' });
  return JSON.parse(readFileSync(f, 'utf8'));
}

const mark = (s) => (s >= 90 ? 'PASS' : s >= 50 ? 'WARN' : 'FAIL');

function report(lh, strat) {
  writeFileSync(join(outDir, `lh-${strat}.json`), JSON.stringify(lh, null, 1));
  console.log(`\n===== ${strat.toUpperCase()} - ${lh.finalDisplayUrl || url} =====`);
  let allPass = true;
  for (const c of CATS) {
    const s = Math.round((lh.categories[c]?.score ?? 0) * 100);
    if (s < 90) allPass = false;
    console.log(`[${mark(s)}] ${c.padEnd(16)} ${s}`);
  }
  console.log('\nMetrics:');
  for (const [id, [name, good, poor]] of Object.entries(METRICS)) {
    const a = lh.audits[id];
    if (!a) continue;
    const v = a.numericValue;
    const m = v <= good ? 'GOOD' : v <= poor ? 'WARN' : 'POOR';
    console.log(`[${m}] ${name.padEnd(4)} ${a.displayValue}`);
  }
  for (const c of CATS) {
    const refs = lh.categories[c].auditRefs
      .map((r) => ({ ...r, a: lh.audits[r.id] }))
      .filter(
        ({ a }) =>
          a &&
          a.score !== null &&
          a.score < 0.9 &&
          a.scoreDisplayMode !== 'notApplicable' &&
          a.scoreDisplayMode !== 'manual',
      )
      .sort(
        (x, y) =>
          (y.a.details?.overallSavingsMs || 0) - (x.a.details?.overallSavingsMs || 0) ||
          y.weight - x.weight,
      );
    if (!refs.length) continue;
    console.log(`\n[${c}] Failing audits:`);
    for (const { id, a } of refs) {
      console.log(`- ${id}: ${a.title}${a.displayValue ? ` (${a.displayValue})` : ''}`);
    }
  }
  const lcp = lh.audits['largest-contentful-paint-element']?.details?.items?.[0]?.items?.[0]?.node?.snippet;
  if (lcp) console.log(`\nLCP element: ${lcp.slice(0, 180)}`);
  return allPass;
}

const strategies = strategy === 'both' ? ['mobile', 'desktop'] : [strategy];
let overallOk = true;
for (const strat of strategies) {
  const lh = runStrategy(strat);
  if (!report(lh, strat)) overallOk = false;
}
if (!overallOk) {
  process.exitCode = 1;
}
