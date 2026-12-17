import assert from 'node:assert/strict'
import { after, afterEach, type TestContext, test } from 'node:test'

import { GlobalRegistrator } from '@happy-dom/global-registrator'

import type { UserView } from '../../../types/auth'

GlobalRegistrator.register({ url: 'http://127.0.0.1:8080/', width: 1400, height: 900 })

const { cleanup, render, waitFor, within } = await import('@testing-library/react')
const { userEvent } = await import('@testing-library/user-event')
const { MantineProvider } = await import('@mantine/core')
const { ModalsProvider } = await import('@mantine/modals')
const { QueryClient, QueryClientProvider } = await import('@tanstack/react-query')
const { notifications } = await import('../../../lib/notifications')
const { UsersSection } = await import('./UsersSection')

const configAdmin: UserView = {
  email: 'boss@example.com',
  role: 'admin',
  locked: true,
  first_seen_at: null,
  last_seen_at: null,
}
const ana: UserView = {
  email: 'ana@example.com',
  role: 'viewer',
  locked: false,
  first_seen_at: '2026-12-01T00:00:00Z',
  last_seen_at: '2026-12-17T08:00:00Z',
}
const anaPath = '/api/v1/users/ana%40example.com'
const view = () => within(document.body)

interface Call {
  method: string
  url: string
  body: unknown
}

type Reply = [number, unknown]

function serve(context: TestContext, mutation: Reply = [200, ana]): Call[] {
  const calls: Call[] = []
  context.mock.method(globalThis, 'fetch', async (url: string, init: RequestInit = {}) => {
    const method = init.method ?? 'GET'
    calls.push({ method, url, body: init.body ? JSON.parse(String(init.body)) : undefined })
    const [status, body] = method === 'GET' ? [200, [configAdmin, ana]] : mutation

    return new Response(status === 204 ? null : JSON.stringify(body), { status })
  })

  return calls
}

const writes = (calls: Call[]): Call[] => calls.filter((call) => call.method !== 'GET')

function mount() {
  const client = new QueryClient({ defaultOptions: { queries: { retry: false }, mutations: { retry: false } } })

  render(
    <MantineProvider env="test">
      <QueryClientProvider client={client}>
        <ModalsProvider>
          <UsersSection />
        </ModalsProvider>
      </QueryClientProvider>
    </MantineProvider>
  )
}

afterEach(() => cleanup())

after(() => GlobalRegistrator.unregister())

test('lists every user with a role, last seen and a locked marker for config admins', async (context) => {
  serve(context)
  mount()

  const role = await view().findByRole<HTMLSelectElement>('combobox', { name: 'Role for ana@example.com' })
  assert.equal(role.value, 'viewer')
  assert.equal(role.disabled, false)
  assert.equal(view().getByRole('button', { name: 'Remove ana@example.com' }).hasAttribute('disabled'), false)
  assert.ok(view().getByText(/Last seen/))

  const locked = view().getByRole<HTMLSelectElement>('combobox', { name: 'Role for boss@example.com' })
  assert.equal(locked.value, 'admin')
  assert.equal(locked.disabled, true)
  assert.equal(view().getByRole('button', { name: 'Remove boss@example.com' }).hasAttribute('disabled'), true)
  assert.ok(view().getByText('from config'))
  assert.ok(view().getByText('Never signed in'))
})

test('adding a user sends the email and role and reloads the list', async (context) => {
  const calls = serve(context)
  const user = userEvent.setup({ document })
  mount()

  await user.type(view().getByRole('textbox', { name: 'Email' }), 'new@example.com')
  await user.selectOptions(view().getByRole('combobox', { name: 'Role' }), 'operator')
  await user.click(view().getByRole('button', { name: 'Add user' }))

  await waitFor(() =>
    assert.deepEqual(writes(calls), [
      { method: 'POST', url: '/api/v1/users', body: { email: 'new@example.com', role: 'operator' } },
    ])
  )
  await waitFor(() => assert.equal(calls.filter((call) => call.method === 'GET').length, 2))
  assert.equal(view().getByRole<HTMLInputElement>('textbox', { name: 'Email' }).value, '')
})

test('changing a role sends the new role for that user', async (context) => {
  const calls = serve(context, [200, { ...ana, role: 'operator' }])
  const user = userEvent.setup({ document })
  mount()

  await user.selectOptions(await view().findByRole('combobox', { name: 'Role for ana@example.com' }), 'operator')

  await waitFor(() =>
    assert.deepEqual(writes(calls), [{ method: 'PUT', url: `${anaPath}/role`, body: { role: 'operator' } }])
  )
})

test('removing a user waits for confirmation', async (context) => {
  const calls = serve(context, [204, null])
  const user = userEvent.setup({ document })
  mount()

  await user.click(await view().findByRole('button', { name: 'Remove ana@example.com' }))
  const confirmation = await view().findByRole('dialog', { name: 'Remove ana@example.com?' })
  assert.deepEqual(writes(calls), [])

  await user.click(within(confirmation).getByRole('button', { name: 'Remove' }))

  await waitFor(() => assert.deepEqual(writes(calls), [{ method: 'DELETE', url: anaPath, body: undefined }]))
})

const failures: Array<{ code: string; status: number; message: string; title: string; act: 'role' | 'add' }> = [
  {
    code: 'LOCKED_USER',
    status: 409,
    message: "ana@example.com is an admin from PIPEDASH_ADMIN_EMAILS and can't be changed.",
    title: "Couldn't change role",
    act: 'role',
  },
  {
    code: 'LAST_ADMIN',
    status: 409,
    message: 'ana@example.com is the last admin.',
    title: "Couldn't change role",
    act: 'role',
  },
  { code: 'INVALID_ROLE', status: 400, message: 'Unknown role: operator', title: "Couldn't change role", act: 'role' },
  {
    code: 'INVALID_EMAIL',
    status: 400,
    message: 'Not a valid email address: "nope"',
    title: "Couldn't add user",
    act: 'add',
  },
]

for (const failure of failures) {
  test(`a ${failure.code} answer shows the server message`, async (context) => {
    serve(context, [failure.status, { code: failure.code, message: failure.message }])
    const shown = context.mock.method(notifications, 'show')
    const user = userEvent.setup({ document })
    mount()

    if (failure.act === 'role') {
      await user.selectOptions(await view().findByRole('combobox', { name: 'Role for ana@example.com' }), 'operator')
    } else {
      await user.type(view().getByRole('textbox', { name: 'Email' }), 'nope')
      await user.click(view().getByRole('button', { name: 'Add user' }))
    }

    await waitFor(() =>
      assert.ok(
        shown.mock.calls.some(
          (call) => call.arguments[0]?.title === failure.title && call.arguments[0]?.message === failure.message
        )
      )
    )
  })
}
