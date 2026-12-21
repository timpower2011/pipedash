import assert from 'node:assert/strict'
import { after, afterEach, test } from 'node:test'

import { GlobalRegistrator } from '@happy-dom/global-registrator'
import { createElement, type ReactNode } from 'react'

GlobalRegistrator.register({ url: 'http://127.0.0.1:8080/', width: 1400, height: 900 })

const { act, cleanup, renderHook, waitFor } = await import('@testing-library/react')
const { QueryClient, QueryClientProvider } = await import('@tanstack/react-query')
const { queryKeys } = await import('../../../lib/queryKeys')
const { useLiveBoard } = await import('./useLiveBoard')

const board = {
  counts: { running: 1, queued: 0, success: 0, failed: 0 },
  rows: [],
  total: 1,
  facets: { organizations: [], provider_ids: [] },
  updated_at: null,
}
const query = { statuses: ['running', 'pending'] as const, date_range: '24h' as const, utc_offset_minutes: 0 }
let client = new QueryClient()

afterEach(async () => {
  await act(async () => cleanup())
  client.clear()
})

after(async () => {
  await GlobalRegistrator.unregister()
})

test('fetches /pipeline-views/live with the status list joined', async (context) => {
  const urls: string[] = []
  context.mock.method(globalThis, 'fetch', async (url: string) => {
    urls.push(url)
    return new Response(JSON.stringify(board), { status: 200 })
  })
  client = new QueryClient({ defaultOptions: { queries: { retry: false } } })
  const wrapper = ({ children }: { children: ReactNode }) => createElement(QueryClientProvider, { client }, children)

  const { result } = renderHook(() => useLiveBoard({ ...query, statuses: [...query.statuses] }), { wrapper })

  await waitFor(() => assert.deepEqual(result.current.data, board))
  assert.equal(urls.length, 1)
  const url = urls[0] ?? ''
  assert.ok(url.includes('/pipeline-views/live?'), url)
  assert.ok(url.includes('statuses=running%2Cpending'), url)
})

test('the live key sits under the view page prefix', () => {
  const key = queryKeys.pipelines.live({ utc_offset_minutes: 0 })
  const prefix = queryKeys.pipelines.pages()

  assert.deepEqual(key.slice(0, prefix.length), [...prefix])
})
