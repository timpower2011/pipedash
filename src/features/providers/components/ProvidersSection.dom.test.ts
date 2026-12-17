import assert from 'node:assert/strict'
import { after, afterEach, type TestContext, test } from 'node:test'

import { GlobalRegistrator } from '@happy-dom/global-registrator'
import { createElement, Fragment } from 'react'

import type { CurrentUser } from '../../../types/auth'
import type { ProviderSummary } from '../../../types/providers'

GlobalRegistrator.register({ width: 1400, height: 900 })

const { act, cleanup, render, within } = await import('@testing-library/react')
const { MantineProvider } = await import('@mantine/core')
const { QueryClient, QueryClientProvider } = await import('@tanstack/react-query')
const { MemoryRouter } = await import('react-router-dom')
const { ProvidersSection } = await import('./ProvidersSection')
const { ProviderTransferActions } = await import('./ProviderTransferActions')
const { apiService } = await import('../../../services/api')
const { queryKeys } = await import('../../../lib/queryKeys')
const { providerSummaryFixture } = await import('../../../testing/fixtures')

const view = () => within(document.body)
const operator: CurrentUser = {
  email: 'ana@example.com',
  role: 'operator',
  can: { operate: true, configure: false, manage_users: false },
}
let client = new QueryClient()

afterEach(async () => {
  await act(async () => cleanup())
  client.clear()
})

after(async () => {
  await GlobalRegistrator.unregister()
})

async function mount(context: TestContext, user: CurrentUser | null, providers: ProviderSummary[]): Promise<void> {
  context.mock.method(apiService, 'getAvailablePlugins', async () => [])
  context.mock.method(apiService, 'getStorageConfig', async () => {
    throw new Error('not needed')
  })
  client = new QueryClient({ defaultOptions: { queries: { retry: false }, mutations: { retry: false } } })
  client.setQueryData(queryKeys.currentUser(), user)
  client.setQueryData(queryKeys.providers.list(), providers)
  await act(async () => {
    render(
      createElement(
        MantineProvider,
        null,
        createElement(
          QueryClientProvider,
          { client },
          createElement(
            MemoryRouter,
            null,
            createElement(Fragment, null, createElement(ProviderTransferActions), createElement(ProvidersSection))
          )
        )
      )
    )
  })
}

const configButtons = /^(Add provider|Edit|Remove|Import|Export|Edit refresh interval)/

test('an operator sees providers but no add, edit, remove, import or export', async (context) => {
  await mount(context, operator, [providerSummaryFixture({ id: 7, name: 'Acme CI' })])

  assert.ok(view().getByText('Acme CI'))
  assert.deepEqual(
    view()
      .queryAllByRole('button')
      .filter((button) => configButtons.test(button.getAttribute('aria-label') ?? button.textContent ?? '')),
    []
  )
})

test('an operator with no providers gets no Add provider button', async (context) => {
  await mount(context, operator, [])

  assert.ok(view().getByText('No providers configured'))
  assert.equal(view().queryByRole('button', { name: 'Add provider' }), null)
})

test('without roles the provider configuration actions stay', async (context) => {
  await mount(context, null, [providerSummaryFixture({ id: 7, name: 'Acme CI' })])

  assert.ok(view().getByRole('button', { name: 'Edit' }))
  assert.ok(view().getByRole('button', { name: 'Remove' }))
  assert.ok(view().getByRole('button', { name: 'Edit refresh interval for Acme CI' }))
  assert.ok(view().getByRole('button', { name: 'Import' }))
  assert.ok(view().getByRole('button', { name: 'Export' }))
})
