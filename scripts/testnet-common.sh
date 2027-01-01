# Shared by regress-testnet.sh and sim-vs-real-testnet.sh; sourced, not run.
# The Testnet guard, the identity check and the top-up of the Blind test token.
# See the safety notes in regress-testnet.sh.

NETWORK=testnet
TESTNET_PASSPHRASE='Test SDF Network ; September 2015'
BLIND_TOKEN=CCNIPWVKCN225GVSFC77LBI6Y4TZLQRR3LUTS7JLGBXED3Y2PMDI6SSG
MINT_ADMIN=alice
MAX_MINT=500000000   # smallest-unit cap for one mint call

# account|balance needed at the start of one Blind run|spent by one run
# (spent is a safe upper bound; it decides how much extra a second run needs)
BLIND_NEEDS=(
  "alice|10000000|0"
  "bob|5000000|5000000"
  "dave|100000|10000"
  "erin|10000000|10000000"
  "grace|100000001|60000000"
)

die() { echo "ABORT: $*" >&2; exit 2; }

# --- Blind token helpers -----------------------------------------------------
balance() { # <identity name> -> integer, or empty when it cannot be read
  local out
  out=$(stellar contract invoke --id "$BLIND_TOKEN" --source-account "$MINT_ADMIN" --network "$NETWORK" \
        --quiet --send=no -- balance --account "$(addr "$1")" 2>/dev/null | tr -d '"') || return 1
  case "$out" in ''|*[!0-9]*) return 1 ;; esac
  echo "$out"
}

print_balances() { # <label>
  local line="$1:" row n b
  for row in "${BLIND_NEEDS[@]}"; do
    n=${row%%|*}; b=$(balance "$n") || b="?"
    line="$line $n=$b"
  done
  echo "$line"
}

topup_blind() { # <number of Blind runs still to do>
  local runs=$1 row n base spend target have short
  balance "$MINT_ADMIN" >/dev/null || die "cannot read the Blind token on testnet (is $BLIND_TOKEN there?)"
  print_balances "Blind balances before top-up"
  for row in "${BLIND_NEEDS[@]}"; do
    IFS='|' read -r n base spend <<<"$row"
    target=$(( base + spend * (runs - 1) ))
    have=$(balance "$n") || die "cannot read the Blind balance of $n"
    [ "$have" -ge "$target" ] && continue
    short=$(( target - have ))
    [ "$short" -le "$MAX_MINT" ] || die "$n would need a mint of $short, above the cap $MAX_MINT; mint by hand if intended"
    echo "  minting $short to $n (had $have, target $target)"
    stellar contract invoke --id "$BLIND_TOKEN" --source-account "$MINT_ADMIN" --network "$NETWORK" --quiet \
      -- mint --to "$(addr "$n")" --amount "$short" >/dev/null 2>&1 || die "mint to $n failed (is $MINT_ADMIN the token admin?)"
    have=$(balance "$n") || die "cannot re-read the Blind balance of $n"
    [ "$have" -ge "$target" ] || die "after the mint $n holds $have, below the target $target"
  done
  print_balances "Blind balances after top-up "
}

addr() { stellar keys address "$1" 2>/dev/null; }

# Stops unless every setting points at Testnet and the 7 identities exist.
testnet_guard() {
  command -v stellar >/dev/null || die "stellar CLI not found on PATH"
  command -v node >/dev/null || die "node not found on PATH"
  [ -z "${STELLAR_NETWORK:-}" ] || [ "${STELLAR_NETWORK}" = "$NETWORK" ] || die "STELLAR_NETWORK is '${STELLAR_NETWORK}', not testnet"
  [ -z "${STELLAR_NETWORK_PASSPHRASE:-}" ] || [ "${STELLAR_NETWORK_PASSPHRASE}" = "$TESTNET_PASSPHRASE" ] || die "STELLAR_NETWORK_PASSPHRASE is not the testnet passphrase"
  case "${STELLAR_RPC_URL:-}" in ""|*testnet*) ;; *) die "STELLAR_RPC_URL does not look like a testnet endpoint" ;; esac
  local n
  for n in alice bob carol dave erin frank grace; do
    [ -n "$(addr "$n")" ] || die "identity '$n' is missing (stellar keys generate $n --network testnet --fund)"
  done
}
