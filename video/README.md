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
