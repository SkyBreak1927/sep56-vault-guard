import { ArrowRightIcon } from '@/components/Icons'
import { siteLinks } from '@/config/site'

/** Opens the run form with Mainnet already chosen (RunForm reads the hash). */
export function MainnetCta({ className }: { className: string }) {
  return (
    <a href={siteLinks.checkMainnet} className={className}>
      Check a Mainnet vault
      <ArrowRightIcon className="size-4" />
    </a>
  )
}
