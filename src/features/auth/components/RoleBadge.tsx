import { Badge } from '@mantine/core'
import type { ReactNode } from 'react'
import type { Role } from '../../../types/auth'
import { useCurrentUser } from '../queries/useCurrentUser'

const LABELS: Partial<Record<Role, string>> = { viewer: 'Read-only', operator: 'Operator' }

export function RoleBadge(): ReactNode {
  const { user } = useCurrentUser()
  const label = user && LABELS[user.role]

  if (!label) {
    return null
  }

  return (
    <Badge variant="light" color="gray" title={user.email}>
      {label}
    </Badge>
  )
}
