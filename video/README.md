# Evidence Hub — product demo video

`product_demo.mp4`: 80 s, 1920×1080, 30 fps, H.264 + AAC. Every screen in the
video is the real application running locally (`http://127.0.0.1:8090`),
captured while it answers real questions on the full SFS corpus. The music and
sound effects are synthesised with ffmpeg (no third-party audio).

## Rebuild

```sh
cd video
npm install                               # puppeteer-core only; uses the installed Google Chrome
node capture.mjs ../storage/video/shots   # drive the running app, capture every state (2x)
node render.mjs stills 12 24 31.8         # optional: review stills
node render.mjs video ../storage/video/video_silent.mp4 30
python3 audio.py ../storage/video/music.wav
ffmpeg -i ../storage/video/video_silent.mp4 -i ../storage/video/music.wav \
  -c:v copy -c:a aac -b:a 192k -shortest product_demo.mp4
```

Captures and renders go to the git-ignored `storage/video/`, because they show
text from SFS documents.

| File | Role |
| --- | --- |
| `capture.mjs` | Puppeteer script: asks the SFS assistant four real questions, opens the audit report, Verify, Fund and Paper Check, and screenshots each state |
| `composition.html` | The whole video as one page: `render(t)` sets every layer for time `t` (camera moves, 3D tilts, masks, highlights, kinetic type, diagram, counters) |
| `render.mjs` | Renders `render(t)` frame by frame and pipes JPEG frames into ffmpeg |
| `audio.py` | Synthesises pad, pulse, hats, risers, whooshes on cuts, UI ticks and impacts |

## Scene by scene

| Time | Scene | On screen |
| --- | --- | --- |
| 0:00–0:08 | Opening | “8,300 pages. / 4 languages. / One right answer.” → “Which one is it, and can you prove it?” → Evidence Hub logo with impact, tagline “Beyond RAG: answers you can verify.” |
| 0:08–0:17 | The platform | The Evidence Hub home rises in 3D and flattens; camera pans down to the two modules, Research audit and SFS product knowledge, both highlighted. Caption: “One engine that checks every answer against its source.” |
| 0:17–0:27 | SFS product knowledge | The BS-6,1 question is typed, Apertus answers in 6.8 s; zoom into “35 mm bis 300 mm … 2156413” and its source card. Caption: “The exact row. Cited to the page.” |
| 0:27–0:35 | Computed, not guessed | “Which TIA and sleeve for 250 mm on concrete?” → camera pushes into the TIA clamping table of the cited PDF page. Caption: “Read from SFS tables by code.” |
| 0:35–0:42 | False premise | “Material number for BS-6,1×320?” → “not documented”, then the real product-range table. Caption: “BS-6,1 in 320 mm does not exist.” |
| 0:42–0:47 | No guessing | “Passt die Tülle auf unsere Schraube?” → clarifying question in 0.0 s, no model call. Caption: “Too vague? It asks back.” |
| 0:47–0:57 | Research audit | Walnut Paste audit: “5/10 quotes found verbatim”, integrity chain with the Bitcoin fingerprint, a struck-through quote that is not in the text. Caption: “Every quote checked against the text.” |
| 0:57–1:03 | Why it matters | “Code verifies evidence. AI explains the answer.” The five engine steps draw in: Extract, Structure, Retrieve, Compute, Verify. |
| 1:03–1:09 | Results | Counters: 11 → 18 of 20 SFS questions, 84 % exact article numbers, 73 % on questions it was never tuned on. |
| 1:09–1:20 | Closing | Logo, “Every answer points to its source. / If it can’t, it says so.”, “Canton Zero · Built on Apertus · Hack Apertus Basel 2026”, fade out. |

## Voice-over script (optional, about 150 words)

Record over the finished video; each line starts at the time shown.

