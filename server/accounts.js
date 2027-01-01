// The test accounts of one Testnet slot, in a configuration folder of their own.
// Not for the first slot, which uses the accounts docker-entrypoint.sh makes.
const { spawn } = require('child_process');
const fsp = require('fs/promises');
const path = require('path');

// The identities the CLI asks for by name (see docker-entrypoint.sh).
const NAMES = ['alice', 'bob', 'carol', 'dave', 'erin', 'frank', 'grace'];
const COMMAND_TIMEOUT_MS = 60 * 1000;

/** What points `stellar`, and so the CLI, at the accounts in `home`. */
function accountsEnv(home) {
  return { XDG_CONFIG_HOME: home, XDG_DATA_HOME: home };
}

/**
 * Makes sure the seven accounts exist in `home` and hold Testnet XLM; rejects
 * when one does not. Safe to repeat. One command at a time, because a check may
 * be running next to it. `command(args)` returns `{ file, args, options }`.
 */
async function prepareAccounts(home, command) {
  await fsp.mkdir(path.join(home, 'stellar'), { recursive: true, mode: 0o700 });

  // No STELLAR_* variable may point these commands at another network.
  const inherited = Object.entries(process.env).filter(([name]) => !name.startsWith('STELLAR_'));
  const env = { ...Object.fromEntries(inherited), ...accountsEnv(home) };

  // Only whether it worked is used: the output can hold key material, so it is
  // never read or logged.
  const succeeds = (args) =>
    new Promise((resolve) => {
      const { file, args: argv, options } = command(args);
      const child = spawn(file, argv, { ...options, env, stdio: 'ignore', timeout: COMMAND_TIMEOUT_MS });
      child.on('error', () => resolve(false));
      child.on('close', (code) => resolve(code === 0));
    });

  for (const name of NAMES) {
    if (!(await succeeds(['keys', 'address', name])) && !(await succeeds(['keys', 'generate', name, '--network', 'testnet']))) {
      throw new Error(`could not create the account ${name}`);
    }
    // Apart from `generate --fund`, which exits 0 even when the funding failed.
    if (!(await succeeds(['keys', 'fund', name, '--network', 'testnet']))) {
      throw new Error(`could not fund the account ${name}`);
    }
  }
}

module.exports = { accountsEnv, prepareAccounts };
