import assert from 'node:assert/strict'
import { after, afterEach, type TestContext, test } from 'node:test'

import { GlobalRegistrator } from '@happy-dom/global-registrator'
import { createElement, type ReactNode } from 'react'

import type { CurrentUser, Role } from '../../../types/auth'

GlobalRegistrator.register({ width: 1400, height: 900 })

const { act, cleanup, renderHook } = await import('@testing-library/react')
const { QueryClient, QueryClientProvider } = await import('@tanstack/react-query')
const { queryKeys } = await import('../../../lib/queryKeys')
const { usersTauriService } = await import('../../../services/tauri/users')
const { useSettingsSections } = await import('./useSettingsSections')

let client = new QueryClient()

const signedIn = (role: Role): CurrentUser => ({
  email: `${role}@example.com`,
  role,
  can: { operate: role !== 'viewer', configure: role === 'admin', manage_users: role === 'admin' },
})

function sectionIds(context: TestContext, user: CurrentUser | null | 'pending'): string[] {
  context.mock.method(globalThis, 'fetch', () => new Promise<Response>(() => undefined))
  client = new QueryClient({ defaultOptions: { queries: { retry: false } } })
  if (user !== 'pending') {
    client.setQueryData(queryKeys.currentUser(), user)
  }
  const wrapper = ({ children }: { children: ReactNode }) => createElement(QueryClientProvider, { client }, children)
  const { result } = renderHook(useSettingsSections, { wrapper })

  return result.current.map((section) => section.id)
}

afterEach(async () => {
  await act(async () => cleanup())
  client.clear()
})

after(async () => {
  await GlobalRegistrator.unregister()
})

test('an admin with roles on gets the Users and roles section', (context) => {
  assert.ok(sectionIds(context, signedIn('admin')).includes('users'))
})

test('viewers and operators do not get the Users and roles section', (context) => {
  assert.ok(!sectionIds(context, signedIn('viewer')).includes('users'))
  assert.ok(!sectionIds(context, signedIn('operator')).includes('users'))
})

test('with roles off every section but Users and roles stays', (context) => {
  const ids = sectionIds(context, null)

  assert.ok(!ids.includes('users'))
  assert.ok(ids.includes('general'))
  assert.ok(ids.includes('storage'))
})

test('the desktop app has no Users and roles section', async (context) => {
  assert.ok(!sectionIds(context, await usersTauriService.getCurrentUser()).includes('users'))
})

test('while the current user is loading Users and roles is not listed', (context) => {
  assert.ok(!sectionIds(context, 'pending').includes('users'))
})
