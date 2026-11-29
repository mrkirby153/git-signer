import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip'
import { formatTime, timeAgo } from '@/lib/format'

export function RelativeTime({ ts }: { ts: number }) {
  return (
    <Tooltip>
      <TooltipTrigger asChild>
        <time dateTime={new Date(ts * 1000).toISOString()} className="whitespace-nowrap">
          {timeAgo(ts)}
        </time>
      </TooltipTrigger>
      <TooltipContent>{formatTime(ts)}</TooltipContent>
    </Tooltip>
  )
}
