#!/usr/bin/env bash
# JAR-618, temporary: the catalogue's Qwen3.5-9B on the shipped llama.cpp
# build (CPU), with the application's arguments, then one request to warm it.
set -euo pipefail
dir="$RUNNER_TEMP/llm"
mkdir -p "$dir"
node --input-type=module -e '
  import { download } from "./.github/scripts/download.mjs";
  const dir = process.argv[1];
  await download("https://huggingface.co/unsloth/Qwen3.5-9B-GGUF/resolve/3885219b6810b007914f3a7950a8d1b469d598a5/Qwen3.5-9B-Q4_K_M.gguf", `${dir}/model.gguf`, "03b74727a860a56338e042c4420bb3f04b2fec5734175f4cb9fa853daf52b7e8");
  await download("https://github.com/ggml-org/llama.cpp/releases/download/b13551/llama-b13551-bin-ubuntu-x64.tar.gz", `${dir}/llama.tar.gz`, "1bf9bb566002644e5060d2fccf8ae929568df372a2f2f1f011404a108e4c53fc");
' "$dir"
tar -xzf "$dir/llama.tar.gz" -C "$dir"
server="$(find "$dir" -name llama-server -type f | head -1)"
nproc
free -h
LD_LIBRARY_PATH="$(dirname "$server")" nohup "$server" --host 127.0.0.1 --port 8089 --model "$dir/model.gguf" \
  --jinja --ctx-size 32768 --cache-type-k q8_0 --cache-type-v q8_0 --flash-attn on \
  --moe-cache-fit --parallel 1 --no-webui > "$RUNNER_TEMP/server.log" 2>&1 &
for _ in $(seq 120); do
  curl -fs http://127.0.0.1:8089/health > /dev/null && break
  sleep 5
done
curl -fs http://127.0.0.1:8089/health
# The first request reads the whole system prompt and the tools: it may pass
# the five minutes Node's fetch waits for the headers, so it is tried again.
head -1 scripts/s1-bench/holdout.jsonl > "$dir/warm.jsonl"
for try in 1 2 3; do
  HOLDOUT="$dir/warm.jsonl" node scripts/s1-bench/tools-bench.mjs http://127.0.0.1:8089 1 scripts/s1-bench/prompt.txt && break
  [ "$try" = 3 ] && exit 1
done
rm scripts/s1-bench/tools-bench-*.md
