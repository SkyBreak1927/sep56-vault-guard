import type { Metadata } from 'next'
import Link from 'next/link'
import type { ReactNode } from 'react'
import { PageAmbience } from '@/components/Ambience'
import { BrandLogo } from '@/components/BrandLogo'
import { secondaryButton } from '@/components/styles'
import { SiteFooter } from '@/sections/footer/SiteFooter'
import { RecordingStatus } from '@/sections/privacy/RecordingStatus'
import { YourData } from '@/sections/privacy/YourData'

export const metadata: Metadata = {
  title: 'Privacy · Aegis Vault',
  description: 'What Aegis Vault records, why, who can see it, how long it is kept, and how to have it deleted.',
}

/** How to reach the team. Filled in by the owner before recording is switched on. */
const CONTACT = '[KONTAK: diisi Pandebu]'

function Part({ id, title, children }: { id?: string; title: string; children: ReactNode }) {
  return (
    <section id={id} className="flex scroll-mt-space-xl flex-col gap-space-md">
      <h2 className="text-headline-lg-mobile text-balance text-fg md:text-headline-lg">{title}</h2>
      <div className="flex flex-col gap-space-md text-body-md text-pretty text-muted md:text-body-lg">{children}</div>
    </section>
  )
}

const List = ({ children }: { children: ReactNode }) => (
  <ul className="flex list-disc flex-col gap-space-sm pl-space-lg marker:text-subtle">{children}</ul>
)

const Strong = ({ children }: { children: ReactNode }) => <strong className="font-medium text-fg">{children}</strong>

export default function PrivacyPage() {
  return (
    <div className="relative isolate overflow-clip">
      <PageAmbience />
      <header className="shell flex h-16 items-center justify-between gap-space-md">
        <BrandLogo href="/" />
        <Link href="/#try-it" className={`${secondaryButton} pointer-coarse:h-11`}>
          Run a check
        </Link>
      </header>

      <main className="shell py-space-xl">
        <article className="mx-auto flex max-w-2xl flex-col gap-space-xl">
          <div className="flex flex-col gap-space-md">
            <h1 className="text-headline-xl-mobile text-balance text-fg md:text-headline-xl">Privacy</h1>
            <p className="text-body-md text-pretty text-muted md:text-body-lg">
              Aegis Vault saves the checks people run and counts page views, so the team can see how the tool is used and what
              goes wrong. This page says what is saved, who can see it, and how to have it deleted.
            </p>
            <RecordingStatus />
          </div>

          <Part title="What is saved when you run a check">
            <List>
              <li>The vault address, the network, and when the check started and ended.</li>
              <li>The full report, and the version of the tool that made it. A report can contain public Stellar addresses you entered.</li>
              <li>How the check ended, also when it failed, took too long or was refused because the queue was full.</li>
              <li>Your account, only if you are signed in.</li>
            </List>
            <p>
              Never paste a secret key. The form refuses anything that looks like one, and it is not saved. Testnet checks also
              send transactions, which are public on the network itself.
            </p>
          </Part>

          <Part title="What is saved when you open a page">
            <List>
              <li>Which page, when, and how long it was in view.</li>
              <li>A random number that lives in this browser tab and is gone when you close it. It links the pages and checks of one visit.</li>
              <li>The kind of device (phone, tablet or desktop), the country, and the site you came from, without the exact page.</li>
            </List>
            <p>
              <Strong>Not saved:</Strong> your IP address, the details of your browser, anything after a “?” in an address, or a
              cookie for counting visits. If your browser sends Do Not Track or Global Privacy Control, your page views are not
              saved and your checks are not linked to a visit.
            </p>
          </Part>

          <Part title="If you have an account">
            <p>
              Signing in stores your email address and, with Google or GitHub, the name and picture they share. A cookie keeps you
              signed in. You do not need an account to run checks.
            </p>
          </Part>

          <Part title="What it is used for">
            <p>To see which checks fail and why, to fix problems, and to learn how many people use the tool. It is not sold and not used for advertising.</p>
          </Part>

          <Part title="Who can see it">
            <p>
              Members of the Aegis Vault team who have admin access and sign in with a second step. Each time one of them opens a
              saved report, that is logged. The data is stored with Supabase. The site runs on Vercel and the checker on Render;
              like every host, they see your IP address when your browser connects to them.
            </p>
          </Part>

          <Part title="How long it is kept">
            <p>
              12 months, then it is deleted automatically. After that only totals per day are left, such as the number of checks,
              and they cannot be traced to anyone.
            </p>
          </Part>

          <Part id="your-data" title="Your data">
            <YourData />
          </Part>

          <Part title="Ask for deletion">
            <p>
              To have your account deleted, or a check you ran without signing in, write to <Strong>{CONTACT}</Strong>. For a check
              without an account, give the vault address and the date, because there is nothing else to find it by.
            </p>
          </Part>
        </article>
      </main>
      <SiteFooter />
    </div>
  )
}
