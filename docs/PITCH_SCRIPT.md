# Evidence Hub — pitch speech (Canton Zero)

Simple English, about 4½ minutes for 9 slides. Short sentences: read them
slowly and pause at each full stop. *Italics* are stage directions.

---

## 1 · Evidence Hub (20 s)

Hi, we are Canton Zero. This is Evidence Hub.
Our idea is simple: an AI answer is only useful if you can check it.
Many AI tools find some text and write an answer that sounds good.
We added a checking layer on top.
We tested it on the SFS challenge, with Apertus.

## 2 · The problem (30 s)

Look at this real question from SFS:
up to which length is the BS-6,1 sold, and what is the number of the 300 mm one?
The answer is one row in one table, on page 2 of a product sheet:
35 to 300 mm, number 2156413.
A normal AI search took rows of another product with a similar name.
It said 60 to 100 mm. It sounded sure. It was wrong.
On a roof, a wrong screw length is a real risk.
And the normal system cannot see its own mistake.

## 3 · The engine (40 s)

Our rule is: the code checks the facts, the AI only writes the answer.
It works in five steps.
One: we read every document and keep tables as tables, with page and row.
Two: we turn product tables into clean data.
For us, concrete and aerated concrete are different things.
Three: we search by meaning and by exact product code.
Four: the code does the math. For example: which sleeve fits a roof of a given thickness.
Five: we check every answer. Each fact must point to a real source.
If we have no proof, we say so, or we ask a question.

## 4 · The pipeline (30 s)

Here is how the data moves.
First, once for all documents: we read 819 files, about 8,300 pages.
We cut them into 23 thousand pieces and keep 6,700 tables.
We store everything in a search database.
From the 57 product sheets we build a small product database.
Then, for every question: simple rules answer things like prices right away.
Search and code collect the facts. Apertus writes the answer. The code checks it.
You get the answer with links to the pages, in about six seconds.

## 5 · Results (30 s)

Does it work?
We used the same 20 SFS questions and the same AI model.
A normal system got 11 right. Evidence Hub gets 18 right.
Product numbers, checked by a script, went from 50 to 84 percent.
We also asked 40 questions in new words that we never used for tuning:
73 percent fully right.
It is a small test. It shows the method works. It is not a promise for production.

## 6 · Real-world demo (40 s)

Here are four things normal search cannot do.
Ask for a 250 mm roof on concrete: the code checks the SFS table
and lists every sleeve and screw that fits, with numbers.
Ask about a TPO roof sheet on concrete: we follow the documents
from the plate, to the sleeve, to the right screws.
Ask for BS-6,1 in 320 mm: this size does not exist, and we say so.
Ask for all screws for concrete: we do not mix in products for other kinds of concrete.
*If there is time:* Let me show one of these live.

## 7 · Beyond industry (25 s)

The same engine also works for science.
You upload a paper. We check each claim.
The code looks for every quote in the text.
We compare who paid for the study with what the paper says.
For example, for the famous paper "Attention Is All You Need",
the public registry lists nine funders, but the paper itself names none.
We show this gap as a question for a human, not as an accusation.

## 8 · Verifiable by design (20 s)

Every paper audit gets a digital fingerprint.
We save it in the Bitcoin blockchain, for free.
Later, anyone can prove that the document and the report were not changed.
And your documents stay with you: Apertus runs in Switzerland, or on your own servers.

## 9 · What's next (25 s)

What is next?
First, a two-week test with the SFS support team, on real customer questions.
Second, a general table engine, so new products only need data, not new code.
Third, a second area: checking papers with a journal or a funder.
Evidence Hub: every answer shows its source. If it cannot, it says so.
Thank you.

---

## Live demo (optional, 1 min)

*Open http://localhost:8090. Ask:* "Welche TIA und Tüllenlänge brauche ich für 250 mm Aufbau auf Beton?"
*Say:* The code read the SFS table and found every combination that fits.
*Click a source number:* Here is the page and the table. You can check it yourself.
*Ask:* "Bitte die Materialnummer für die BS-6,1×320."
*Say:* This size does not exist. The system does not invent a number.

---

## Technical details (for questions)

**Stack.** Rust (Axum) API and indexer, React UI, Qdrant vector database,
Python scripts for knowledge building and evaluation. Apertus v1.5 70B through
the Keera gateway on CSCS (OpenAI-compatible API, temperature 0, JSON mode).

