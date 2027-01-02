'use client'

import { useRecording } from '@/lib/recording'

/** Says so when the backend does not record at the moment; the page describes what happens when it does. */
export function RecordingStatus() {
  if (useRecording() !== false) return null
  return (
    <p role="status" className="rounded border border-line bg-surface p-space-md text-body-md text-pretty text-fg">
      Saving is switched off at the moment. No check and no page view is being saved.
    </p>
  )
}
