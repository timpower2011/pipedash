import assert from 'node:assert/strict'
import { after, afterEach, type TestContext, test } from 'node:test'

import { GlobalRegistrator } from '@happy-dom/global-registrator'

import { viewPipelineFixture } from '../../../testing/fixtures'
import type { LiveBoard, LiveBoardQuery, LiveRow } from '../../../types/views'

GlobalRegistrator.register({ width: 1400, height: 900 })

const { act, cleanup, fireEvent, render, waitFor, within } = await import('@testing-library/react')
const { MantineProvider } = await import('@mantine/core')
const { QueryClient, QueryClientProvider } = await import('@tanstack/react-query')
const { MemoryRouter, Route, Routes, useLocation } = await import('react-router-dom')
const { service } = await import('../../../services/service')
const { fromOf } = await import('../../../components/layout/mobileChrome')
const { LiveBoardPage } = await import('./LiveBoardPage')

function row(name: string, status: LiveRow['status'], run: number | null = null): LiveRow {
  return {
    ...viewPipelineFixture({ id: `stub__1__${name}`, name, status, repository: `acme/${name}` }),
    run_number: run,
  }
}

function board(rows: LiveRow[], total = rows.length): LiveBoard {
  return {
    counts: { running: 1, queued: 0, success: 1, failed: 0 },
    rows,
    total,
    facets: { organizations: ['acme'], provider_ids: [1, 2] },
    updated_at: '2026-12-21T11:30:00Z',
  }
}

function Location() {
  const location = useLocation()
  const from = fromOf(location.state) ?? ''

  return (
    <>
      <output aria-label="Location">{location.pathname}</output>
      <output aria-label="From">{from}</output>
    </>
  )
}

