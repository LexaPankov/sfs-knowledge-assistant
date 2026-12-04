#!/usr/bin/env python3
"""Run questions end to end through the assistant API and score them.

Two uses:
  * Practice sets (with golden answers): records status, sources, latency and
    scores status match, gold-document hit and, with --judge, an Apertus
    LLM-as-judge verdict on must-have / must-not-say facts.
  * Final question set (no answers): run with --no-score and hand the CSV
    (answer, sources, response time) to the SFS mentor.

Input files may be .jsonl (keys "ID"/"Question"), .xlsx (first sheet with an
"ID" and a "Question" header) or .txt (one question per line). Only the
Python standard library is used.
"""

import argparse
import csv
import json
import os
import re
import statistics
import time
import urllib.error
import urllib.request
import zipfile
import xml.etree.ElementTree as ET
from pathlib import Path

DEFAULT_SETS = [
    "practice_set/SFS_training_set_10.jsonl",
    "practice_set/SFS_extra_training_set_10.jsonl",
]
EXPECTED_STATUS = {
    "answer": {"answered"},
    "no answer": {"not_in_documents", "out_of_scope"},
    "clarifying question": {"needs_clarification"},
}


def load_env(path=".env"):
    if not Path(path).is_file():
        return
    for line in Path(path).read_text().splitlines():
        line = line.strip()
        if line and not line.startswith("#") and "=" in line:
            key, value = line.split("=", 1)
            os.environ.setdefault(key.strip(), value.strip())


def read_xlsx(path):
    ns = {"m": "http://schemas.openxmlformats.org/spreadsheetml/2006/main"}
    with zipfile.ZipFile(path) as archive:
        shared = []
        if "xl/sharedStrings.xml" in archive.namelist():
            root = ET.fromstring(archive.read("xl/sharedStrings.xml"))
            for item in root.findall("m:si", ns):
                shared.append("".join(t.text or "" for t in item.iter(f"{{{ns['m']}}}t")))
        sheet = sorted(n for n in archive.namelist() if n.startswith("xl/worksheets/sheet"))[0]
        root = ET.fromstring(archive.read(sheet))
    rows = []
    for row in root.iter(f"{{{ns['m']}}}row"):
        values = {}
        for cell in row.findall("m:c", ns):
            column = re.sub(r"\d", "", cell.get("r", ""))
            node = cell.find("m:v", ns)
            inline = cell.find("m:is", ns)
            if cell.get("t") == "s" and node is not None:
                value = shared[int(node.text)]
            elif inline is not None:
                value = "".join(t.text or "" for t in inline.iter(f"{{{ns['m']}}}t"))
            else:
                value = node.text if node is not None else ""
            values[column] = value
        rows.append(values)
    if not rows:
        return []
    header = rows[0]
    return [
        {header[col]: value for col, value in row.items() if col in header}
        for row in rows[1:]
        if any(v.strip() for v in row.values())
    ]


def load_questions(path):
    path = Path(path)
    if path.suffix == ".jsonl":
        items = [json.loads(line) for line in path.read_text().splitlines() if line.strip()]
    elif path.suffix == ".xlsx":
        items = read_xlsx(path)
    else:
        items = [
            {"ID": f"Q{index:03d}", "Question": line.strip()}
            for index, line in enumerate(path.read_text().splitlines(), 1)
            if line.strip()
        ]
    for index, item in enumerate(items, 1):
        lowered = {k.strip().lower(): v for k, v in item.items()}
        item.setdefault("ID", lowered.get("id") or f"{path.stem}-{index:03d}")
        item.setdefault("Question", lowered.get("question") or lowered.get("frage") or "")
    return [item for item in items if str(item["Question"]).strip()]


def post_json(url, body, headers=None, timeout=300):
    request = urllib.request.Request(
        url,
        json.dumps(body).encode(),
        {"Content-Type": "application/json", **(headers or {})},
        method="POST",
    )
    with urllib.request.urlopen(request, timeout=timeout) as response:
        return json.load(response)


def normalize(text):
    return re.sub(r"[^a-z0-9]+", " ", str(text).lower().replace(",", ".")).strip()


CODE = re.compile(r"\b[A-Z][A-Za-z0-9/]*-[A-Za-z0-9,.\-×x/]*\d[A-Za-z0-9,.\-×x/]*")
MATERIAL = re.compile(r"\b\d{7}\b")


