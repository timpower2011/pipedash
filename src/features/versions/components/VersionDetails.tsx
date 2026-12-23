import { Anchor, Code, Group, Stack, Text } from '@mantine/core'
import type { ReactNode } from 'react'
import { Link, useLocation } from 'react-router-dom'
import { CopyButton } from '../../../components/atoms/CopyButton'
import { StandardModal } from '../../../components/common/StandardModal'
import { pushState } from '../../../components/layout/mobileChrome'
import type { AppVersion, ImageVersion } from '../../../types/views'
import { formatRelativeTime } from '../../../utils/formatRelativeTime'

function ImageList({ title, images }: { title: string; images: ImageVersion[] }): ReactNode {
  if (images.length === 0) {
    return null
  }

  return (
    <Stack gap={4}>
      <Text size="sm" fw={600}>
        {title}
      </Text>
      {images.map(({ image }) => (
        <Group key={image} gap="xs" wrap="nowrap">
          <Code style={{ overflowWrap: 'anywhere' }}>{image}</Code>
          <CopyButton value={image} label={`Copy ${image}`} />
        </Group>
      ))}
    </Stack>
  )
}

interface VersionDetailsProps {
  app: AppVersion | null
  now: number
  onClose: () => void
}

export function VersionDetails({ app, now, onClose }: VersionDetailsProps): ReactNode {
  const location = useLocation()
  const details = app && [
    { label: 'Sync', value: app.sync_status },
    { label: 'Health', value: app.health_status },
    { label: 'Last sync', value: app.last_sync_time && formatRelativeTime(app.last_sync_time, now) },
    { label: 'Git revision', value: app.revision },
    { label: 'Namespace', value: app.namespace },
    { label: 'Cluster', value: app.cluster },
  ]

  return (
    <StandardModal opened={app !== null} onClose={onClose} title={app?.name ?? ''} size="lg">
      {app && (
        <Stack gap="md">
          <ImageList title="Version" images={app.main} />
          <ImageList title="Helper images" images={app.others} />
          <Stack gap={4}>
            {details
              ?.filter(({ value }) => value)
              .map(({ label, value }) => (
                <Group key={label} gap="sm" wrap="nowrap" align="flex-start">
                  <Text size="sm" c="dimmed" w={110} style={{ flexShrink: 0 }}>
                    {label}
                  </Text>
                  <Text size="sm" style={{ overflowWrap: 'anywhere' }}>
                    {value}
                  </Text>
                </Group>
              ))}
          </Stack>
          <Anchor
            component={Link}
            size="sm"
            to={`/pipelines/${encodeURIComponent(app.pipeline_id)}`}
            state={pushState(location.pathname, location.search, location.state)}
          >
            Open pipeline
          </Anchor>
        </Stack>
      )}
    </StandardModal>
  )
}
