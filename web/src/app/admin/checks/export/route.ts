import { notFound } from 'next/navigation'
import type { NextRequest } from 'next/server'
import { CHECK_DEFS } from '@/config/checks'
import { adminState, logExport, readChecks, type CheckRow } from '@/lib/admin'
import { checksCsv, readQuery } from '@/lib/adminView'

const SIZE = 1000
/** More than this in one file is left out, and the file name says so. */
const LIMIT = 20_000

/** The checks of the chosen filters as CSV, without reports or accounts. Logged by the database. */
export async function GET(request: NextRequest) {
  if ((await adminState()) !== 'ok') notFound()
  const { days, network, outcome, vault } = readQuery(Object.fromEntries(request.nextUrl.searchParams))
  const rows: CheckRow[] = []
  let total = 0
  try {
    await logExport()
    for (let page = 1; page === 1 || (rows.length < total && rows.length < LIMIT); page += 1) {
      const part = await readChecks({ days, network, outcome, vault }, page, SIZE)
      total = part.total
      if (part.rows.length === 0) break
      rows.push(...part.rows)
    }
  } catch (error) {
    console.error(error)
    return new Response('The data could not be read. Try again in a few minutes.\n', { status: 503 })
  }
  const name = `aegis-checks-${days}-days${rows.length < total ? '-incomplete' : ''}.csv`
  return new Response(checksCsv(rows, CHECK_DEFS.map(({ id }) => id)), {
    headers: { 'content-type': 'text/csv; charset=utf-8', 'content-disposition': `attachment; filename="${name}"`, 'cache-control': 'no-store' },
  })
}
