import { CloudOff, Lock } from 'lucide-react'
import type { ReactNode } from 'react'
import { Button } from '@/components/ui/button'
import {
  Empty,
  EmptyContent,
  EmptyDescription,
  EmptyHeader,
  EmptyMedia,
  EmptyTitle,
} from '@/components/ui/empty'
import { Skeleton } from '@/components/ui/skeleton'
import { ApiError, type BrokerState, useBrokerState } from '@/lib/api'

function Loading() {
  return (
    <div className="space-y-6">
      <Skeleton className="h-8 w-48" />
      <div className="grid gap-4 sm:grid-cols-2 xl:grid-cols-4">
        {['a', 'b', 'c', 'd'].map((id) => (
          <Skeleton key={id} className="h-28" />
        ))}
      </div>
      <Skeleton className="h-72" />
    </div>
  )
}

/** Renders `children` once broker state loads, or explains why it could not. */
export function StateGate({ children }: { children: (state: BrokerState) => ReactNode }) {
  const { data, error, isPending, refetch, isRefetching } = useBrokerState()

  if (data) return children(data)
  if (isPending) return <Loading />

  const forbidden = error instanceof ApiError && error.status === 403
  return (
    <Empty className="min-h-[60vh]">
      <EmptyHeader>
        <EmptyMedia variant="icon">{forbidden ? <Lock /> : <CloudOff />}</EmptyMedia>
        <EmptyTitle>{forbidden ? 'Not authorized' : 'Broker unreachable'}</EmptyTitle>
        <EmptyDescription>
          {forbidden
            ? `${error.message}. Add your Tailscale login or node to [admin] in the broker config.`
            : error.message}
        </EmptyDescription>
      </EmptyHeader>
      {!forbidden && (
        <EmptyContent>
          <Button variant="outline" onClick={() => refetch()} disabled={isRefetching}>
            Retry
          </Button>
        </EmptyContent>
      )}
    </Empty>
  )
}
