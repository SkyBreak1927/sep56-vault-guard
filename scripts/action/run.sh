#!/usr/bin/env bash
# The main step of action.yml: checks the inputs, installs the tools, runs the
# checker and writes the report. The exit code of the checker goes to the output
# `exit-code`; finish.sh turns it into the result of the step after the upload.
set -euo pipefail
export LC_ALL=C

refuse() { echo "::error::$1"; exit 2; }

# Every value is checked as a whole (`^` and `$` are the ends of the text, not
# of a line) and named, never repeated, when it is wrong.
public_key='^G[A-Z2-7]{55}$'
[[ ${INPUT_VAULT:-} =~ ^C[A-Z2-7]{55}$ ]] || refuse 'The input vault is not a contract address (C and 55 more characters).'
[[ ${INPUT_NETWORK:-} =~ ^(testnet|mainnet)$ ]] || refuse 'The input network must be testnet or mainnet.'
[[ ${INPUT_FAIL_ON_FAIL:-} =~ ^(true|false)$ ]] || refuse 'The input fail-on-fail must be true or false.'
[[ ${INPUT_ARTIFACT_NAME:-} =~ ^[A-Za-z0-9._-]{0,100}$ ]] || refuse 'The input artifact-name may hold letters, digits, dot, dash and underscore only.'
[[ $(uname -s)-$(uname -m) == Linux-x86_64 || -n ${AEGIS_ACTION_TEST:-} ]] || refuse 'This action runs on Linux x86_64 runners only (ubuntu-latest).'

args=(--vault "$INPUT_VAULT")
if [[ $INPUT_NETWORK == mainnet ]]; then
  [[ ${INPUT_RPC_URL:-} =~ ^https://[^[:space:][:cntrl:]]+$ ]] || refuse 'Mainnet needs the input rpc-url, an https:// address.'
  echo "::add-mask::$INPUT_RPC_URL"
  [[ ${INPUT_SOURCE_ADDRESS:-} =~ $public_key ]] || refuse 'Mainnet needs the input source-address, a public key (G…).'
  # The security checks would put a copy of the vault on Testnet, which can cost
  # thousands of Testnet XLM, so they are left out as on aegisvault.site.
  args+=(--network mainnet --source-address "$INPUT_SOURCE_ADDRESS" --skip-security-copy)
  for name in depositor holder; do
    variable=INPUT_${name^^}
    [[ -z ${!variable:-} ]] && continue
    [[ ${!variable} =~ $public_key ]] || refuse "The input $name is not a public key (G…)."
    args+=("--$name" "${!variable}")
  done
  export AEGIS_MAINNET_RPC_URL=$INPUT_RPC_URL
elif [[ -n ${INPUT_RPC_URL:-}${INPUT_SOURCE_ADDRESS:-}${INPUT_DEPOSITOR:-}${INPUT_HOLDER:-} ]]; then
  refuse 'The inputs rpc-url, source-address, depositor and holder are for network: mainnet only.'
fi

work=$(mktemp -d "${RUNNER_TEMP:?}/aegis-vault.XXXXXX")
reports=$work/report
mkdir "$reports" "$work/config" "$work/data"
# The keys of the throwaway accounts end with the step.
trap 'rm -rf "$work/config" "$work/data"' EXIT
export XDG_CONFIG_HOME=$work/config XDG_DATA_HOME=$work/data

[[ -n ${AEGIS_ACTION_TEST:-} ]] || bash "$(dirname "$0")/install.sh" "$work/bin"
export PATH="$work/bin:$PATH"

# Testnet: the checker needs seven funded accounts. Funding fails now and then,
# and `keys generate --fund` hides it, so it is a call of its own.
account() {
  stellar keys generate "$1" --network testnet >/dev/null 2>&1 || return 1
  for pause in 3 10 20 0; do
    stellar keys fund "$1" --network testnet >/dev/null 2>&1 && return
    sleep "$pause"
  done
  return 1
}
if [[ $INPUT_NETWORK == testnet ]]; then
  echo 'Making seven throwaway Testnet accounts'
  waiting=()
  for name in alice bob carol dave erin frank grace; do account "$name" & waiting+=($!); done
  for pid in "${waiting[@]}"; do
    wait "$pid" || refuse 'The Testnet accounts could not be made or funded (Friendbot). Run the job again later.'
  done
fi

# What the vault itself says ends up in these files. On the log, no line of it
# may act as a workflow command.
status=0
sep56-vault-guard "${args[@]}" --output markdown --summary-file "$reports/summary.json" \
  --status-file "$work/status.json" >"$reports/report.md" 2>"$work/messages.txt" || status=$?
[[ $status =~ ^[0-3]$ ]] || { echo "The checker ended with the unexpected exit code $status"; status=2; }

pause_token=$(od -An -N16 -tx1 /dev/urandom | tr -d ' \n')
echo "::stop-commands::$pause_token"
cat "$work/messages.txt" "$reports/report.md"
echo "::$pause_token::"

[[ ! -s $work/status.json ]] || cp "$work/status.json" "$reports/report.json"
{
  if [[ -s $reports/report.md ]]; then
    head -c 900000 "$reports/report.md"
  else
    echo 'Aegis Vault: the checker wrote no report. See the log of the step.'
  fi
  echo
  echo "Exit code: \`$status\`"
} >>"$GITHUB_STEP_SUMMARY"

{
  echo "exit-code=$status"
  echo "report-dir=$reports"
  echo "artifact-name=${INPUT_ARTIFACT_NAME:-aegis-vault-$INPUT_NETWORK-$INPUT_VAULT}"
} >>"$GITHUB_OUTPUT"
