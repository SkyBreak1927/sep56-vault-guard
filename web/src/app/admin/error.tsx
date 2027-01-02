'use client'

import { panel, secondaryButton } from '@/components/styles'

export default function AdminError({ retry }: { error: unknown; retry: () => void }) {
  return (
    <div className="shell py-space-xl">
      <div role="alert" className={`${panel} flex flex-col items-center gap-space-md px-space-lg py-space-xl text-center`}>
        <h1 className="text-headline-md text-fg">The data could not be read</h1>
        <p className="max-w-md text-body-md text-pretty text-muted">
          The database did not answer, or your session ended. Checks that visitors run are not affected.
        </p>
        <button type="button" className={`${secondaryButton} pointer-coarse:h-11`} onClick={() => retry()}>
          Try again
        </button>
      </div>
    </div>
  )
}
