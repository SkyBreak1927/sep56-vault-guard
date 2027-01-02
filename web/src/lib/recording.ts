'use client'

import { useEffect, useState } from 'react'
import { API_BASE, type RecordingFields } from '@/services/api'
import { getSupabase } from './supabase'

/**
 * Recording of checks and page views (docs/design-admin-panel.md). The backend
 * says whether it records. The notice is shown exactly when it does, and only
 * what comes from a page that shows the notice is sent for recording.
 */

let asked: Promise<boolean> | undefined

/** Whether the backend records; an older one, or one that does not answer, does not. */
function recordingEnabled() {
  asked ??= (API_BASE ? fetch(`${API_BASE}/api/recording`) : Promise.reject(new Error('no backend')))
    .then(async (res) => res.ok && (await res.json()).enabled === true)
    .catch(() => false)
  return asked
}

/** null until the backend has answered. */
export function useRecording(): boolean | null {
  const [enabled, setEnabled] = useState<boolean | null>(null)
  useEffect(() => {
    let gone = false
    recordingEnabled().then((value) => !gone && setEnabled(value))
    return () => {
      gone = true
    }
  }, [])
  return enabled
}

/** Do Not Track or Global Privacy Control is on in this browser. */
export const asksForPrivacy = () =>
  navigator.doNotTrack === '1' || (navigator as { globalPrivacyControl?: boolean }).globalPrivacyControl === true

const SESSION_KEY = 'aegis-tab'

/** A random id of this tab, gone when the tab closes; null when the visitor asks for privacy. */
export function tabSession(): string | null {
  if (asksForPrivacy()) return null
  try {
    const known = sessionStorage.getItem(SESSION_KEY)
    if (known) return known
    const id = crypto.randomUUID()
    sessionStorage.setItem(SESSION_KEY, id)
    return id
  } catch {
    return null
  }
}

/** What a check carries when its visitor saw the notice: the tab, and the account if signed in. */
export async function recordingFields(): Promise<RecordingFields> {
  const session = await getSupabase()?.auth.getSession().catch(() => null)
  const token = session?.data.session?.access_token
  return {
    body: { recording_notice: true, session: tabSession() },
    headers: token ? { Authorization: `Bearer ${token}` } : undefined,
  }
}
