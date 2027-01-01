// Loaded with `node -r` before index.js: the stall guard (30 s past the CLI's
// time limit) fires 1 s past it instead. Every other timeout keeps its length.
const guard = Number(process.env.CHECK_TIMEOUT_MS) + 30000;
const realTimeout = global.setTimeout;
global.setTimeout = (fn, ms, ...rest) => realTimeout(fn, ms === guard ? ms - 29000 : ms, ...rest);
