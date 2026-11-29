import { useState } from 'react'
import { DecisionBadge } from '@/components/decision-badge'
import { EventSheet } from '@/components/event-sheet'
import { RelativeTime } from '@/components/relative-time'
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from '@/components/ui/table'
import { type AuditEvent, eventKey } from '@/lib/api'
import { shortId, shortNode } from '@/lib/format'

export function EventsTable({
  events,
  compact = false,
}: {
  events: AuditEvent[]
  compact?: boolean
}) {
  const [selected, setSelected] = useState<AuditEvent>()
  const showReason = events.some((event) => event.reason)

  return (
    <>
      <Table>
        <TableHeader>
          <TableRow>
            <TableHead className="w-28">Time</TableHead>
            <TableHead className="w-28">Decision</TableHead>
            <TableHead>Agent</TableHead>
            {!compact && <TableHead className="hidden md:table-cell">Node</TableHead>}
            {!compact && <TableHead className="hidden lg:table-cell">Object</TableHead>}
            {!compact && <TableHead className="hidden xl:table-cell">Email</TableHead>}
            {showReason && <TableHead className="w-full">Reason</TableHead>}
          </TableRow>
        </TableHeader>
        <TableBody>
          {events.map((event) => (
            <TableRow
              key={eventKey(event)}
              className="cursor-pointer"
              tabIndex={0}
              onClick={() => setSelected(event)}
              onKeyDown={(e) => {
                if (e.key === 'Enter' || e.key === ' ') {
                  e.preventDefault()
                  setSelected(event)
                }
              }}
            >
              <TableCell className="text-muted-foreground">
                <RelativeTime ts={event.ts} />
              </TableCell>
              <TableCell>
                <DecisionBadge decision={event.decision} />
              </TableCell>
              <TableCell className="font-medium">
                {event.agent ?? <span className="text-muted-foreground">unknown</span>}
              </TableCell>
              {!compact && (
                <TableCell className="hidden font-mono text-xs text-muted-foreground md:table-cell">
                  {event.node ? shortNode(event.node) : event.peer}
                </TableCell>
              )}
              {!compact && (
                <TableCell className="hidden font-mono text-xs lg:table-cell">
                  {event.kind && event.target ? (
                    <>
                      <span className="text-muted-foreground">{event.kind} </span>
                      {shortId(event.target)}
                    </>
                  ) : (
                    <span className="text-muted-foreground">—</span>
                  )}
                </TableCell>
              )}
              {!compact && (
                <TableCell className="hidden text-muted-foreground xl:table-cell">
                  {event.email ?? '—'}
                </TableCell>
              )}
              {showReason && (
                // max-w-0 lets the cell fill leftover width and truncate instead of widening the table.
                <TableCell
                  className="w-full max-w-0 truncate text-muted-foreground"
                  title={event.reason}
                >
                  {event.reason ?? ''}
                </TableCell>
              )}
            </TableRow>
          ))}
        </TableBody>
      </Table>
      <EventSheet event={selected} onOpenChange={(open) => !open && setSelected(undefined)} />
    </>
  )
}
