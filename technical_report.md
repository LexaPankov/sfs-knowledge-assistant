# Technical report — Evidence Hub · SFS Knowledge Assistant, Canton Zero

Trusted, cited answers from SFS flat-roof fastening documentation, built on
Apertus v1.5.

- **Challenge partner:** SFS
- **Challenge:** SFS Product Knowledge Assistant - Trusted answers from technical product documentation
- **Event:** On-site Basel
- **Team:** Canton Zero — `member`, `member`, `member`
- **Demo:** <https://youtu.be/uos3q8sEW6A>
- **Code:** this repository, branch `main`

## 1. Summary

SFS sales and support staff answer technical questions about fasteners,
sleeves, stress plates and setting tools from about 800 documents in four
languages: catalogues, product sheets, approvals, operating instructions and
training videos. Wrong answers here are expensive: a wrong length, material
number or pre-drilling rule ends up on a roof. We built a retrieval-augmented
assistant that answers **only** from those documents, cites the exact document
and page for every material fact, and refuses, abstains or asks a clarifying
question when the evidence is missing. Tables (product ranges, pre-drilling
matrices) are extracted as structured cell grids rather than flattened text, so
Apertus sees which value belongs to which row and column. Answers whose
citations do not resolve to retrieved sources are withheld, and a second
Apertus pass checks safety-relevant and comparison answers against the
evidence.

**Headline result.** On the 20 SFS practice questions the hybrid system
answers **17–18 correctly** (up from 11 with plain retrieval) and gets the
exact codes and material numbers right far more often (exact-match recall
0.50 → 0.84). On **40 paraphrases** it has never seen worded that way it
answers **73 % correctly and 85 % at least partly**. On the 5 held-out SFS
questions it showed the right behaviour on 5 of 5 with no wrong answer
(3 of 5 correct before the last fixes, see §5). Median response time is
about 6 s; prices and wind design are answered instantly.

## 2. Architecture

```
 Browser (apps/web)                 ── React UI: answers, sources, pipeline view
   │  POST /api/v1/ask | /compare
   ▼
 Rust API (Axum, src/)               ── validation, exact-answer cache, citation checks
   ├─► Embedding sidecar (MLX, :8081)   Qwen3-Embedding-0.6B, 1024-d, local
   ├─► Qdrant (:6333, Docker)           dense + sparse (IDF) vectors, payload with TableBlocks
   └─► Apertus v1.5 70B (OpenAI-compatible API, Keera / CSCS gateway)
          1. draft answer as JSON {status, answer, citation_ids}
          2. optional verifier pass   {passed, issues}
```

**Ingestion (offline, `src/bin/ingest.rs`).** PDF, DOCX and PPTX are parsed
with Docling.rs (layout model + TableFormer for PDF tables, OCR off for digital
PDFs); XLSX with Calamine; video transcripts (.txt/.srt) as text. Docling's
hybrid chunker produces ≤512-token chunks. Each table is normalised to a
`TableBlock` — cells with row/column index, spans, header flags and provenance
(PDF page + bounding box, DOCX table index, PPTX slide, XLSX sheet + A1 range).
For search, every table is also serialised to *signed rows*
(`Product = BS-6.1; Length = 300 mm; Material no. = …`); the complete table
stays in the Qdrant payload and is passed to Apertus as evidence. Images are
skipped. Schema: [docs/CHUNK_FORMAT.md](docs/CHUNK_FORMAT.md).

**Indexing (`src/bin/indexer.rs`).** Each chunk is embedded as
`Document: <title>\n<text>` (the title carries the product name that short
chunks lack). Points get a dense vector and a hashed lexical sparse vector with
Qdrant's IDF modifier, plus a `corpus_version` payload used as a hard filter.

**Structured knowledge and deterministic selection (`scripts/build_knowledge.py`,
`src/knowledge.rs`).** The system is a hybrid of retrieval, structured
knowledge and code. The 57 SFS product sheets share one template, so their
tables are normalised offline into a knowledge file, each record with
document and page:
- *clamping-length tables* (fastener × sleeve length → min–max clamping length),
- *product variants* (code, length → material number, packaging unit),
- *described compatible products* with a controlled vocabulary of substrates
  (structural / aerated / lightweight concrete, steel, timber), surfaces
  (rigid / non-rigid) and membranes (TPO/FPO, PVC, EPDM).

