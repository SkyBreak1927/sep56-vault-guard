#!/usr/bin/env bash
# Simulated vs real results of deposit, mint, withdraw and redeem on the 6
# reference vaults (docs/sow2/handoff.md section 9), on Testnet.
#
#   scripts/sim-vs-real-testnet.sh --binary <sep56-vault-guard> \
#       [--only reference,blind] [--no-topup] [--out <dir>]
#
# Each vault gets one normal run with --compare-simulation: right before each
# real transaction the CLI simulates the same call with --send=no. The vaults
# run one after the other, because every run uses the same test accounts.
# scripts/sim-vs-real-report.mjs turns the files into Markdown tables.
#
# Safety: as in regress-testnet.sh. Testnet only, identity names only, and the
# checks change the state of the vaults, so run it only against these fixtures.
set -u -o pipefail

# shellcheck source=testnet-common.sh
. "$(dirname "$0")/testnet-common.sh" || exit 2

# title|name|vault
VAULTS=(
  "Reference Vault|reference|CAMDXP2QABDOUMU6F6WPQ5HVKVXCD4MOWPLBZF4KHIBXAD7NT3AGYTNF"
  "Demo Vault|demo|CAPH3KBZTQQCCP6QD5DRXFFFRAMTQVAGBTW5TLHEHLNJMXY7GKGIJBNQ"
  "Vault A|vault-a|CAWUBSRHD4DUDWAJENO7XHI3QVEXKIU3ZZ4HRM3RFZ4PNBSCCYXH4VTA"
  "Vault B|vault-b|CAZBXMYP5TQWEHCFMUD6ZEON7DUWAC2BCKNCKKVBIRX7GZN7M6I2P6HV"
  "Hardened Vault|hardened|CCVC5VLAH2RNCPWLR76P3IP6PCLOGG4AIOXXIQ5RNNG3DCKJ3ULBJUVG"
  "Blind Vault|blind|CCW5GTIFMGRPURESMVVFDFRQHX5ZBW3BTDKVPFNV2KFWY6Q7MVZLHGV7"
)

BINARY=""; ONLY=""; TOPUP=1
OUT="$(cd "$(dirname "$0")/.." && pwd)/target/sim-vs-real"
while [ $# -gt 0 ]; do
  case "$1" in
    --binary) BINARY="${2:-}"; shift 2 ;;
    --only) ONLY="${2:-}"; shift 2 ;;
    --no-topup) TOPUP=0; shift ;;
    --out) OUT="${2:-}"; shift 2 ;;
    *) die "unknown argument: $1" ;;
  esac
done
[ -x "$BINARY" ] || die "give --binary as the path of an executable binary"
testnet_guard
mkdir -p "$OUT" || die "cannot create $OUT"
ls "$OUT"/*.compare.jsonl >/dev/null 2>&1 && die "$OUT already holds results; the CLI appends, so give an empty --out"

problems=0
reports=()
for row in "${VAULTS[@]}"; do
  IFS='|' read -r title name vault <<<"$row"
  if [ -n "$ONLY" ] && [[ ",$ONLY," != *",$name,"* ]]; then continue; fi
  echo "=== $title ($vault)"
  [ "$name" = "blind" ] && [ "$TOPUP" -eq 1 ] && topup_blind 1
  "$BINARY" --vault "$vault" --output json --compare-simulation --compare-file "$OUT/$name.compare.jsonl" \
    --command-log "$OUT/$name.commands.jsonl" >"$OUT/$name.json" 2>"$OUT/$name.err"
  code=$?
  lines=$(wc -l <"$OUT/$name.compare.jsonl" 2>/dev/null || echo 0)
  echo "    exit $code, $lines comparison line(s)"
  [ "$lines" -eq 4 ] || problems=$((problems + 1))
  reports+=("$title=$OUT/$name.compare.jsonl")
done

node "$(dirname "$0")/sim-vs-real-report.mjs" "${reports[@]}" >"$OUT/report.md" || die "the report could not be written"
echo "Report: $OUT/report.md"
[ "$problems" -eq 0 ] || { echo "RESULT: $problems vault(s) without the expected 4 lines"; exit 1; }
echo "RESULT: 4 comparison lines for every vault"
