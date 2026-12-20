// Run: node test.mjs  (uses preinstalled Playwright + Chromium with a fake mic)
import { createRequire } from 'node:module';
const { chromium } = createRequire(import.meta.url)('playwright');
import assert from 'node:assert';

const browser = await chromium.launch({ args: ['--use-fake-device-for-media-stream', '--use-fake-ui-for-media-stream', '--autoplay-policy=no-user-gesture-required'] });
const page = await browser.newPage();
const errors = [];
page.on('pageerror', e => errors.push(e.message));
await page.goto('file://' + new URL('index.html', import.meta.url).pathname);

// Pitch shifter: 440 Hz sine through the worklet should come out at 440 * ratio.
for (const ratio of [0.5, 0.65, 1.5, 2]) {
  const hz = await page.evaluate(async ratio => {
    const sr = 48000, ctx = new OfflineAudioContext(1, sr, sr);
    await ctx.audioWorklet.addModule('data:text/javascript,' + encodeURIComponent(WORKLET));
    const osc = new OscillatorNode(ctx, { frequency: 440 }), ps = new AudioWorkletNode(ctx, 'pitch-shift');
    ps.parameters.get('pitch').value = ratio;
    osc.connect(ps).connect(ctx.destination); osc.start();
    const d = (await ctx.startRendering()).getChannelData(0).slice(sr / 4);
    // Strongest DFT bin, 1 Hz resolution over 1 s would need full length; use 0.75 s window.
    let best = 0, bestF = 0;
    for (let f = 100; f < 1000; f++) {
      let re = 0, im = 0;
      for (let i = 0; i < d.length; i++) { const a = 2 * Math.PI * f * i / sr; re += d[i] * Math.cos(a); im += d[i] * Math.sin(a); }
      const m = re * re + im * im; if (m > best) { best = m; bestF = f; }
    }
    return bestF;
  }, ratio);
  console.log(`pitch ${ratio}: ${hz} Hz (want ${440 * ratio})`);
  assert(Math.abs(hz - 440 * ratio) <= 440 * ratio * 0.06, `pitch ${ratio} gave ${hz} Hz`);
}

// Full page: start mic, pick preset, record 1 s, expect a download.
await page.click('#start');
await page.waitForSelector('#rec:not([disabled])');
await page.click('text=Robot');
await page.click('#rec');
await page.waitForTimeout(1000);
await page.click('#rec');
await page.waitForSelector('#dl:not([hidden])');
const size = await page.evaluate(async () => (await (await fetch(document.getElementById('dl').href)).blob()).size);
console.log('recording bytes:', size);
assert(size > 1000, 'recording empty');
assert.deepEqual(errors, []);
await browser.close();
console.log('ok');
