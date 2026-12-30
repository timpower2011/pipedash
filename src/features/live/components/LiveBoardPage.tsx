import { Center, Group, Loader, Stack, Text, Title } from '@mantine/core'
import { type ReactNode, useState } from 'react'
import { useLocation, useNavigate } from 'react-router-dom'
import { ErrorState } from '../../../components/common/ErrorState'
import { FilterBar } from '../../../components/common/FilterBar'
import { pushState } from '../../../components/layout/mobileChrome'
import { useNow } from '../../../hooks/useNow'
import { STATUS_META } from '../../../theme/status'
import type { PipelineStatus } from '../../../types/pipelines'
import type { ProviderSummary } from '../../../types/providers'
import { isDateRange } from '../../../utils/dateRange'
import { formatRelativeTime } from '../../../utils/formatRelativeTime'
import { useLiveBoard } from '../queries/useLiveBoard'
import { LiveBoardList } from './LiveBoardList'
import { LiveCountStrip } from './LiveCountStrip'

const isPipelineStatus = (value: string): value is PipelineStatus => Object.hasOwn(STATUS_META, value)

function pick<T>(list: T[], value: T, selected: boolean): T[] {
  const rest = list.filter((item) => item !== value)

  return selected ? [...rest, value] : rest
}

interface LiveBoardPageProps {
  providers: ProviderSummary[]
  onViewRun: (pipelineId: string, runNumber: number) => void
}

export function LiveBoardPage({ providers, onViewRun }: LiveBoardPageProps): ReactNode {
  const navigate = useNavigate()
  const location = useLocation()
  const linkState = pushState(location.pathname, location.search, location.state)
  const now = useNow(30_000)
  const [statuses, setStatuses] = useState<PipelineStatus[]>([])
  const [search, setSearch] = useState('')
  const [providerIds, setProviderIds] = useState<number[]>([])
  const [organization, setOrganization] = useState<string | null>(null)
  const [dateRange, setDateRange] = useState<string | null>('24h')

  const { data, isLoading, error, refetch, isFetching } = useLiveBoard({
    statuses,
    search: search || undefined,
    provider_ids: providerIds,
    organization: organization ?? undefined,
    date_range: isDateRange(dateRange) ? dateRange : undefined,
    all_time: isDateRange(dateRange) ? undefined : true,
    utc_offset_minutes: -new Date().getTimezoneOffset(),
  })

  const toggle = (status: PipelineStatus) => setStatuses((current) => pick(current, status, !current.includes(status)))
  const providerOptions = (data?.facets.provider_ids ?? []).map((id) => ({
    value: String(id),
    label: providers.find((p) => p.id === id)?.name ?? String(id),
  }))

  return (
    <Stack p="md" gap="md">
      <Group justify="space-between">
        <Title order={3}>Live</Title>
        {data?.updated_at && (
          <Text size="sm" c="dimmed">
            Updated {formatRelativeTime(data.updated_at, now)}
          </Text>
        )}
      </Group>
      <FilterBar
        filters={{
          search: { value: search, onChange: setSearch, placeholder: 'Search pipelines' },
          status: {
            value: statuses,
            onSelect: (value, selected) => {
              if (isPipelineStatus(value)) {
                setStatuses((current) => pick(current, value, selected))
              }
            },
            onClear: () => setStatuses([]),
          },
          providers: {
            value: providerIds.map(String),
            onSelect: (value, selected) => setProviderIds((current) => pick(current, Number(value), selected)),
            onClear: () => setProviderIds([]),
            options: providerOptions,
          },
          organization: { value: organization, onChange: setOrganization, options: data?.facets.organizations ?? [] },
          dateRange: { value: dateRange, onChange: setDateRange },
        }}
        onClearAll={() => {
          setSearch('')
          setProviderIds([])
          setOrganization(null)
          setDateRange('24h')
          setStatuses([])
        }}
      />
      {data && <LiveCountStrip counts={data.counts} selected={statuses} onToggle={toggle} />}
      {isLoading && (
        <Center p="xl">
          <Loader />
        </Center>
      )}
      {error && !data && (
        <ErrorState
          title="Couldn't load the live board"
          error={error}
          onRetry={() => void refetch()}
          retrying={isFetching}
        />
      )}
      {data && data.rows.length === 0 && (
        <Text c="dimmed" ta="center" p="xl">
          Nothing running or finished in this window
        </Text>
      )}
      {data && data.rows.length > 0 && (
        <LiveBoardList
          rows={data.rows}
          providers={providers}
          linkState={linkState}
          onOpen={(to) => navigate(to, { state: linkState })}
          onViewRun={onViewRun}
        />
      )}
      {data && data.total > data.rows.length && (
        <Text size="sm" c="dimmed" ta="center">
          Showing {data.rows.length} of {data.total}
        </Text>
      )}
    </Stack>
  )
}
