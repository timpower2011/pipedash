import { Anchor, Group, Table, Text } from '@mantine/core'
import type { ReactNode } from 'react'
import { Link } from 'react-router-dom'
import { ProviderIcon } from '../../../components/atoms/ProviderIcon'
import { PipelineStatusBadge } from '../../../components/common/PipelineStatusBadge'
import { useNow } from '../../../hooks/useNow'
import type { ProviderSummary } from '../../../types/providers'
import type { LiveRow } from '../../../types/views'
import { formatRelativeTime } from '../../../utils/formatRelativeTime'

interface LiveBoardListProps {
  rows: LiveRow[]
  providers: ProviderSummary[]
  linkState: unknown
  onOpen: (to: string) => void
  onViewRun: (pipelineId: string, runNumber: number) => void
}

interface RowNameProps {
  row: LiveRow
  to: string
  linkState: unknown
  onOpen: () => void
}

function RowName({ row, to, linkState, onOpen }: RowNameProps): ReactNode {
  const shared = { size: 'sm', fw: 500, c: 'inherit', 'data-testid': 'live-row-name' } as const

  if (row.run_number === null) {
    return (
      <Anchor {...shared} component={Link} to={to} state={linkState} onClick={(event) => event.stopPropagation()}>
        {row.name}
      </Anchor>
    )
  }

  return (
    <Anchor
      {...shared}
      component="button"
      type="button"
      ta="left"
      onClick={(event) => {
        event.stopPropagation()
        onOpen()
      }}
    >
      {row.name} #{row.run_number}
    </Anchor>
  )
}

interface LiveBoardRowProps extends Omit<LiveBoardListProps, 'rows'> {
  row: LiveRow
  now: number
}

function LiveBoardRow({ row, now, providers, linkState, onOpen, onViewRun }: LiveBoardRowProps): ReactNode {
  const provider = providers.find((p) => p.id === row.provider_id)
  const providerName = provider?.name ?? row.provider_type
  const to = `/pipelines/${encodeURIComponent(row.id)}`
  const open = () => (row.run_number === null ? onOpen(to) : onViewRun(row.id, row.run_number))

  return (
    <Table.Tr style={{ cursor: 'pointer' }} onClick={open}>
      <Table.Td>
        <RowName row={row} to={to} linkState={linkState} onOpen={open} />
      </Table.Td>
      <Table.Td>
        <Group gap="xs" wrap="nowrap">
          <ProviderIcon name={providerName} icon={provider?.icon ?? null} size={20} />
          <Text size="sm">{providerName}</Text>
        </Group>
      </Table.Td>
      <Table.Td>
        <Text size="sm">{row.repository}</Text>
      </Table.Td>
      <Table.Td>
        <Text size="sm">{row.branch ?? ''}</Text>
      </Table.Td>
      <Table.Td>
        <PipelineStatusBadge pipeline={row} provider={provider} />
      </Table.Td>
      <Table.Td>
        <Text size="sm" c="dimmed">
          {row.last_run ? formatRelativeTime(row.last_run, now) : ''}
        </Text>
      </Table.Td>
    </Table.Tr>
  )
}

export function LiveBoardList({ rows, ...shared }: LiveBoardListProps): ReactNode {
  const now = useNow(30_000)

  return (
    <Table highlightOnHover verticalSpacing="sm">
      <Table.Thead>
        <Table.Tr>
          <Table.Th>Pipeline</Table.Th>
          <Table.Th>Provider</Table.Th>
          <Table.Th>Repository</Table.Th>
          <Table.Th>Branch</Table.Th>
          <Table.Th>Status</Table.Th>
          <Table.Th>Last activity</Table.Th>
        </Table.Tr>
      </Table.Thead>
      <Table.Tbody>
        {rows.map((row) => (
          <LiveBoardRow key={`${row.id}#${row.run_number ?? ''}`} row={row} now={now} {...shared} />
        ))}
      </Table.Tbody>
    </Table>
  )
}