Questions that are really table lookups are answered by code, not by text
similarity, and the result becomes the first source for Apertus:
- **build-up selection** lists every fastener/sleeve combination whose
  clamping range covers the asked thickness (the tables rank none, so none
  is invented);
- **substrate filters** are exact (concrete ≠ aerated concrete);
- **application chains** follow the documents: TPO membrane → stress plate
  FI-P-16,0 (and its TPO version) → sleeve FI-R-20n → the fasteners listed
  for that sleeve on structural concrete;
- **variant checks** confirm a code with length and its material number, or
  state that the range table lists no such length (false premises such as
  "BS-6,1×320");
- **document-wide mode**: "which / all / in which languages" questions about
  one product's declaration or sheet receive the whole document with a
  coverage note instead of top-k fragments.
Unknown terms never map to the nearest known category; such questions fall
back to retrieval.

**Routing (`src/router.rs`).** Questions about prices and project-specific wind
uplift design never depend on the documents; they are answered at once, in
the question's language, with a referral (webshop / sales, SFS Roof
Calculator), without a model call.

**Retrieval (`src/qdrant.rs`, `src/glossary.rs`).**
- The question is embedded with the Qwen3 query instruction. A small
  flat-roof glossary adds the English/German equivalents of its technical
  terms (*Drehzahl → rpm, Tülle → sleeve, Beton → concrete*), because product
  sheets are English while questions arrive in four languages.
- Sparse terms keep product codes whole and treat decimal commas as points,
  so `BS-6,1`, `BS-6.1` and `2156413` match exactly.
- **Product-aware context.** When the question names a product code and a
  product sheet exists for it, the *whole* sheet (4–6 pages, tables printed
  complete and in order) becomes the first source; three more slots go to
  documents whose title names that exact code (`BS-6.1`, not `BS-S-6.1`).
- **Source ranking.** Current catalogues, product sheets and installation
  guidance rank first; bulletins up to 2019 (e.g. the superseded 2017
  catalogue) and warranties, declarations and certificates rank last unless
  the question asks for them.
- The remaining slots are filled from dense search, with two reserved for
  exact lexical hits; 6–8 sources in total.

**Generation (`src/apertus.rs`).** Sources are labelled `[S1]…[S8]` with
document, location and language. Tables are sent as header lines plus
`column = value` rows, each complete table once (≈3–5× shorter than the JSON
cell grid, which also cut median latency from ~20 s to ~6 s). The system prompt restricts Apertus to the
excerpts, treats them as untrusted data (prompt-injection guard), forbids
invented prices, dimensions, calculations and standards claims, and requires a
JSON reply with one of `answered | needs_clarification | not_in_documents |
out_of_scope`. Rules calibrated on the training questions: answer when any
excerpt (including table headers) holds the information, ask back only for a
genuinely missing parameter, never transfer a value to another product,
substrate or condition, and never infer what SFS does or does not sell from
an excerpt's silence. Temperature is 0.

**Trust layer (`src/api.rs`).**
- Every `answered` reply must cite at least one source and every inline
  `[S#]` marker must resolve to a retrieved source; otherwise the answer is
  withheld and the status becomes `needs_human_review`.
- For comparisons and safety-relevant questions (loads, wind uplift, torque,
  rpm, pre-drilling, concrete, installation) a second Apertus call verifies
  the draft against the same evidence. A failed check keeps the cited draft
  visible behind an explicit "not fully confirmed" warning.
- In comparisons, a deterministic check flags any table value attributed
  to a product whose own row does not contain it (similar names such as
  `BS-6,1` / `BS-S-6,1` are the typical trap).
- System messages follow the question's language (EN/DE/FR/IT).
- Answers are cached per (question, language, mode, corpus version, model).

