#!/usr/bin/env python3
"""Build public, per-game Arctic-Embed vectors; never reads a Steam CSV.

This is an explicit maintainer command, not a web-build/runtime dependency. The
model is downloaded at an immutable revision and executed locally with ONNX.
Only public catalogue text and compact int8-derived vectors are written.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import math
from pathlib import Path
import sys

MODEL = "Snowflake/snowflake-arctic-embed-xs"
REVISION = "d8c86521100d3556476a063fc2342036d45c106f"
DIMENSIONS = 384
SCHEMA = "roguelite-public-semantic-v1"
ROOT = Path(__file__).resolve().parents[1]


def public_text(game: dict) -> str:
    """Stable document-side input; no query prefix (see the model card)."""
    tags = ", ".join(game.get("tags", []))
    return f"Title: {game['name']}\nGame description: {game['why']}\nTags: {tags}"


def quantized(vector: list[float]) -> tuple[list[int], float, float]:
    norm = math.sqrt(math.fsum(value * value for value in vector))
    if not math.isfinite(norm) or norm <= 0:
        raise ValueError("model returned a non-finite or zero embedding")
    vector = [value / norm for value in vector]
    maximum = max(abs(value) for value in vector)
    scale = maximum / 127.0
    values = [max(-127, min(127, round(value / scale))) for value in vector]
    quantized_norm = scale * math.sqrt(math.fsum(value * value for value in values))
    return values, scale, quantized_norm


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--catalogue", type=Path, default=ROOT / "data/catalogue.json")
    parser.add_argument("--output", type=Path, default=ROOT / "data/semantic-embeddings.json")
    parser.add_argument("--audit", type=Path, default=ROOT / "evaluation/semantic-neighbours.json")
    parser.add_argument("--check", action="store_true", help="verify checked-in output without rewriting")
    parser.add_argument("--allow-synthetic", action="store_true", help="permit only synthetic-* evaluation IDs")
    parser.add_argument("--centering", choices=["mean", "none"], default="mean")
    args = parser.parse_args()
    games = json.loads(args.catalogue.read_text())
    allowed = (lambda game: game["id"].startswith("synthetic-")) if args.allow_synthetic else (lambda game: game.get("group") in {"core", "hybrid", "classic"})
    if not games or any(not allowed(game) for game in games):
        raise SystemExit("semantic inputs must be entirely public roguelite or explicitly synthetic records")
    ids = [game["id"] for game in games]
    if len(ids) != len(set(ids)):
        raise SystemExit("catalogue contains duplicate IDs")

    try:
        import numpy as np
        import onnxruntime as ort
        from huggingface_hub import hf_hub_download
        from tokenizers import Tokenizer
    except ImportError as error:
        raise SystemExit(
            "Install the pinned maintainer-only semantic requirements first: "
            "python3 -m pip install -r tools/semantic-requirements.txt"
        ) from error

    tokenizer_path = hf_hub_download(MODEL, "tokenizer.json", revision=REVISION)
    model_path = hf_hub_download(MODEL, "onnx/model.onnx", revision=REVISION)
    tokenizer = Tokenizer.from_file(tokenizer_path)
    tokenizer.enable_truncation(max_length=512)
    options = ort.SessionOptions()
    options.intra_op_num_threads = 1
    options.inter_op_num_threads = 1
    options.execution_mode = ort.ExecutionMode.ORT_SEQUENTIAL
    session = ort.InferenceSession(model_path, sess_options=options, providers=["CPUExecutionProvider"])
    input_names = {item.name for item in session.get_inputs()}

    records = []
    raw_vectors = []
    for game in games:
        text = public_text(game)
        encoded = tokenizer.encode(text)
        tokens = np.asarray([encoded.ids], dtype=np.int64)
        attention = np.asarray([encoded.attention_mask], dtype=np.int64)
        types = np.asarray([encoded.type_ids], dtype=np.int64)
        feeds = {"input_ids": tokens, "attention_mask": attention}
        if "token_type_ids" in input_names:
            feeds["token_type_ids"] = types
        output = session.run(None, feeds)[0]
        # Arctic-Embed model card: CLS token, then L2 normalization. Both items
        # are documents, so neither receives the model's query-only prefix.
        vector = [float(value) for value in output[0, 0]]
        norm = math.sqrt(math.fsum(value * value for value in vector))
        raw_vectors.append([value / norm for value in vector])

    # Short game descriptions share template vocabulary, making raw cosine
    # broad and over-optimistic. Mean removal is a deterministic, fitted-only-
    # on-public-items de-biasing step, not a learned user representation.
    mean = [math.fsum(vector[d] for vector in raw_vectors) / len(raw_vectors) for d in range(DIMENSIONS)] if args.centering == "mean" else [0.0] * DIMENSIONS
    quantization_errors = []
    for game, raw in zip(games, raw_vectors):
        text = public_text(game)
        vector = [value - centre for value, centre in zip(raw, mean)]
        vector_norm = math.sqrt(math.fsum(value * value for value in vector))
        vector = [value / vector_norm for value in vector]
        values, scale, norm = quantized(vector)
        restored = [value * scale / norm for value in values]
        quantization_errors.append(math.fsum(abs(a - b) for a, b in zip(vector, restored)) / DIMENSIONS)
        if len(values) != DIMENSIONS:
            raise ValueError(f"unexpected embedding width for {game['id']}: {len(values)}")
        records.append({
            "id": game["id"],
            "text_sha256": hashlib.sha256(text.encode()).hexdigest(),
            "scale": scale,
            "norm": norm,
            "values": values,
        })

    payload = {
        "schema": SCHEMA,
        "model": MODEL,
        "revision": REVISION,
        "license": "Apache-2.0",
        "paper": "https://arxiv.org/abs/2405.05374",
        "dimensions": DIMENSIONS,
        "centering": args.centering,
        "quantization_mean_absolute_dimension_error": math.fsum(quantization_errors) / len(quantization_errors),
        "quantization_max_mean_absolute_dimension_error": max(quantization_errors),
        "preprocessing": f"Title/description/tags; document mode; tokenizer truncation 512; CLS; float32 L2; {args.centering} de-biasing; L2; per-vector absmax int8; symmetric round-to-nearest; no zero-point",
        "items": records,
    }
    text = json.dumps(payload, indent=2, ensure_ascii=False, allow_nan=False) + "\n"
    if args.check:
        if not args.output.exists() or args.output.read_text() != text:
            raise SystemExit(f"semantic output differs: {args.output}")
    else:
        args.output.write_text(text)

    by_id = {record["id"]: record for record in records}
    audit = {"schema": "roguelite-semantic-neighbour-audit-1", "model_revision": REVISION, "centering": args.centering, "games": []}
    for game in games:
        source = by_id[game["id"]]
        neighbours = []
        for other in games:
            if other["id"] == game["id"]:
                continue
            target = by_id[other["id"]]
            dot = math.fsum(a * b for a, b in zip(source["values"], target["values"]))
            similarity = dot * source["scale"] * target["scale"] / (source["norm"] * target["norm"])
            neighbours.append({"id": other["id"], "name": other["name"], "cosine": round(similarity, 6)})
        neighbours.sort(key=lambda item: (-item["cosine"], item["id"]))
        audit["games"].append({"id": game["id"], "name": game["name"], "nearest": neighbours[:5]})
    audit_text = json.dumps(audit, indent=2, ensure_ascii=False) + "\n"
    if args.check:
        if not args.audit.exists() or args.audit.read_text() != audit_text:
            raise SystemExit(f"semantic audit differs: {args.audit}")
    else:
        args.audit.parent.mkdir(parents=True, exist_ok=True)
        args.audit.write_text(audit_text)
    if not args.check:
        print(f"Wrote {len(records)} public vectors ({DIMENSIONS} int8 dimensions each) and audit", file=sys.stderr)


if __name__ == "__main__":
    main()
