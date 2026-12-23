import { Badge, Group, Stack, Text, UnstyledButton } from '@mantine/core'
import type { ReactNode } from 'react'
import { CopyButton } from '../../../components/atoms/CopyButton'
import type { AppVersion, VersionCell } from '../../../types/views'

const SHOWN_IMAGES = 2

interface VersionCellContentProps {
  cell: VersionCell
  onOpen: (app: AppVersion) => void
}

export function VersionCellContent({ cell, onOpen }: VersionCellContentProps): ReactNode {
  return (
    <Stack gap="xs">
      {cell.apps.map((app) => (
        <Stack key={app.pipeline_id} gap={2} align="flex-start">
          {cell.apps.length > 1 && (
            <Text size="xs" c="dimmed">
              {app.name}
            </Text>
          )}
          {app.main.slice(0, SHOWN_IMAGES).map((version) => (
            <Group key={version.image} gap={4} wrap="nowrap">
              <UnstyledButton
                aria-label={`${app.name} ${version.short_tag}, show details`}
                title={version.image}
                onClick={() => onOpen(app)}
              >
                <Text size="sm" ff="monospace" style={{ whiteSpace: 'nowrap' }}>
                  {version.short_tag}
                </Text>
              </UnstyledButton>
              <CopyButton value={version.image} label={`Copy ${version.image}`} />
            </Group>
          ))}
          {app.main.length > SHOWN_IMAGES && (
            <UnstyledButton onClick={() => onOpen(app)}>
              <Text size="xs" c="dimmed">
                +{app.main.length - SHOWN_IMAGES} more
              </Text>
            </UnstyledButton>
          )}
          {app.main.length === 0 && (
            <UnstyledButton aria-label={`${app.name} No image, show details`} onClick={() => onOpen(app)}>
              <Text size="sm" c="dimmed">
                No image
              </Text>
            </UnstyledButton>
          )}
          {app.multiple_versions && (
            <Badge size="xs" variant="light" color="orange">
              Multiple versions
            </Badge>
          )}
        </Stack>
      ))}
    </Stack>
  )
}
