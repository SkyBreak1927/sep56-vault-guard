import Link from 'next/link'
import type { ReactNode } from 'react'
import { ChevronRightIcon } from '@/components/Icons'
import { panel, secondaryButton } from '@/components/styles'
import { PAGE_SIZE, PERIODS, utc, withQuery } from '@/lib/adminView'

type Params = Record<string, string | number | undefined>

/** 7 / 30 / 90 days; keeps the other filters and goes back to the first page. */
export function PeriodFilter({ path, params, days }: { path: string; params?: Params; days: number }) {
  return (
    <nav aria-label="Period" className="flex gap-space-xs rounded border border-line bg-surface p-space-xs max-md:w-full">
      {PERIODS.map((period) => (
        <Link
          key={period}
          href={withQuery(path, { ...params, days: period, page: undefined })}
          prefetch={false}
          aria-current={period === days ? 'true' : undefined}
          className="inline-flex h-7 items-center justify-center rounded-sm px-3 text-label-md text-muted no-underline transition-colors duration-150 ease-out aria-[current]:bg-interactive aria-[current]:text-fg max-md:h-11 max-md:flex-1 pointer-coarse:h-11 can-hover:text-fg"
        >
          {period} days
        </Link>
      ))}
    </nav>
  )
}

export function Empty({ title, children }: { title: string; children: ReactNode }) {
  return (
    <div className={`${panel} flex flex-col items-center gap-space-sm px-space-lg py-space-xl text-center`}>
      <h2 className="text-headline-md text-fg">{title}</h2>
      <p className="max-w-md text-body-md text-pretty text-muted">{children}</p>
    </div>
  )
}

/** What opens and closes a <details className="group">. */
export const Summary = ({ children }: { children: ReactNode }) => (
  <summary className="inline-flex min-h-6 cursor-pointer items-center gap-space-xs rounded-sm pointer-coarse:min-h-11 can-hover:text-fg">
    <ChevronRightIcon className="size-4 transition-transform duration-150 ease-out group-open:rotate-90 motion-reduce:transition-none" />
    {children}
  </summary>
)

/** Stands in for data that is being read. */
export function Loading({ rows = 8 }: { rows?: number }) {
  return (
    <div role="status" className={`${panel} flex flex-col gap-space-md p-space-lg`}>
      <span className="sr-only">Loading…</span>
      {Array.from({ length: rows }, (_, i) => (
        <span key={i} className="h-5 rounded-sm bg-raised motion-safe:animate-pulse" aria-hidden="true" />
      ))}
    </div>
  )
}

export function Pages({ path, params, page, total }: { path: string; params?: Params; page: number; total: number }) {
  const last = Math.max(1, Math.ceil(total / PAGE_SIZE))
  const first = (page - 1) * PAGE_SIZE + 1
  const step = (to: number, label: string) =>
    to >= 1 && to <= last ? (
      <Link href={withQuery(path, { ...params, page: to })} prefetch={false} className={`${secondaryButton} pointer-coarse:h-11`}>
        {label}
      </Link>
    ) : (
      <span aria-disabled="true" className={`${secondaryButton} opacity-50 pointer-coarse:h-11`} data-unconfigured="">
        {label}
      </span>
    )
  return (
    <nav aria-label="Pages" className="flex flex-wrap items-center justify-between gap-space-md">
      <p className="text-body-md text-muted tabular-nums">
        {first <= total ? `${first}–${Math.min(page * PAGE_SIZE, total)} of ${total}` : `${total} in total`}
      </p>
      {last > 1 && (
        <div className="flex gap-space-sm">
          {step(Math.min(page - 1, last), 'Previous')}
          {step(page + 1, 'Next')}
        </div>
      )}
    </nav>
  )
}

/** A table that scrolls inside its panel when it is wider than the screen. */
export function Table({ label, head, children }: { label: string; head: ReactNode; children: ReactNode }) {
  return (
    <div role="region" aria-label={label} tabIndex={0} className={`${panel} overflow-x-auto`}>
      <table className="w-full border-collapse text-left text-body-md">
        <thead className="border-b border-line text-label-sm tracking-wider text-muted uppercase">
          <tr>{head}</tr>
        </thead>
        <tbody className="[&>tr:not(:last-child)]:border-b [&>tr]:border-line-row">{children}</tbody>
      </table>
    </div>
  )
}

/** On a phone the less important columns are left out; the report has them all. */
const wideOnly = 'max-md:hidden'
const cellBase = 'px-space-md py-space-sm align-middle whitespace-nowrap first:pl-space-lg last:pr-space-lg max-md:px-space-sm max-md:first:pl-space-md max-md:last:pr-space-md'
export const Head = ({ children, wide, right }: { children: ReactNode; wide?: boolean; right?: boolean }) => (
  <th scope="col" className={`${cellBase} h-10 font-semibold ${wide ? wideOnly : ''} ${right ? 'text-right' : ''}`}>
    {children}
  </th>
)
export const Cell = ({ children, wide, right, mono, wrap }: { children: ReactNode; wide?: boolean; right?: boolean; mono?: boolean; wrap?: boolean }) => (
  <td
    className={`${cellBase} h-11 ${wide ? wideOnly : ''} ${right ? 'text-right tabular-nums' : ''} ${mono ? 'font-mono text-code-md' : ''} ${wrap ? 'min-w-40 !whitespace-normal' : ''}`}
  >
    {children}
  </td>
)

/** A moment in UTC; a phone leaves out the year to make room. */
export const Time = ({ at }: { at: string | null }) => (
  <time dateTime={at ?? undefined}>
    <span className="max-md:hidden">{utc(at).slice(0, 5)}</span>
    {utc(at).slice(5) || <span className="md:hidden">{utc(at)}</span>}
  </time>
)

/** A full page load on purpose: a link that loads ahead would log reports nobody opened. */
export const reportHref = (id: string) => `${process.env.NEXT_PUBLIC_BASE_PATH ?? ''}/admin/checks/${id}`
export const tableLink = 'text-fg underline decoration-line-strong underline-offset-4 can-hover:text-accent-hover can-hover:decoration-current'