**Ingestion.** Docling.rs with layout model and TableFormer (OCR off for
digital PDFs), Calamine for Excel. 674 files parsed with 0 failures →
23,153 chunks, 6,773 with structured tables (`TableBlock`: cells with row,
column, spans, header flags, page and bounding box). Boilerplate such as
warranty text repeated in 224 documents is capped at two copies → 17,630
indexed points.

**Retrieval.** Qwen3-Embedding-0.6B (4-bit, MLX, local, 1024-d) with the Qwen3
query instruction, plus a hashed lexical sparse vector with Qdrant IDF.
Product codes are normalised (`BS-6,1` = `BS-6.1`); a DE↔EN glossary adds
equivalents (*Drehzahl → rpm, Tülle → sleeve*). If a product code is named,
its whole product sheet (tables complete and in order) becomes the first
source. Current catalogues and product sheets rank above archived bulletins,
warranties and declarations. "Which / all" questions about one product's
document read that whole document with a coverage note; large tables come with
an all-rows overview of their values.

**Structured knowledge** (`scripts/build_knowledge.py`, `src/knowledge.rs`),
built from the 57 product sheets (one shared template): 152 clamping-length
rows (TIA-T25-6,3, ASTL50/75), 475 variants with material numbers, 153
described compatible products with a controlled vocabulary of substrates
(structural / aerated / lightweight concrete, steel, timber), surfaces
(rigid / non-rigid) and membranes (TPO/FPO, PVC, EPDM). Deterministic solvers:
clamping-range selection, exact substrate filters, membrane → plate → sleeve →
fastener chains, variant existence checks. Every fact keeps document and page.

**Rules before the model** (`src/router.rs`): prices, project wind-uplift
design, "does SFS supply insulation boards?" and compatibility questions that
name no product are answered instantly in the user's language (labelled
"SFS rules · no model call").

**Verification.** Citation gate: answers whose `[S#]` markers do not resolve
to retrieved sources are withheld. A second Apertus pass checks comparisons
and safety topics. In comparisons, code flags table values attributed to the
wrong product. Every answer logs query, retrieval and answer hashes with the
prompt version, so run-to-run differences can be traced.

**Evaluation** (`scripts/evaluate_answers.py`). Three sets kept apart:
20 SFS practice questions (development), 40 paraphrases grouped by source
question (validation) and 5 held-out SFS questions. Apertus as judge against
SFS reference answers, plus a model-free exact check of product codes and
7-digit material numbers.

| | Correct | Exact codes | Median |
| --- | --- | --- | --- |
| Plain RAG, 20 questions | 11 | 50 % | 6 s |
| Evidence Hub, 20 questions | 17–18 | 75–84 % | ~6 s |
| Evidence Hub, 40 rewordings | 29 (73 %) | 57 % | ~7 s |
| Held-out 5, before last fixes (independent) | 3 | — | 3 s |

**Paper audit.** Upload (PDF / TXT / Markdown, `src/audit.rs`) or DOI / arXiv
(`src/research.rs`, OpenAlex + Crossref + arXiv, all free). Apertus rates
claims; quotes are searched in the document by code; claims are matched to
cited works' abstracts with the local embedder; funders in text vs. declaration
vs. registries; retracted references and self-citations counted. Records are
hashed and timestamped with OpenTimestamps (verifiable with the official `ots`
client or opentimestamps.org).

---

## Questions from the jury — simple answers

**"20 questions is not a lot."**
You are right. That is why we also tested 40 new questions we never used for tuning.
There we get 73 percent. It shows the method. A real test with SFS is the next step.

**"Did you just tune it to your test questions?"**
No. We built general tools: reading tables, a word list for materials, range checks.
On new questions the score is lower, 73 percent. That is the honest number.

**"What if a product has no table?"**
Then the system uses normal search, but it still shows the source for every fact.

**"Why Bitcoin?"**
Only to prove that a report was not changed. It is free and public. No tokens, no personal data, only a fingerprint.

**"Does our data leave the company?"**
No. The documents and the database stay on your server.
Only the question and a few text pieces go to Apertus, in Switzerland or on your own servers.

**"How fast is it?"**
About six seconds. Simple questions like prices are instant.

**"What does it still get wrong?"**
Questions about products without tables, very long "list everything" questions,
and some new ways of asking. But it shows when it is not sure, and every answer has a page link.
