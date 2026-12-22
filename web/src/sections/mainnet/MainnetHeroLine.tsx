import { secondaryButton } from '@/components/styles'
import { MainnetCta } from './MainnetCta'

/** Option 2: a chip, one short line and the button, inside the hero. */
export function MainnetHeroLine() {
  return (
    <div className="mt-space-lg flex max-w-[34rem] flex-wrap items-center gap-x-space-md gap-y-space-sm">
      <MainnetCta className={`${secondaryButton} h-11`} />
      <p className="flex flex-wrap items-center gap-x-space-sm gap-y-space-xs text-body-sm text-muted">
        <span className="inline-flex h-[22px] items-center rounded border border-accent/30 bg-accent/10 px-2 text-label-sm text-accent-hover">
          Read-only
        </span>
        No transaction, no secret key.
      </p>
    </div>
  )
}
