import assert from 'node:assert/strict'
import { after, afterEach, type TestContext, test } from 'node:test'

import { GlobalRegistrator } from '@happy-dom/global-registrator'
import { createElement, type ReactNode } from 'react'

GlobalRegistrator.register({ url: 'http://127.0.0.1:8080/', width: 1400, height: 900 })

const { act, cleanup, renderHook, waitFor } = await import('@testing-library/react')
const { QueryClient, QueryClientProvider } = await import('@tanstack/react-query')
const { useCurrentUser } = await import('./useCurrentUser')

const full = { operate: true, configure: true, manage_users: true }
const viewer = {
  email: 'ana@example.com',
  role: 'viewer',
  can: { operate: false, configure: false, manage_users: false },
}
let client = new QueryClient()

function answer(context: TestContext, status: number, body: unknown): string[] {
  const paths: string[] = []
  context.mock.method(globalThis, 'fetch', async (url: string) => {
    paths.push(url)
    return new Response(JSON.stringify(body), { status })
  })
  return paths
}

function renderCurrentUser() {
  client = new QueryClient({ defaultOptions: { queries: { retry: false } } })
  const wrapper = ({ children }: { children: ReactNode }) => createElement(QueryClientProvider, { client }, children)

  return renderHook(useCurrentUser, { wrapper })
}

afterEach(async () => {
  await act(async () => cleanup())
  client.clear()
})

after(async () => {
  await GlobalRegistrator.unregister()
})

test('roles off: a 404 from /me leaves every action available and no user', async (context) => {
  const paths = answer(context, 404, { code: 'NOT_FOUND', message: 'Roles are off for this request' })
  const { result } = renderCurrentUser()

  await waitFor(() => assert.equal(client.isFetching(), 0))
  assert.deepEqual(paths, ['/api/v1/me'])
  assert.equal(result.current.user, undefined)
  assert.deepEqual(result.current.can, full)
})

test('while /me is still loading every action stays available', (context) => {
  context.mock.method(globalThis, 'fetch', () => new Promise<Response>(() => undefined))
  const { result } = renderCurrentUser()

  assert.equal(result.current.user, undefined)
  assert.deepEqual(result.current.can, full)
})

test('a server error is not a role and keeps every action available', async (context) => {
  answer(context, 503, { code: 'ROLE_STORE_UNAVAILABLE', message: 'down' })
  const { result } = renderCurrentUser()

  await waitFor(() => assert.equal(client.isFetching(), 0))
  assert.deepEqual(result.current.can, full)
})

test('an explicit viewer role restricts actions to what the server allows', async (context) => {
  answer(context, 200, viewer)
  const { result } = renderCurrentUser()

  await waitFor(() => assert.deepEqual(result.current.user, viewer))
  assert.deepEqual(result.current.can, viewer.can)
})
