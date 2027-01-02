import Link from 'next/link'
import { notFound } from 'next/navigation'
import type { ReactNode } from 'react'
import { BrandLogo } from '@/components/BrandLogo'
import { adminState } from '@/lib/admin'
import { TwoStep } from './TwoStep'

const PAGES = [
  { title: 'Overview', href: '/admin' },
  { title: 'Checks', href: '/admin/checks' },
  { title: 'Users', href: '/admin/users' },
  { title: 'Problems', href: '/admin/problems' },
]

/**
 * Frame of every admin page. Nothing of a page is rendered before the visitor is
 * known to be an admin with two steps: everyone else gets the site's usual 404.
 * It must stay outside any Suspense boundary, or the 404 would be sent as a 200.
 */
export async function AdminShell({ page, under = page, actions, children }: { page: string; under?: string; actions?: ReactNode; children: ReactNode }) {
  const state = await adminState()
  if (state === 'none') notFound()

  return (
    <div className="flex min-h-svh flex-col">
      <header className="sticky top-0 z-20 border-b border-line bg-canvas/85 backdrop-blur-md">
        <div className="shell flex flex-wrap items-center gap-x-space-lg">
          <div className="flex h-16 items-center gap-space-sm max-md:h-14">
            <BrandLogo href="/" />
            <span className="inline-flex h-5 items-center rounded-sm bg-fg px-1.5 font-mono text-code-sm font-semibold tracking-wider text-canvas">ADMIN</span>
          </div>
          {state === 'ok' && (
            <nav aria-label="Admin" className="-mx-3 max-md:w-full">
              <ul className="flex max-md:justify-between">
                {PAGES.map(({ title, href }) => (
                  <li key={title}>
                    <Link
                      href={href}
                      prefetch={false}
                      aria-current={title === under ? (title === page ? 'page' : 'true') : undefined}
                      className="relative flex h-11 items-center px-3 text-label-md text-muted no-underline transition-colors duration-150 ease-out aria-[current]:text-fg aria-[current]:after:absolute aria-[current]:after:inset-x-3 aria-[current]:after:-bottom-px aria-[current]:after:h-0.5 aria-[current]:after:rounded-full aria-[current]:after:bg-accent md:h-16 can-hover:text-fg"
                    >
                      {title}
                    </Link>
                  </li>
                ))}
              </ul>
            </nav>
          )}
        </div>
      </header>

      <main className="shell flex flex-1 flex-col gap-space-lg py-space-xl">
        {state === 'needs_aal2' ? (
          <TwoStep />
        ) : (
          <>
            <div className="flex flex-col justify-between gap-space-md md:flex-row md:items-center">
              <h1 className="text-headline-xl-mobile text-fg md:text-headline-xl">{page}</h1>
              {actions}
            </div>
            {children}
          </>
        )}
      </main>
    </div>
  )
}
