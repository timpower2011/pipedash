import assert from 'node:assert/strict'
import { after, afterEach, type TestContext, test } from 'node:test'

import { GlobalRegistrator } from '@happy-dom/global-registrator'

import type { CurrentUser } from '../../../types/auth'

GlobalRegistrator.register({ width: 1400, height: 900 })

const { act, cleanup, render, waitFor } = await import('@testing-library/react')
const { MantineProvider } = await import('@mantine/core')
const { QueryClient, QueryClientProvider } = await import('@tanstack/react-query')
const { MemoryRouter, Route, Routes, useLocation } = await import('react-router-dom')
const { queryKeys } = await import('../../../lib/queryKeys')
const { SettingsRoute } = await import('./SettingsRoute')

const operator: CurrentUser = {
  email: 'ana@example.com',
  role: 'operator',
  can: { operate: true, configure: false, manage_users: false },
}
let client = new QueryClient()
let path = ''

function Probe() {
  path = useLocation().pathname
  return null
}

async function open(context: TestContext, user: CurrentUser | 'pending'): Promise<void> {
  context.mock.method(globalThis, 'fetch', () => new Promise<Response>(() => undefined))
  client = new QueryClient({ defaultOptions: { queries: { retry: false } } })
  if (user !== 'pending') {
    client.setQueryData(queryKeys.currentUser(), user)
  }
  await act(async () => {
    render(
      <MantineProvider env="test">
        <QueryClientProvider client={client}>
          <MemoryRouter initialEntries={['/settings/users']}>
            <Probe />
            <Routes>
              <Route path="/settings/:section" element={<SettingsRoute />} />
              <Route path="/settings/providers" element={null} />
            </Routes>
          </MemoryRouter>
        </QueryClientProvider>
      </MantineProvider>
    )
  })
}

afterEach(async () => {
  await act(async () => cleanup())
  client.clear()
})

after(async () => {
  await GlobalRegistrator.unregister()
})

test('a link to Users and roles waits for the current user instead of redirecting', async (context) => {
  await open(context, 'pending')

  assert.equal(path, '/settings/users')
  assert.doesNotMatch(document.body.textContent ?? '', /not found/)
})

test('a link to Users and roles sends a non-admin to their first section', async (context) => {
  await open(context, operator)

  await waitFor(() => assert.equal(path, '/settings/providers'))
})
