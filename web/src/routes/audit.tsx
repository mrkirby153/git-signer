import { createFileRoute } from '@tanstack/react-router'
import { Download, Search, X } from 'lucide-react'
import { useMemo } from 'react'
import { z } from 'zod'
import { EventsTable } from '@/components/events-table'
import { PageHeader } from '@/components/page-header'
import { Alert, AlertDescription } from '@/components/ui/alert'
import { Button } from '@/components/ui/button'
import { Card, CardContent } from '@/components/ui/card'
import { Empty, EmptyHeader, EmptyTitle } from '@/components/ui/empty'
import { Input } from '@/components/ui/input'
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from '@/components/ui/select'
import { ToggleGroup, ToggleGroupItem } from '@/components/ui/toggle-group'
import { type AuditEvent, useLoadedState } from '@/lib/api'

const ALL = 'all'

const auditSearch = z.object({
  decision: z.enum(['allow', 'deny']).optional().catch(undefined),
  agent: z.string().optional().catch(undefined),
  q: z.string().optional().catch(undefined),
})

export const Route = createFileRoute('/audit')({
  validateSearch: auditSearch,
  component: AuditLog,
})

const PAGE = 200

function matches(event: AuditEvent, query: string) {
  const fields = [
    event.agent,
    event.node,
    event.login,
    event.email,
    event.reason,
    event.target,
    event.peer,
    event.payload_sha256,
    event.key,
  ]
  return fields.some((field) => field?.toLowerCase().includes(query))
}

function download(events: AuditEvent[]) {
  const body = `${events.map((event) => JSON.stringify(event)).join('\n')}\n`
  const url = URL.createObjectURL(new Blob([body], { type: 'application/x-ndjson' }))
  const link = document.createElement('a')
  link.href = url
  link.download = `git-signer-audit-${new Date().toISOString().slice(0, 19)}.jsonl`
  link.click()
  URL.revokeObjectURL(url)
}

function AuditLog() {
  const { events, agents, events_truncated, broker } = useLoadedState()
  const search = Route.useSearch()
  const navigate = Route.useNavigate()

  const filtered = useMemo(() => {
    const query = search.q?.trim().toLowerCase()
    return events.filter(
      (event) =>
        (!search.decision || event.decision === search.decision) &&
        (!search.agent || event.agent === search.agent) &&
        (!query || matches(event, query)),
    )
  }, [events, search])

  const filtering = Boolean(search.decision || search.agent || search.q)
  const update = (next: Partial<z.infer<typeof auditSearch>>) =>
    navigate({ search: (prev) => ({ ...prev, ...next }), replace: true })

  return (
    <div className="space-y-6">
      <PageHeader
        title="Audit log"
        description={<code className="font-mono text-xs">{broker.audit_log}</code>}
        actions={
          <Button variant="outline" size="sm" onClick={() => download(filtered)}>
            <Download /> Export JSONL
          </Button>
        }
      />

      <div className="flex flex-wrap items-center gap-2">
        <div className="relative w-full sm:w-72">
          <Search className="pointer-events-none absolute top-1/2 left-2.5 size-4 -translate-y-1/2 text-muted-foreground" />
          <Input
            value={search.q ?? ''}
            onChange={(e) => update({ q: e.target.value || undefined })}
            placeholder="Search node, email, reason, hash…"
            className="pl-8"
            aria-label="Search audit log"
          />
        </div>
        <ToggleGroup
          type="single"
          variant="outline"
          size="sm"
          value={search.decision ?? ALL}
          onValueChange={(value) =>
            update({ decision: value === 'allow' || value === 'deny' ? value : undefined })
          }
        >
          <ToggleGroupItem value={ALL}>All</ToggleGroupItem>
          <ToggleGroupItem value="allow">Signed</ToggleGroupItem>
          <ToggleGroupItem value="deny">Denied</ToggleGroupItem>
        </ToggleGroup>
        <Select
          value={search.agent ?? ALL}
          onValueChange={(value) => update({ agent: value === ALL ? undefined : value })}
        >
          <SelectTrigger size="sm" className="w-44" aria-label="Filter by agent">
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            <SelectItem value={ALL}>All agents</SelectItem>
            {agents.map((agent) => (
              <SelectItem key={agent.name} value={agent.name}>
                {agent.name}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
        {filtering && (
          <Button variant="ghost" size="sm" onClick={() => navigate({ search: {}, replace: true })}>
            <X /> Clear
          </Button>
        )}
        <span className="ml-auto text-sm text-muted-foreground tabular-nums">
          {filtered.length.toLocaleString()} of {events.length.toLocaleString()} records
        </span>
      </div>

      {events_truncated && (
        <Alert>
          <AlertDescription>
            Showing the most recent {events.length.toLocaleString()} records. Older entries are
            still in the audit log on the broker host.
          </AlertDescription>
        </Alert>
      )}

      <Card className="py-0">
        <CardContent className="px-0">
          {filtered.length > 0 ? (
            <EventsTable events={filtered.slice(0, PAGE)} />
          ) : (
            <Empty className="py-16">
              <EmptyHeader>
                <EmptyTitle>
                  {filtering ? 'No matching records' : 'No signing requests yet'}
                </EmptyTitle>
              </EmptyHeader>
            </Empty>
          )}
        </CardContent>
      </Card>
      {filtered.length > PAGE && (
        <p className="text-center text-sm text-muted-foreground">
          Showing the newest {PAGE} matches. Export to get the rest.
        </p>
      )}
    </div>
  )
}
