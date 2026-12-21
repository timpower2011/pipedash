import { ActionIcon, Center, NavLink, Tooltip } from '@mantine/core'
import { IconActivity } from '@tabler/icons-react'
import type { ReactNode } from 'react'
import { Link, useLocation } from 'react-router-dom'

export function LiveNavEntry({ compact }: { compact: boolean }): ReactNode {
  const active = useLocation().pathname === '/live'
  const current = active ? ('page' as const) : undefined

  if (compact) {
    return (
      <Center pt="sm">
        <Tooltip label="Live" position="right">
          <ActionIcon
            component={Link}
            to="/live"
            aria-label="Live"
            aria-current={current}
            variant={active ? 'light' : 'subtle'}
            size="lg"
          >
            <IconActivity size={20} />
          </ActionIcon>
        </Tooltip>
      </Center>
    )
  }

  return (
    <NavLink
      component={Link}
      to="/live"
      label="Live"
      aria-current={current}
      active={active}
      leftSection={<IconActivity size={18} />}
    />
  )
}
