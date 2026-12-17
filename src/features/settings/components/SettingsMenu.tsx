import { Stack } from '@mantine/core'
import { IconLock } from '@tabler/icons-react'
import type { ReactNode } from 'react'
import type { SettingsSection } from '../../../components/common/SettingsSidebar'
import { IosGroup, IosRow } from '../../../components/ios/IosList'
import { useLockVault, useVaultStatus } from '../../../queries/useVaultQueries'
import { lockMeansSomething } from '../../../utils/appLock'
import { useSettingsSections } from '../hooks/useSettingsSections'

const GROUPS: SettingsSection[][] = [
  ['general', 'notifications', 'providers', 'devices', 'users'],
  ['metrics', 'cache', 'storage'],
  ['about'],
]

export function SettingsMenu(): ReactNode {
  const { data: vaultStatus } = useVaultStatus()
  const lockVault = useLockVault()
  const sections = useSettingsSections()
  const canLock = vaultStatus ? lockMeansSomething(vaultStatus) && vaultStatus.is_unlocked : false

  return (
    <Stack gap="lg" pb="md">
      {GROUPS.filter((ids) => ids.some((id) => sections.some((item) => item.id === id))).map((ids) => (
        <IosGroup key={ids.join()}>
          {ids.map((id) => {
            const section = sections.find((item) => item.id === id)

            if (!section) {
              return null
            }

            return <IosRow key={id} title={section.label} icon={section.icon} to={`/settings/${id}`} />
          })}
        </IosGroup>
      ))}
      {canLock && (
        <IosGroup footer="Pipedash asks you to unlock it again before it shows your pipelines.">
          <IosRow
            title="Lock Pipedash"
            icon={<IconLock size={16} />}
            disabled={lockVault.isPending}
            onClick={() => lockVault.mutate()}
          />
        </IosGroup>
      )}
    </Stack>
  )
}
