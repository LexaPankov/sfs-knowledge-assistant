# Demo video script (≤ 2:00)

Screen recording of <http://localhost:8080> (QuickTime → File → New Screen
Recording, or `Cmd + Shift + 5`). Run every question once before recording so
answers come from the cache and the video stays short; the latency shown
then reads "cached", so say the real time in the voice-over.

| Time | Screen | Voice-over |
| --- | --- | --- |
| 0:00–0:15 | Start page | "SFS support staff answer technical questions from about 800 catalogues, product sheets, approvals and manuals in four languages. The SFS Knowledge Assistant answers only from those documents, with a citation for every fact, using Apertus 70B." |
| 0:15–0:40 | Ask (DE): *Bis zu welcher Länge gibt es die BS-6,1 und welche Materialnummer hat die 300 mm?* Click a `[S1]` chip. | "A German question about a product range. The answer comes from the product-sheet table: length and material number, with the document and page. Clicking the marker jumps to the source." |
| 0:40–1:00 | Ask (DE): *Muss ich bei einer 12,5 mm Knauf Aquapanel Deckplatte mit dem isotak Tüllensystem vorbohren?* | "Tables are extracted cell by cell, so the pre-drilling rule for this exact board and system is read from the right row. Safety-relevant answers get a second Apertus check." |
| 1:00–1:15 | Ask (DE): *Was kostet die BS-6,1×100 pro 100 Stück?* | "Prices aren't in the documents, so it says so instead of guessing." |
| 1:15–1:30 | Ask (DE): *Passt die Tülle auf unsere Schraube?* | "Ambiguous question: it asks which sleeve and screw are meant." |
| 1:30–1:45 | Compare tab: *Compare isofast, isotak and isoweld.* | "Comparison mode, verified against the sources." |
| 1:45–2:00 | Architecture slide or `GET /health` | "Documents, embeddings and the index stay on premise; only the question and the selected passages go to Apertus on Swiss CSCS infrastructure, or to a locally hosted Apertus for air-gapped use." |

Check before recording: Qdrant, the embedder and the API are running, and
`/health` shows the full collection and the current corpus version.
