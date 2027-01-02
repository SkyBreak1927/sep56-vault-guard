'use client'

import { useEffect, useState, type SubmitEvent } from 'react'
import { fieldLabel, panel, primaryButton, raisedField } from '@/components/styles'
import { AuthNotice } from '@/sections/auth/AuthShell'
import { getSupabase } from '@/lib/supabase'

type Factor = { id: string; qr?: string; secret?: string }

/** The admin's authenticator app, or a new one to set up when there is none yet. */
async function findFactor(): Promise<Factor> {
  const mfa = getSupabase()?.auth.mfa
  if (!mfa) throw new Error('not configured')
  const { data, error } = await mfa.listFactors()
  if (error) throw error
  const ready = data.totp[0]
  if (ready) return { id: ready.id }
  // One that was started and never finished cannot be shown again.
  for (const factor of data.all) if (factor.factor_type === 'totp') await mfa.unenroll({ factorId: factor.id })
  const made = await mfa.enroll({ factorType: 'totp', friendlyName: 'Authenticator app', issuer: 'Aegis Vault' })
  if (made.error) throw made.error
  return { id: made.data.id, qr: made.data.totp.qr_code, secret: made.data.totp.secret }
}

let finding: Promise<Factor> | undefined

/** Second step of an admin: the six digits of an authenticator app, set up here the first time. */
export function TwoStep() {
  const [factor, setFactor] = useState<Factor | null>(null)
  const [code, setCode] = useState('')
  const [busy, setBusy] = useState(false)
  const [problem, setProblem] = useState<string | null>(null)

  useEffect(() => {
    // Kept outside the component, so that mounting twice does not set up two.
    finding ??= findFactor()
    finding.then(setFactor, () => {
      finding = undefined
      setProblem('The second step could not be loaded. Reload the page to try again.')
    })
  }, [])

  const submit = async (event: SubmitEvent) => {
    event.preventDefault()
    if (!factor) return
    setBusy(true)
    setProblem(null)
    const { error } = (await getSupabase()?.auth.mfa.challengeAndVerify({ factorId: factor.id, code })) ?? { error: true }
    if (!error) return window.location.reload()
    setBusy(false)
    setCode('')
    setProblem('That code was not accepted. Enter the one your app shows now.')
  }

  return (
    <div className="mx-auto flex w-full max-w-md flex-1 flex-col justify-center">
      <form className={`${panel} flex flex-col gap-space-lg p-space-lg md:p-space-xl`} onSubmit={submit}>
        <div className="flex flex-col gap-space-xs text-center">
          <h1 className="text-headline-lg-mobile text-balance text-fg md:text-headline-lg">{factor?.qr ? 'Set up the second step' : 'Enter your code'}</h1>
          <p className="text-body-md text-pretty text-muted">
            {factor?.qr
              ? 'Scan this with an authenticator app, then enter the six digits it shows.'
              : 'Open your authenticator app and enter the six digits for Aegis Vault.'}
          </p>
        </div>
        {factor?.qr && (
          <div className="flex flex-col items-center gap-space-md">
            {/* The code reader needs dark on light. */}
            <img src={factor.qr} alt="QR code for your authenticator app" className="size-48 rounded bg-fg p-space-sm" />
            <details className="w-full text-body-md text-muted">
              <summary className="flex min-h-11 cursor-pointer items-center justify-center rounded-sm can-hover:text-fg">Can’t scan it?</summary>
              <p className="text-pretty">
                Enter this key in the app: <span className="font-mono text-code-md break-all text-fg select-all">{factor.secret}</span>
              </p>
            </details>
          </div>
        )}
        <div className="flex flex-col gap-space-xs">
          <label htmlFor="code" className={fieldLabel}>
            Six-digit code
          </label>
          <input
            id="code"
            className={`${raisedField} h-11 text-center font-mono text-body-lg tracking-widest`}
            inputMode="numeric"
            autoComplete="one-time-code"
            pattern="[0-9]{6}"
            maxLength={6}
            required
            value={code}
            disabled={!factor || busy}
            onChange={(event) => setCode(event.target.value.replace(/\D/g, ''))}
          />
        </div>
        <AuthNotice notice={problem ? { tone: 'error', text: problem } : null} />
        <button type="submit" className={`${primaryButton} h-11`} disabled={!factor || busy || code.length !== 6}>
          {busy ? 'Checking…' : 'Continue'}
        </button>
      </form>
    </div>
  )
}
