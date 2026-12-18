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

function mount(current: CurrentUser | null, compact = false) {
  const client = new QueryClient()
  client.setQueryData(queryKeys.currentUser(), current)
  render(
    <MantineProvider env="test">
      <QueryClientProvider client={client}>
        <RoleBadge compact={compact} />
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

test('an admin sees their email and an Admin badge', () => {
  mount(user('admin'))

  assert.ok(within(document.body).getByText('Admin'))
  assert.ok(within(document.body).getByText('ana@example.com'))
})

test('the compact rail names the user and role without the inline text', () => {
  mount(user('admin'), true)

  assert.ok(within(document.body).getByLabelText('ana@example.com · Admin'))
  assert.equal(within(document.body).queryByText('ana@example.com'), null)
})

test('no chip when the request is not proxied', () => {
  mount(null)

  assert.equal(within(document.body).queryByText(/Read-only|Operator|Admin/), null)
  assert.equal(within(document.body).queryByText('ana@example.com'), null)
})
