#!/usr/bin/env node
// A stand-in for the sep56-vault-guard CLI, for the server tests. It does what
// the real CLI does at the edges the server sees: it answers --version, writes
// the --status-file snapshot, prints --output json and exits with the CLI's
// exit codes. What it prints is chosen by the vault address: the scenario name
// follows the leading "CA" (see `vaultFor` in server.test.js). Nothing here
// touches a network.
const fs = require('fs');

const args = process.argv.slice(2);
if (args[0] === '--version') {
  console.log('sep56-vault-guard 0.0.0-fake');
  process.exit(0);
}

const value = (flag) => {
  const at = args.indexOf(flag);
  return at >= 0 ? args[at + 1] : undefined;
};
const vault = value('--vault') || '';
const statusFile = value('--status-file');
const summaryFile = value('--summary-file');

const IDS = [
  ['total_assets', 'conformance'], ['deposit', 'conformance'], ['mint', 'conformance'],
  ['withdraw', 'conformance'], ['redeem', 'conformance'], ['convert_to_shares', 'conformance'],
  ['convert_to_assets', 'conformance'], ['donation_attack', 'security'], ['overflow_protection', 'security'],
  ['rounding_direction', 'security'], ['access_control_probing', 'security'],
];

function writeStatus(statuses) {
  if (!statusFile) return;
  const checks = IDS.map(([id, group], i) => ({ id, group, status: statuses[i] || 'pending', detail: null }));
  fs.writeFileSync(statusFile, JSON.stringify({ vault, updated_at_ms: Date.now(), checks }));
}

// The --summary-file object, shaped as the real CLI writes it.
function writeSummary(text) {
  if (!summaryFile) return;
  fs.writeFileSync(summaryFile, text || JSON.stringify({
    vault,
    network: 'testnet',
    mode: 'testnet',
    underlying_asset: null,
    asset_symbol: null,
    asset_decimals: null,
    vault_decimals: 7,
    total_assets: { raw: '12500000', formatted: null },
    total_supply: { raw: '10000000', formatted: '1.0000000' },
    share_price: null,
    unavailable: { underlying_asset: 'fake reason' },
  }));
}

// The 11 result rows; `overrides` maps a check id to [status, reason_code].
function rows(overrides) {
  return IDS.map(([id, group]) => {
    const [status, reason_code] = overrides[id] || ['PASS', null];
    const row = { name: id, category: group, status, detail: `${id}: fake` };
    if (reason_code) row.reason_code = reason_code;
    return row;
  });
}

function finish(result, code) {
  const statuses = Array.isArray(result) ? result.map((r) => r.status.toLowerCase()) : [];
  writeStatus(statuses);
  process.stdout.write(JSON.stringify(result));
  process.exit(code);
}

function preflight(code, extra) {
  const body = {
    error: 'preflight_failed',
    code,
    problem: `problem for ${code}.`,
    fix: `fix for ${code}.`,
    mode: 'testnet',
    spec: 'SEP-0056 v0.1.2 (Draft)',
    ...extra,
  };
  process.stdout.write(JSON.stringify(body));
  process.exit(2);
}

// Tells a test which runs overlapped and which accounts each one had.
function record(event) {
  if (!process.env.FAKE_CLI_LOG) return;
  fs.appendFileSync(process.env.FAKE_CLI_LOG, `${JSON.stringify({ event, vault, home: process.env.XDG_CONFIG_HOME || null })}\n`);
}

// The last characters hold the checksum.
const scenario = vault.slice(2, 52).replace(/A+$/, '');
writeStatus([]);

record('start');
process.on('exit', () => record('end'));

// SLOW and HANG take any suffix, so that a test can have several such vaults.
switch (/^(SLOW|HANG)/.exec(scenario)?.[0] || scenario) {
  case 'SLOW':
    writeStatus(['pass', 'running']);
    setTimeout(() => finish(rows({}), 0), 1500);
    break;
  case 'DIES':
    process.kill(process.pid, 'SIGKILL');
    break;
  case 'LEAVESCHILD':
    // Ends, but a process it started keeps the output open: the server never
    // sees the run close.
    require('child_process').spawn(process.execPath, ['-e', 'setTimeout(() => {}, 15000)'], { stdio: 'inherit', detached: true }).unref();
    process.exit(0);
    break;
  case 'COMPLETE':
    writeSummary();
    finish(rows({ donation_attack: ['FAIL', null] }), 1);
    break;
  case 'ARGS':
    // The arguments the server passed, as the detail of the first row.
    finish(rows({}).map((row, i) => (i === 0 ? { ...row, detail: JSON.stringify(args) } : row)), 0);
    break;
  case 'STDERRARGS':
    process.stderr.write(`could not reach ${value('--rpc-url')} now`);
    process.exit(101);
    break;
  case 'NETINCONCLUSIVE':
    finish(rows({
      deposit: ['INCONCLUSIVE', 'network_error'],
      mint: ['INCONCLUSIVE', 'rpc_timeout'],
      withdraw: ['INCONCLUSIVE', 'unclassified_error'],
    }), 3);
    break;
  case 'RATELIMITED':
    writeSummary('{"vault": ');
    finish(rows({ redeem: ['INCONCLUSIVE', 'rpc_rate_limited'] }), 3);
    break;
  case 'UNSUPPORTED':
    preflight('unsupported_interface', { missing_functions: ['deposit', 'mint'], mismatched_functions: [] });
    break;
  case 'UNSUPPORTEDSUM':
    // Not what the CLI does today (it writes no summary when preflight fails).
    writeSummary();
    preflight('unsupported_interface', { missing_functions: ['deposit'], mismatched_functions: [] });
    break;
  case 'NOTCONTRACT':
    preflight('vault_not_a_contract');
    break;
  case 'RPCDOWN':
    preflight('rpc_unavailable');
    break;
  case 'MISMATCH':
    preflight('network_mismatch');
    break;
  case 'NOIDENTITIES':
    preflight('identities_missing');
    break;
  case 'GARBLED':
    process.stdout.write('this is not JSON');
    process.stderr.write('x'.repeat(3000));
    process.exit(101);
    break;
  case 'HANG':
    // Two checks done, the third running; then silence until the server stops
    // the run. Ends by itself after 20 s so nothing is left behind.
    writeStatus(['pass', 'pass', 'running']);
    setTimeout(() => process.exit(0), 20000);
    break;
  default:
    process.stderr.write(`fake CLI: unknown scenario ${scenario}`);
    process.exit(70);
}
