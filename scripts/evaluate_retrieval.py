#!/usr/bin/env python3
"""Compare sparse and hybrid retrieval against the SFS training-set gold files."""

import argparse
import json
import math
import os
import urllib.request

GOLD_FILES = {
    "FS-003": "BS-6.1_Product Sheet_EN_V3.01.pdf",
    "FS-004": "System and Product Overview_FR fastening systems_EN_V4.01.pdf",
    "FS-006": "Hardboard pre-drilling recommendations_Knauf_Aquapanel_en.pdf",
    "FS-009": "BS-6.1_Product Sheet_EN_V3.01.pdf",
}


def post(url, body, timeout=300):
    data = json.dumps(body).encode()
    request = urllib.request.Request(
        url, data, {"Content-Type": "application/json"}, method="POST"
    )
    with urllib.request.urlopen(request, timeout=timeout) as response:
        return json.load(response)


def sparse_vector(text):
    tokens, token = [], ""
    for char in text.lower():
        if char.isalnum() or char in "-_/. ,".replace(" ", ""):
            token += char
        else:
            token = token.strip("-_/. ,")
            if len(token) >= 2:
                tokens.append(token)
            token = ""
    token = token.strip("-_/. ,")
    if len(token) >= 2:
        tokens.append(token)
    counts = {}
    for term in tokens:
        hashed = 2166136261
        for byte in term.encode("utf-8"):
            hashed = ((hashed ^ byte) * 16777619) & 0xFFFFFFFF
        hashed = max(hashed, 1)
        counts[hashed] = counts.get(hashed, 0) + 1
    indices = sorted(counts)
    return {
        "indices": indices,
        "values": [math.log1p(counts[index]) for index in indices],
    }


def query(collection, vector, using, limit, qdrant_url):
    return post(
        f"{qdrant_url.rstrip('/')}/collections/{collection}/points/query",
        {
            "query": vector,
            "using": using,
            "filter": {
                "must": [
                    {
                        "key": "corpus_version",
                        "match": {"value": os.getenv("SFS_CORPUS_VERSION", "local-dev")},
                    }
                ]
            },
            "limit": limit,
            "with_payload": True,
            "with_vectors": False,
        },
    )["result"]["points"]


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--collection", default=os.getenv("QDRANT_COLLECTION", "sfs_hybrid"))
    parser.add_argument("--mode", choices=("sparse", "hybrid"), default="hybrid")
    parser.add_argument("--training", default="practice_set/SFS_training_set_10.jsonl")
    args = parser.parse_args()
    qdrant_url = os.getenv("QDRANT_URL", "http://127.0.0.1:6333")
    embed_url = os.getenv("SFS_EMBEDDING_URL", "http://127.0.0.1:8081")
    expected = []
    hits = {"@6": 0, "@8": 0, "@32": 0}

    for line in open(args.training, encoding="utf-8"):
        item = json.loads(line)
        if item["ID"] not in GOLD_FILES:
            continue
        sparse = sparse_vector(item["Question"])
        sparse_points = query(args.collection, sparse, "sparse", 32, qdrant_url)
        if args.mode == "hybrid":
            dense = post(f"{embed_url.rstrip('/')}/embed", {"texts": [item["Question"]]})[
                "vectors"
            ][0]
            dense_points = query(args.collection, dense, "dense", 32, qdrant_url)
        else:
            dense_points = []

        selected, seen = [], set()
        dense_slots = 6 if args.mode == "hybrid" else 0
        sparse_slots = 8 if args.mode == "sparse" else 2
        for points, slots in ((dense_points, dense_slots), (sparse_points, sparse_slots)):
            added = 0
            for point in points:
                chunk_id = point.get("payload", {}).get("chunk_id", str(point.get("id")))
                if chunk_id in seen:
                    continue
                selected.append(point)
                seen.add(chunk_id)
                added += 1
                if added >= slots:
                    break
        for points in (dense_points, sparse_points):
            for point in points:
                chunk_id = point.get("payload", {}).get("chunk_id", str(point.get("id")))
                if chunk_id not in seen:
                    selected.append(point)
                    seen.add(chunk_id)
                if len(selected) >= 8:
                    break
            if len(selected) >= 8:
                break
        gold = GOLD_FILES[item["ID"]].lower()
        best = next(
            (
                rank
                for rank, point in enumerate(selected, start=1)
                if gold
                in (
                    point.get("payload", {}).get("source", "")
                    + " "
                    + point.get("payload", {}).get("title", "")
                ).lower()
            ),
            None,
        )
        for cutoff in (6, 8, 32):
            if best is not None and best <= cutoff:
                hits[f"@{cutoff}"] += 1
        expected.append({"id": item["ID"], "gold": GOLD_FILES[item["ID"]], "rank": best})

    count = len(expected)
    print(json.dumps({"mode": args.mode, "collection": args.collection,
                      "positive_questions": count,
                      "hit_rate": {k: f"{v}/{count}" for k, v in hits.items()},
                      "results": expected}, indent=2))


if __name__ == "__main__":
    main()
