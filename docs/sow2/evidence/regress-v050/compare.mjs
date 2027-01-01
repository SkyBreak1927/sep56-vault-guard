#!/usr/bin/env node
// Compares CLI v0.5.0 with the dev-sow2 build on one fixture, from saved `--output json` runs.
//
//   node compare.mjs <before.json> <after.json> <before_exit> <after_exit> [--sep41]
//
// Every difference is put in one of these groups:
//   new-field   a key v0.5.0 does not have: reason, raw_error, mode, spec, runs_on
//   sep41       the SEP-41 names exception: access_control_probing INCONCLUSIVE -> PASS
//   wording     `detail` equal after the replacements in scripts/text-maps/wording-pass.json
//   OTHER       anything else
// Numbers and addresses in `detail` are masked, because they change from run to run.
// Reads files only. Exit code 1 when there is an OTHER difference.
import { readFileSync } from 'node:fs'
import { dirname, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

const [beforePath, afterPath, bx, ax, flag] = process.argv.slice(2)
const load = (path) => JSON.parse(readFileSync(path, 'utf8'))
const map = load(resolve(dirname(fileURLToPath(import.meta.url)), '../../../../scripts/text-maps/wording-pass.json'))
const NEW = new Set(['reason', 'raw_error', 'mode', 'spec', 'runs_on'])
const mask = (t) => String(t ?? '').replace(/\b[GC][A-Z2-7]{55}\b/g, '<addr>').replace(/\d+/g, '#')
const reword = (t) =>
  map.detail.reduce((s, e) => (e.when && !s.includes(e.when) ? s : e.re ? s.replace(new RegExp(e.re, 'g'), e.new) : s.split(e.old).join(e.new)), String(t ?? ''))

const before = load(beforePath)
const after = load(afterPath)
const found = { 'new-field': new Set(), sep41: [], wording: [], OTHER: [] }
if (before.length !== after.length) found.OTHER.push(`row count ${before.length} -> ${after.length}`)
before.forEach((b, i) => {
  const a = after[i] ?? {}
  const sep41 = flag === '--sep41' && b.name === 'access_control_probing' && b.status === 'INCONCLUSIVE' && a.status === 'PASS'
  if (sep41) found.sep41.push(`${b.name}: ${b.status} (${b.reason_code}) -> ${a.status}`)
  for (const key of Object.keys(a)) if (!(key in b)) (NEW.has(key) ? found['new-field'].add(key) : found.OTHER.push(`${b.name}: unexpected key ${key}`))
  for (const key of Object.keys(b)) {
    if (sep41 && ['status', 'reason_code', 'detail'].includes(key)) continue
    if (key === 'detail') {
      if (mask(b.detail) === mask(a.detail)) continue
      if (mask(reword(b.detail)) === mask(a.detail)) found.wording.push(b.name)
      else found.OTHER.push(`${b.name}: detail\n      before: ${b.detail}\n      after:  ${a.detail}`)
    } else if (b[key] !== a[key]) found.OTHER.push(`${b.name}: ${key} ${b[key]} -> ${a[key]}`)
  }
})
if (bx !== ax) (found.sep41.length ? found.sep41 : found.OTHER).push(`exit code ${bx} -> ${ax}`)
console.log(`new fields: ${[...found['new-field']].sort().join(', ') || 'none'}`)
for (const key of ['sep41', 'wording', 'OTHER']) console.log(`${key}: ${found[key].length ? found[key].join('; ') : 'none'}`)
process.exit(found.OTHER.length ? 1 : 0)
