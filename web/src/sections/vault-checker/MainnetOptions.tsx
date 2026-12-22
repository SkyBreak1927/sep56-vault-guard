import { useId } from 'react'
import { siteLinks } from '@/config/site'
import { ACCOUNT_ADDRESS_RE, SECRET_REFUSED } from '@/lib/addressInput'
import { field, fieldLabel } from '@/components/styles'

/** What a Mainnet run does and does not do; takes the place of the Testnet consent box. */
export function MainnetNotice({ className = '' }: { className?: string }) {
  const headingId = useId()
  return (
    <div
      role="group"
      aria-labelledby={headingId}
      className={`flex flex-col gap-space-sm rounded border border-line-strong bg-canvas p-space-md ${className}`}
    >
      <h4 id={headingId} className="text-label-md font-semibold text-fg">
        Mainnet runs are read-only
      </h4>
      <p className="max-w-prose text-body-sm text-pretty text-fg">
        No transaction is signed or sent, no private key is needed, and your vault is not touched. Deposit, mint,
        withdraw and redeem are only simulated.
      </p>
      <p className="max-w-prose text-body-sm text-pretty text-muted">
        The four security checks are not run from this page. The CLI can run them on a temporary Testnet copy of the
        vault&apos;s code.
      </p>
      {/* A new tab, so what was typed in the form is kept. */}
      <a
        href={siteLinks.coverage}
        target="_blank"
        rel="noreferrer"
        className="inline-flex w-fit items-center text-body-sm text-accent underline decoration-accent/40 underline-offset-4 transition-colors duration-150 ease-out hover:text-accent-hover hover:decoration-accent-hover pointer-coarse:min-h-11"
      >
        See what each check covers in each mode
      </a>
    </div>
  )
}

export type AccountName = 'depositor' | 'holder'
export type AccountValues = Record<AccountName, string>
/** Why an account field is marked: not an address, or refused as a secret. */
export type AccountErrors = Partial<Record<AccountName, 'invalid' | 'secret'>>

const ACCOUNTS: { name: AccountName; label: string; help: string }[] = [
  { name: 'depositor', label: 'Depositor address (optional)', help: 'An account that holds the underlying asset. Used to simulate deposit and mint.' },
  { name: 'holder', label: 'Holder address (optional)', help: 'An account that holds shares of the vault. Used to simulate withdraw and redeem.' },
]

const ERROR_TEXT = {
  invalid: 'Invalid address. It must start with "G" and be 56 characters long, or leave it empty.',
  secret: SECRET_REFUSED,
}

/** Which filled-in account fields are not public addresses. */
export function invalidAccounts(values: AccountValues): AccountErrors {
  const errors: AccountErrors = {}
  for (const { name } of ACCOUNTS) {
    if (values[name].trim() && !ACCOUNT_ADDRESS_RE.test(values[name].trim())) errors[name] = 'invalid'
  }
  return errors
}

/** The two public addresses a Mainnet run can simulate its calls from. */
export function MainnetAccounts({
  className = '',
  values,
  errors,
  disabled,
  onChange,
}: {
  className?: string
  values: AccountValues
  errors: AccountErrors
  disabled: boolean
  onChange: (name: AccountName, value: string) => void
}) {
  const noteId = useId()
  return (
    <div role="group" aria-label="Accounts for the simulated calls" className={`flex flex-col gap-space-sm ${className}`}>
      <div className="grid grid-cols-1 gap-3 md:grid-cols-2">
        {ACCOUNTS.map(({ name, label, help }) => {
          const error = errors[name]
          const helpId = `${name}-help`
          return (
            <div key={name} className="flex flex-col gap-space-xs">
              <label htmlFor={`${name}-input`} className={fieldLabel}>
                {label}
              </label>
              <input
                id={`${name}-input`}
                type="text"
                spellCheck={false}
                autoComplete="off"
                placeholder="G…"
                className={`${field} h-11 font-mono text-code-md ${error ? 'border-fail-base/60' : ''}`}
                value={values[name]}
                disabled={disabled}
                aria-invalid={error ? true : undefined}
                aria-describedby={`${helpId} ${noteId}`}
                onChange={(e) => onChange(name, e.target.value)}
              />
              <p id={helpId} aria-live="polite" className={`text-body-sm text-pretty ${error ? 'text-fail' : 'text-muted'}`}>
                {error ? ERROR_TEXT[error] : help}
              </p>
            </div>
          )
        })}
      </div>
      <p id={noteId} className="text-body-sm text-pretty text-muted">
        Public addresses only. Without them, the checks that need them end as inconclusive.
      </p>
    </div>
  )
}
