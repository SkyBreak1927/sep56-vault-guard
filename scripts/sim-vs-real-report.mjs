#!/usr/bin/env node
// Markdown tables from the --compare-file lines of sim-vs-real-testnet.sh.
//
//   node scripts/sim-vs-real-report.mjs "<title>=<file.jsonl>" ... > report.md
//
// Results are printed as they were recorded: a difference is counted and shown,
// never corrected. Reads files only; touches no network and no key.
import { readFileSync } from 'node:fs'

const inputs = process.argv.slice(2).map((arg) => {
  const at = arg.indexOf('=')
  return { title: arg.slice(0, at), path: arg.slice(at + 1) }
})
if (!inputs.length || inputs.some((i) => !i.title || !i.path)) {
  console.error('usage: sim-vs-real-report.mjs "<title>=<file.jsonl>" ...')
  process.exit(2)
}

const show = (value) => (value === null || value === undefined ? '-' : `\`${typeof value === 'string' ? value : JSON.stringify(value)}\``)
const guard = (g) => (g.unchanged === null ? 'not read' : g.unchanged ? 'unchanged' : 'changed')

const vaults = inputs.map(({ title, path }) => ({
  title,
  rows: readFileSync(path, 'utf8').split('\n').filter(Boolean).map((line) => JSON.parse(line)),
}))
const all = vaults.flatMap((v) => v.rows)
const out = []

const counts = {}
for (const row of all) counts[row.reason] = (counts[row.reason] ?? 0) + 1
out.push('## Totals', '')
out.push(`${all.length} transactions on ${vaults.length} vaults; ${all.filter((r) => r.match).length} with equal values.`, '')
out.push('| Reason | Transactions |', '|---|---|')
for (const [reason, n] of Object.entries(counts).sort()) out.push(`| \`${reason}\` | ${n} |`)

for (const { title, rows } of vaults) {
  out.push('', `## ${title}`, '', `\`${rows[0]?.vault ?? 'no comparison was recorded'}\``, '')
  out.push('| Function | Simulated value | Real value | Match | Reason | State around the simulation | Ledgers (approximate) |')
  out.push('|---|---|---|---|---|---|---|')
  for (const r of rows) {
    out.push(
      `| \`${r.function}\` | ${show(r.sim_value)} | ${show(r.real_value)} | ${r.match ? 'yes' : 'no'} | \`${r.reason}\` | ${guard(r.state_guard)} | ${r.ledger_before_sim ?? '-'} to ${r.ledger_after_tx ?? '-'} |`,
    )
  }
}

out.push(
  '',
  '## Limits',
  '',
  '- A simulation does not check signatures. An equal result does not show that a real signature would be accepted.',
  '- Fees and resources are not compared, only the value the function returns.',
  '- The results hold for Testnet and for these vaults at the time of the run. They say nothing about Mainnet.',
  '- `total_assets` and `total_supply` are read before and after each simulation. A change between those reads gives `state_moved`. A change after the last read is not seen.',
  '- The ledger numbers come from Horizon and are approximate.',
)
console.log(out.join('\n'))
