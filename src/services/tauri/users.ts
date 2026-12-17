import type { UsersService } from '../types'

const unsupported = async (): Promise<never> => {
  throw new Error('User management is not available in the desktop app')
}

export const usersTauriService: UsersService = {
  getCurrentUser: async () => null,
  listUsers: unsupported,
  addUser: unsupported,
  setUserRole: unsupported,
  removeUser: unsupported,
}
