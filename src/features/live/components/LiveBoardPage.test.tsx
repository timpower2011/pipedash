import assert from 'node:assert/strict'
import { after, afterEach, type TestContext, test } from 'node:test'

import { GlobalRegistrator } from '@happy-dom/global-registrator'

import { viewPipelineFixture } from '../../../testing/fixtures'
import type { LiveBoard, LiveBoardQuery, ViewPipeline } from '../../../types/views'

GlobalRegistrator.register({ width: 1400, height: 900 })

const { act, cleanup, fireEvent, render, waitFor, within } = await import('@testing-library/react')
const { MantineProvider } = await import('@mantine/core')
const { QueryClient, QueryClientProvider } = await import('@tanstack/react-query')
const { MemoryRouter, Route, Routes, useLocation } = await import('react-router-dom')
const { service } = await import('../../../services/service')
const { LiveBoardPage } = await import('./LiveBoardPage')

function row(name: string, status: ViewPipeline['status']): ViewPipeline {
  return viewPipelineFixture({ id: `stub__1__${name}`, name, status, repository: `acme/${name}` })
}

function board(rows: ViewPipeline[], total = rows.length): LiveBoard {
  return {
    counts: { running: 1, queued: 0, success: 1, failed: 0 },
    rows,
    total,
    facets: { organizations: ['acme'], provider_ids: [1] },
    updated_at: '2026-12-21T11:30:00Z',
  }
}

function Location() {
  return <output aria-label="Location">{useLocation().pathname}</output>
}

function mount(context: TestContext, answer: LiveBoard): LiveBoardQuery[] {
  const queries: LiveBoardQuery[] = []
  context.mock.method(service, 'getLiveBoard', async (query: LiveBoardQuery) => {
    queries.push(query)
    return answer
  })
  render(
    <MantineProvider env="test">
      <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
        <MemoryRouter initialEntries={['/live']}>
          <Routes>
            <Route path="/live" element={<LiveBoardPage providers={[]} />} />
            <Route path="*" element={null} />
          </Routes>
          <Location />
        </MemoryRouter>
      </QueryClientProvider>
    </MantineProvider>
  )
  return queries
}

afterEach(async () => {
  await act(async () => cleanup())
})
after(() => GlobalRegistrator.unregister())

test('rows render in server order', async (context) => {
  mount(context, board([row('deploy', 'running'), row('build', 'success')]))
  const body = within(document.body)

  await waitFor(() => assert.ok(body.getByText('deploy')))
  const names = body.getAllByTestId('live-row-name').map((el) => el.textContent)
  assert.deepEqual(names, ['deploy', 'build'])
})

test('clicking a row opens the pipeline', async (context) => {
  mount(context, board([row('deploy', 'running')]))
  const body = within(document.body)

  await waitFor(() => assert.ok(body.getByText('deploy')))
  fireEvent.click(body.getByText('deploy'))

  await waitFor(() =>
    assert.equal(body.getByRole('status', { name: 'Location' }).textContent, '/pipelines/stub__1__deploy')
  )
})

test('a capped list says how many it shows', async (context) => {
  mount(context, board([row('deploy', 'running')], 250))

  await waitFor(() => assert.ok(within(document.body).getByText('Showing 1 of 250')))
})

test('a tile click refetches with that status', async (context) => {
  const queries = mount(context, board([row('deploy', 'running')]))
  const body = within(document.body)

  await waitFor(() => assert.ok(body.getByText('deploy')))
  fireEvent.click(body.getByRole('button', { name: /Running/ }))

  await waitFor(() => assert.deepEqual(queries.at(-1)?.statuses, ['running']))
  assert.equal(queries[0]?.date_range, '24h')
})
