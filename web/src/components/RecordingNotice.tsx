'use client'

import Link from 'next/link'
import { usePathname } from 'next/navigation'
import { useEffect } from 'react'
import { asksForPrivacy, tabSession, useRecording } from '@/lib/recording'
import { API_BASE } from '@/services/api'

const link = 'text-fg underline underline-offset-4 can-hover:text-accent-hover'

/** Beside a button that starts a check. Nothing when the backend does not record. */
export function CheckNotice({ enabled }: { enabled: boolean }) {
  if (!enabled) return null
  return (
    <p className="text-body-sm text-pretty text-muted">
      Results are saved and the Aegis Vault team can see them.{' '}
      <Link href="/privacy" className={link}>
        Privacy
      </Link>
    </p>
  )
}

let firstPage = true

/** The site a visitor came from, without the page, for the first page of a visit only. */
function referrerHost() {
  const host = firstPage && document.referrer ? new URL(document.referrer).hostname : ''
  firstPage = false
  return host && host !== window.location.hostname ? host : undefined
}

/** Reports a page view: once when the page opens, and how long it was looked at when it is left. */
function useVisit(enabled: boolean, path: string) {
  useEffect(() => {
    const session = enabled ? tabSession() : null
    if (!session) return
    const id = crypto.randomUUID()
    const referrer = referrerHost()
    let active = 0
    let since = document.visibilityState === 'visible' ? performance.now() : null
    const send = () => {
      if (since !== null) active += performance.now() - since
      since = null
      navigator.sendBeacon(`${API_BASE}/api/visit`, JSON.stringify({ id, session, path, referrer, active_ms: Math.round(active) }))
    }
    const onVisibility = () => {
      if (document.visibilityState === 'hidden') send()
      else since ??= performance.now()
    }
    send()
    if (document.visibilityState === 'visible') since = performance.now()
    document.addEventListener('visibilitychange', onVisibility)
    return () => {
      document.removeEventListener('visibilitychange', onVisibility)
      send()
    }
  }, [enabled, path])
}

/** Ends every page that is recorded, and is what records it: no notice, no record. */
export function VisitNotice() {
  const path = usePathname()
  const enabled = useRecording() === true && !path.startsWith('/admin')
  useVisit(enabled, path)
  if (!enabled) return null
  return (
    <aside aria-label="Privacy notice" className="border-t border-line">
      <p className="shell py-space-md text-body-sm text-pretty text-muted">
        {asksForPrivacy()
          ? 'Your browser asks not to be tracked, so this visit is not recorded.'
          : 'We count page views, without cookies and without your IP address.'}{' '}
        <Link href="/privacy" className={link}>
          Privacy
        </Link>
      </p>
    </aside>
  )
}
