import { CircleCheck, ShieldX } from 'lucide-react'
import { Badge } from '@/components/ui/badge'
import type { Decision } from '@/lib/api'

export function DecisionBadge({ decision }: { decision: Decision }) {
  return decision === 'allow' ? (
    <Badge variant="outline" className="gap-1">
      <CircleCheck className="text-signed" aria-hidden />
      Signed
    </Badge>
  ) : (
    <Badge variant="outline" className="gap-1">
      <ShieldX className="text-denied" aria-hidden />
      Denied
    </Badge>
  )
}
