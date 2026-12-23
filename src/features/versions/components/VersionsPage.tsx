import { Center, Group, Loader, Stack, Switch, Text, Title } from '@mantine/core'
import { type ReactNode, useState } from 'react'
import { ErrorState } from '../../../components/common/ErrorState'
import { FilterBar } from '../../../components/common/FilterBar'
import { useNow } from '../../../hooks/useNow'
import type { AppVersion } from '../../../types/views'
import { formatRelativeTime } from '../../../utils/formatRelativeTime'
import { useVersionBoard } from '../queries/useVersionBoard'
import { VersionDetails } from './VersionDetails'
import { VersionGrid } from './VersionGrid'

export function VersionsPage(): ReactNode {
  const now = useNow(30_000)
  const [search, setSearch] = useState('')
  const [environment, setEnvironment] = useState<string | null>(null)
  const [onlyDifferent, setOnlyDifferent] = useState(false)
  const [showEmpty, setShowEmpty] = useState(false)
  const [opened, setOpened] = useState<AppVersion | null>(null)

  const { data, isLoading, error, refetch, isFetching } = useVersionBoard({
    search: search || undefined,
    environment: environment || undefined,
    only_different: onlyDifferent,
    show_empty: showEmpty,
  })

  return (
    <Stack p="md" gap="md" h="100%">
      <Group justify="space-between">
        <Title order={3}>Versions</Title>
        {data?.updated_at && (
          <Text size="sm" c="dimmed">
            Updated {formatRelativeTime(data.updated_at, now)}
          </Text>
        )}
      </Group>
      <FilterBar
        filters={{
          search: { value: search, onChange: setSearch, placeholder: 'Search service, image or tag' },
          organization: {
            value: environment,
            onChange: setEnvironment,
            options: data?.all_environments ?? [],
            label: 'Environment',
            allLabel: 'All environments',
          },
        }}
      />
      <Group gap="lg">
        <Switch
          label="Only services that differ"
          checked={onlyDifferent}
          onChange={(event) => setOnlyDifferent(event.currentTarget.checked)}
        />
        <Switch
          label="Show apps without images"
          checked={showEmpty}
          onChange={(event) => setShowEmpty(event.currentTarget.checked)}
        />
      </Group>
      {isLoading && (
        <Center p="xl">
          <Loader />
        </Center>
      )}
      {error && !data && (
        <ErrorState title="Couldn't load versions" error={error} onRetry={() => void refetch()} retrying={isFetching} />
      )}
      {data && data.services.length === 0 && (
        <Text c="dimmed" ta="center" p="xl">
          {data.all_environments.length === 0
            ? 'No running versions yet. Refresh your providers to load them.'
            : 'No services match these filters'}
        </Text>
      )}
      {data && data.services.length > 0 && (
        <>
          <VersionGrid board={data} onOpen={setOpened} />
          <Text size="sm" c="dimmed">
            Showing {data.services.length} of {data.total} services
          </Text>
        </>
      )}
      <VersionDetails app={opened} now={now} onClose={() => setOpened(null)} />
    </Stack>
  )
}
