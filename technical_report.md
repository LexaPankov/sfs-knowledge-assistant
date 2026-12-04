# Technical report — SFS Knowledge Assistant, `TeamName`

Trusted, cited answers from SFS flat-roof fastening documentation, built on
Apertus v1.5.

- **Challenge partner:** SFS
- **Challenge:** SFS Product Knowledge Assistant - Trusted answers from technical product documentation
- **Event:** On-site Basel
- **Team:** `TeamName` — `member`, `member`, `member`
- **Demo:** `link to video`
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

**Headline result** (20 practice questions, Apertus v1.5 70B):
see [§5 Evaluation](#5-evaluation).

## 2. Architecture

```
 Browser (web/)                     ── HTML/CSS/JS, no framework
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

**Retrieval (`src/qdrant.rs`).** The question is embedded with the Qwen3 query
instruction; the sparse vector uses the bare question so product codes such as
`BS-6,1`, `FI-R-20n` or `2156413` match exactly. Of 8 context slots, 6 come from
dense search and 2 are reserved for sparse (lexical) hits, de-duplicated.

**Generation (`src/apertus.rs`).** Sources are labelled `[S1]…[S8]` with
document, location and language. The system prompt restricts Apertus to the
excerpts, treats them as untrusted data (prompt-injection guard), forbids
invented prices, dimensions, calculations and standards claims, and requires a
JSON reply with one of `answered | needs_clarification | not_in_documents |
out_of_scope`. Temperature is 0.

**Trust layer (`src/api.rs`).**
- Every `answered` reply must cite at least one source and every inline
  `[S#]` marker must resolve to a retrieved source; otherwise the answer is
  withheld and the status becomes `needs_human_review`.
- For comparisons and safety-relevant questions (loads, wind uplift, torque,
  rpm, pre-drilling, concrete, installation) a second Apertus call verifies
  the draft against the same evidence. A failed check keeps the cited draft
  visible behind an explicit "not fully confirmed" warning.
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
  JSON output; a second inference pass as evidence verifier; and, for
  evaluation only, as LLM judge against the SFS reference answers.
- **Where it runs:** hosted endpoint, Keera gateway on CSCS
  (`https://gateway.keera.ch/api/v1`), OpenAI-compatible chat completions,
  `temperature = 0`, `response_format = json_object`.
- No fine-tuning or adapters. Prompts are in `src/apertus.rs` (answer and
  verifier) and `scripts/evaluate_answers.py` (judge).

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
and server latency. It scores (1) **behaviour** — the expected outcome
(answer / no answer / clarifying question) versus the returned status;
(2) **gold document cited** — whether a cited file matches the SFS
"source of truth"; and (3) **correctness** — Apertus as judge against the
reviewed answer, must-have facts and must-not-say facts
(`correct / partially_correct / incorrect`).

RESULTS_PLACEHOLDER

## 6. Limitations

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

## 6. Reproducibility

Hardware used: Apple M1, 8 GB RAM, macOS 14; Docker Desktop. Exact commit:
see the repository's `main` branch.

```sh
# 0. prerequisites: Rust ≥1.85, Docker, Python 3.11, Apple Silicon
cp .env.example .env            # set LLM_API_KEY; LLM_NAME/LLM_BASE_URL preset
docker compose up -d qdrant
./scripts/setup-local-tools.sh  # Docling.rs + tokenizer (pinned, checksummed)
./scripts/setup-mlx-embedder.sh # then start the printed embedder command
# 1. ingest the authorised corpus (≈2–3 h on M1)
cargo run --release --bin ingest -- /path/to/SFS_HackApertus_Basel_2026 storage/sfs_chunks_v2.jsonl
# 2. index (collection and corpus version come from .env)
cargo run --release --bin indexer -- storage/sfs_chunks_v2.jsonl
# 3. serve on http://localhost:8080
cargo run --release
# 4. evaluate
python3 scripts/evaluate_answers.py --judge --out storage/eval/training
python3 scripts/evaluate_answers.py practice_set/SFS_test_set_5.jsonl --judge --out storage/eval/test
# 5. final question set (no answers): CSV with answer, sources, latency
python3 scripts/evaluate_answers.py final_questions.xlsx --no-score --out storage/eval/final
```

Determinism: Apertus is called with `temperature = 0`; retrieval is
deterministic for a fixed index. Gateway-side model updates can still change
answers.

## License

Creative Commons Attribution 4.0 (CC-BY-4.0). All HackApertus projects are open-sourced.
