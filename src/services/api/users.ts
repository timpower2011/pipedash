import type { CurrentUser, UserView } from '../../types/auth'
import { getHttpStatus } from '../../types/errors'
import type { HttpClient } from '../http'
import type { UsersService } from '../types'

const userPath = (email: string): string => `/users/${encodeURIComponent(email)}`

export function createUsersApi(client: HttpClient): UsersService {
  return {
    getCurrentUser: async () => {
      try {
        return await client.get<CurrentUser>('/me')
      } catch (error) {
        if (getHttpStatus(error) === 404) {
          return null
        }
        throw error
      }
    },

    listUsers: async () => client.get<UserView[]>('/users'),

    addUser: async (email, role) => client.post<UserView>('/users', { email, role }),

    setUserRole: async (email, role) => client.put<UserView>(`${userPath(email)}/role`, { role }),

    removeUser: async (email) => {
      await client.requestVoid('DELETE', userPath(email))
    },
  }
}