- **0:00** — Eight thousand pages. Four languages. One right answer. Can you prove it?
- **0:05** — This is Evidence Hub. Answers you can verify.
- **0:09** — One engine checks every answer against its source.
- **0:17** — Ask SFS anything about their fasteners. You get the exact row from the product sheet, with the page.
- **0:27** — When the question is a calculation, code reads the SFS table. Nothing is guessed.
- **0:36** — If a product does not exist, it says so.
- **0:42** — If the question is too vague, it asks back.
- **0:47** — The same engine audits research papers. Every quote is checked against the text, and the result gets a fingerprint on Bitcoin.
- **0:57** — The rule is simple: code verifies the evidence, AI explains the answer.
- **1:03** — On real SFS questions: from eleven to eighteen correct answers out of twenty.
- **1:10** — Evidence Hub. Every answer points to its source. If it can’t, it says so.

## Honesty notes

- All UI is real and captured from the running app; answers, latencies and the
  audit report are what the system produced. The audit shown is a real audit
  of a real paper (Walnut Paste).
- “11 → 18”, “84 %” and “73 %” come from `technical_report.md` §5
  (20 SFS practice questions; 40 rewordings never used for tuning).
- The Bitcoin fingerprint is submitted to OpenTimestamps; it shows as pending
  until the calendar’s Bitcoin transaction confirms.

---

# Showcase — 2 min platform film

`showcase.mp4`: 120 s, 1920×1080, 30 fps. Black with cyan, blue and violet
accents; subtitles are burned in, so it works without sound; it starts and ends
on black, so it loops cleanly. `showcase.srt` carries the same subtitles.

The scenes after the opening are timed on a 90 s scene clock; `KN`/`KO` in
`showcase.html` (and the same table in `audio.py`) stretch it to the film.

```sh
cd video
node capture.mjs ../storage/video/shots pipeline     # pipeline dashboard, live + measured
node capture.mjs ../storage/video/shots pipeline3 "<a question not asked yet>"
COMP=showcase.html node render.mjs stills 6 25 60 100
COMP=showcase.html node render.mjs video ../storage/video/showcase/video_silent.mp4 30
python3 audio.py ../storage/video/showcase_music.wav showcase
ffmpeg -i ../storage/video/showcase/video_silent.mp4 -i ../storage/video/showcase_music.wav \
  -c:v copy -c:a aac -b:a 192k -shortest showcase.mp4
```

| Time | Scene | On screen |
| --- | --- | --- |
| 0:00–0:04 | Opening | “Every decision rests on a document.” / “But can you trust it?” |
| 0:04–0:17 | The problem | Problem 01 · Research, *claims you can’t check*: funding not disclosed, citations that don’t back the claim, results changed later without a trace. Problem 02 · Industry, *answers you can’t find*: thousands of PDF pages in four languages, one wrong article number means the wrong part on site, generic chatbots invent numbers |
| 0:17–0:22 | Root cause | “One root cause: claims without verifiable evidence.” → logo, “Decentralized science, verified by algorithms.” |
| 0:22–0:33 | Platform | Home page: Verify / Fund / Preserve; the two modules (research audit, SFS product knowledge); “How an audit works” |
| 0:33–0:47 | Research audit | Paper Check on *Attention Is All You Need*: claims vs. cited works, declared funding vs. registry data, report timestamped in Bitcoin |
| 0:47–0:54 | Quote check | Uploaded paper: 5/10 quotes verbatim, integrity chain, invented quote struck through |
| 0:54–0:58 | Fund | Campaigns for audited papers, milestone by milestone |
| 0:58–1:09 | The edge | Six verification algorithms; 11/20 plain RAG vs 18/20 pipeline, same model |
| 1:09–1:18 | SFS | 8,300 PDF pages · 4 languages; BS-6,1 question → exact row and material number, cited |
| 1:18–1:28 | Live pipeline | The dashboard while Apertus works, then measured stages: computed fact from the SFS table, time by service |
| 1:28–1:37 | Self-check | Claim verifier flags an unsupported claim → specialist review; BS-6,1×320 → “not documented” |
| 1:37–1:48 | Business impact | 10 min (assumed) vs 6 s (measured) → ≈ 730 h and ≈ CHF 87,000 a year for one support desk, assumptions on screen |
| 1:48–1:54 | Stack | AI × Pipelines × Blockchain |
| 1:54–2:00 | Close | Logo, “Every claim points to its source. If it can’t, we say so.”, Canton Zero, fade to black |

