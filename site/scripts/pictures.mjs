// Draws the pictures of the README and of link previews from the built page:
//   npm run build && npm run pictures [mosaic layers desktops wall memory linkPreview]
// Needs Playwright with Chromium and ffmpeg, which the page itself does not.
import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { createRequire } from "node:module";
import { tmpdir } from "node:os";
import { extname, join } from "node:path";

const { chromium } = createRequire(import.meta.url)("playwright");
const SITE = join(import.meta.dirname, "..");
const README = join(SITE, "../assets/readme");
const FRAMES = mkdtempSync(join(tmpdir(), "tessera-pictures-"));
const TYPES = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".svg": "image/svg+xml", ".jpg": "image/jpeg", ".png": "image/png", ".woff2": "font/woff2" };
const TOUR = ["Sandstone", "Synthwave", "Forest"];
const FRAME_MS = 90;
const TURN_FRAMES = 24;
const REST_MS = 1400;

const server = createServer((request, response) => {
  const path = new URL(request.url, "http://site").pathname.replace(/^\/tessera/, "").replace(/\/$/, "/index.html");
  try {
    const body = readFileSync(join(SITE, "out", path));
    response.writeHead(200, { "content-type": TYPES[extname(path)] ?? "application/octet-stream" }).end(body);
  } catch {
    response.writeHead(404).end();
  }
});
await new Promise((ready) => server.listen(0, ready));
const address = `http://localhost:${server.address().port}/tessera/`;
const browser = await chromium.launch({ args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"] });

const ffmpeg = (...args) => execFileSync("ffmpeg", ["-loglevel", "error", "-y", ...args]);
const webp = (from, name, quality = 86) =>
  ffmpeg("-i", from, "-c:v", "libwebp", "-quality", String(quality), join(README, `${name}.webp`));

async function open(viewport, scale = 2) {
  const page = await browser.newPage({ viewport, deviceScaleFactor: scale });
  return page;
}

async function visit(page, css) {
  await page.goto(address, { waitUntil: "networkidle" });
  await page.addStyleTag({ content: `html { background: transparent !important; scroll-behavior: auto !important } header { display: none !important } ${css}` });
}

/** Tiles turning over from theme to theme. The clock is ours, so that every
 *  frame lasts the same however long it takes to draw. */
async function mosaic() {
  const page = await open({ width: 1600, height: 1000 }, 1);
  await page.clock.install();
  await visit(page, "[class*=stage]::before, [class*=copy] { display: none !important }");
  await page.clock.pauseAt(Date.now() + 60_000);
  await page.waitForTimeout(500);
  // Playwright waits for an element to rest by the clock we hold.
  const clip = await page.evaluate(() => {
    const { x, y, width, height } = document.querySelector("#top canvas").getBoundingClientRect();
    return { x, y, width: Math.min(width, innerWidth - x), height };
  });
  let frame = 0;
  for (const name of TOUR) {
    await page.evaluate((label) => document.querySelector(`#top [aria-label="${label}"]`).click(), name);
    await page.waitForTimeout(600);
    for (let step = 0; step < TURN_FRAMES; step++) {
      await page.clock.runFor(FRAME_MS);
      await page.screenshot({ path: join(FRAMES, `${String(frame++).padStart(4, "0")}.png`), omitBackground: true, clip });
    }
  }
  await page.close();
  const list = Array.from({ length: frame }, (_, index) => {
    const seconds = (index + 1) % TURN_FRAMES ? FRAME_MS / 1000 : REST_MS / 1000;
    return `file ${String(index).padStart(4, "0")}.png\nduration ${seconds}`;
  });
  writeFileSync(join(FRAMES, "list.txt"), list.join("\n"));
  ffmpeg("-f", "concat", "-i", join(FRAMES, "list.txt"), "-vf", "scale=760:-1:flags=lanczos", "-fps_mode", "vfr", "-c:v", "libwebp_anim", "-quality", "55", "-compression_level", "2", "-loop", "0", join(README, "mosaic.webp"));
}

/** The layers of the desktop apart, all of them lit. */
async function layers() {
  const page = await open({ width: 1500, height: 900 });
  await visit(page, `
    html { background: #121a14 !important }
    #parts { display: block !important; width: 100vw !important; padding: 0 !important }
    #parts > :first-child { margin: 0 !important; padding-top: 90px }
    #parts > :last-child { opacity: 0 }
    [class*=camera] { width: 43% !important; transform: translate(14%, 16%) !important }
    [class*=layer] { --u: calc(43cqw / 1280) !important; opacity: 1 !important; border-color: #4c6b4e !important }
    [class*=stage][data-apart] [class*=layer] { --gap: 7.4 !important }
    [class*=layer] > span { top: 0 !important; padding: 0 !important; font-size: 0 !important }
    .name { position: fixed; z-index: 9; left: 90px; display: flex; align-items: center; gap: 16px; font-size: 24px; font-weight: 560; translate: 0 -50% }
    .name::after { content: ""; flex: 1; height: 1px; background: #4c6b4e }`);
  await page.locator('[data-step="files"]').evaluate((step) => scrollTo(0, step.offsetTop + step.offsetParent.offsetTop));
  await page.waitForTimeout(2500);
  // The names stand beside the stack, each with a line to its layer.
  await page.evaluate(() => {
    for (const tag of document.querySelectorAll("#parts [class*=layer] > span")) {
      const corner = tag.getBoundingClientRect();
      const name = Object.assign(document.createElement("div"), { className: "name", textContent: tag.textContent });
      name.style.top = `${corner.top}px`;
      name.style.width = `${corner.left - 90}px`;
      document.body.append(name);
    }
  });
  const file = join(FRAMES, "layers.png");
  await page.screenshot({ path: file });
  await page.close();
  webp(file, "layers");
}

async function desktops() {
  const page = await open({ width: 1440, height: 1000 }, 1.5);
  await visit(page, "");
  const buttons = page.locator("#desktops [role=group] button");
  for (const [index, name] of ["tessera", "macos", "macos-dark", "windows", "neon", "control", "quiet", "studio", "board", "dusk", "morning", "terminal"].entries()) {
    await buttons.nth(index).click();
    await page.waitForTimeout(1200);
    const file = join(FRAMES, `${name}.png`);
    await page.locator("#desktops [class*=inside]").screenshot({ path: file, omitBackground: true });
    webp(file, `desktop-${name}`);
  }
  await page.close();
}

async function wall() {
  const page = await open({ width: 1440, height: 900 }, 1.5);
  await visit(page, "[class*=row] button { outline: none !important }");
  await page.locator("#themes [class*=band]").scrollIntoViewIfNeeded();
  await page.waitForTimeout(1500);
  const file = join(FRAMES, "wall.png");
  await page.locator("#themes [class*=band]").screenshot({ path: file, omitBackground: true });
  await page.close();
  webp(file, "themes", 80);
}

/** The chart in ink that reads on the light and on the dark page of GitHub. */
async function memory() {
  const page = await open({ width: 1000, height: 900 });
  for (const [scheme, theme] of [["light", "Fluent Light"], ["dark", "Fluent Dark"]]) {
    await visit(page, "#memory dl + p { padding-bottom: 8px } #memory dl i { transform: none !important; transition: none !important }");
    await page.evaluate((label) => document.querySelector(`#top [aria-label="${label}"]`).click(), theme);
    await page.locator("#memory dl").scrollIntoViewIfNeeded();
    await page.waitForTimeout(2500);
    const chart = await page.locator("#memory dl").boundingBox();
    const limit = await page.locator("#memory dl + p").boundingBox();
    const file = join(FRAMES, `memory-${scheme}.png`);
    await page.screenshot({ path: file, omitBackground: true, clip: { ...chart, height: limit.y + limit.height - chart.y } });
    webp(file, `memory-${scheme}`, 92);
  }
  await page.close();
}

async function linkPreview() {
  const page = await open({ width: 1200, height: 630 }, 1);
  await page.goto(address, { waitUntil: "networkidle" });
  await page.addStyleTag({ content: "header { display: none !important } #top { padding-top: 40px !important } [class*=themes], [class*=note] { display: none }" });
  await page.waitForTimeout(2000);
  await page.screenshot({ path: join(SITE, "public/og.jpg"), quality: 88, type: "jpeg" });
  await page.close();
}

mkdirSync(README, { recursive: true });
try {
  const all = { mosaic, layers, desktops, wall, memory, linkPreview };
  const named = process.argv.slice(2);
  await Promise.all(Object.entries(all).map(([name, draw]) => (named.length && !named.includes(name) ? null : draw())));
} finally {
  await browser.close();
  server.close();
  rmSync(FRAMES, { recursive: true });
}