def exact_tokens(text):
    """Product codes and 7-digit material numbers, normalised so that
    'BS-6,1 x 300', 'BS-6.1×300' and 'bs-6,1×300' compare equal."""
    text = str(text or "")
    tokens = set(MATERIAL.findall(text))
    for code in CODE.findall(text):
        code = code.rstrip(".,;:").lower().replace("x", "×").replace(".", ",")
        if len(code) >= 4 and not code.startswith("art,-nr"):
            tokens.add(code)
    return tokens


def exact_check(reference, answer):
    """Share of the reference's codes and material numbers found in the answer."""
    expected = exact_tokens(reference)
    if not expected:
        return None, [], []
    found = exact_tokens(answer)
    missing = sorted(expected - found)
    return round(1 - len(missing) / len(expected), 2), sorted(expected), missing


def gold_document_hit(source_of_truth, citations):
    """True if a cited file name shares the distinctive tokens of the gold document."""
    gold = str(source_of_truth or "").split("|")[0]
    gold = re.sub(r"\b(product sheet|p\.|s\.|page)\b", " ", gold, flags=re.I)
    tokens = {t for t in normalize(gold).split() if len(t) >= 3 or any(c.isdigit() for c in t)}
    if not tokens:
        return None
    for citation in citations:
        cited = set(normalize(citation.get("source", "")).split())
        if len(tokens & cited) >= max(1, (len(tokens) + 1) // 2):
            return True
    return False


JUDGE_PROMPT = """You grade answers of a technical product assistant against a reviewed reference.
Return only JSON: {"verdict": "correct" | "partially_correct" | "incorrect", "missing_facts": [..], "forbidden_statements": [..], "comment": "..."}.
- "correct": all must-have facts present (any language, equivalent wording ok) and no must-not-say statement.
- "partially_correct": some must-have facts missing, nothing forbidden.
- "incorrect": wrong facts, a must-not-say statement, or wrong behaviour (answering when it should abstain or ask, or abstaining when an answer was expected).
Expected behaviour may be: answer, no answer (abstain / not in documents), or a clarifying question."""


def judge(item, result):
    base = os.environ.get("LLM_BASE_URL", "").rstrip("/")
    key = os.environ.get("LLM_API_KEY", "")
    model = os.environ.get("LLM_NAME", "apertus-v1-5-70b")
    reference = {
        "expected_behaviour": item.get("Expected result") or "answer",
        "reference_answer": item.get("Expected answer") or item.get("Reviewed answer"),
        "must_have_facts": item.get("Must-have facts"),
        "must_not_say": item.get("Must not say"),
    }
    user = json.dumps(
        {
            "question": item["Question"],
            "reference": reference,
            "assistant_status": result.get("status"),
            "assistant_answer": result.get("answer"),
        },
        ensure_ascii=False,
    )
    body = {
        "model": model,
        "temperature": 0,
        "response_format": {"type": "json_object"},
        "messages": [
            {"role": "system", "content": JUDGE_PROMPT},
            {"role": "user", "content": user},
        ],
    }
    response = post_json(
        f"{base}/chat/completions", body, {"Authorization": f"Bearer {key}"}, timeout=180
    )
    content = response["choices"][0]["message"]["content"].strip()
    content = re.sub(r"^```(?:json)?|```$", "", content).strip()
    return json.loads(content)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("files", nargs="*", default=DEFAULT_SETS)
    parser.add_argument("--api", default="http://127.0.0.1:8080")
    parser.add_argument("--language", default="auto")
    parser.add_argument("--out", default="storage/eval/run")
    parser.add_argument("--judge", action="store_true", help="grade with Apertus as LLM judge")
    parser.add_argument("--no-score", action="store_true", help="final set: only collect answers")
    args = parser.parse_args()
    load_env()

    items = [item for path in args.files for item in load_questions(path)]
    out = Path(args.out)
    out.parent.mkdir(parents=True, exist_ok=True)
    rows = []
    for item in items:
        started = time.perf_counter()
        try:
            result = post_json(
                f"{args.api.rstrip('/')}/api/v1/ask",
                {"question": item["Question"], "language": args.language},
            )
        except urllib.error.HTTPError as error:
            result = {"status": "error", "answer": error.read().decode(errors="replace")}
        except Exception as error:  # noqa: BLE001 - keep the batch running
            result = {"status": "error", "answer": str(error)}
        wall_ms = round((time.perf_counter() - started) * 1000)
        citations = result.get("citations") or []
        row = {
            "id": item["ID"],
            "language": item.get("Language", ""),
            "question": item["Question"],
            "status": result.get("status"),
            "answer": result.get("answer", ""),
            "sources": "; ".join(
                f"{c.get('id')}: {c.get('source')} ({c.get('location')})" for c in citations
            ),
            "latency_ms": result.get("latency_ms", wall_ms),
            "wall_ms": wall_ms,
            "verifier_used": result.get("verifier_used"),
            "cached": result.get("cached"),
        }
        if not args.no_score:
            expected = str(item.get("Expected result") or "Answer").strip().lower()
            row["expected"] = expected
            row["status_ok"] = row["status"] in EXPECTED_STATUS.get(expected, {"answered"})
            if expected == "answer" and item.get("Source of truth"):
                row["gold_doc_cited"] = gold_document_hit(item["Source of truth"], citations)
            # Exact, model-free check of codes and material numbers.
            if expected == "answer":
                reference = " ".join(
                    str(item.get(k) or "") for k in ("Expected answer", "Reviewed answer", "Must-have facts")
                )
                recall, wanted, missing = exact_check(reference, row["answer"])
                if recall is not None:
                    row["exact_recall"] = recall
                    row["exact_missing"] = " ".join(missing)
            if args.judge and row["status"] != "error":
                try:
                    verdict = judge(item, result)
                    row["judge"] = verdict.get("verdict")
                    row["judge_comment"] = verdict.get("comment", "")
                    row["missing_facts"] = "; ".join(map(str, verdict.get("missing_facts") or []))
                except Exception as error:  # noqa: BLE001
                    row["judge"] = "judge_error"
                    row["judge_comment"] = str(error)
        rows.append(row)
        print(
            f"{row['id']:8} {str(row['status']):20} {row['latency_ms']:>6} ms"
            + (f"  status_ok={row.get('status_ok')}" if "status_ok" in row else "")
            + (f"  gold={row['gold_doc_cited']}" if "gold_doc_cited" in row else "")
            + (f"  judge={row['judge']}" if "judge" in row else "")
            + (f"  exact={row['exact_recall']}" if "exact_recall" in row else ""),
            flush=True,
        )

    with open(out.with_suffix(".jsonl"), "w") as handle:
        for row in rows:
            handle.write(json.dumps(row, ensure_ascii=False) + "\n")
    fields = list(dict.fromkeys(key for row in rows for key in row))
    with open(out.with_suffix(".csv"), "w", newline="") as handle:
        writer = csv.DictWriter(handle, fieldnames=fields)
        writer.writeheader()
        writer.writerows(rows)

    latencies = [row["latency_ms"] for row in rows if row["status"] != "error"]
    summary = {"questions": len(rows), "errors": sum(r["status"] == "error" for r in rows)}
    if latencies:
        ordered = sorted(latencies)
        summary["latency_p50_ms"] = round(statistics.median(ordered))
        summary["latency_p95_ms"] = ordered[min(len(ordered) - 1, round(0.95 * (len(ordered) - 1)))]
        summary["latency_max_ms"] = ordered[-1]
    if not args.no_score:
        summary["status_ok"] = sum(bool(r.get("status_ok")) for r in rows)
        exact = [r["exact_recall"] for r in rows if "exact_recall" in r]
        if exact:
            summary["exact_recall_mean"] = round(sum(exact) / len(exact), 2)
            summary["exact_full_match"] = f"{sum(e == 1 for e in exact)}/{len(exact)}"
        gold = [r["gold_doc_cited"] for r in rows if r.get("gold_doc_cited") is not None]
        if gold:
            summary["gold_doc_cited"] = f"{sum(gold)}/{len(gold)}"
        if args.judge:
            for verdict in ("correct", "partially_correct", "incorrect", "judge_error"):
                summary[f"judge_{verdict}"] = sum(r.get("judge") == verdict for r in rows)
    out.with_suffix(".summary.json").write_text(json.dumps(summary, indent=2))
    print(json.dumps(summary, indent=2))
    print(f"Wrote {out.with_suffix('.csv')} and {out.with_suffix('.jsonl')}")


if __name__ == "__main__":
    main()
