import { Badge, Box, Group, Table, Text } from '@mantine/core'
import type { ReactNode } from 'react'
import type { AppVersion, VersionBoard } from '../../../types/views'
import { VersionCellContent } from './VersionCellContent'
import classes from './VersionGrid.module.css'

interface VersionGridProps {
  board: VersionBoard
  onOpen: (app: AppVersion) => void
}

export function VersionGrid({ board, onOpen }: VersionGridProps): ReactNode {
  return (
    <Box className={classes.scroll}>
      <Table withTableBorder verticalSpacing="sm" className={classes.table}>
        <Table.Thead>
          <Table.Tr>
            <Table.Th scope="col" className={classes.service}>
              Service
            </Table.Th>
            {board.environments.map((environment) => (
              <Table.Th key={environment} scope="col">
                {environment}
              </Table.Th>
            ))}
          </Table.Tr>
        </Table.Thead>
        <Table.Tbody>
          {board.services.map((row) => (
            <Table.Tr key={row.service}>
              <Table.Th scope="row" className={classes.service}>
                <Group gap="xs" wrap="nowrap">
                  <Text size="sm" fw={500}>
                    {row.service}
                  </Text>
                  {row.differs && (
                    <Badge size="xs" variant="light" color="gray" style={{ flexShrink: 0 }}>
                      Differs
                    </Badge>
                  )}
                </Group>
              </Table.Th>
              {row.cells.map((cell) => (
                <Table.Td key={cell.environment}>
                  <VersionCellContent cell={cell} onOpen={onOpen} />
                </Table.Td>
              ))}
            </Table.Tr>
          ))}
        </Table.Tbody>
      </Table>
    </Box>
  )
}