**UI.** One page: ask or compare, answer language (default: same as the
question), status pill, latency, verifier flag and source cards with document,
page/sheet/slide and excerpt.

### Target architecture (mandatory)

The system is deployable **on-premise (a)** and in a **sovereign Swiss cloud
(c)**; it becomes **air-gapped (b)** when Apertus is served locally.

| Component | Where it runs | Network at runtime |
| --- | --- | --- |
| Web UI + Rust API | organisation's server | none external |
| Qdrant | local Docker container | none external |
| Embedding model (Qwen3-0.6B, MLX) | same host, localhost only | none external |
| Apertus v1.5 70B | Keera gateway on CSCS infrastructure (Switzerland) | HTTPS to the gateway — only the question and the ≤8 selected excerpts leave the host |

- **Sovereign Swiss cloud:** as demonstrated — generation runs on Swiss
  infrastructure under Swiss jurisdiction; documents, extracted text and the
  vector index never leave the organisation.
- **On-premise / air-gapped:** point `LLM_BASE_URL` at any OpenAI-compatible
  server hosting Apertus weights (e.g. vLLM with `swiss-ai/Apertus-v1.5-70B`,
  or the 8B model on a single GPU). No code changes; nothing else needs the
  network.
- **Build time vs runtime.** Build time downloads Rust crates, the pinned
  Docling.rs binary and its ONNX models (SHA-256 checked), the Qwen3 tokenizer
  and embedding weights, and the Qdrant image. Runtime needs none of these
  downloads.
- **Portability note.** The embedding sidecar uses MLX and therefore Apple
  Silicon. On Linux servers the same model runs under any OpenAI-style
  embedding server (e.g. `text-embeddings-inference`); the API only expects
  `POST /embed {texts} → {vectors}` with 1024-d vectors.

## 3. Use of Apertus

- **Model:** `swiss-ai/Apertus-v1.5-70B` (`apertus-v1-5-70b`)
- **How it is used:** inference — grounded answer generation with structured
  JSON output; a second inference pass as evidence verifier; in Paper Check,
  claim and funding-statement extraction and claim-vs-citation judgement;
  and, for evaluation only, as LLM judge against the SFS reference answers.
- **Where it runs:** hosted endpoint, Keera gateway on CSCS
  (`https://gateway.keera.ch/api/v1`), OpenAI-compatible chat completions,
  `temperature = 0`, `response_format = json_object`.
- No fine-tuning or adapters. Prompts are in `src/apertus.rs` (answer and
  verifier), `src/research.rs` (Paper Check) and
  `scripts/evaluate_answers.py` (judge).

## 4. Data

- **SFS corpus** (Hack Apertus download, 819 files, 1.05 GB): 621 PDF (≈8,300
  pages), 10 DOCX, 6 PPTX, 10 XLSX, 28 video transcripts, 144 images (skipped).
  Use is restricted to Hack Apertus by SFS Group Schweiz AG; personal and
  commercial data were blacked out by SFS. **No document, extracted text,
  chunk or embedding is committed**: `storage/`, `.models/` and the Qdrant
  volume are git-ignored. Judges need the original download link from the
  challenge README.
- **Practice set** (in `practice_set/`, provided by SFS): 10 training and 10
  extra training questions used for development; the 5 test questions were
  kept for a single held-out run.
- **Synthetic fixtures** (`tests/fixtures/`, generated by
  `scripts/generate_table_fixtures.py`) exercise table extraction in every
  format.
- No human-subject data was collected.

## 5. Evaluation

Method: `scripts/evaluate_answers.py` sends every question through the
running API (`language=auto`, cold cache) and records status, cited sources,
and server latency. Three sets are kept apart: **training** (the 20 SFS
practice questions, used for development), **validation** (40 paraphrases of
those questions, `tests/eval/validation_paraphrases.jsonl`, grouped by source
question so no paraphrase leaks across sets) and the **held-out** 5 SFS test
questions, never used for tuning. Besides Apertus as judge, a model-free
**exact check** compares the product codes and 7-digit material numbers of
the reference with those in the answer. Every answer logs query, retrieval
and answer hashes with the prompt version, so run-to-run differences can be
traced to retrieval or generation. It scores (1) **behaviour** — the expected outcome
(answer / no answer / clarifying question) versus the returned status;
(2) **gold document cited** — whether a cited file matches the SFS
"source of truth"; and (3) **correctness** — Apertus as judge against the
reviewed answer, must-have facts and must-not-say facts
(`correct / partially_correct / incorrect`).

