// Shared by the server tests: the fake CLI's wrapper and vault addresses.
const fs = require('fs');
const path = require('path');
const { encodeAddress } = require('../input.js');

// A wrapper the server can start directly: a .cmd on Windows, a shell script
// elsewhere. Written to a temporary folder so no executable bit is needed in git.
function writeWrapper(dir) {
  const fake = path.join(__dirname, 'fake-cli.js');
  if (process.platform === 'win32') {
    const file = path.join(dir, 'fake-cli.cmd');
    fs.writeFileSync(file, `@"${process.execPath}" "${fake}" %*\r\n`);
    return file;
  }
  const file = path.join(dir, 'fake-cli.sh');
  fs.writeFileSync(file, `#!/bin/sh\nexec "${process.execPath}" "${fake}" "$@"\n`, { mode: 0o755 });
  return file;
}

// A contract address with a correct checksum that tells the fake CLI what to do.
const BASE32 = 'ABCDEFGHIJKLMNOPQRSTUVWXYZ234567';
function vaultFor(scenario) {
  const text = `CA${scenario}`.padEnd(56, 'A');
  const bits = [...text].map((c) => BASE32.indexOf(c).toString(2).padStart(5, '0')).join('');
  const bytes = Buffer.from(bits.match(/.{8}/g).map((b) => parseInt(b, 2)));
  return encodeAddress('C', bytes.subarray(1, 33));
}

module.exports = { writeWrapper, vaultFor };
