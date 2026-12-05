#!/usr/bin/env bash
# Generates the CI corpus of jarvis-bench (corpus/ci) with Piper voices.
#
# Needs the Piper command-line program (release 2023.11.14-2), sox, soxi and awk,
# and two voices of rhasspy/piper-voices v1.0.0 (see corpus/ci/README.md):
#
#   PIPER=/path/to/piper/piper \
#   FR_VOICE=/path/to/fr_FR-siwis-medium.onnx \
#   EN_VOICE=/path/to/en_US-kristin-medium.onnx \
#   crates/jarvis-bench/corpus/generate.sh
#
# Each sentence is synthesized, its silences trimmed, then converted to
# 16 kHz mono 16-bit and padded with 0.5 s of silence before and 1.0 s after,
# so `start` and `end` in reference.jsonl bound the speech exactly.
set -euo pipefail

: "${PIPER:?path of the piper program}"
: "${FR_VOICE:?path of fr_FR-siwis-medium.onnx}"
: "${EN_VOICE:?path of en_US-kristin-medium.onnx}"

out="$(cd "$(dirname "$0")" && pwd)/ci"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
mkdir -p "$out"
: >"$out/reference.jsonl"

lead=0.5
tail=1.0
gap=1.5

# Sum of the arguments, to the millisecond.
add() {
  awk 'BEGIN { s = 0; for (i = 1; i < ARGC; i++) s += ARGV[i]; printf "%.3f", s }' "$@"
}

# Synthesizes $2 with voice $1 into $3: trimmed speech, 16 kHz mono 16-bit.
speech() {
  echo "$2" | "$PIPER" --model "$1" --output_file "$work/raw.wav" --quiet >/dev/null
  sox "$work/raw.wav" -r 16000 -c 1 -b 16 "$3" \
    silence 1 0.01 0.5% reverse silence 1 0.01 0.5% reverse
}

# Text as a JSON string body: backslashes and quotes escaped.
json_text() {
  printf '%s' "$1" | sed -e 's/\\/\\\\/g' -e 's/"/\\"/g'
}

# One utterance per line of reference.jsonl: file, start, end, lang, text.
line() {
  printf '{"audio":"%s","start":%s,"end":%s,"lang":"%s","text":"%s"}\n' \
    "$1" "$2" "$3" "$4" "$(json_text "$5")" >>"$out/reference.jsonl"
}

# A recording of one sentence.
single() {
  local file="$1" lang="$2" voice="$3" text="$4"
  speech "$voice" "$text" "$work/speech.wav"
  sox "$work/speech.wav" "$out/$file" pad "$lead" "$tail"
  local length
  length="$(soxi -D "$work/speech.wav")"
  line "$file" "$lead" "$(add "$lead" "$length")" "$lang" "$text"
}

# A recording of two sentences separated by a silence of $gap seconds.
pair() {
  local file="$1" lang="$2" voice="$3" first="$4" second="$5"
  speech "$voice" "$first" "$work/one.wav"
  speech "$voice" "$second" "$work/two.wav"
  sox "$work/one.wav" "$work/one-padded.wav" pad 0 "$gap"
  sox "$work/one-padded.wav" "$work/two.wav" "$work/both.wav"
  sox "$work/both.wav" "$out/$file" pad "$lead" "$tail"
  local one two
  one="$(soxi -D "$work/one.wav")"
  two="$(soxi -D "$work/two.wav")"
  local end1 start2 end2
  end1="$(add "$lead" "$one")"
  start2="$(add "$lead" "$one" "$gap")"
  end2="$(add "$lead" "$one" "$gap" "$two")"
  line "$file" "$lead" "$end1" "$lang" "$first"
  line "$file" "$start2" "$end2" "$lang" "$second"
}

single fr-timer.wav fr "$FR_VOICE" "Jarvis, mets un minuteur de 3 minutes."
single fr-reminder.wav fr "$FR_VOICE" "Rappelle-moi d'appeler Claire demain à 9 heures."
single fr-lights.wav fr "$FR_VOICE" "Éteins la lumière du salon, s'il te plaît."
pair fr-two-requests.wav fr "$FR_VOICE" "Jarvis." "Quelle heure est-il à Montréal ?"
single en-weather.wav en "$EN_VOICE" "Jarvis, what is the weather like tomorrow?"

if command -v sha256sum >/dev/null; then
  (cd "$out" && sha256sum ./*.wav reference.jsonl)
else
  (cd "$out" && shasum -a 256 ./*.wav reference.jsonl)
fi
