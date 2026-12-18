import { Badge, Group, Text, Tooltip } from '@mantine/core'
import { IconUserCircle } from '@tabler/icons-react'
import type { ReactNode } from 'react'
import type { Role } from '../../../types/auth'
import { useCurrentUser } from '../queries/useCurrentUser'

const LABELS: Record<Role, string> = { viewer: 'Read-only', operator: 'Operator', admin: 'Admin' }

export function RoleBadge({ compact = false }: { compact?: boolean }): ReactNode {
  const { user } = useCurrentUser()

  if (!user) {
    return null
  }

  const label = LABELS[user.role]

  if (compact) {
    return (
      <Tooltip label={`${user.email} · ${label}`} position="right">
        <Group justify="center" mb="xs" aria-label={`${user.email} · ${label}`}>
          <IconUserCircle size={22} stroke={1.5} />
        </Group>
      </Tooltip>
    )
  }

  return (
    <Group gap="xs" wrap="nowrap" mb="xs" title={user.email}>
      <IconUserCircle size={20} stroke={1.5} />
      <Text size="sm" truncate="end" style={{ flex: 1, minWidth: 0 }}>
        {user.email}
      </Text>
      <Badge variant="light" color={user.role === 'admin' ? 'blue' : 'gray'}>
        {label}
      </Badge>
    </Group>
  )
}
