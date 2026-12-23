import assert from 'node:assert/strict'
import { after, afterEach, type TestContext, test } from 'node:test'

import { GlobalRegistrator } from '@happy-dom/global-registrator'

import type { AppVersion, ServiceVersions, VersionBoard, VersionQuery } from '../../../types/views'

GlobalRegistrator.register({ width: 1400, height: 900 })

const { act, cleanup, fireEvent, render, waitFor, within } = await import('@testing-library/react')
const { MantineProvider } = await import('@mantine/core')
const { QueryClient, QueryClientProvider } = await import('@tanstack/react-query')
const { MemoryRouter } = await import('react-router-dom')
const { service } = await import('../../../services/service')
const { VersionsPage } = await import('./VersionsPage')

const image = (tag: string) => ({ image: `acme/web:release-web.${tag}`, short_tag: tag })

function app(environment: string, tags: string[], extra: Partial<AppVersion> = {}): AppVersion {
  return {
    pipeline_id: `stub__1__${environment}-web`,
    name: `${environment}-web`,
    main: tags.map(image),
    others: [],
    multiple_versions: false,
    sync_status: 'Synced',
    health_status: 'Healthy',
    last_sync_time: '2026-12-20T10:00:00Z',
    revision: 'abc123def456',
    namespace: 'web-ns',
    cluster: 'https://10.0.0.1',
    ...extra,
  }
}

function board(dev: AppVersion[], qa: AppVersion[] = []): VersionBoard {
  const web: ServiceVersions = {
    service: 'web',
    differs: true,
    cells: [
      { environment: 'dev', apps: dev },
      { environment: 'qa', apps: qa },
    ],
  }
  return {
    environments: ['dev', 'qa'],
    all_environments: ['dev', 'qa'],
    services: [web],
    total: 3,
    without_images: 0,
    updated_at: '2026-12-23T10:00:00Z',
  }
}

let client = new QueryClient()

function mount(context: TestContext, answer: VersionBoard | Error | (() => VersionBoard)): VersionQuery[] {
  const queries: VersionQuery[] = []
  context.mock.method(service, 'getVersionBoard', async (query: VersionQuery) => {
    queries.push(query)
    if (answer instanceof Error) {
      throw answer
    }
    return typeof answer === 'function' ? answer() : answer
  })
  client = new QueryClient({ defaultOptions: { queries: { retry: false } } })
  render(
    <MantineProvider env="test">
      <QueryClientProvider client={client}>
        <MemoryRouter initialEntries={['/versions']}>
          <VersionsPage />
        </MemoryRouter>
      </QueryClientProvider>
    </MantineProvider>
  )
  return queries
}

const body = () => within(document.body)

afterEach(async () => {
  await act(async () => cleanup())
})
after(() => GlobalRegistrator.unregister())

test('cells show short tags under their environment', async (context) => {
  mount(context, board([app('dev', ['prod.1.4.0'])], [app('qa', ['LAB.7082.1'])]))
  await waitFor(() => assert.ok(body().getByText('prod.1.4.0')))

  assert.deepEqual(
    body()
      .getAllByRole('columnheader')
      .map((header) => header.textContent),
    ['Service', 'dev', 'qa']
  )
  const cells = body().getAllByRole('cell')
  assert.ok(within(cells[0] ?? document.body).getByText('prod.1.4.0'))
  assert.ok(within(cells[1] ?? document.body).getByText('LAB.7082.1'))
  assert.ok(body().getByText('Differs'))
  assert.ok(body().getByText('Showing 1 of 3 services'))
})

test('more than two images collapse and several tags are marked', async (context) => {
  mount(context, board([app('dev', ['1', '2', '3', '4'], { multiple_versions: true })]))

  await waitFor(() => assert.ok(body().getByText('+2 more')))
  assert.equal(body().queryByText('3'), null)
  assert.ok(body().getByText('Multiple versions'))
})

test('copy gives the full image and keeps the details closed', async (context) => {
  const copied: string[] = []
  context.mock.method(navigator.clipboard, 'writeText', async (text: string) => {
    copied.push(text)
  })
  mount(context, board([app('dev', ['1.2'])]))

  fireEvent.click(await body().findByRole('button', { name: 'Copy acme/web:release-web.1.2' }))

  await waitFor(() => assert.deepEqual(copied, ['acme/web:release-web.1.2']))
  assert.equal(body().queryByRole('dialog'), null)
})

