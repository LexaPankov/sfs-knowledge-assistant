#!/usr/bin/env python3
"""Build a validation set of paraphrased training questions.

Each paraphrase keeps the ID of its source question as `group` and copies its
reference fields, so paraphrases of one question always stay in the same
split (no leakage between training and held-out data). Only the training
files are paraphrased; the held-out test set is never touched.

Usage: python3 scripts/make_paraphrases.py [out.jsonl] [per_question]
"""

import json
import os
import re
import sys
import urllib.request
from pathlib import Path

SOURCES = [
    "practice_set/SFS_training_set_10.jsonl",
    "practice_set/SFS_extra_training_set_10.jsonl",
]
SYSTEM = """You rewrite questions for a test set. Keep the language, every product code, number and unit exactly, and the meaning; change wording and word order as a real customer might. Return only JSON: {"paraphrases": ["...", "..."]}."""


def load_env(path=".env"):
    if Path(path).is_file():
        for line in Path(path).read_text().splitlines():
            if "=" in line and not line.lstrip().startswith("#"):
                key, value = line.split("=", 1)
                os.environ.setdefault(key.strip(), value.strip())


def paraphrase(question, count):
    body = {
        "model": os.environ.get("LLM_NAME", "apertus-v1-5-70b"),
        "temperature": 0.7,
        "response_format": {"type": "json_object"},
        "messages": [
            {"role": "system", "content": SYSTEM},
            {"role": "user", "content": f"Write {count} paraphrases of: {question}"},
        ],
    }
    request = urllib.request.Request(
        os.environ["LLM_BASE_URL"].rstrip("/") + "/chat/completions",
        json.dumps(body).encode(),
        {"Content-Type": "application/json", "Authorization": f"Bearer {os.environ['LLM_API_KEY']}"},
    )
    with urllib.request.urlopen(request, timeout=120) as response:
        content = json.load(response)["choices"][0]["message"]["content"]
    content = re.sub(r"^```(?:json)?|```$", "", content.strip()).strip()
    return [p.strip() for p in json.loads(content).get("paraphrases", []) if p.strip()][:count]


def keeps_codes(original, rewritten):
    """Every number and product code of the original must survive."""
    tokens = re.findall(r"[A-Za-z]*[\-]?\d[\w,.×\-]*", original)
    return all(token in rewritten for token in tokens)


def main():
    out = Path(sys.argv[1] if len(sys.argv) > 1 else "tests/eval/validation_paraphrases.jsonl")
    count = int(sys.argv[2]) if len(sys.argv) > 2 else 2
    load_env()
    out.parent.mkdir(parents=True, exist_ok=True)
    written = skipped = 0
    with open(out, "w", encoding="utf-8") as handle:
        for path in SOURCES:
            for line in open(path, encoding="utf-8"):
                item = json.loads(line)
                for index, text in enumerate(paraphrase(item["Question"], count), 1):
                    if not keeps_codes(item["Question"], text):
                        skipped += 1
                        continue
                    record = dict(item)
                    record["group"] = item["ID"]
                    record["ID"] = f"{item['ID']}-P{index}"
                    record["Question"] = text
                    handle.write(json.dumps(record, ensure_ascii=False) + "\n")
                    written += 1
    print(f"{written} paraphrases written to {out} ({skipped} dropped for changed codes or numbers)")


if __name__ == "__main__":
    main()