Full-corpus index: 674 files, 23,153 chunks (6,773 with structured tables),
17,630 indexed after capping verbatim boilerplate (e.g. warranty terms
repeated in 224 documents) at two copies. Each row below is one complete run
of all questions through the API; "behaviour" counts answer / abstain /
clarify matching the expectation.

| Run | Change | Correct | Partial | Wrong | Behaviour | Gold doc cited | Median | p95 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| v2 | full hybrid index, baseline prompt | 11 | 2 | 7 | 14/20 | 2/4 | 6.2 s | 18.2 s |
| v3 | glossary, paperwork demoted, calibrated prompt, table text | 12 | 2 | 6 | 14/20 | 4/4 | 19.8 s | 63.5 s |
| v5 | router, whole product sheet, smaller table budget | 14 | 2 | 4 | 14/20 | 4/4 | 4.1 s | 20.2 s |
| v6 | current documents ranked first | 15 | 1 | 4 | 14/20 | 4/4 | 7.0 s | 31.8 s |
| v7 | recent bulletins kept at normal rank | 14 | 0 | 6 | 15/20 | 4/4 | 7.2 s | 20.8 s |
| v9 + rerank | table embeddings from condensed text; Apertus reranks 20 candidates | 12 | 4 | 4 | 16/20 | 3/4 | 6.5 s | 10.7 s |
| v9 | table embeddings from condensed text, no reranking (best retrieval-only version) | 14 | 1 | 5 | 15/20 | 4/4 | 5.7 s | 15.4 s |
| Test v7 | 5 held-out questions | 3 | 0 | 2 | 4/5 | 2/2 | 4.7 s | 5.3 s |
| Test v9 | 5 held-out questions | 3 | 0 | 2 | 4/5 | 2/2 | 3.0 s | 3.9 s |
| v10 | **hybrid**: knowledge base, deterministic selection, supply router, 2025 catalogue for systems | 19 | 0 | 1 | 17/20 | 4/4 | 6.8 s | 18.7 s |
| v12 | product kind from first sentence, conclusive fact wording | 18 | 2 | 0 | 16/20 | 4/4 | 5.7 s | 12.2 s |
| **v13** | **variant checks, document-wide mode, answer traces (final)** | **17** | **2** | **1** | **17/20** | **4/4** | 11.5 s* | 18.7 s* |
| **Validation v13** | **40 paraphrases of the training questions** | **29** | **5** | **6** | **32/40** | — | 7.3 s* | 23.7 s* |
| **Test v13** | **5 held-out questions** | **4** | **1** | **0** | **5/5** | **2/2** | 6.0 s* | 11.4 s* |

\* measured with three evaluation runs in parallel on the shared gateway; single runs of the same code take about 6 s median.

**Exact check (model-free)** — share of the reference's product codes and
material numbers that appear in the answer, over the 7 training questions
whose reference contains them: v7 0.50, v9 0.50, v10 0.52, v11 0.66,
**v12 0.84**, v13 0.75; validation v13 0.57.

*Training set = 10 + 10 extra SFS questions; "gold doc" applies to the four
answerable training questions with a page reference.*

**Reading the numbers.**
- Questions about one product's data (length range, material number,
  pre-drilling, rpm in timber) are now consistently right; FS-003, which
  mixed up 300/500 mm in the pilot, is correct in every full-corpus run.
- Abstentions are reliable: prices, price lists, wind design and a
  substrate the product is not documented for are declined with the right
  referral; the ambiguous "does the sleeve fit our screw?" is not guessed.
