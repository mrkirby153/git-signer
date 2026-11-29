import { useBrokerState } from '@/lib/api'
import { cn } from '@/lib/utils'

export function LiveIndicator() {
  const { isError, dataUpdatedAt, data } = useBrokerState()
  if (!data) return null
  const updated = new Date(dataUpdatedAt).toLocaleTimeString()
  return (
    <span className="flex items-center gap-2 text-xs text-muted-foreground">
      <span className="relative flex size-2">
        {!isError && (
          <span className="absolute inline-flex size-full animate-ping rounded-full bg-signed opacity-60 motion-reduce:hidden" />
        )}
        <span
          className={cn(
            'relative inline-flex size-2 rounded-full',
            isError ? 'bg-muted-foreground' : 'bg-signed',
          )}
        />
      </span>
      {isError ? `Stale · last updated ${updated}` : `Live · updated ${updated}`}
    </span>
  )
}
