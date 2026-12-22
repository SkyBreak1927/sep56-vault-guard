import { code, optional, param, params, table, text, unverified, verified } from '../blocks'
import type { DocsPage } from '../types'

export const cli: DocsPage = {
  slug: 'cli',
  tag: 'CLI',
  title: 'Running a check',
  lead: 'Command-line options, which test account each check uses, and how long a run takes.',
  sections: [
    {
      id: 'usage',
      title: 'sep56-vault-guard',
      blocks: [
        code(
          'text',
          'terminal',
          'sep56-vault-guard [--vault <CONTRACT_ADDRESS>] [--output text|json|markdown] [--status-file <PATH>]',
          'SIGNATURE',
        ),
        params(
          [
            optional(
              '--vault',
              'string',
              "Contract address of the vault to check (starts with `C`, 56 characters). Defaults to the project's reference vault `CAMDXP2QABDOUMU6F6WPQ5HVKVXCD4MOWPLBZF4KHIBXAD7NT3AGYTNF`.",
            ),
            optional(
              '--output',
              'text | json | markdown',
              'Output format. Default `text`. `json` prints an array for programs. `markdown` prints a report you can save as a `.md` file (since v0.5.0).',
            ),
            optional(
              '--status-file',
              'path',
              'Writes a JSON snapshot that is updated as each check starts and finishes. Reporting only; it never changes a result.',
            ),
            optional('--version', 'flag', 'Prints the version, for example `sep56-vault-guard 0.5.0`.'),
            optional('--help', 'flag', 'Prints usage.'),
          ],
          'PARAMETERS',
        ),
        code(
          'bash',
          'terminal',
          `# Reference vault, text output
./sep56-vault-guard

# A specific vault, JSON output
./sep56-vault-guard --vault <CONTRACT_ADDRESS> --output json

# A specific vault, Markdown report
./sep56-vault-guard --vault <CONTRACT_ADDRESS> --output markdown > report.md

# With a live status file
./sep56-vault-guard --vault <CONTRACT_ADDRESS> --status-file ./status.json`,
          'EXAMPLE',
        ),
      ],
    },
    {
      id: 'mainnet',
      title: 'Mainnet, read-only',
      blocks: [
        text(
          'With `--network mainnet` nothing is signed for Mainnet and nothing is sent to it. The vault is read, and `deposit`, `mint`, `withdraw` and `redeem` are simulated with `--send=no`. No option changes this, and the tool never asks for a secret key.',
        ),
        unverified('This mode is not in the v0.5.0 binaries. Until the next release, build from source.'),
        code(
          'bash',
          'terminal',
          `./sep56-vault-guard \\
  --network mainnet \\
  --rpc-url <YOUR_MAINNET_RPC_URL> \\
  --vault <CONTRACT_ADDRESS> \\
  --source-address <G_ADDRESS> \\
  --depositor <G_ADDRESS> \\
  --holder <G_ADDRESS>`,
          'EXAMPLE',
        ),
        params(
          [
            param('--network mainnet', 'flag', 'Read-only run on Mainnet. `--vault` must be given.'),
            optional('--rpc-url', 'url', 'The Mainnet RPC endpoint. Without it, the environment variable `AEGIS_MAINNET_RPC_URL` is used. One of the two is needed; there is no built-in endpoint.'),
            param('--source-address', 'G… address', 'The public key that simulations name as their source.'),
            optional('--depositor', 'G… address', "A public key that holds the vault's underlying asset, for `deposit` and `mint`."),
            optional('--holder', 'G… address', 'A public key that holds shares of the vault, for `withdraw` and `redeem`.'),
            optional('--skip-security-copy', 'flag', 'Leave out the 4 security checks. They become `NOT_APPLICABLE`.'),
          ],
          'PARAMETERS',
        ),
        text(
          'The addresses must not belong to an identity stored in your Stellar CLI. Without `--depositor` or `--holder`, the two checks that need it end as `INCONCLUSIVE` with `missing_input`.',
        ),
        text(
          "Without `--skip-security-copy`, the 4 security checks run on a Testnet copy of the vault's code, paid with Testnet XLM from your test identities. Nothing of that touches Mainnet.",
        ),
        text('`--read-only` gives the same mode for a Testnet vault.'),
      ],
    },
    {
      id: 'accounts',
      title: 'Which account each check uses',
      blocks: [
        text(
          'In a normal Testnet run, the 7 conformance checks run one after another on the target vault. The 4 security checks run at the same time as each other and as the conformance sequence, so each has its own account.',
        ),
        table(
          ['Account', 'Check'],
          [
            ['`alice`', 'all 7 conformance checks (on the target vault)'],
            ['`grace`, `bob`', '`donation_attack` (attacker, victim)'],
            ['`carol`', '`overflow_protection`'],
            ['`dave`', '`rounding_direction`'],
            ['`erin`, `frank`', '`access_control_probing` (owner, operator)'],
          ],
        ),
      ],
    },
    {
      id: 'timing',
      title: 'Run time and network',
      blocks: [
        text(
          'A run usually takes about a minute, sometimes longer. Every chain interaction calls `stellar contract invoke` or `stellar contract deploy`.',
        ),
        verified('Testnet is the default network. Every `stellar` command passes one gate (`cli/src/net.rs`), which lets only reads and `--send=no` simulations through to Mainnet.'),
        text(
          'Do not run two checks at the same time with the same identities: transactions from one account race on sequence numbers, and the failures would be about the collision, not about the vault.',
        ),
      ],
    },
  ],
}
