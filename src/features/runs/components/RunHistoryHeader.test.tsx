import assert from 'node:assert/strict'
import { after, afterEach, test } from 'node:test'

import { GlobalRegistrator } from '@happy-dom/global-registrator'

import { pipelineFixture } from '../../../testing/fixtures'
import type { CurrentUser } from '../../../types/auth'
import { pluginFixture } from '../../providers/components/AddProviderModal/pluginFixture'

GlobalRegistrator.register({ width: 1400, height: 900 })

Object.assign(window, {
  __TAURI_OS_PLUGIN_INTERNALS__: { platform: 'linux' },
  __TAURI_INTERNALS__: { invoke: async (command: string) => (command === 'get_plugins' ? [] : null) },
})

const { cleanup, render, within } = await import('@testing-library/react')
const { MantineProvider } = await import('@mantine/core')
const { QueryClient, QueryClientProvider } = await import('@tanstack/react-query')
const { MemoryRouter } = await import('react-router-dom')
const { queryKeys } = await import('../../../lib/queryKeys')
const { RunActionsProvider } = await import('./RunActionsContext')
const { RunHistoryHeader } = await import('./RunHistoryHeader')

const view = () => within(document.body)

function mount(overrides: Parameters<typeof pipelineFixture>[0], user: CurrentUser | null = null) {
  const pipeline = pipelineFixture({ provider_type: 'stub', ...overrides })
  const client = new QueryClient()
  client.setQueryData(queryKeys.plugins.list(), [pluginFixture({ provider_type: 'stub' })])
  client.setQueryData(queryKeys.currentUser(), user)
  render(
    <MantineProvider env="test">
      <QueryClientProvider client={client}>
        <MemoryRouter>
          <RunActionsProvider pipeline={pipeline}>
            <RunHistoryHeader
              pipeline={pipeline}
              showCustomize={false}
              customizationDisabled={false}
              onBack={() => undefined}
              onCustomize={() => undefined}
            />
          </RunActionsProvider>
        </MemoryRouter>
      </QueryClientProvider>
    </MantineProvider>
  )
}

afterEach(() => cleanup())
after(() => GlobalRegistrator.unregister())

test('names the pipeline and leaves its state and message to the rows and run details', () => {
  mount({
    name: 'checkout',
    status: 'degraded',
    resource_state: { label: 'Progressing', message: 'Waiting for rollout' },
  })

  assert.ok(view().getAllByText('checkout').length > 0)
  assert.equal(view().queryByText('Progressing'), null)
  assert.equal(view().queryByText('Waiting for rollout'), null)
})

const triggerLabel = pluginFixture({ provider_type: 'stub' }).presentation.terminology.trigger
const user = (role: CurrentUser['role'], operate: boolean): CurrentUser => ({
  email: 'ana@example.com',
  role,
  can: { operate, configure: false, manage_users: false },
})

test('a viewer gets no trigger button', () => {
  mount({ name: 'checkout' }, user('viewer', false))

  assert.equal(view().queryByRole('button', { name: triggerLabel }), null)
})

test('an operator keeps the trigger button', () => {
  mount({ name: 'checkout' }, user('operator', true))

  assert.ok(view().getByRole('button', { name: triggerLabel }))
})
