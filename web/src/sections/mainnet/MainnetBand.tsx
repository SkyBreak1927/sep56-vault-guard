import { InlineText } from '@/sections/docs/InlineText'
import { SectionEyebrow, SectionHeadline } from '@/components/Section'
import { accentOutlineButton, panel } from '@/components/styles'
import { siteLinks } from '@/config/site'
import { MainnetCta } from './MainnetCta'

/** What happens to each group of checks in a Mainnet run started here (see /docs/coverage). */
const ROWS = [
  { how: 'Read', what: '`total_assets`, `convert_to_shares`, `convert_to_assets`' },
  { how: 'Simulated', what: '`deposit`, `mint`, `withdraw`, `redeem`' },
  { how: 'Not run here', what: 'The four security checks. The CLI can run them on a Testnet copy.' },
]

/** The Mainnet read-only run, as a section of its own below the hero. */
export function MainnetBand() {
  return (
    <section id="mainnet" aria-labelledby="mainnet-title" className="shell section-gap">
      <div className={`${panel} grid grid-cols-1 gap-space-lg p-space-lg lg:grid-cols-2 lg:items-center lg:gap-space-xl lg:p-margin`}>
        <div className="flex flex-col gap-space-lg">
          <div className="flex flex-col gap-space-sm">
            <SectionEyebrow>Mainnet, read-only</SectionEyebrow>
            <SectionHeadline id="mainnet-title">Vault already on Mainnet?</SectionHeadline>
            <p className="max-w-prose text-body-lg text-pretty text-muted">
              Check it without a transaction and without a secret key. The vault is not changed.
            </p>
          </div>
          <div className="flex flex-wrap items-center gap-x-space-lg gap-y-space-sm">
            <MainnetCta className={`${accentOutlineButton} h-11 px-5 max-md:w-full`} />
            <a
              href={siteLinks.coverage}
              className="inline-flex min-h-11 items-center text-body-md text-accent underline decoration-accent/40 underline-offset-4 transition-colors duration-150 ease-out hover:text-accent-hover hover:decoration-accent-hover"
            >
              See the coverage table
            </a>
          </div>
        </div>

        <dl className="divide-y divide-line-row border-line max-lg:border-t lg:border-l lg:pl-space-xl">
          {ROWS.map(({ how, what }) => (
            <div key={how} className="flex flex-col gap-space-xs py-space-md md:flex-row md:gap-space-md">
              <dt className="text-label-md font-semibold text-fg md:w-28 md:flex-none md:pt-0.5">{how}</dt>
              <dd className="text-body-md leading-6 text-pretty text-muted">
                <InlineText text={what} />
              </dd>
            </div>
          ))}
        </dl>
      </div>
    </section>
  )
}
