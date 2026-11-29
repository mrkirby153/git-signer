import type { ReactNode } from 'react'
import { CodeBlock } from '@/components/code-block'
import { DecisionBadge } from '@/components/decision-badge'
import { Fingerprint } from '@/components/fingerprint'
import { Badge } from '@/components/ui/badge'
import { Separator } from '@/components/ui/separator'
import {
  Sheet,
  SheetContent,
  SheetDescription,
  SheetHeader,
  SheetTitle,
} from '@/components/ui/sheet'
import type { AuditEvent } from '@/lib/api'
import { formatTime } from '@/lib/format'

function Field({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="grid grid-cols-[7rem_1fr] items-baseline gap-3 text-sm">
      <dt className="text-muted-foreground">{label}</dt>
      <dd className="min-w-0 break-words">{children}</dd>
    </div>
  )
}

function Mono({ children }: { children: ReactNode }) {
  return <code className="font-mono text-xs break-all">{children}</code>
}

export function EventSheet({
  event,
  onOpenChange,
}: {
  event: AuditEvent | undefined
  onOpenChange: (open: boolean) => void
}) {
  return (
    <Sheet open={event !== undefined} onOpenChange={onOpenChange}>
      <SheetContent className="w-full gap-0 overflow-y-auto sm:max-w-lg">
        {event && (
          <>
            <SheetHeader>
              <div className="flex items-center gap-2">
                <DecisionBadge decision={event.decision} />
                {event.kind && <Badge variant="secondary">{event.kind}</Badge>}
              </div>
              <SheetTitle>{event.agent ?? 'Unknown caller'}</SheetTitle>
              <SheetDescription>{formatTime(event.ts)}</SheetDescription>
            </SheetHeader>
            <div className="space-y-6 px-4 pb-6">
              {event.reason && (
                <div className="rounded-lg border border-denied/30 bg-denied/5 p-3 text-sm">
                  {event.reason}
                </div>
              )}
              <dl className="space-y-3">
                <Field label="Node">{event.node ? <Mono>{event.node}</Mono> : '—'}</Field>
                <Field label="Login">{event.login ?? '—'}</Field>
                <Field label="Peer">
                  <Mono>{event.peer}</Mono>
                </Field>
                {event.tags && event.tags.length > 0 && (
                  <Field label="Tags">
                    <span className="flex flex-wrap gap-1">
                      {event.tags.map((tag) => (
                        <Badge key={tag} variant="outline">
                          {tag}
                        </Badge>
                      ))}
                    </span>
                  </Field>
                )}
              </dl>
              <Separator />
              <dl className="space-y-3">
                <Field label="Email">{event.email ?? '—'}</Field>
                <Field label={event.kind === 'tag' ? 'Object' : 'Tree'}>
                  {event.target ? <Mono>{event.target}</Mono> : '—'}
                </Field>
                <Field label="Object time">
                  {event.object_ts ? formatTime(event.object_ts) : '—'}
                </Field>
                <Field label="Key">{event.key ? <Fingerprint value={event.key} /> : '—'}</Field>
                <Field label="Payload">
                  <Mono>{event.payload_sha256}</Mono>
                </Field>
              </dl>
              <Separator />
              <div className="space-y-2">
                <h3 className="text-sm font-medium">Raw record</h3>
                <CodeBlock code={JSON.stringify(event, null, 2)} wrap />
              </div>
            </div>
          </>
        )}
      </SheetContent>
    </Sheet>
  )
}
