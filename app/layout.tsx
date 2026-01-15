import './globals.css'
import type { Metadata } from 'next'

export const metadata: Metadata = {
  title: 'Memecoin Trading Bot',
  description: 'Advanced memecoin trading bot with gem detection and rug pull protection',
}

export default function RootLayout({
  children,
}: {
  children: React.ReactNode
}) {
  return (
    <html lang="en">
      <body>{children}</body>
    </html>
  )
}
