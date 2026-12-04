#!/bin/sh
set -eu

DOC_VERSION=2.94.2
DOC_ARCHIVE_SHA256=546511faebc5fc7a4b7922162c04b0897c8195502971150e594a902df4994f8e
TOKENIZER_SHA256=def76fb086971c7867b829c23a26261e38d9d74e02139253b38aeb9df8b4b50a
TOOLS_DIR="${TOOLS_DIR:-storage/tools}"
PROJECT_DIR="$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)"
TMP_DIR="$(mktemp -d "${TMPDIR:-/tmp}/sfs-rag-tools.XXXXXX")"
trap 'rm -rf "$TMP_DIR"' EXIT HUP INT TERM

curl --fail --location --silent --show-error \
  --output "$TMP_DIR/docling-rs.tar.gz" \
  "https://github.com/docling-project/docling.rs/releases/download/v${DOC_VERSION}/docling-rs-v${DOC_VERSION}-aarch64-apple-darwin.tar.gz"
printf '%s  %s\n' "$DOC_ARCHIVE_SHA256" "$TMP_DIR/docling-rs.tar.gz" | shasum -a 256 -c -
tar -xzf "$TMP_DIR/docling-rs.tar.gz" -C "$TMP_DIR"

curl --fail --location --silent --show-error \
  --output "$TMP_DIR/qwen3-tokenizer.json" \
  https://huggingface.co/Qwen/Qwen3-Embedding-0.6B/resolve/main/tokenizer.json
printf '%s  %s\n' "$TOKENIZER_SHA256" "$TMP_DIR/qwen3-tokenizer.json" | shasum -a 256 -c -

curl --fail --location --silent --show-error \
  --output "$TMP_DIR/download_docling_models.sh" \
  "https://raw.githubusercontent.com/docling-project/docling.rs/v${DOC_VERSION}/scripts/install/download_dependencies.sh"
sh -n "$TMP_DIR/download_docling_models.sh"

mkdir -p "$TOOLS_DIR"
install -m 755 "$TMP_DIR/docling-rs" "$TOOLS_DIR/docling-rs"
install -m 644 "$TMP_DIR/qwen3-tokenizer.json" "$TOOLS_DIR/qwen3-tokenizer.json"
(
  cd "$PROJECT_DIR"
  sh "$TMP_DIR/download_docling_models.sh" --no-asr --no-chunk
)
printf 'Installed Docling and Qwen3 tokenizer in %s\n' "$TOOLS_DIR"
