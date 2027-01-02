import { Suspense } from 'react'
import { adminState, readUsers } from '@/lib/admin'
import { readQuery } from '@/lib/adminView'
import { AdminShell } from '@/sections/admin/AdminShell'
import { Cell, Empty, Head, Loading, Pages, Table, Time } from '@/sections/admin/parts'

export default async function UsersPage({ searchParams }: PageProps<'/admin/users'>) {
  const { page } = readQuery(await searchParams)
  return (
    <AdminShell page="Users">
      <p className="max-w-prose text-body-md text-pretty text-muted">People with an account. Names and email addresses are not shown here.</p>
      <Suspense key={page} fallback={<Loading />}>
        <Rows page={page} />
      </Suspense>
    </AdminShell>
  )
}

async function Rows({ page }: { page: number }) {
  if ((await adminState()) !== 'ok') return null
  const { total, rows } = await readUsers(page)
  if (total === 0) return <Empty title="No accounts yet">People show up here after they sign up.</Empty>
  return (
    <>
      <Table
        label="Users"
        head={
          <>
            <Head>Account</Head>
            <Head wide>Signed up (UTC)</Head>
            <Head>Last active (UTC)</Head>
            <Head right>Checks</Head>
          </>
        }
      >
        {rows.map((row) => (
          <tr key={row.id}>
            <Cell mono>
              <span title={row.id}>{row.id.slice(0, 8)}</span>
            </Cell>
            <Cell wide mono>
              <Time at={row.created_at} />
            </Cell>
            <Cell mono>
              <Time at={row.last_active} />
            </Cell>
            <Cell right>{row.checks}</Cell>
          </tr>
        ))}
      </Table>
      <Pages path="/admin/users" page={page} total={total} />
    </>
  )
}
