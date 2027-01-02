import { CHECK_DEFS, type CheckGroup, type CheckStatus } from '@/config/checks'
import type { CheckRun } from './types'
import { summaryRows } from './vaultSummary'
import { countStatuses, defsInGroup } from './useCheckRun'

export type ReportFormat = 'json' | 'md'

/** The SEP-56 text the checks were written against; keep in step with VAULT_CHECKS.md. */
export const SPEC_REFERENCE = 'SEP-0056 v0.1.2 (Draft)'

const GROUP_LABEL: Record<CheckGroup, string> = { conformance: 'Core function checks', security: 'Basic security checks' }

/**
 * Headline for the run as a whole. A warn stays on the "Review required"
 * side, as it was before inconclusive / not applicable existed.
 */
export function summaryTitle(counts: Record<CheckStatus, number>, total: number) {
  if (counts.fail > 0 || counts.warn > 0) return 'Review required'
  if (counts.inconclusive > 0) return 'Some checks could not finish'
  if (total - counts.not_applicable === 0) return 'No applicable checks'
  if (counts.not_applicable > 0) return 'All applicable checks passed'
  return 'All checks passed'
}

/**
 * Per-group "X of N passed", where N is the checks the data puts in that group
 * that are not "not applicable" (inconclusive ones still count). There is
 * deliberately no single overall percentage.
 */
export function groupProgress(run: CheckRun, group: CheckGroup) {
  const counts = countStatuses(run, group)
  return { passed: counts.pass, total: defsInGroup(run, group).length - counts.not_applicable }
}

type Summary = Report['summary']

export function summaryLines(summary: Summary) {
  const lines = (['conformance', 'security'] as const).map((group) => {
    const { passed, total } = summary.groups[group]
    return total === 0 ? `${GROUP_LABEL[group]}: not applicable` : `${GROUP_LABEL[group]}: ${passed} of ${total} passed`
  })
  if (summary.inconclusive > 0) lines.push(`Inconclusive: ${summary.inconclusive}`)
  if (summary.not_applicable > 0) lines.push(`Not applicable: ${summary.not_applicable}`)
  return lines
}

/** What a run on each network did, for the Markdown report. */
const NETWORK_TEXT = {
  testnet: {
    mode: '- Mode: Testnet. The 7 conformance checks send real transactions to the target vault with Testnet funds and change its state. The 4 security checks run on a temporary copy; the target is only read.',
    scope: 'checks 7 core SEP-56 functions and four basic security risks, on Testnet.',
  },
  mainnet: {
    mode: "- Mode: Mainnet, read-only. Nothing is signed or sent, and the vault is not changed. deposit, mint, withdraw and redeem are simulated; signatures are not checked. The 4 security checks are not run from the web app; the CLI can run them on a temporary Testnet copy of the vault's code.",
    scope: 'checks 7 core SEP-56 functions on Mainnet, read-only. The four basic security risks were not checked in this run.',
  },
} as const

export function buildReport(run: CheckRun) {
  const counts = countStatuses(run)
  const startedAt = run.startedAt ?? 0
  const completedAt = run.completedAt ?? startedAt
  return {
    tool: 'Aegis Vault',
    vault: run.vault ?? '',
    network: run.network ?? 'testnet',
    spec: SPEC_REFERENCE,
    cli_version: run.meta?.cliVersion ?? null,
    cli_commit: run.meta?.cliCommit ?? null,
    started_at: new Date(startedAt).toISOString(),
    completed_at: new Date(completedAt).toISOString(),
    duration_seconds: Math.round((completedAt - startedAt) / 1000),
    summary: {
      total: CHECK_DEFS.length,
      pass: counts.pass,
      fail: counts.fail,
      warn: counts.warn,
      inconclusive: counts.inconclusive,
      not_applicable: counts.not_applicable,
      groups: { conformance: groupProgress(run, 'conformance'), security: groupProgress(run, 'security') },
      title: summaryTitle(counts, CHECK_DEFS.length),
    },
    vault_summary: run.summary ?? undefined,
    checks: CHECK_DEFS.map((def, i) => {
      const state = run.checks[def.id]
      return {
        number: i + 1,
        id: def.id,
        group: state.group,
        name: def.name,
        status: state.status,
        detail: state.detail,
        settled_at: state.settledAt ? new Date(state.settledAt).toISOString() : null,
        // Left out of the file when the backend did not send them.
        reason: state.reason,
        raw_error: state.rawError,
      }
    }),
    timing_note: 'Timestamps are recorded by the browser while polling the backend every 5 s, so each is accurate to about 5 s.',
  }
}

export type Report = ReturnType<typeof buildReport>