function mount(
  context: TestContext,
  answer: LiveBoard | Error,
  onViewRun: (pipelineId: string, runNumber: number) => void = () => undefined
): LiveBoardQuery[] {
  const queries: LiveBoardQuery[] = []
  context.mock.method(service, 'getLiveBoard', async (query: LiveBoardQuery) => {
    queries.push(query)
    if (answer instanceof Error) {
      throw answer
    }
    return answer
  })
  render(
    <MantineProvider env="test">
      <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
        <MemoryRouter initialEntries={['/live']}>
          <Routes>
            <Route path="/live" element={<LiveBoardPage providers={[]} onViewRun={onViewRun} />} />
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

test('runs of one pipeline are separate rows that open their own run', async (context) => {
  const opened: [string, number][] = []
  mount(context, board([row('deploy', 'running', 61), row('deploy', 'success', 60)]), (id, run) => {
    opened.push([id, run])
  })
  const body = within(document.body)

  const older = await body.findByRole('button', { name: 'deploy #60' })
  assert.ok(body.getByRole('button', { name: 'deploy #61' }))
  fireEvent.click(older)
  const [newest] = body.getAllByText('acme/deploy')
  assert.ok(newest)
  fireEvent.click(newest)

  assert.deepEqual(opened, [
    ['stub__1__deploy', 60],
    ['stub__1__deploy', 61],
  ])
  assert.equal(body.getByRole('status', { name: 'Location' }).textContent, '/live')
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

test('back from an opened pipeline returns to the live board', async (context) => {
  mount(context, board([row('deploy', 'running')]))
  const body = within(document.body)

  await waitFor(() => assert.ok(body.getByText('deploy')))
  fireEvent.click(body.getByText('deploy'))

  await waitFor(() => assert.equal(body.getByRole('status', { name: 'From' }).textContent, '/live'))
})

test('the pipeline name is a keyboard reachable link', async (context) => {
  mount(context, board([row('deploy', 'running')]))
  const body = within(document.body)

  const link = await body.findByRole('link', { name: 'deploy' })
  assert.equal(link.getAttribute('href'), '/pipelines/stub__1__deploy')
})

test('a failed read shows an error with a retry', async (context) => {
  mount(context, new Error('boom'))
  const body = within(document.body)

  await waitFor(() => assert.ok(body.getByText("Couldn't load the live board")))
  assert.ok(body.getByRole('button', { name: /Retry/ }))
})

test('clearing the time range asks for all time', async (context) => {
  const queries = mount(context, board([row('deploy', 'running')]))
  const body = within(document.body)

  await waitFor(() => assert.ok(body.getByText('deploy')))
  assert.equal(queries[0]?.all_time, undefined)
  fireEvent.click(body.getByRole('button', { name: 'Clear time range filter' }))

  await waitFor(() => assert.equal(queries.at(-1)?.all_time, true))
  assert.equal(queries.at(-1)?.date_range, undefined)
})

test('the status filter and the tiles share one selection', async (context) => {
  const queries = mount(context, board([row('deploy', 'running')]))
  const body = within(document.body)

  await waitFor(() => assert.ok(body.getByText('deploy')))
  fireEvent.click(body.getByRole('combobox', { name: 'Status' }))
  fireEvent.click(await body.findByRole('option', { name: 'Failed', hidden: true }))

  await waitFor(() => assert.deepEqual(queries.at(-1)?.statuses, ['failed']))
  assert.equal(body.getByRole('button', { name: /Failed/ }).getAttribute('aria-pressed'), 'true')
})

test('several providers can be ticked and cleared', async (context) => {
  const queries = mount(context, board([row('deploy', 'running')]))
  const body = within(document.body)

  await waitFor(() => assert.ok(body.getByText('deploy')))
  assert.deepEqual(queries[0]?.provider_ids, [])
  fireEvent.click(body.getByRole('combobox', { name: 'Provider' }))
  fireEvent.click(await body.findByRole('option', { name: '1', hidden: true }))
  fireEvent.click(await body.findByRole('option', { name: '2', hidden: true }))
  await waitFor(() => assert.deepEqual(queries.at(-1)?.provider_ids, [1, 2]))

  fireEvent.click(body.getByRole('option', { name: '1', hidden: true }))
  await waitFor(() => assert.deepEqual(queries.at(-1)?.provider_ids, [2]))

  fireEvent.click(body.getByRole('button', { name: 'Clear filters' }))
  await waitFor(() => assert.equal(body.queryByRole('button', { name: 'Clear provider filter' }), null))
})

test('choosing all organizations removes the filter', async (context) => {
  const queries = mount(context, board([row('deploy', 'running')]))
  const body = within(document.body)

  await waitFor(() => assert.ok(body.getByText('deploy')))
  fireEvent.click(body.getByRole('combobox', { name: 'Organization' }))
  fireEvent.click(await body.findByRole('option', { name: 'acme', hidden: true }))
  await waitFor(() => assert.equal(queries.at(-1)?.organization, 'acme'))
  fireEvent.click(body.getByRole('combobox', { name: 'Organization' }))
  fireEvent.click(await body.findByRole('option', { name: 'All organizations', hidden: true }))

  await waitFor(() => assert.ok(body.getByText('deploy')))
  assert.equal(body.queryByRole('button', { name: 'Clear organization filter' }), null)
  assert.ok(queries.every((query) => query.organization !== ''))
})

test('a status can be unticked in the dropdown', async (context) => {
  const queries = mount(context, board([row('deploy', 'running')]))
  const body = within(document.body)

  await waitFor(() => assert.ok(body.getByText('deploy')))
  fireEvent.click(body.getByRole('combobox', { name: 'Status' }))
  fireEvent.click(await body.findByRole('option', { name: 'Failed', hidden: true }))
  await waitFor(() => assert.deepEqual(queries.at(-1)?.statuses, ['failed']))
  fireEvent.click(body.getByRole('option', { name: 'Failed', hidden: true }))

  await waitFor(() => assert.equal(body.queryByRole('button', { name: 'Clear status filter' }), null))
  assert.equal(body.getByRole('button', { name: /Failed/ }).getAttribute('aria-pressed'), 'false')
})
