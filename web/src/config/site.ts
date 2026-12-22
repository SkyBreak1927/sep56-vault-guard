/**
 * Destinations used by the header, hero, sections and footer.
 *
 * In-page anchors default to section ids on this page. External URLs default
 * to the destinations given in the landing-page brief and can be overridden
 * through environment variables (`NEXT_PUBLIC_*`, see `.env.example`); a link
 * with no destination renders as an inert placeholder, never an invented URL.
 */
const optional = (value: string | undefined) => (value && value.trim() ? value.trim() : undefined)

const REPO_URL = 'https://github.com/SkyBreak1927/sep56-vault-guard'

export interface NavLink {
  label: string
  href: string | undefined
  /** Third-party destination (marked with ↗ in the footer). */
  offsite?: boolean
}

export const siteLinks = {
  whyItMatters: optional(process.env.NEXT_PUBLIC_LINK_WHY_IT_MATTERS) ?? '#why-it-matters',
  tryIt: optional(process.env.NEXT_PUBLIC_LINK_TRY_IT) ?? '#try-it',
  integrate: '#integrate',
  github: optional(process.env.NEXT_PUBLIC_GITHUB_URL) ?? REPO_URL,
  sep56Spec:
    optional(process.env.NEXT_PUBLIC_SEP56_SPEC_URL) ??
    'https://github.com/stellar/stellar-protocol/blob/master/ecosystem/sep-0056.md',
  runChecks: optional(process.env.NEXT_PUBLIC_RUN_CHECKS_URL) ?? '#try-it',
  sep41Spec:
    optional(process.env.NEXT_PUBLIC_SEP41_SPEC_URL) ??
    'https://github.com/stellar/stellar-protocol/blob/master/ecosystem/sep-0041.md',
  // The /docs site in this app; a plain <a>, so it carries the basePath itself.
  docs: optional(process.env.NEXT_PUBLIC_DOCS_URL) ?? `${process.env.NEXT_PUBLIC_BASE_PATH ?? ''}/docs`,
  x: 'https://x.com/Aegis_Vault',
  youtube: 'https://www.youtube.com/@Aegis_Vault',
  /** The own-vault form with Mainnet chosen; RunForm gives its form this id and reads the hash. */
  checkMainnet: '#check-mainnet',
  /** Docs page: what each check does on Testnet and on Mainnet. */
  coverage: `${process.env.NEXT_PUBLIC_BASE_PATH ?? ''}/docs/coverage`,
  /**
   * Walkthrough video beside "Just exploring?", served from public/ (a plain path,
   * so it needs the basePath prefix). The original HEVC recording, remuxed with
   * faststart so playback can begin before the whole file has downloaded.
   */
  walkthroughVideo: `${process.env.NEXT_PUBLIC_BASE_PATH ?? ''}/aegis-vault-walkthrough-demo.mp4`,
  /** Running time shown on the walkthrough poster; update it with the video. */
  walkthroughLength: '3:55',
  /** YouTube walkthrough for "Already have a vault?"; hidden until set. */
  checkVideo: optional(process.env.NEXT_PUBLIC_CHECK_VIDEO_URL),
} as const

/** Files in the GitHub repository. */
const repoPath = (path: string) => `${siteLinks.github.replace(/\/$/, '')}/${path}`

/**
 * Prebuilt CLI binaries (see .github/workflows/release.yml). `releases/latest/download/`
 * always resolves to the newest release; each package has a `.sha256` beside it.
 */
const latestAsset = (file: string) => repoPath(`releases/latest/download/${file}`)

export const downloads = {
  windows: latestAsset('sep56-vault-guard-windows-x86_64.zip'),
  linux: latestAsset('sep56-vault-guard-linux-x86_64.tar.gz'),
  macos: latestAsset('sep56-vault-guard-macos-universal.tar.gz'),
}

/** README section the Build from Source card points to. */
export const buildGuide = repoPath('blob/main/README.md#build-from-source')

export const footerNav: { title: string; links: NavLink[] }[] = [
  {
    title: 'Protocol standards',
    links: [
      { label: 'SEP-0056 Specification', href: siteLinks.sep56Spec, offsite: true },
      { label: 'SEP-0041 Token Interface', href: siteLinks.sep41Spec, offsite: true },
    ],
  },
  {
    title: 'Security & checking',
    links: [
      { label: 'Findings & scope', href: repoPath('blob/main/SECURITY.md') },
      { label: 'Docs', href: siteLinks.docs },
    ],
  },
]

/**
 * Where the home page offers the Mainnet read-only run: 'section' (option 1, below the hero)
 * or 'hero' (option 2). Temporary: keep one option and remove this switch after the choice.
 */
export const homeMainnet: 'section' | 'hero' = process.env.NEXT_PUBLIC_HOME_MAINNET === 'hero' ? 'hero' : 'section'

export const primaryNav: NavLink[] = [
  { label: 'Why', href: siteLinks.whyItMatters },
  { label: 'Try Now', href: siteLinks.tryIt },
  { label: 'Integrate', href: siteLinks.integrate },
]
