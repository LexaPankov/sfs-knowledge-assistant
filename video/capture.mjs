// Drives the real running app and captures every state the video needs.
// Output goes to storage/video/shots (git-ignored: it shows SFS document text).
import puppeteer from "puppeteer-core";
import { mkdirSync } from "node:fs";

const CHROME = "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome";
const BASE = process.env.APP_URL ?? "http://127.0.0.1:8090";
const OUT = process.argv[2] ?? "../storage/video/shots";
const only = process.argv[3]; // optional: capture one group
mkdirSync(OUT, { recursive: true });

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const browser = await puppeteer.launch({ executablePath: CHROME, headless: "new", args: ["--hide-scrollbars"] });
const page = await browser.newPage();
await page.setViewport({ width: 1600, height: 1000, deviceScaleFactor: 2 });
const shot = async (name, opts = {}) => {
  await sleep(opts.settle ?? 400);
  await page.screenshot({ path: `${OUT}/${name}.png`, ...opts.clip && { clip: opts.clip } });
  console.log("shot", name);
};
const go = async (route) => {
  // A full reload per scene: hash changes alone keep the old conversation.
  await page.goto("about:blank");
  await page.goto(`${BASE}/#${route}`, { waitUntil: "networkidle0" });
  // Focus rings read as errors on video.
  await page.addStyleTag({ content: "*:focus, *:focus-visible { outline: none !important; box-shadow: none !important; }" });
  await sleep(700);
};
// Pages scroll inside a container, not the window.
const scrollTo = (top) =>
  page.evaluate((y) => {
    const boxes = [document.scrollingElement, ...document.querySelectorAll("main, div")];
    const box = boxes.filter((el) => el && el.scrollHeight > el.clientHeight + 40)
      .sort((a, b) => b.scrollHeight - a.scrollHeight)[0];
    if (box) box.scrollTop = y;
    return box ? box.scrollHeight : 0;
  }, top);

async function ask(prefix, question, { waitFor = 90000 } = {}) {
  await go("/sfs");
  const box = await page.waitForSelector("textarea");
  await shot(`${prefix}_0_empty`);
  // Type in a few steps so the video can show the question being written.
  const steps = 4;
  for (let i = 1; i <= steps; i++) {
    const part = question.slice(Math.floor(((i - 1) * question.length) / steps), Math.floor((i * question.length) / steps));
    await box.type(part, { delay: 8 });
    await shot(`${prefix}_1_type${i}`, { settle: 120 });
  }
  await page.keyboard.press("Enter");
  await shot(`${prefix}_2_loading`, { settle: 700 });
  // Wait for this answer: its status line shows a latency like "6.3 s".
  await page.waitForFunction(
    () => /\d+\.\d s/.test(document.body.innerText) && !/is writing|Searching/i.test(document.body.innerText),
    { timeout: waitFor, polling: 300 },
  );
  await sleep(2500); // let the PDF page in the sources panel render
  await shot(`${prefix}_3_answer`, { settle: 1200 });
}

if (!only || only === "home") {
  await go("/");
  await shot("home_top");
  await scrollTo(560);
  await shot("home_modules");
}

if (!only || only === "sfs") {
  await ask("q1", "Bis zu welcher Länge gibt es die BS-6,1 und welche Materialnummer hat die 300 mm?");
  await ask("q2", "Welche TIA und Tüllenlänge brauche ich für 250 mm Aufbau auf Beton?");
  await ask("q3", "Bitte die Materialnummer für die BS-6,1×320.");
  await ask("q4", "Passt die Tülle auf unsere Schraube?");
}

if (!only || only === "audit") {
  const projects = await (await fetch(`${BASE}/api/v1/audit/projects`)).json();
  const walnut = projects.find((p) => /walnut/i.test(p.title)) ?? projects[0];
  await go(`/project/${walnut.id}`);
  const height = await scrollTo(0);
  for (let y = 0, i = 0; y < Math.min(height, 6000); y += 800, i++) {
    await scrollTo(y);
    await shot(`audit_${String(i).padStart(2, "0")}`);
  }
  await go("/audit");
  await shot("audit_upload");
  await go("/verify");
  await shot("verify");
  await go("/fund");
  await shot("fund");
}

if (!only || only === "papers") {
  await go("/papers");
  await shot("papers_empty");
  const input = await page.waitForSelector("input");
  await input.type("arXiv:1706.03762", { delay: 10 });
  await page.keyboard.press("Enter");
  await page.waitForFunction(() => /claims vs\. cited works/i.test(document.body.innerText), { timeout: 600000, polling: 500 });
  await sleep(800);
  const height = await scrollTo(0);
  for (let y = 0, i = 0; y < Math.min(height, 5000); y += 800, i++) {
    await scrollTo(y);
    await shot(`papers_${String(i).padStart(2, "0")}`);
  }
}

// The pipeline dashboard under each answer: live frames while the answer is
// produced, then the measured trace.
async function askPipeline(prefix, question) {
  await go("/sfs");
  const box = await page.waitForSelector("textarea");
  await box.type(question, { delay: 4 });
  await page.keyboard.press("Enter");
  for (let i = 0; i < 8; i++) await shot(`${prefix}_live${i}`, { settle: 380 });
  await page.waitForFunction(() => /Waterfall/i.test(document.body.innerText), { timeout: 90000, polling: 300 });
  await sleep(2600); // bars and rows animate in
  await shot(`${prefix}_done0`, { settle: 200 });
  for (const [i, y] of [[1, 380], [2, 760]]) {
    await scrollTo(y);
    await shot(`${prefix}_done${i}`, { settle: 500 });
  }
}

if (only === "pipeline3") {
  await askPipeline("p3", process.argv[4] ?? "What is the difference between isofast, isotak and isoweld?");
}

if (only === "pipeline") {
  await askPipeline("p1", "Bis zu welcher Länge gibt es die BS-6,1 und welche Materialnummer hat die 300 mm?");
  await askPipeline("p2", "Welche TIA und Tüllenlänge brauche ich für 250 mm Aufbau auf Beton?");
}

await browser.close();
