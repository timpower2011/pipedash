import {
  SETTINGS_SECTIONS,
  type SettingsSection,
  type SettingsSectionItem,
} from '../../../components/common/SettingsSidebar'
import { useCurrentUser } from '../../auth/queries/useCurrentUser'

const UNCONFIGURED_SECTIONS: ReadonlySet<SettingsSection> = new Set(['providers', 'about'])

export function useSettingsSections(): SettingsSectionItem[] {
  const { user, can } = useCurrentUser()

  return SETTINGS_SECTIONS.filter((section) =>
    section.id === 'users' ? user?.can.manage_users === true : can.configure || UNCONFIGURED_SECTIONS.has(section.id)
  )
}
