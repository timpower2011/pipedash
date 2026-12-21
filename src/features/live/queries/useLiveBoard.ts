import { keepPreviousData, type UseQueryResult, useQuery } from '@tanstack/react-query'
import { GC_TIMES, STALE_TIMES } from '../../../lib/cacheConfig'
import { queryKeys } from '../../../lib/queryKeys'
import { service } from '../../../services/service'
import type { LiveBoard, LiveBoardQuery } from '../../../types/views'

export function useLiveBoard(query: LiveBoardQuery): UseQueryResult<LiveBoard, Error> {
  return useQuery({
    queryKey: queryKeys.pipelines.live(query),
    queryFn: () => service.getLiveBoard(query),
    placeholderData: keepPreviousData,
    staleTime: STALE_TIMES.FAST_CHANGING,
    gcTime: GC_TIMES.SHORT,
  })
}
