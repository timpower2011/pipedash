import assert from 'node:assert/strict'
import { after, afterEach, test } from 'node:test'

import { GlobalRegistrator } from '@happy-dom/global-registrator'

import type { PipelineStatus } from '../../../types/pipelines'

GlobalRegistrator.register({ width: 1400, height: 900 })

const { act, cleanup, fireEvent, render, within } = await import('@testing-library/react')
const { MantineProvider } = await import('@mantine/core')
const { LiveCountStrip } = await import('./LiveCountStrip')

const counts = { running: 3, queued: 2, success: 7, failed: 1 }

afterEach(async () => {
  await act(async () => cleanup())
})
after(() => GlobalRegistrator.unregister())

function mount(selected: PipelineStatus[], onToggle: (status: PipelineStatus) => void = () => {}) {
  render(
    <MantineProvider env="test">
      <LiveCountStrip counts={counts} selected={selected} onToggle={onToggle} />
    </MantineProvider>
  )
}

test('shows the four tiles with their counts', () => {
  mount([])
  const body = within(document.body)

  for (const [label, count] of [
    ['Running', '3'],
    ['Queued', '2'],
    ['Success', '7'],
    ['Failed', '1'],
  ] as const) {
    const tile = body.getByRole('button', { name: new RegExp(label) })
    assert.ok(within(tile).getByText(count), label)
  }
})

test('clicking a tile toggles its status', () => {
  const toggled: PipelineStatus[] = []
  mount([], (status) => toggled.push(status))

  fireEvent.click(within(document.body).getByRole('button', { name: /Queued/ }))

  assert.deepEqual(toggled, ['pending'])
})

test('a selected tile is pressed', () => {
  mount(['running'])
  const body = within(document.body)

  assert.equal(body.getByRole('button', { name: /Running/ }).getAttribute('aria-pressed'), 'true')
  assert.equal(body.getByRole('button', { name: /Failed/ }).getAttribute('aria-pressed'), 'false')
})
