import { Group, Table, Text } from '@mantine/core'
import type { ReactNode } from 'react'
import { ProviderIcon } from '../../../components/atoms/ProviderIcon'
import { PipelineStatusBadge } from '../../../components/common/PipelineStatusBadge'
import { useNow } from '../../../hooks/useNow'
import type { ProviderSummary } from '../../../types/providers'
import type { ViewPipeline } from '../../../types/views'
import { formatRelativeTime } from '../../../utils/formatRelativeTime'

interface LiveBoardListProps {
  rows: ViewPipeline[]
  providers: ProviderSummary[]
  onOpen: (pipeline: ViewPipeline) => void
}

export function LiveBoardList({ rows, providers, onOpen }: LiveBoardListProps): ReactNode {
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
        {rows.map((row) => {
          const provider = providers.find((p) => p.id === row.provider_id)

          return (
            <Table.Tr key={row.id} style={{ cursor: 'pointer' }} onClick={() => onOpen(row)}>
              <Table.Td>
                <Text size="sm" fw={500} data-testid="live-row-name">
                  {row.name}
                </Text>
              </Table.Td>
              <Table.Td>
                <Group gap="xs" wrap="nowrap">
                  <ProviderIcon name={provider?.name ?? row.provider_type} icon={provider?.icon ?? null} size={20} />
                  <Text size="sm">{provider?.name ?? row.provider_type}</Text>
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
        })}
      </Table.Tbody>
    </Table>
  )
}
