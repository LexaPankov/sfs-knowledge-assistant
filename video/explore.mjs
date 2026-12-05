// Screenshots every route of the running app so the video uses the real UI.
import puppeteer from "puppeteer-core";
import { mkdirSync } from "node:fs";

const CHROME = "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome";
const BASE = process.env.APP_URL ?? "http://127.0.0.1:8090";
const OUT = process.argv[2] ?? "../storage/video/explore";
mkdirSync(OUT, { recursive: true });

const browser = await puppeteer.launch({ executablePath: CHROME, headless: "new", args: ["--hide-scrollbars"] });
const page = await browser.newPage();
await page.setViewport({ width: 1600, height: 1000, deviceScaleFactor: 1 });
for (const route of ["/", "/sfs", "/audit", "/fund", "/verify", "/papers"]) {
  await page.goto(`${BASE}/#${route}`, { waitUntil: "networkidle0" });
  await new Promise((r) => setTimeout(r, 800));
  const name = route === "/" ? "home" : route.slice(1);
  await page.screenshot({ path: `${OUT}/${name}.png`, fullPage: true });
  const text = await page.evaluate(() => document.body.innerText.slice(0, 600).replace(/\n+/g, " | "));
  console.log(`== ${route}: ${text}`);
}
await browser.close();
