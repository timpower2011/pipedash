import assert from 'node:assert/strict'
import { after, afterEach, test } from 'node:test'

import { GlobalRegistrator } from '@happy-dom/global-registrator'

import type { CurrentUser } from '../../../types/auth'

GlobalRegistrator.register({ width: 1400, height: 900 })

const { act, cleanup, render, within } = await import('@testing-library/react')
const { MantineProvider } = await import('@mantine/core')
const { QueryClient, QueryClientProvider } = await import('@tanstack/react-query')
const { queryKeys } = await import('../../../lib/queryKeys')
const { RoleBadge } = await import('./RoleBadge')

const user = (role: CurrentUser['role']): CurrentUser => ({
  email: 'ana@example.com',
  role,
  can: { operate: role !== 'viewer', configure: role === 'admin', manage_users: role === 'admin' },
})

function mount(current: CurrentUser | null) {
  const client = new QueryClient()
  client.setQueryData(queryKeys.currentUser(), current)
  render(
    <MantineProvider env="test">
      <QueryClientProvider client={client}>
        <RoleBadge />
      </QueryClientProvider>
    </MantineProvider>
  )
}

afterEach(async () => {
  await act(async () => cleanup())
})
after(() => GlobalRegistrator.unregister())

test('a viewer sees a Read-only badge', () => {
  mount(user('viewer'))

  assert.ok(within(document.body).getByText('Read-only'))
})

test('an operator sees an Operator badge', () => {
  mount(user('operator'))

  assert.ok(within(document.body).getByText('Operator'))
})

for (const current of [null, user('admin')]) {
  test(`no badge when the user is ${current?.role ?? 'not proxied'}`, () => {
    mount(current)

    assert.equal(within(document.body).queryByText(/Read-only|Operator|Admin/), null)
  })
}
