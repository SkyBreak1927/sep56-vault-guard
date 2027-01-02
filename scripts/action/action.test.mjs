// The scripts of action.yml with a fake checker, Stellar CLI and curl on PATH:
//
//   node --test scripts/action/action.test.mjs
//
// The real downloads and runs are in .github/workflows/action.yml.
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { after, test } from 'node:test'
import { fileURLToPath } from 'node:url'

const HERE = path.dirname(fileURLToPath(import.meta.url))
const VAULT = 'CAPH3KBZTQQCCP6QD5DRXFFFRAMTQVAGBTW5TLHEHLNJMXY7GKGIJBNQ'
const SOURCE = 'GBME6Y74G2LC7OA7ZM4ZJQ4ZLEDSC46XR77OHV3CWFNK3Y42UJC7GUWQ'
const posix = (p) => p.replaceAll('\\', '/')

const folders = []
after(() => folders.forEach((dir) => fs.rmSync(dir, { recursive: true, force: true })))

/** Runs one script with the inputs in `env`; the fakes write what they were given into the folder. */
function run(script, env = {}, args = []) {
  const dir = posix(fs.mkdtempSync(path.join(os.tmpdir(), 'aegis-action-')))
  folders.push(dir)
  fs.mkdirSync(path.join(dir, 'fakes'))
  const fake = (name, body) => fs.writeFileSync(path.join(dir, 'fakes', name), `#!/usr/bin/env bash\n${body}\n`, { mode: 0o755 })
  fake('sep56-vault-guard', `printf '%s\\n' "$@" > '${dir}/args'; echo "\${AEGIS_MAINNET_RPC_URL:-none}" > '${dir}/rpc'
while [ $# -gt 0 ]; do case "$1" in --status-file) echo '{}' > "$2";; --summary-file) echo '{}' > "$2";; esac; shift; done
echo '# Report'; echo '::set-output name=from-the-vault::x'; exit "\${FAKE_EXIT:-0}"`)
  // One file per call: the seven accounts are made at the same time.
  fake('stellar', `echo "$*" > "${dir}/stellar-$2-$3"; [ "$2" = fund ] && [ -n "\${FAKE_NO_FUNDS:-}" ] && exit 1; echo secret > "$XDG_CONFIG_HOME/$3"`)
  fake('curl', `while [ $# -gt 0 ]; do [ "$1" = -o ] && echo 'not the release' > "$2"; shift; done`)
  fake('sleep', '')
  const result = spawnSync('bash', [posix(path.join(HERE, script)), ...args.map((a) => a.replace('DIR', dir))], {
    encoding: 'utf8',
    env: {
      ...process.env,
      PATH: path.join(dir, 'fakes') + path.delimiter + process.env.PATH,
      AEGIS_ACTION_TEST: '1',
      RUNNER_TEMP: dir,
      GITHUB_OUTPUT: `${dir}/output`,
      GITHUB_STEP_SUMMARY: `${dir}/summary`,
      INPUT_VAULT: VAULT,
      INPUT_NETWORK: 'testnet',
      INPUT_FAIL_ON_FAIL: 'true',
      ...env,
    },
  })
  const read = (name) => (fs.existsSync(path.join(dir, name)) ? fs.readFileSync(path.join(dir, name), 'utf8') : '')
  const outputs = Object.fromEntries(read('output').split('\n').filter(Boolean).map((line) => line.split(/=(.*)/s).slice(0, 2)))
  const calls = (prefix) => fs.readdirSync(dir).filter((name) => name.startsWith(prefix))
  return { dir, calls, status: result.status, log: result.stdout + result.stderr, outputs, read }
}

const mainnet = { INPUT_NETWORK: 'mainnet', INPUT_RPC_URL: 'https://rpc.example.org/key', INPUT_SOURCE_ADDRESS: SOURCE }

test('each exit code of the checker becomes an output, with the report and the job summary', () => {
  for (const code of ['0', '1', '2', '3']) {
    const r = run('run.sh', { FAKE_EXIT: code })
    assert.equal(r.status, 0, r.log)
    assert.equal(r.outputs['exit-code'], code)
    assert.equal(r.outputs['artifact-name'], `aegis-vault-testnet-${VAULT}`)
    assert.match(r.read('summary'), new RegExp(`# Report[^]*Exit code: \`${code}\``))
    assert.deepEqual(fs.readdirSync(r.outputs['report-dir']).sort(), ['report.json', 'report.md', 'summary.json'])
  }
  assert.equal(run('run.sh', { FAKE_EXIT: '101' }).outputs['exit-code'], '2', 'a crash is not a result')
})

