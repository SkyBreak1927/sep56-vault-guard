'use client'

import { useState } from 'react'
import { panel } from '@/components/styles'

interface Day {
  day: string
  count: number
}

const shortDay = (day: string) => new Date(`${day}T00:00:00Z`).toLocaleDateString('en-GB', { day: 'numeric', month: 'short', timeZone: 'UTC' })

/** The next round number that leaves room above the tallest bar. */
function scaleTop(max: number) {
  if (max <= 4) return 4
  const unit = 10 ** Math.floor(Math.log10(max))
  return [1, 2, 4, 6, 8, 10].map((step) => step * unit).find((top) => top >= max) ?? max
}

/** One bar per day. The value of a day shows on hover, on focus and in the table below. */
export function DailyChart({ title, unit, days }: { title: string; unit: [one: string, many: string]; days: Day[] }) {
  const [shown, setShown] = useState<number | null>(null)
  const top = scaleTop(Math.max(...days.map(({ count }) => count)))
  const total = days.reduce((sum, { count }) => sum + count, 0)
  const say = (count: number) => `${count} ${count === 1 ? unit[0] : unit[1]}`
  const move = (by: number) => setShown((at) => Math.min(Math.max((at ?? (by > 0 ? -1 : days.length)) + by, 0), days.length - 1))
  const current = shown === null ? null : days[shown]

  return (
    <figure className={`${panel} flex min-w-0 flex-col gap-space-md p-space-lg max-md:p-space-md`}>
      <figcaption className="flex items-baseline justify-between gap-space-md">
        <span className="text-headline-md text-fg">{title}</span>
        <span className="text-body-md text-muted tabular-nums" aria-live="polite">
          {current ? `${shortDay(current.day)}: ${say(current.count)}` : `${say(total)} in total`}
        </span>
      </figcaption>

      <div className="flex gap-space-sm">
        <div className="flex h-40 w-8 flex-none flex-col justify-between text-right text-body-sm text-muted tabular-nums" aria-hidden="true">
          <span className="-translate-y-1/2">{top}</span>
          <span className="-translate-y-1/2">{top / 2}</span>
          <span className="translate-y-1/2">0</span>
        </div>
        <div
          role="group"
          aria-label={`${title}, one bar per day. Use the arrow keys to read a day.`}
          tabIndex={0}
          className="relative flex h-40 min-w-0 flex-1 rounded-sm"
          onPointerLeave={() => setShown(null)}
          onBlur={() => setShown(null)}
          onKeyDown={(event) => {
            const by = { ArrowRight: 1, ArrowLeft: -1 }[event.key]
            if (!by) return
            event.preventDefault()
            move(by)
          }}
        >
          <span className="pointer-events-none absolute inset-x-0 top-0 border-t border-line-row" />
          <span className="pointer-events-none absolute inset-x-0 top-1/2 border-t border-line-row" />
          <span className="pointer-events-none absolute inset-x-0 bottom-0 border-t border-line-strong" />
          {days.map(({ day, count }, i) => (
            <span
              key={day}
              className={`flex h-full min-w-0 flex-1 items-end justify-center px-px ${i === shown ? 'bg-raised' : ''}`}
              onPointerEnter={() => setShown(i)}
              onPointerDown={() => setShown(i)}
            >
              {count > 0 && (
                <span
                  className={`min-h-0.5 w-full max-w-6 rounded-t-sm ${i === shown ? 'bg-accent-hover' : 'bg-accent'}`}
                  style={{ height: `${(count / top) * 100}%` }}
                />
              )}
            </span>
          ))}
        </div>
      </div>
      <div className="flex justify-between pl-10 text-body-sm text-muted tabular-nums" aria-hidden="true">
        <span>{shortDay(days[0].day)}</span>
        <span>{shortDay(days[Math.floor(days.length / 2)].day)}</span>
        <span>{shortDay(days[days.length - 1].day)}</span>
      </div>

      <details className="text-body-md text-muted">
        <summary className="inline-flex min-h-6 cursor-pointer items-center rounded-sm pointer-coarse:min-h-11 can-hover:text-fg">Show as a table</summary>
        <div className="mt-space-sm max-h-60 overflow-y-auto rounded border border-line" tabIndex={0} role="region" aria-label={`${title} as a table`}>
          <table className="w-full text-left tabular-nums">
            <tbody>
              {days.toReversed().map(({ day, count }) => (
                <tr key={day} className="border-b border-line-row last:border-0">
                  <th scope="row" className="px-space-md py-space-xs font-normal">
                    {day}
                  </th>
                  <td className="px-space-md py-space-xs text-right text-fg">{count}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </details>
    </figure>
  )
}
