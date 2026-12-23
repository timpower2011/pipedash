import { ActionIcon, Center, NavLink, Tooltip } from '@mantine/core'
import type { Icon } from '@tabler/icons-react'
import type { ReactNode } from 'react'
import { Link, useLocation } from 'react-router-dom'

interface PageNavEntryProps {
  to: string
  label: string
  icon: Icon
  compact: boolean
}

export function PageNavEntry({ to, label, icon: PageIcon, compact }: PageNavEntryProps): ReactNode {
  const active = useLocation().pathname === to
  const current = active ? ('page' as const) : undefined

  if (compact) {
    return (
      <Center pt="sm">
        <Tooltip label={label} position="right">
          <ActionIcon
            component={Link}
            to={to}
            aria-label={label}
            aria-current={current}
            variant={active ? 'light' : 'subtle'}
            size="lg"
          >
            <PageIcon size={20} />
          </ActionIcon>
        </Tooltip>
      </Center>
    )
  }

  return (
    <NavLink
      component={Link}
      to={to}
      label={label}
      aria-current={current}
      active={active}
      leftSection={<PageIcon size={18} />}
    />
  )
}
