// The queue of one network: the jobs that wait, and the slots they run in. It
// only decides what may run next; starting and ending runs is up to index.js.

// Jobs that may wait per usable slot, so a longer queue never means a longer wait.
const WAITING_PER_SLOT = 5;

/** `slots` are `{ id, ready, env }`; a slot that is not ready is never given a job. */
function createLane(slots) {
  const waiting = [];
  for (const slot of slots) slot.job = null;
  const freeSlot = () => slots.find((slot) => slot.ready && !slot.job);

  return {
    /** Every job that has not ended: the running ones, then the waiting ones in order of arrival. */
    jobs() {
      return [...slots.map((slot) => slot.job).filter(Boolean), ...waiting];
    },

    isFull() {
      return !freeSlot() && waiting.length >= WAITING_PER_SLOT * Math.max(1, slots.filter((slot) => slot.ready).length);
    },

    add(job) {
      waiting.push(job);
    },

    /** Gives a free slot to the job that waits longest, and returns `{ slot, job }`; null when nothing can start. */
    next() {
      const slot = freeSlot();
      if (!slot || waiting.length === 0) return null;
      slot.job = waiting.shift();
      return { slot, job: slot.job };
    },

    release(slot) {
      slot.job = null;
    },

    /** Where a waiting job is, counted from 1, and why it waits; null when it is not waiting. */
    place(jobId) {
      const at = waiting.findIndex((job) => job.jobId === jobId);
      return at < 0 ? null : { position: at + 1, wait_reason: 'slots_full' };
    },
  };
}

module.exports = { createLane, WAITING_PER_SLOT };
