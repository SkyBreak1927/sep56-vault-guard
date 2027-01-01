import { list, text, unverified, verified } from '../blocks'
import type { DocsPage } from '../types'

/** One row per check, in the fixed check order. Source: docs/sow2/coverage-matrix.md; a test compares the two. */
const READ = 'Read'
const RUNS = 'Runs, changes the vault'
const SIMULATED = 'Simulated'
const COPY = 'Temporary copy'
const CLI_COPY = 'CLI only: Testnet copy'

const ROWS: string[][] = [
  ['`total_assets`', READ, READ, 'Reads the value from the vault.'],
  ['`deposit`', RUNS, SIMULATED, 'Testnet: a real transaction. Mainnet: needs the depositor address.'],
  ['`mint`', RUNS, SIMULATED, 'Testnet: a real transaction. Mainnet: needs the depositor address.'],
  ['`withdraw`', RUNS, SIMULATED, 'Testnet: a real transaction. Mainnet: needs the holder address.'],
  ['`redeem`', RUNS, SIMULATED, 'Testnet: a real transaction. Mainnet: needs the holder address.'],
  ['`convert_to_shares`', READ, READ, 'Reads a conversion from the vault.'],
  ['`convert_to_assets`', READ, READ, 'Reads a conversion from the vault.'],
  ['`donation_attack`', COPY, CLI_COPY, 'Runs one donation scenario on the copy.'],
  ['`overflow_protection`', COPY, CLI_COPY, 'Tries an extreme deposit on the copy.'],
  ['`rounding_direction`', COPY, CLI_COPY, 'Compares rounding at one ratio on the copy.'],
  ['`access_control_probing`', COPY, CLI_COPY, 'Tries withdrawals without enough approval on the copy.'],
]

export const coverage: DocsPage = {
  slug: 'coverage',
  tag: 'Checks',
  title: 'Coverage table',
  lead: 'The tool checks 7 core SEP-56 functions and four basic security risks. This page shows how each check runs on Testnet and on Mainnet.',
  sections: [
    {
      id: 'checks-by-network',
      title: 'The 11 checks by network',
      blocks: [
        { type: 'table', stack: true, head: ['Check', 'Testnet', 'Mainnet read-only', 'How it runs'], rows: ROWS },
        text(
          'The CLI option `--read-only` gives a Testnet vault the Mainnet column for the first seven checks; the four security checks still run on a temporary copy.',
        ),
      ],
    },
    {
      id: 'words',
      title: 'What the words mean',
      blocks: [
        list(
          'Read: a call to a function that only reads the vault.',
          "Runs, changes the vault: a real Testnet transaction to the vault you enter, paid with Testnet funds. It changes that vault's state.",
          'Simulated: the call runs with `--send=no` against the current ledger. Nothing is signed, sent or written.',
          'Temporary copy: a new contract with the same code is deployed on Testnet, and the scenario runs on that copy. The vault itself is only read.',
          "CLI only, Testnet copy: the web app does not run these four checks for a Mainnet vault. The CLI can run them on a Testnet copy of the vault's code, with Testnet XLM as the asset. The result applies to the copy, not to the Mainnet vault.",
        ),
      ],
    },
    {
      id: 'mainnet-addresses',
      title: 'Addresses for a Mainnet run',
      blocks: [
        text(
          'Both are optional and public (`G…`). The depositor holds the underlying asset; the holder holds shares of the vault. Without them, the checks that need them end as `INCONCLUSIVE`. Never enter a secret key.',
        ),
      ],
    },
    {
      id: 'limits',
      title: 'What is not covered',
      blocks: [
        list(
          'Signatures are not checked in a simulation: one that works does not show that the signed call would be accepted.',
          'Changes of `total_assets` and `total_supply` are compared only in a normal Testnet run.',
          'Events are not checked on any network.',
          'The `max_*` functions are checked only as a lower bound.',
        ),
        verified('On Testnet, simulated and real results were equal for 24 of 24 transactions on 6 vaults. That says nothing about Mainnet.'),
        verified("One Mainnet vault has been checked to the end: the project's own demo vault, on 31 December 2026, from the CLI (10 PASS, 1 FAIL)."),
        unverified('No Mainnet vault of another team has been checked yet.'),
        text(
          'A result describes the scenarios that were run. It is not a statement that a vault is safe or correct. The full matrix with links to the code is `docs/sow2/coverage-matrix.md` in the repository.',
        ),
      ],
    },
  ],
}
