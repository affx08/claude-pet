// Records each scene in stage.html with Chrome's screencast (every rendered frame, timestamped),
// resamples it to a steady 25 fps and encodes GIFs with ffmpeg.
//   npm run media                 all scenes
//   npm run media -- hero prompt  some scenes
// Needs ffmpeg on PATH and a Chromium: set CHROME=/path/to/chrome, or have Playwright's installed.
import { chromium } from 'playwright-core';
import { createServer } from 'node:http';
import { readFile, writeFile, mkdir, rm } from 'node:fs/promises';
import { existsSync, readdirSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
import { join, extname, resolve } from 'node:path';
import { homedir } from 'node:os';

const ROOT = resolve(new URL('../..', import.meta.url).pathname);
const OUT = join(ROOT, 'docs/media');
const FPS = 25;
const SCENES = { hero: 8800, working: 8800, prompt: 9400, projects: 13600, tricks: 8000, cards: 0 }; // ms; 0 = still PNG

function findChrome() {
  if (process.env.CHROME) return process.env.CHROME;
  const base = join(homedir(), '.cache/ms-playwright');
  const dir = existsSync(base) && readdirSync(base).filter((d) => /^chromium-\d+$/.test(d)).sort().pop();
  if (dir) return join(base, dir, 'chrome-linux64/chrome');
  throw new Error('No Chromium found: set CHROME=/path/to/chrome');
}

const types = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.png': 'image/png' };
const server = createServer(async (req, res) => {
  const file = join(ROOT, decodeURIComponent(new URL(req.url, 'http://x').pathname));
  if (!file.startsWith(ROOT)) return res.writeHead(403).end();
  let body;
  try { body = await readFile(file); } catch { return res.writeHead(404).end(); }
  res.writeHead(200, { 'Content-Type': types[extname(file)] || 'application/octet-stream' }).end(body);
}).listen(0, '127.0.0.1');
await new Promise((r) => server.once('listening', r));
const base = `http://127.0.0.1:${server.address().port}`;

const browser = await chromium.launch({ executablePath: findChrome(), args: ['--hide-scrollbars', '--font-render-hinting=none'] });
const wanted = process.argv.slice(2).length ? process.argv.slice(2) : Object.keys(SCENES);

for (const name of wanted) {
  const ms = SCENES[name];
  const page = await browser.newPage({ viewport: { width: 800, height: 450 }, deviceScaleFactor: 1 });
  page.on('pageerror', (e) => { console.error(`${name}: page error: ${e.message}`); process.exitCode = 1; });
  await page.goto(`${base}/docs/media/stage.html?scene=${name}&record`);
  await page.waitForLoadState('load');
  const cdp = await page.context().newCDPSession(page);
  if (!ms) {
    await page.evaluate((n) => playScene(n), name);
    await page.waitForTimeout(1500);
    await page.locator('#stage').screenshot({ path: join(OUT, `${name}.png`) });
    console.log(`${name}.png`);
    await page.close();
    continue;
  }
  const dir = join(OUT, '.frames', name);
  await rm(dir, { recursive: true, force: true });
  await mkdir(dir, { recursive: true });
  // Chrome's screencast streams every rendered frame with a timestamp; play the scene in real time
  const shots = [];
  cdp.on('Page.screencastFrame', (f) => { shots.push({ t: f.metadata.timestamp, data: f.data }); cdp.send('Page.screencastFrameAck', { sessionId: f.sessionId }).catch(() => {}); });
  await cdp.send('Page.startScreencast', { format: 'png', everyNthFrame: 1, maxWidth: 800, maxHeight: 450 });
  await page.waitForTimeout(300);
  await page.evaluate((n) => playScene(n), name);
  const t0 = await page.evaluate(() => window.t0);
  await cdp.send('Page.stopScreencast');
  // resample to a steady frame rate: each tick shows the newest frame rendered by then
  const step = 1 / FPS, frames = Math.round(ms / 1000 / step);
  let j = 0;
  for (let i = 0; i < frames; i++) {
    const tick = t0 + i * step;
    while (j + 1 < shots.length && shots[j + 1].t <= tick) j++;
    await writeFile(join(dir, `f${String(i).padStart(4, '0')}.png`), Buffer.from(shots[j].data, 'base64'));
  }
  // flat colours and pixel art: a per-scene palette with no dithering keeps edges crisp
  execFileSync('ffmpeg', ['-y', '-loglevel', 'error', '-framerate', String(FPS), '-i', join(dir, 'f%04d.png'),
    '-vf', 'split[a][b];[a]palettegen=max_colors=128:stats_mode=full[p];[b][p]paletteuse=dither=none', '-loop', '0', join(OUT, `${name}.gif`)]);
  await rm(dir, { recursive: true, force: true });
  console.log(`${name}.gif  (${frames} frames)`);
  await page.close();
}
await browser.close();
server.close();
