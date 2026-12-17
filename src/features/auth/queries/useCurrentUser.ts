import { useQuery } from '@tanstack/react-query'
import { STALE_TIMES } from '../../../lib/cacheConfig'
import { queryKeys } from '../../../lib/queryKeys'
import { service } from '../../../services/service'
import { type CurrentUser, FULL_ACCESS, type Permissions } from '../../../types/auth'

export function useCurrentUser(): { user: CurrentUser | undefined; can: Permissions; pending: boolean } {
  const { data, isPending } = useQuery({
    queryKey: queryKeys.currentUser(),
    queryFn: () => service.getCurrentUser(),
    staleTime: STALE_TIMES.SLOW_CHANGING,
  })

  return { user: data ?? undefined, can: data?.can ?? FULL_ACCESS, pending: isPending }
}
