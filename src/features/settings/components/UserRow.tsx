import { ActionIcon, Badge, Group, NativeSelect, type NativeSelectProps, Stack, Text } from '@mantine/core'
import { IconTrash } from '@tabler/icons-react'
import type { ReactNode } from 'react'

import { IosRow } from '@/components/ios/IosList'
import { useMobileShell } from '@/hooks/useIsMobile'
import type { Role, UserView } from '@/types/auth'
import { formatRelativeTime } from '@/utils/formatRelativeTime'

const ROLES: Role[] = ['viewer', 'operator', 'admin']

const ROLE_OPTIONS = [
  { value: 'viewer', label: 'Viewer' },
  { value: 'operator', label: 'Operator' },
  { value: 'admin', label: 'Admin' },
]

const LOCKED_LABEL = 'from config'

type RoleSelectProps = Omit<NativeSelectProps, 'data' | 'value' | 'onChange'> & {
  value: Role
  onChange: (role: Role) => void
}

export function RoleSelect({ value, onChange, ...props }: RoleSelectProps): ReactNode {
  return (
    <NativeSelect
      {...props}
      data={ROLE_OPTIONS}
      value={value}
      onChange={(event) => {
        const role = ROLES.find((item) => item === event.currentTarget.value)

        if (role) {
          onChange(role)
        }
      }}
    />
  )
}

interface UserRowProps {
  user: UserView
  now: number
  busy: boolean
  onRole: (role: Role) => void
  onRemove: () => void
}

function lastSeen(user: UserView, now: number): string {
  return user.last_seen_at ? `Last seen ${formatRelativeTime(user.last_seen_at, now)}` : 'Never signed in'
}

export function UserRow({ user, now, busy, onRole, onRemove }: UserRowProps): ReactNode {
  const mobileShell = useMobileShell()
  const removeLabel = `Remove ${user.email}`
  const controls = (
    <Group gap="xs" wrap="nowrap" style={{ flexShrink: 0 }}>
      <RoleSelect
        aria-label={`Role for ${user.email}`}
        size="xs"
        value={user.role}
        disabled={user.locked || busy}
        onChange={onRole}
      />
      <ActionIcon
        variant="subtle"
        color="red"
        size={mobileShell ? 'xl' : 'lg'}
        aria-label={removeLabel}
        disabled={user.locked}
        loading={busy}
        onClick={onRemove}
      >
        <IconTrash size={mobileShell ? 20 : 16} aria-hidden />
      </ActionIcon>
    </Group>
  )

  if (mobileShell) {
    const subtitle = user.locked ? `${lastSeen(user, now)} · ${LOCKED_LABEL}` : lastSeen(user, now)

    return <IosRow title={user.email} subtitle={subtitle} accessory={controls} />
  }

  return (
    <Group justify="space-between" wrap="nowrap" gap="sm">
      <Stack gap={0} miw={0}>
        <Group gap="xs" wrap="nowrap">
          <Text size="sm" fw={500} truncate>
            {user.email}
          </Text>
          {user.locked && (
            <Badge size="xs" variant="light" color="gray">
              {LOCKED_LABEL}
            </Badge>
          )}
        </Group>
        <Text size="xs" c="dimmed">
          {lastSeen(user, now)}
        </Text>
      </Stack>
      {controls}
    </Group>
  )
}
