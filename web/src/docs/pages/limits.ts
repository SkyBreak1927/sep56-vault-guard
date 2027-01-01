import { table, text, verified } from '../blocks'
import type { DocsPage } from '../types'

export const limits: DocsPage = {
  slug: 'limits',
  tag: 'Backend',
  title: 'Limits and queue',
  lead: 'Testnet and Mainnet have separate queues, and each runs one check at a time. Testnet runs share the same seven accounts, so they cannot overlap. Mainnet runs do not use those accounts and do not wait for Testnet runs.',
  sections: [
    {
      id: 'limits',
      title: 'Limits',
      blocks: [
        table(
          ['Limit', 'Value', 'Response when exceeded'],
          [
            ['Checks running at once', '1 per network', 'Others wait in the queue of their network'],
            ['Queue length', '5 waiting jobs per network', '`503`'],
            ['Active jobs per IP', '1, counting both networks', '`429` with the existing `jobId`'],
            ['Requests to `POST /api/check`', '5 per minute per IP', '`429`'],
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
          'Poll `GET /api/check/:jobId` every few seconds until `status` is `complete` or `error`. While the job waits, `queued` and `position` tell you where it is in the queue of its network.',
        ),
      ],
    },
  ],
}
