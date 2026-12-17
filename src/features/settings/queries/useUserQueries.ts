import {
  type UseMutationResult,
  type UseQueryResult,
  useMutation,
  useQuery,
  useQueryClient,
} from '@tanstack/react-query'

import { STALE_TIMES } from '../../../lib/cacheConfig'
import { queryKeys } from '../../../lib/queryKeys'
import { service } from '../../../services/service'
import type { Role, UserView } from '../../../types/auth'
import { displayErrorNotification } from '../../../utils/errorDisplay'

export interface RoleChange {
  email: string
  role: Role
}

export function useUsers(): UseQueryResult<UserView[], Error> {
  return useQuery({
    queryKey: queryKeys.users(),
    queryFn: () => service.listUsers(),
    staleTime: STALE_TIMES.FAST_CHANGING,
  })
}

function useUserMutation<T>(
  mutationFn: (input: T) => Promise<unknown>,
  failure: string
): UseMutationResult<unknown, unknown, T> {
  const queryClient = useQueryClient()

  return useMutation<unknown, unknown, T>({
    mutationFn,
    onError: (error) => displayErrorNotification(error, failure),
    onSettled: () =>
      Promise.all([
        queryClient.invalidateQueries({ queryKey: queryKeys.users() }),
        queryClient.invalidateQueries({ queryKey: queryKeys.currentUser() }),
      ]),
  })
}

export function useAddUser(): UseMutationResult<unknown, unknown, RoleChange> {
  return useUserMutation<RoleChange>(({ email, role }) => service.addUser(email, role), "Couldn't add user")
}

export function useSetUserRole(): UseMutationResult<unknown, unknown, RoleChange> {
  return useUserMutation<RoleChange>(({ email, role }) => service.setUserRole(email, role), "Couldn't change role")
}

export function useRemoveUser(): UseMutationResult<unknown, unknown, string> {
  return useUserMutation<string>((email) => service.removeUser(email), "Couldn't remove user")
}
