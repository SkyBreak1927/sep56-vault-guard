// The rules of one lane (queue.js), without a server.
const { test } = require('node:test');
const assert = require('node:assert/strict');
const { createLane, WAITING_PER_SLOT } = require('../queue.js');

const slot = (id, ready = true) => ({ id, ready });
/** Queues jobs with these ids. */
const add = (lane, ...ids) => ids.forEach((jobId) => lane.add({ jobId }));
/** Starts everything that can start; returns the runs. */
function startAll(lane) {
  const runs = [];
  for (let run = lane.next(); run; run = lane.next()) runs.push(run);
  return runs;
}
const ids = (jobs) => jobs.map((job) => job.jobId);

for (const count of [1, 2, 10]) {
  test(`${count} slot(s): that many run at once, in order of arrival`, () => {
    const lane = createLane(Array.from({ length: count }, (_, i) => slot(i + 1)));
    const all = Array.from({ length: 25 }, (_, i) => `job-${i}`);
    add(lane, ...all);
    const order = [];
    for (let going = startAll(lane); going.length > 0; going = [...going.slice(1), ...startAll(lane)]) {
      assert.ok(going.length <= count);
      order.push(going[0].job.jobId);
      lane.release(going[0].slot);
    }
    assert.deepEqual(order, all);
  });
}

test('a waiting job has a place and a reason; a running or unknown one has none', () => {
  const lane = createLane([slot(1)]);
  add(lane, 'a', 'b', 'c');
  startAll(lane);
  assert.equal(lane.place('a'), null);
  assert.deepEqual(lane.place('c'), { position: 2, wait_reason: 'slots_full' });
  assert.equal(lane.place('nobody'), null);
  assert.deepEqual(ids(lane.jobs()), ['a', 'b', 'c']);
});

test('five jobs may wait per open slot, and one that can start at once is never refused', () => {
  const lane = createLane([slot(1), slot(2)]);
  add(lane, 'a');
  startAll(lane);
  assert.equal(lane.isFull(), false);
  add(lane, 'b');
  startAll(lane);
  for (let i = 0; i < 2 * WAITING_PER_SLOT; i += 1) {
    assert.equal(lane.isFull(), false);
    add(lane, `w${i}`);
  }
  assert.equal(lane.isFull(), true);
});

test('a slot that is not ready takes no job and adds no places', () => {
  const second = slot(2, false);
  const lane = createLane([slot(1), second]);
  add(lane, 'a', 'b', 'c', 'd', 'e', 'f');
  assert.deepEqual(startAll(lane).map((run) => run.slot.id), [1]);
  assert.equal(lane.isFull(), true);
  second.ready = true;
  assert.deepEqual(startAll(lane).map((run) => run.job.jobId), ['b']);
  assert.equal(lane.isFull(), false);
});