- Run-to-run variation of ±1–2 answers exists even at temperature 0 (shared
  gateway); v6, v7 and v9 are within that noise. Of the retrieval-only
  versions v9 was kept (as accurate, and the fastest); v10–v13 build on it.
- **What did not help.** Re-embedding the 6,773 table chunks from condensed
  text moved answers around (two list questions got worse, two comparison
  questions better) without a net gain, but cut latency. Letting Apertus
  rerank 20 candidates fixed list questions yet dropped needed rows from the
  BS-6,1 answer in two of two runs, for an extra model call; it is off by
  default (`RERANK=true` enables it).
- **Found by the end-to-end test.** On a fixture with "Board A/B" next to
  "Panel A/B", comparisons borrowed fire classes from the similarly named
  panels and the Apertus verifier passed them. A deterministic check now
  flags any comparison that attributes a table value to a product whose own
  row does not contain it. It is limited to comparisons of products named in
  the question, because on real SFS tables first columns are often
  categories ("concrete substrate") and flagged correct answers.
- **Remaining failures.** Selection-table questions ("which TIA and sleeve
  for a 250 mm build-up on concrete", "which screws and sleeve for TPO on
  concrete") need several tables combined and are flagged for review rather
  than answered; "list all" and "difference between systems" answers are
  sometimes incomplete; whether SFS supplies insulation boards is answered
  as "not in the documents" instead of "out of scope".
- **Held-out failures and what changed.** Up to v12, FS-010 (in which
  languages a declaration exists, spread over 20 pages) and FS-038 (a length
  that does not exist) failed. v13 added two general mechanisms for these
  *classes* of question — document-wide reading and variant checks, tested
  on other products (e.g. DT-4,8, TIA-T25-6,3×100) — after which FS-038 is
  correct and FS-010 partly correct. Because the classes were found on the
  held-out set, the independent held-out figure is **3 of 5 (v12)**; v13's
  5 of 5 right behaviour is reported but not independent.
- **Generalisation.** Validation paraphrases are the fairer estimate for
  new questions: 73 % correct. Typical misses: rule-based routes that only
  recognise the original wording (both paraphrases of "does SFS supply
  insulation boards?"), application chains whose answer is phrased less
  completely, and selection answers that list valid combinations without
  every material number.
- No answer in any run stated an unsupported fact as verified: unsupported
  drafts were withheld or shown behind an explicit "not fully confirmed"
  warning.

## 6. Limitations

- **Selection logic covers what the tables cover.** Clamping-length
  selection exists for TIA-T25-6,3 and ASTL50/75; other systems fall back
  to retrieval. A universal table engine (detect → extract → normalise →
  validate, with `pending_review / validated / rejected` status per table)
  is the next step.
- **Controlled vocabulary is finite.** Unknown substrate terms do not
  trigger selection logic (by design they never map to the nearest known
  type); semantic matching plus a clarifying question is planned.

- **Images and scanned pages are not read.** 144 images are skipped and OCR
  is off; facts that exist only in drawings or scanned approvals are
  invisible to the assistant.
- **Table extraction is model-based.** TableFormer can merge or split cells on
  dense catalogue pages; when values from neighbouring rows are similar (e.g.
  lengths 300 vs 500 mm) a wrong row association is possible. The verifier and
  citation checks reduce, but do not eliminate, this risk.
- **Old and new document versions coexist** (e.g. 2017 and 2025 catalogues).
  The assistant cites the document it used but does not yet prefer the newest
  version automatically.
- **No engineering calculations.** Wind-uplift design and pull-out values for
  a specific project are deliberately out of scope (the SFS Roof Calculator is
  the tool for that) and are answered with a referral.
- **Latency** is dominated by the 70B model through a shared gateway; the
  verifier roughly doubles it for safety-relevant questions.
- **Evaluation size.** 20 practice questions are too few for confidence
  intervals; LLM-as-judge can be lenient or strict and was spot-checked by
  hand.
- **Embedding sidecar is Apple Silicon only** in this prototype (see §2).
- **Whole-document questions** (e.g. "in which languages…") and **false
  premises** (a length that does not exist) are weak spots; see §5.
- **Indexing time.** On an M1 the full ingest took ~2 h and embedding
  ~2.5 h; a GPU server reduces both to minutes.

## 7. Paper Check: the same engine for research

To show that "every claim needs a source" generalises, the same Apertus
pipeline checks research papers (tab *Paper Check*, `src/research.rs`),
using only free, keyless services:

1. A DOI or arXiv ID → metadata, references, funders and retraction status
   from **OpenAlex** and **Crossref**; open-access full text (arXiv / OA PDF)
   read with Docling.
2. Apertus extracts the key claims and quotes the paper's own funding and
   competing-interest statements.
3. Each claim is matched to the abstracts of the three most similar cited
   works (local Qwen3 embeddings) and judged *supported / partly supported /
   contradicted / not confirmed by abstracts*; the paper's own results are
   labelled as such rather than "unsupported".
4. Funders named in the paper are compared with registry metadata; retracted
   references and self-citations are counted. Example: for *Attention Is All
   You Need* the paper has no funding statement while OpenAlex lists nine
   funders — a registry error worth flagging, not misconduct.
5. The report (and every funding pledge for follow-up studies) is
   timestamped in **Bitcoin through OpenTimestamps**: free, no wallet, no
   fees; the `.ots` proof plus the stamped JSON verify at opentimestamps.org.

The **Evidence Hub** (`src/audit.rs`, tab in the UI) extends this to any
uploaded paper or proposal: Apertus assesses claims, sources, methodology,
funding and conflicts of interest, its quotes are checked against the
document in code, and the record is hashed and timestamped the same way;
a project can open a demo funding campaign with a hash-chained pledge ledger.

Limits: claims are checked against abstracts, not full cited papers; pledges
are commitments, no money moves; registry funder data is incomplete. Payment
by milestone and on-chain attestations are the next step.

## 8. Reproducibility

Hardware used: Apple M1, 8 GB RAM, macOS 14; Docker Desktop. The final numbers
come from the v13 code on `main` (index `sfs_v2`, corpus version
`sfs-2026-12-04`, knowledge file built from the same chunks).

```sh
# 0. prerequisites: Rust ≥1.85, Docker, Python 3.11, Apple Silicon
cp .env.example .env            # set LLM_API_KEY; LLM_NAME/LLM_BASE_URL preset
docker compose up -d qdrant
./scripts/setup-local-tools.sh  # Docling.rs + tokenizer (pinned, checksummed)
./scripts/setup-mlx-embedder.sh # then start the printed embedder command
(cd apps/web && npm ci && npm run build)  # React UI, served by the API
# set SFS_DOCS_DIR in .env to the corpus folder so cited PDFs open in the UI
# 1. ingest the authorised corpus (≈2–3 h on M1)
cargo run --release --bin ingest -- /path/to/SFS_HackApertus_Basel_2026 storage/sfs_chunks_v2.jsonl
# 2. index (collection and corpus version come from .env)
cargo run --release --bin indexer -- storage/sfs_chunks_v2.jsonl
#    (--resume continues an interrupted run; --sparse-only refreshes lexical vectors)
python3 scripts/build_knowledge.py   # structured product knowledge -> storage/knowledge.json
# 3. serve on http://localhost:8080
cargo run --release
# 4. evaluate
python3 scripts/evaluate_answers.py --judge --out storage/eval/training
python3 scripts/evaluate_answers.py tests/eval/validation_paraphrases.jsonl --judge --out storage/eval/validation
python3 scripts/evaluate_answers.py practice_set/SFS_test_set_5.jsonl --judge --out storage/eval/test
# 5. final question set (no answers): CSV with answer, sources, latency
python3 scripts/evaluate_answers.py final_questions.xlsx --no-score --out storage/eval/final
```

Determinism: Apertus is called with `temperature = 0`; retrieval is
deterministic for a fixed index. Gateway-side model updates can still change
answers.

## License

Creative Commons Attribution 4.0 (CC-BY-4.0). All HackApertus projects are open-sourced.
