import type { CheckRun } from '@/lib/types'
import { describeRunError } from '@/lib/runError'
import { ChevronRightIcon } from '@/components/Icons'
import { fieldLabel, panel } from '@/components/styles'

/** What the checker reported when a run ended without results, below the banner that explains it. */
export function RunErrorPanel({ run }: { run: CheckRun }) {
  const detail = describeRunError(run)?.detail
  const preflight = run.error?.preflight
  if (!detail) return null

  if (run.error?.kind === 'vault_not_supported' && preflight) {
    return (
      <section className={`${panel} overflow-hidden`} aria-labelledby="run-error-title">
        <h3 id="run-error-title" className={`${fieldLabel} border-b border-line px-space-md py-2.5`}>
          Why no check ran
        </h3>
        {/* `problem` already names every missing function. */}
        <div className="flex max-w-prose flex-col gap-space-sm px-space-md py-3 text-body-md break-words">
          <p className="text-fg">{preflight.problem}</p>
          <p className="text-muted">{preflight.fix}</p>
        </div>
      </section>
    )
  }

  return (
    <details className={`${panel} group`}>
      <summary className="flex min-h-11 cursor-pointer list-none items-center gap-space-sm px-space-md py-3 text-body-md text-fg [&::-webkit-details-marker]:hidden">
        <ChevronRightIcon className="size-4 text-muted transition-transform duration-150 ease-out group-open:rotate-90" />
        Message from the checker
      </summary>
      <pre className="mx-space-md mb-space-md rounded border border-line bg-canvas px-3 py-2 font-mono text-code-trace whitespace-pre-wrap break-words text-muted">
        {detail}
      </pre>
    </details>
  )
}
