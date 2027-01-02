'use client'

import Link from 'next/link'
import { useEffect, useState } from 'react'
import { secondaryButton } from '@/components/styles'
import { withNext } from '@/lib/returnTo'
import { getSupabase } from '@/lib/supabase'
import { useAuth } from '@/lib/useAuth'

type History = { checks: number; oldest: string | null }

const checks = (count: number) => (count === 1 ? '1 saved check' : `${count} saved checks`)

/** What is stored for the signed-in account, and the button that deletes it. */
export function YourData() {
  const { user, loading } = useAuth()
  const [history, setHistory] = useState<History | 'failed' | null>(null)
  const [step, setStep] = useState<'idle' | 'confirm' | 'deleting' | 'deleted' | 'failed'>('idle')
  const userId = user?.id

  useEffect(() => {
    if (!userId) return
    let gone = false
    const read = async () => {
      const { data, error } = (await getSupabase()?.rpc('my_history')) ?? {}
      if (!gone) setHistory(error || !data ? 'failed' : (data as History))
    }
    read().catch(() => !gone && setHistory('failed'))
    return () => {
      gone = true
    }
  }, [userId])

  if (loading) return <p>Looking for your account…</p>
  if (!user) {
    return (
      <p>
        <Link href={withNext('/sign-in', '/privacy#your-data')} className="text-fg underline underline-offset-4 can-hover:text-accent-hover">
          Sign in
        </Link>{' '}
        to see how many checks are saved with your account and to delete them.
      </p>
    )
  }

  const remove = async () => {
    setStep('deleting')
    const { error } = (await getSupabase()?.rpc('delete_my_history')) ?? { error: true }
    setStep(error ? 'failed' : 'deleted')
    if (!error) setHistory({ checks: 0, oldest: null })
  }

  const button = `${secondaryButton} h-11 max-md:w-full`
  return (
    <div className="flex flex-col items-start gap-space-md" aria-live="polite">
      {step === 'deleted' ? (
        <p className="text-fg">Your saved checks are deleted.</p>
      ) : history === null ? (
        <p>Counting your saved checks…</p>
      ) : history === 'failed' ? (
        <p>Your saved checks can’t be shown right now. Try again in a few minutes.</p>
      ) : (
        <p>
          <span className="text-fg">{history.checks ? checks(history.checks) : 'No saved checks'}</span> with your account
          {history.oldest && `, the oldest from ${history.oldest.slice(0, 10)}`}.
        </p>
      )}

      {step === 'confirm' || step === 'deleting' ? (
        <div className="flex w-full flex-col gap-space-md rounded border border-fail-base/20 bg-fail-base/10 p-space-md">
          <p className="text-fg">
            Delete your saved checks and the page views of the same visits? This can’t be undone. If someone else joined one of
            your checks, its result is kept without your account.
          </p>
          <div className="flex flex-wrap gap-space-sm">
            <button type="button" className={button} disabled={step === 'deleting'} onClick={remove}>
              {step === 'deleting' ? 'Deleting…' : 'Delete my checks'}
            </button>
            <button type="button" className={button} disabled={step === 'deleting'} onClick={() => setStep('idle')}>
              Keep them
            </button>
          </div>
        </div>
      ) : (
        history !== null &&
        history !== 'failed' &&
        history.checks > 0 && (
          <button type="button" className={button} onClick={() => setStep('confirm')}>
            Delete my checks…
          </button>
        )
      )}
      {step === 'failed' && <p className="text-fail">Nothing was deleted. Try again in a few minutes.</p>}
    </div>
  )
}
