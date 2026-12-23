// Loaded with `node -r` before index.js, so the server itself needs no test
// hook: Date.now() runs TEST_CLOCK_SCALE times as fast, and intervals of a
// minute or more fire that much sooner. Timeouts keep their real length.
const scale = Number(process.env.TEST_CLOCK_SCALE);
const realNow = Date.now;
const start = realNow();
Date.now = () => start + (realNow() - start) * scale;
const realInterval = global.setInterval;
global.setInterval = (fn, ms, ...rest) => realInterval(fn, ms >= 60000 ? ms / scale : ms, ...rest);
