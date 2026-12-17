export type Role = 'viewer' | 'operator' | 'admin'

export interface Permissions {
  operate: boolean
  configure: boolean
  manage_users: boolean
}

export interface CurrentUser {
  email: string
  role: Role
  can: Permissions
}

export interface UserView {
  email: string
  role: Role
  locked: boolean
  first_seen_at: string | null
  last_seen_at: string | null
}

export const FULL_ACCESS: Permissions = { operate: true, configure: true, manage_users: true }
