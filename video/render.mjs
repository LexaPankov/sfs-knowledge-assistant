// Renders composition.html frame by frame (deterministic: render(t)) and
// pipes JPEG frames straight into ffmpeg, so no frames are written to disk.
//   node render.mjs stills 4 12 23 ...     -> PNG stills for review
//   node render.mjs video out.mp4 [fps]    -> silent MP4 (H.264, 1920x1080)
import puppeteer from "puppeteer-core";
import { spawn } from "node:child_process";
import { mkdirSync } from "node:fs";
import { resolve } from "node:path";

const CHROME = "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome";
const [mode = "stills", ...rest] = process.argv.slice(2);
const html = "file://" + resolve(process.env.COMP ?? "composition.html");
const shots = "file://" + resolve("../storage/video/shots");

const browser = await puppeteer.launch({ executablePath: CHROME, headless: "new", args: ["--hide-scrollbars", "--allow-file-access-from-files"] });
const page = await browser.newPage();
await page.setViewport({ width: 1920, height: 1080, deviceScaleFactor: 1 });
await page.evaluateOnNewDocument((dir) => { window.SHOTS_DIR = dir; }, shots);
await page.goto(html, { waitUntil: "networkidle0" });
await page.evaluate(() => window.ready);

if (mode === "stills") {
  const out = resolve("../storage/video/stills");
  mkdirSync(out, { recursive: true });
  for (const t of rest.map(Number)) {
    await page.evaluate((x) => window.render(x), t);
    await page.screenshot({ path: `${out}/t${String(t).padStart(5, "0")}.png` });
    console.log("still", t);
  }
} else {
  const file = rest[0] ?? "../storage/video/video_silent.mp4";
  const fps = Number(rest[1] ?? 30);
  const duration = await page.evaluate(() => window.DURATION);
  const frames = Math.round(duration * fps);
  const ff = spawn("ffmpeg", ["-y", "-loglevel", "error", "-f", "image2pipe", "-framerate", String(fps), "-c:v", "mjpeg", "-i", "-",
    "-c:v", "libx264", "-preset", "slow", "-crf", "17", "-pix_fmt", "yuv420p", "-movflags", "+faststart", file], { stdio: ["pipe", "inherit", "inherit"] });
  const started = Date.now();
  for (let i = 0; i < frames; i++) {
    await page.evaluate((x) => window.render(x), i / fps);
    const buf = await page.screenshot({ type: "jpeg", quality: 94 });
    if (!ff.stdin.write(buf)) await new Promise((r) => ff.stdin.once("drain", r));
    if (i % 150 === 0) console.log(`frame ${i}/${frames}  ${((Date.now() - started) / 1000).toFixed(0)} s`);
  }
  ff.stdin.end();
  await new Promise((r) => ff.on("close", r));
  console.log("wrote", file);
}
await browser.close();
