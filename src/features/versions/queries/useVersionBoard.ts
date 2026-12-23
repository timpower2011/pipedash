import { keepPreviousData, type UseQueryResult, useQuery } from '@tanstack/react-query'
import { GC_TIMES, STALE_TIMES } from '../../../lib/cacheConfig'
import { queryKeys } from '../../../lib/queryKeys'
import { service } from '../../../services/service'
import type { VersionBoard, VersionQuery } from '../../../types/views'

export function useVersionBoard(query: VersionQuery): UseQueryResult<VersionBoard, Error> {
  return useQuery({
    queryKey: queryKeys.pipelines.versions(query),
    queryFn: () => service.getVersionBoard(query),
    placeholderData: keepPreviousData,
    staleTime: STALE_TIMES.FAST_CHANGING,
    gcTime: GC_TIMES.SHORT,
  })
}
