import { Button, Card, Group, Stack, Text, TextInput } from '@mantine/core'
import { IconPlus } from '@tabler/icons-react'
import { type FormEvent, type ReactNode, useState } from 'react'

import { QueryBoundary } from '@/components/common/QueryBoundary'
import { IosGroup } from '@/components/ios/IosList'
import { useMobileShell } from '@/hooks/useIsMobile'
import { useNow } from '@/hooks/useNow'
import type { Role, UserView } from '@/types/auth'
import { openConfirm } from '@/utils/confirm'

import { useAddUser, useRemoveUser, useSetUserRole, useUsers } from '../queries/useUserQueries'
import { RoleSelect, UserRow } from './UserRow'

const DESCRIPTION =
  "Everyone who has signed in, and the role each one has. Admins listed in PIPEDASH_ADMIN_EMAILS are marked from config and can't be changed here."

function AddUserForm(): ReactNode {
  const [email, setEmail] = useState('')
  const [role, setRole] = useState<Role>('viewer')
  const add = useAddUser()

  const submit = (event: FormEvent<HTMLFormElement>): void => {
    event.preventDefault()
    add.mutate({ email, role }, { onSuccess: () => setEmail('') })
  }

  return (
    <Card padding="md">
      <form noValidate onSubmit={submit}>
        <Group align="flex-end" gap="sm">
          <TextInput
            label="Email"
            type="email"
            autoComplete="off"
            value={email}
            onChange={(event) => setEmail(event.currentTarget.value)}
            flex="1 1 240px"
          />
          <RoleSelect label="Role" value={role} onChange={setRole} />
          <Button
            type="submit"
            loading={add.isPending}
            disabled={!email.trim()}
            leftSection={<IconPlus size={14} aria-hidden />}
          >
            Add user
          </Button>
        </Group>
      </form>
    </Card>
  )
}

function UserList({ users }: { users: UserView[] }): ReactNode {
  const mobileShell = useMobileShell()
  const now = useNow(60_000)
  const setRole = useSetUserRole()
  const remove = useRemoveUser()

  const confirmRemove = (email: string): void => {
    openConfirm({
      title: `Remove ${email}?`,
      children: `${email} becomes a viewer the next time they open Pipedash.`,
      labels: { confirm: 'Remove', cancel: 'Cancel' },
      confirmProps: { color: 'red' },
      onConfirm: () => remove.mutate(email),
    })
  }

  const busy = (email: string): boolean =>
    (setRole.isPending && setRole.variables?.email === email) || (remove.isPending && remove.variables === email)

  const rows = users.map((user) => (
    <UserRow
      key={user.email}
      user={user}
      now={now}
      busy={busy(user.email)}
      onRole={(role) => setRole.mutate({ email: user.email, role })}
      onRemove={() => confirmRemove(user.email)}
    />
  ))

  if (mobileShell) {
    return (
      <IosGroup header="Users" footer={DESCRIPTION}>
        {rows}
      </IosGroup>
    )
  }

  return (
    <Card padding="md">
      <Stack gap="md">
        <Stack gap={0}>
          <Text size="sm" fw={600}>
            Users
          </Text>
          <Text size="xs" c="dimmed">
            {DESCRIPTION}
          </Text>
        </Stack>
        <Stack gap="sm">{rows}</Stack>
      </Stack>
    </Card>
  )
}

export function UsersSection(): ReactNode {
  const query = useUsers()

  return (
    <Stack gap="md">
      <AddUserForm />
      <QueryBoundary query={query} loading="Loading users…" failure="Couldn't load users">
        {(users) => <UserList users={users} />}
      </QueryBoundary>
    </Stack>
  )
}
