import { FULL_ACCESS } from '../../types/auth'
import type { UsersService } from '../types'

const unsupported = async (): Promise<never> => {
  throw new Error('User management is not available in the desktop app')
}

export const usersTauriService: UsersService = {
  getCurrentUser: async () => ({ email: '', role: 'admin', can: FULL_ACCESS }),
  listUsers: unsupported,
  addUser: unsupported,
  setUserRole: unsupported,
  removeUser: unsupported,
}
