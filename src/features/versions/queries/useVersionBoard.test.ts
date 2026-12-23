import assert from 'node:assert/strict'
import { after, afterEach, test } from 'node:test'

import { GlobalRegistrator } from '@happy-dom/global-registrator'
import { createElement, type ReactNode } from 'react'

GlobalRegistrator.register({ url: 'http://127.0.0.1:8080/', width: 1400, height: 900 })

const { act, cleanup, renderHook, waitFor } = await import('@testing-library/react')
const { QueryClient, QueryClientProvider } = await import('@tanstack/react-query')
const { queryKeys } = await import('../../../lib/queryKeys')
const { useVersionBoard } = await import('./useVersionBoard')

const board = {
  environments: ['qa'],
  all_environments: ['dev', 'qa'],
  services: [],
  total: 0,
  without_images: 0,
  updated_at: null,
}
let client = new QueryClient()

afterEach(async () => {
  await act(async () => cleanup())
  client.clear()
})

after(async () => {
  await GlobalRegistrator.unregister()
})

test('fetches the version board with its filters', async (context) => {
  const urls: string[] = []
  context.mock.method(globalThis, 'fetch', async (url: string) => {
    urls.push(url)
    return new Response(JSON.stringify(board), { status: 200 })
  })
  client = new QueryClient({ defaultOptions: { queries: { retry: false } } })
  const wrapper = ({ children }: { children: ReactNode }) => createElement(QueryClientProvider, { client }, children)
  const query = { search: 'LAB.7082', environment: 'qa', only_different: true, show_empty: false }

  const { result } = renderHook(() => useVersionBoard(query), { wrapper })

  await waitFor(() => assert.deepEqual(result.current.data, board))
  const url = urls[0] ?? ''
  assert.ok(url.includes('/pipeline-views/versions?'), url)
  assert.ok(url.includes('search=LAB.7082&environment=qa&only_different=true&show_empty=false'), url)
})

test('the versions key sits under the view page prefix', () => {
  const prefix = queryKeys.pipelines.pages()
  const key = queryKeys.pipelines.versions({ only_different: false, show_empty: false })

  assert.deepEqual(key.slice(0, prefix.length), [...prefix])
})
