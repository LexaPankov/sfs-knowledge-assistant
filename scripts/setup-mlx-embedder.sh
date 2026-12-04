#!/bin/sh
set -eu

VENV="${MLX_VENV:-storage/tools/mlx-venv}"
MODEL_DIR="${SFS_EMBEDDING_MODEL:-storage/models/qwen3-embedding-0.6b-4bit-dwq}"

python3.11 -m venv "$VENV"
"$VENV/bin/python" -m pip install --disable-pip-version-check --no-deps -r requirements-mlx.txt
HF_HUB_DISABLE_XET=1 "$VENV/bin/hf" download \
  mlx-community/Qwen3-Embedding-0.6B-4bit-DWQ \
  --local-dir "$MODEL_DIR"

printf 'MLX embedder ready. Start it with:\n'
printf 'SFS_EMBEDDING_MODEL=%s %s/bin/python scripts/mlx_embed_server.py\n' "$MODEL_DIR" "$VENV"
