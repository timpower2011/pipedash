import assert from 'node:assert/strict'
import { after, afterEach, test } from 'node:test'

import { GlobalRegistrator } from '@happy-dom/global-registrator'

GlobalRegistrator.register({ width: 1400, height: 900 })

const { act, cleanup, render, within } = await import('@testing-library/react')
const { MantineProvider } = await import('@mantine/core')
const { MemoryRouter } = await import('react-router-dom')
const { IconVersions } = await import('@tabler/icons-react')
const { PageNavEntry } = await import('./PageNavEntry')

afterEach(async () => {
  await act(async () => cleanup())
})
after(() => GlobalRegistrator.unregister())

for (const compact of [false, true]) {
  test(`links to its page in the ${compact ? 'rail' : 'tree'} and marks it current there`, () => {
    render(
      <MantineProvider env="test">
        <MemoryRouter initialEntries={['/versions']}>
          <PageNavEntry to="/versions" label="Versions" icon={IconVersions} compact={compact} />
        </MemoryRouter>
      </MantineProvider>
    )
    const link = within(document.body).getByRole('link', { name: /Versions/ })

    assert.equal(link.getAttribute('href'), '/versions')
    assert.equal(link.getAttribute('aria-current'), 'page')
  })
}