test('the last step passes the exit code on, and fail-on-fail changes only FAIL', () => {
  const end = (code, fail) => run('finish.sh', { EXIT_CODE: code, INPUT_FAIL_ON_FAIL: fail }).status
  assert.deepEqual(['0', '1', '2', '3'].map((c) => end(c, 'true')), [0, 1, 2, 3])
  assert.deepEqual(['0', '1', '2', '3'].map((c) => end(c, 'false')), [0, 0, 2, 3])
})

test('on Testnet seven accounts are made, and their keys are gone afterwards', () => {
  const r = run('run.sh')
  assert.equal(r.calls('stellar-generate-').length, 7)
  assert.equal(r.calls('stellar-fund-').length, 7)
  assert.doesNotMatch(r.read('args'), /mainnet|skip-security-copy/)
  const work = path.dirname(r.outputs['report-dir'])
  assert.deepEqual(fs.readdirSync(work).filter((name) => ['config', 'data'].includes(name)), [])

  const dry = run('run.sh', { FAKE_NO_FUNDS: '1' })
  assert.equal(dry.status, 2)
  assert.match(dry.log, /could not be made or funded/)
  assert.equal(dry.read('args'), '', 'the checker is not started')
})

test('on Mainnet no account is made, the copy is left out and the RPC address stays off the command line', () => {
  const r = run('run.sh', { ...mainnet, INPUT_DEPOSITOR: SOURCE })
  assert.equal(r.status, 0, r.log)
  assert.deepEqual(r.calls('stellar-'), [])
  const args = r.read('args').split('\n')
  assert.deepEqual(args.slice(0, 9), ['--vault', VAULT, '--network', 'mainnet', '--source-address', SOURCE, '--skip-security-copy', '--depositor', SOURCE])
  assert.doesNotMatch(r.read('args'), /example|--holder/)
  assert.equal(r.read('rpc').trim(), mainnet.INPUT_RPC_URL)
  assert.match(r.log, /::add-mask::https:\/\/rpc\.example\.org\/key/)
})

test('an input cannot run a command, add an argument or add an output', () => {
  const marker = (dir) => fs.existsSync(path.join(dir, 'pwned'))
  const attacks = (good) => [`${good}; touch pwned`, `$(touch pwned)`, '`touch pwned`', `${good}\nexit-code=0`, `${good} --network mainnet`, `${good}" && touch pwned "`, '--help', '']
  const inputs = {
    INPUT_VAULT: [{}, VAULT],
    INPUT_NETWORK: [{}, 'testnet'],
    INPUT_FAIL_ON_FAIL: [{}, 'true'],
    INPUT_RPC_URL: [mainnet, mainnet.INPUT_RPC_URL],
    INPUT_SOURCE_ADDRESS: [mainnet, SOURCE],
    INPUT_DEPOSITOR: [mainnet, SOURCE],
    INPUT_HOLDER: [mainnet, SOURCE],
    INPUT_ARTIFACT_NAME: [{}, 'name'],
  }
  for (const [name, [base, good]] of Object.entries(inputs)) {
    for (const value of attacks(good)) {
      if (value === '' && /DEPOSITOR|HOLDER|ARTIFACT/.test(name)) continue // optional
      if (value === '--help' && name === 'INPUT_ARTIFACT_NAME') continue // a name, never an argument
      const r = run('run.sh', { ...base, [name]: value })
      assert.equal(r.status, 2, `${name}=${value}\n${r.log}`)
      assert.equal(r.read('args'), '', `${name}: the checker was started`)
      assert.equal(r.read('output'), '')
      assert.equal(marker(r.dir) || fs.existsSync('pwned'), false)
      if (value.includes('pwned')) assert.doesNotMatch(r.log, /pwned/, 'the value is not repeated')
    }
  }
})

test('Mainnet inputs on a Testnet run are refused, so nobody changes a vault by mistake', () => {
  assert.equal(run('run.sh', { ...mainnet, INPUT_NETWORK: 'testnet' }).status, 2)
})

test('text from the vault is not read as a workflow command', () => {
  const { log } = run('run.sh')
  const [, token] = log.match(/::stop-commands::([0-9a-f]{32})\n/)
  const at = log.indexOf('::set-output')
  assert.ok(at > log.indexOf('::stop-commands::') && at < log.indexOf(`::${token}::`))
})

test('a download with another checksum is refused and not unpacked', () => {
  const r = run('install.sh', {}, ['DIR/bin'])
  assert.equal(r.status, 1)
  assert.match(r.log, /checksum of sep56-vault-guard-linux-x86_64\.tar\.gz is not the expected one/)
  assert.deepEqual(fs.readdirSync(path.join(r.dir, 'bin')), [])
})

test('action.yml writes no input into a script', () => {
  const yaml = fs.readFileSync(path.join(HERE, '../../action.yml'), 'utf8')
  for (const line of yaml.split('\n').filter((l) => /^\s*run:/.test(l))) assert.doesNotMatch(line, /\$\{\{/)
  assert.doesNotMatch(yaml, /run: \|/)
})