/** Escapes what Markdown would act on and keeps the text on one line, as the CLI's report does. */
const escapeMd = (text: string) => text.replace(/[\\`*_[\]<>|]/g, '\\$&').replace(/\s*[\r\n]+/g, ' ')

const codeSpan = (text: string) => (/[`\r\n]/.test(text) ? escapeMd(text) : `\`${text}\``)

/** The CLI's `## Vault summary` table; nothing without a summary. */
function vaultSummaryLines(summary: Report['vault_summary']) {
  if (!summary) return []
  const rows = summaryRows(summary).map(({ id, label, value, raw, issuer, reason }) => {
    if (value === null) return `| ${label} | ${escapeMd(`unavailable: ${reason}`)} |`
    if (id === 'underlying_asset') return `| ${label} | ${codeSpan(value)} |`
    if (id === 'asset_type') return `| ${label} | ${escapeMd(value + (issuer ? `, issued by ${issuer}` : '') + (reason ? `: ${reason}` : ''))} |`
    return `| ${label} | ${escapeMd(raw ? `${value} (raw ${raw})` : value)} |`
  })
  return [
    '## Vault summary',
    '',
    'Read with simulated calls before the checks ran, so these are the values at the start of the run.',
    '',
    '| Field | Value |',
    '|---|---|',
    ...rows,
    '',
  ]
}

/**
 * The CLI's `## Reasons` section: one item per check that has a reason, with
 * the raw error text in a code block of its own. Nothing when none has one.
 */
function reasonLines(checks: Report['checks']) {
  const lines: string[] = []
  for (const c of checks) {
    if (!c.reason) continue
    lines.push(`- ${String(c.number).padStart(2, '0')} ${codeSpan(c.id)} ${c.status.toUpperCase()}: ${codeSpan(c.reason.code)} ${escapeMd(c.reason.message)}`)
    if (c.raw_error) {
      // Longer than any run of backticks in the text, so the text cannot close the block.
      const longest = Math.max(2, ...(c.raw_error.match(/`+/g) ?? []).map((run) => run.length))
      const fence = '`'.repeat(longest + 1)
      const text = c.raw_error.replace(/\r?\n$/, '').split(/\r?\n/)
      lines.push('', '  Raw error:', '', `  ${fence}text`, ...text.map((line) => `  ${line}`), `  ${fence}`, '')
    }
  }
  if (lines.length === 0) return []
  if (lines.at(-1) !== '') lines.push('')
  return ['## Reasons', '', ...lines]
}

function reportMarkdown(data: Report) {
  const lines = [
    '# Aegis Vault — SEP-56 Check Report',
    '',
    `- Vault: \`${data.vault}\``,
    `- Network: ${data.network}`,
    NETWORK_TEXT[data.network].mode,
    `- Spec: ${data.spec}`,
    `- Checker: sep56-vault-guard ${data.cli_version ?? 'version unknown'}${data.cli_commit ? ` (commit ${data.cli_commit})` : ''}`,
    `- Scope: ${NETWORK_TEXT[data.network].scope} Events are not checked. A result describes the scenarios that were run; it is not a statement that the vault is safe or correct.`,
    `- Started: ${data.started_at}`,
    `- Completed: ${data.completed_at}`,
    `- Duration: ${data.duration_seconds} s`,
    `- Result: ${data.summary.title}`,
    ...summaryLines(data.summary).map((line) => `- ${line}`),
    '',
    ...vaultSummaryLines(data.vault_summary),
  ]
  for (const [group, title] of [['conformance', 'Core function checks'], ['security', 'Basic security checks']]) {
    lines.push(`## ${title}`, '', '| # | Check | Status | Settled at | Detail |', '|---|---|---|---|---|')
    for (const c of data.checks.filter((c) => c.group === group)) {
      const detail = (c.detail ?? '').replace(/\|/g, '\\|').replace(/\n/g, ' ')
      lines.push(`| ${String(c.number).padStart(2, '0')} | ${c.name} | ${c.status.toUpperCase()} | ${c.settled_at ?? '—'} | ${detail} |`)
    }
    lines.push('')
  }
  lines.push(...reasonLines(data.checks), `_${data.timing_note}_`, '')
  return lines.join('\n')
}

/** Saves the report as a JSON or Markdown file via a temporary download link. */
export function downloadReport(run: CheckRun, format: ReportFormat) {
  const data = buildReport(run)
  const isMd = format === 'md'
  const blob = new Blob([isMd ? reportMarkdown(data) : JSON.stringify(data, null, 2)], {
    type: isMd ? 'text/markdown' : 'application/json',
  })
  const link = document.createElement('a')
  link.href = URL.createObjectURL(blob)
  link.download = `aegis-vault-report-${data.vault.slice(0, 8)}-${data.completed_at.replace(/[:.]/g, '-')}.${format}`
  document.body.appendChild(link)
  link.click()
  link.remove()
  setTimeout(() => URL.revokeObjectURL(link.href), 0)
}
