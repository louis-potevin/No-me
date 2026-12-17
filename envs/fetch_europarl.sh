#!/usr/bin/env bash
# Télécharge le corpus E1 (europarl_raw de nltk_data) dans envs/data/europarl_raw.
set -euo pipefail
cd "$(dirname "$0")/data"
url=https://raw.githubusercontent.com/nltk/nltk_data/gh-pages/packages/corpora/europarl_raw.zip
sha=ad553e177baac263840c10980e6f3e76d5d15f7f7a078bd98520b36edb69b27c
tmp=$(mktemp -d)
curl -sSfL -o "$tmp/europarl_raw.zip" "$url"
echo "$sha  $tmp/europarl_raw.zip" | sha256sum -c -
rm -rf europarl_raw
unzip -q "$tmp/europarl_raw.zip" -d .
rm -r "$tmp"
echo "corpus prêt : $(pwd)/europarl_raw"