test('a cell opens details with every image and a pipeline link', async (context) => {
  const others = [{ image: 'busybox:1.36', short_tag: '1.36' }]
  mount(context, board([app('dev', ['1.2'], { others })]))

  const open = await body().findByRole('button', { name: 'dev-web 1.2, show details' })
  assert.equal(open.tagName, 'BUTTON')
  fireEvent.click(open)

  const dialog = within(await body().findByRole('dialog'))
  for (const text of ['acme/web:release-web.1.2', 'busybox:1.36', 'Synced', 'Healthy', 'abc123def456', 'web-ns']) {
    assert.ok(dialog.getByText(text), text)
  }
  assert.equal(dialog.getByRole('link', { name: 'Open pipeline' }).getAttribute('href'), '/pipelines/stub__1__dev-web')
})

test('two apps in one cell are told apart by name', async (context) => {
  mount(context, board([app('dev', ['1']), app('dev', ['2'], { name: 'other-web', pipeline_id: 'other' })]))

  await waitFor(() => assert.ok(body().getByText('other-web')))
  assert.ok(body().getByText('dev-web'))
})

test('an app without images says so', async (context) => {
  mount(context, board([app('dev', [])]))

  assert.ok(await body().findByRole('button', { name: 'dev-web No image, show details' }))
})

test('filters reach the server', async (context) => {
  const queries = mount(context, board([app('dev', ['1'])]))
  await waitFor(() => assert.ok(body().getByText('web')))
  assert.deepEqual(queries[0], {
    search: undefined,
    environment: undefined,
    only_different: false,
    show_empty: false,
  })

  fireEvent.click(body().getByRole('switch', { name: 'Only services that differ' }))
  fireEvent.click(body().getByRole('switch', { name: 'Show apps without images' }))
  fireEvent.click(body().getByRole('combobox', { name: 'Environment' }))
  fireEvent.click(await body().findByRole('option', { name: 'qa', hidden: true }))

  await waitFor(() =>
    assert.deepEqual(queries.at(-1), {
      search: undefined,
      environment: 'qa',
      only_different: true,
      show_empty: true,
    })
  )
})

test('a failed read offers a retry', async (context) => {
  mount(context, new Error('boom'))

  await waitFor(() => assert.ok(body().getByText("Couldn't load versions")))
  assert.ok(body().getByRole('button', { name: /Retry/ }))
})

const nothing: VersionBoard = {
  environments: [],
  all_environments: [],
  services: [],
  total: 0,
  without_images: 0,
  updated_at: null,
}

test('an empty cache suggests a refresh', async (context) => {
  mount(context, nothing)
  await waitFor(() => assert.ok(body().getByText('No running versions yet. Refresh your providers to load them.')))
})

test('filters that match nothing say so', async (context) => {
  mount(context, { ...board([]), services: [] })
  await waitFor(() => assert.ok(body().getByText('No services match these filters')))
})

test('open details follow a refetch', async (context) => {
  let tag = '1'
  mount(context, () => board([app('dev', [tag], { sync_status: tag === '1' ? 'OutOfSync' : 'Synced' })]))
  fireEvent.click(await body().findByRole('button', { name: 'dev-web 1, show details' }))
  const dialog = within(await body().findByRole('dialog'))
  assert.ok(dialog.getByText('OutOfSync'))

  tag = '2'
  await act(async () => client.invalidateQueries())

  await waitFor(() => assert.ok(dialog.getByText('acme/web:release-web.2')))
  assert.ok(dialog.getByText('Synced'))
  assert.equal(dialog.queryByText('acme/web:release-web.1'), null)
})

test('the switch says how many apps have no image', async (context) => {
  mount(context, { ...board([app('dev', ['1'])]), without_images: 43 })

  assert.ok(await body().findByRole('switch', { name: 'Show apps without images (43)' }))
})

test('a board where no app reports an image says so', async (context) => {
  mount(context, { ...board([]), services: [], total: 0, without_images: 4 })
  await waitFor(() => assert.ok(body().getByText('None of these apps report an image')))
})
