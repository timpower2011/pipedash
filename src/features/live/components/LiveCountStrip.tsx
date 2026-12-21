import { Paper, SimpleGrid, Text, UnstyledButton } from '@mantine/core'
import type { ReactNode } from 'react'
import type { PipelineStatus } from '../../../types/pipelines'
import type { LiveCounts } from '../../../types/views'

const TILES: { key: keyof LiveCounts; status: PipelineStatus; label: string; color: string }[] = [
  { key: 'running', status: 'running', label: 'Running', color: 'blue' },
  { key: 'queued', status: 'pending', label: 'Queued', color: 'yellow' },
  { key: 'success', status: 'success', label: 'Success', color: 'green' },
  { key: 'failed', status: 'failed', label: 'Failed', color: 'red' },
]

interface LiveCountStripProps {
  counts: LiveCounts
  selected: PipelineStatus[]
  onToggle: (status: PipelineStatus) => void
}

export function LiveCountStrip({ counts, selected, onToggle }: LiveCountStripProps): ReactNode {
  return (
    <SimpleGrid cols={{ base: 2, sm: 4 }} spacing="sm">
      {TILES.map((tile) => {
        const pressed = selected.includes(tile.status)

        return (
          <UnstyledButton key={tile.key} aria-pressed={pressed} onClick={() => onToggle(tile.status)}>
            <Paper
              withBorder
              p="md"
              radius="md"
              style={{ borderColor: pressed ? `var(--mantine-color-${tile.color}-6)` : undefined }}
            >
              <Text size="sm" c="dimmed">
                {tile.label}
              </Text>
              <Text fz={28} fw={700} c={`${tile.color}.6`}>
                {counts[tile.key]}
              </Text>
            </Paper>
          </UnstyledButton>
        )
      })}
    </SimpleGrid>
  )
}