## AI voice-over and subtitles

`showcase_vo.mp4` adds a voice made locally with Kokoro-82M (Apache 2.0) through
mlx-audio, voice `am_michael`; nothing leaves the machine. `voiceover.py` holds
the spoken lines. Each line is synthesised whole, then split into subtitle
phrases at the pauses found in the audio, so the subtitles are exactly the
spoken words, shown while they are spoken. It writes `showcase_subs.js` (read by
`showcase.html`) and `showcase.srt`; render the video after it.

```sh
storage/tools/mlx-venv/bin/pip install mlx-audio "misaki[en]"   # once; the model downloads on first run
storage/tools/mlx-venv/bin/python video/voiceover.py synth       # voice track + subtitles
(cd video && COMP=showcase.html node render.mjs video ../storage/video/showcase/video_silent.mp4 30)
storage/tools/mlx-venv/bin/python video/voiceover.py mix storage/video/showcase/video_silent.mp4 \
  storage/video/showcase_music.wav storage/video/showcase/showcase_vo.mp4
```

## Voice-over for a human speaker (about 260 words)

- **0:00** — Every decision rests on a document. But can you trust it?
- **0:04** — In research: who paid for the study? Do the citations really back the claims? And can a result be quietly changed later?
- **0:10** — In industry, the answer hides in thousands of PDF pages, in four languages. One wrong article number, and the wrong part goes on the roof. Generic AI chatbots just make the numbers up.
- **0:17** — Both problems have one root cause: claims without verifiable evidence.
- **0:20** — This is Evidence Hub: decentralized science, verified by algorithms.
- **0:22** — Verify the research. Fund the science. Preserve the evidence.
- **0:33** — Give it a paper. It checks every claim against the works it cites, and compares the declared funding with registry data, so paid research stands out.
- **0:42** — Every report gets a fingerprint on Bitcoin. Anyone can check it, for free.
- **0:47** — Every quote is matched against the text. Invented ones are struck out.
- **0:54** — Backers can then fund follow-up research, milestone by milestone.
- **0:58** — Our edge is not the model. It is how we verify: a library of algorithms, from hybrid search to table solvers to a second verification pass. Same model, same questions: eleven correct out of twenty with plain RAG, eighteen with our pipeline.
- **1:09** — We proved it on SFS: eight thousand three hundred pages of technical documentation. Ask a question, get the exact row, with the page.
- **1:18** — Every answer runs through twelve stages, and you can watch each one. Ranges come from the SFS tables, computed in code, not guessed.
- **1:28** — If a claim is not supported, the answer goes to a specialist. If a product does not exist, it says so.
- **1:37** — For one support desk, that is hundreds of hours a year.
- **1:48** — AI, pipelines and blockchain, on open models you can run yourself.
- **1:54** — Evidence Hub. Every claim points to its source. If it can’t, we say so.

## Honesty notes (showcase)

- All screens are the running app. Pipeline timings are what the trace reported
  for those requests; the Keera gateway was slow at capture time, so Apertus
  dominates them (the 6 s figure is the median from the evaluation runs).
- 11 → 18 of 20: training questions, same model (`technical_report.md` §5).
- The problem cards state problems, not statistics; no figures are claimed.
- The business-impact numbers are an illustration. 6 s is measured; 10 min per
  manual lookup, 20 questions a day, 220 days and CHF 120 per hour are
  assumptions, shown on screen.
- The disclosure mismatch is the app’s output for *Attention Is All You Need*;
  the app itself states that registries can be wrong and that a mismatch is not
  misconduct.
- Fund is a prototype: no real payments.
