import type { Metadata } from 'next'
import { adminState } from '@/lib/admin'

/** Everyone but an admin sees the title of the 404 page. */
export async function generateMetadata(): Promise<Metadata> {
  return (await adminState()) === 'none' ? {} : { title: 'Admin · Aegis Vault', robots: { index: false } }
}

export default function AdminLayout({ children }: LayoutProps<'/admin'>) {
  return children
}
