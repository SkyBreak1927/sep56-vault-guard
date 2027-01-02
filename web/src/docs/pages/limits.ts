import { table, text, verified } from '../blocks'
import type { DocsPage } from '../types'

export const limits: DocsPage = {
  slug: 'limits',
  tag: 'Backend',
  title: 'Limits and queue',
  lead: 'Testnet and Mainnet have separate queues. Each run takes a slot, and the server decides how many slots each network has. A request for a check that is already in progress joins it instead of starting another.',
  sections: [
    {
      id: 'limits',
      title: 'Limits',
      blocks: [
        table(
          ['Limit', 'Value', 'Response when exceeded'],
          [
            ['Mainnet runs at once', '1 unless the server sets `MAINNET_SLOTS`', 'Others wait in the Mainnet queue'],
            ['Testnet runs at once', '1 unless the server sets `TESTNET_SLOTS`', 'Others wait in the Testnet queue'],
            ['Calls to the Mainnet RPC', '4 per second over all runs, unless the server sets `MAINNET_RPC_PER_SECOND`', 'Calls wait, so runs take longer'],
            ['Queue length', '5 waiting jobs per slot', '`503` with `error_kind` `queue_full`'],
            ['Active jobs per IP', '1, counting both networks, unless the server sets `VISITORS_PER_ADDRESS`. Joining a check does not count', '`429` with the existing `jobId`'],
            ['Requests to `POST /api/check`', '5 per minute per IP, times `VISITORS_PER_ADDRESS`', '`429`'],
            ['Page views to `POST /api/visit`', '60 per minute per IP, times `VISITORS_PER_ADDRESS`', '`429`'],
            ['Time limit per run', '280 seconds', 'Job ends with an error'],
            ['How long a finished job is kept', '10 minutes from the start of its run, in memory', '`404` afterwards'],
          ],
        ),
        verified('Values are taken from `server/index.js`. A job that waits or runs is not removed by the 10-minute limit. Jobs are not kept across a backend restart.'),
      ],
    },
    {
      id: 'polling',
      title: 'Polling',
      blocks: [
        text(
          'Poll `GET /api/check/:jobId` every few seconds until `status` is `complete` or `error`. While the job waits, `queued` and `position` tell you where it is in the queue of its network. Jobs start in order of arrival. The server gives no waiting time, because it does not know how long the runs ahead will take.',
        ),
      ],
    },
    {
      id: 'recording',
      title: 'What is saved',
      blocks: [
        text(
          'The server can save checks and page views for 12 months. `GET /api/recording` returns `enabled`, which says whether it does. A request to `POST /api/check` is saved only if its body has `recording_notice: true`, which this site sends when it shows the notice beside the button. A call of your own without that field is never saved. The page `/privacy` lists what is saved.',
        ),
      ],
    },
    {
      id: 'joining',
      title: 'Joining a check in progress',
      blocks: [
        text(
          'When a check with the same network, vault, `depositor` and `holder` is already running or waiting, `POST /api/check` returns its `jobId` with `joined: true`, and `started_at` if it has started. Everyone who joins sees the same progress and the same result. This also means that two Testnet runs never use one vault at the same time: each would change the totals the other compares. A finished run is never used again.',
        ),
      ],
    },
  ],
}
