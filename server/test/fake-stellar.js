// A stand-in for the Stellar CLI's `keys` commands, for the accounts of the
// second Testnet slot. An account is an empty file in the configuration folder;
// funding fails while the file named by FAKE_FRIENDBOT_DOWN exists.
const fs = require('fs');
const path = require('path');

const [, command, name] = process.argv.slice(2);
const home = process.env.XDG_CONFIG_HOME;
if (!home) process.exit(70);
fs.appendFileSync(process.env.FAKE_STELLAR_LOG, `${command} ${name}\n`);

const account = path.join(home, 'stellar', name);
if (command === 'generate') fs.writeFileSync(account, '');
else if (command === 'fund') process.exit(fs.existsSync(process.env.FAKE_FRIENDBOT_DOWN) ? 1 : 0);
else process.exit(fs.existsSync(account) ? 0 : 1);
