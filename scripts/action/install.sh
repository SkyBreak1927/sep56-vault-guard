#!/usr/bin/env bash
# Puts the released checker and the Stellar CLI it calls into <dir>.
#
#   scripts/action/install.sh <dir>
#
# The checksums are written here and not read from the release, so a file that
# was replaced there later is refused.
set -euo pipefail

CHECKER_VERSION=0.6.0
CHECKER_SHA256=c8caffac09b74300f884234c61b4ff90b91c7771f5e8dbb8d7736d6c80ebfc14
STELLAR_VERSION=28.0.0
STELLAR_SHA256=207544486734fccb4df1afc4a7745478f9f1e21688b2f9506f0ef36f60ce3fdc

dir=$1
mkdir -p "$dir"

fetch() { # <url> <sha256> <the one file to take out>
  local archive
  archive=$(mktemp)
  curl -fsSL --proto '=https' --proto-redir '=https' --retry 3 --max-time 120 -o "$archive" "$1"
  if ! echo "$2  $archive" | sha256sum --check --status; then
    echo "::error::The checksum of ${1##*/} is not the expected one. Nothing was run."
    exit 1
  fi
  tar -xzf "$archive" -C "$dir" "$3"
  rm -f "$archive"
  echo "${1##*/}: checksum matches"
}

fetch "https://github.com/SkyBreak1927/sep56-vault-guard/releases/download/v$CHECKER_VERSION/sep56-vault-guard-linux-x86_64.tar.gz" \
  "$CHECKER_SHA256" sep56-vault-guard
fetch "https://github.com/stellar/stellar-cli/releases/download/v$STELLAR_VERSION/stellar-cli-$STELLAR_VERSION-x86_64-unknown-linux-gnu.tar.gz" \
  "$STELLAR_SHA256" stellar
