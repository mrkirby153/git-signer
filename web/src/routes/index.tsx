import { createFileRoute, Link } from '@tanstack/react-router'
import { ArrowRight, Bot, CircleCheck, Clock, ShieldX } from 'lucide-react'
import { useMemo } from 'react'
import { ActivityChart } from '@/components/activity-chart'
import { EventsTable } from '@/components/events-table'
import { PageHeader } from '@/components/page-header'
import { RelativeTime } from '@/components/relative-time'
import { StatCard } from '@/components/stat-card'
import { Button } from '@/components/ui/button'
import {
  Card,
  CardAction,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from '@/components/ui/card'
import { Empty, EmptyHeader, EmptyTitle } from '@/components/ui/empty'
import { Progress } from '@/components/ui/progress'
import { useLoadedState } from '@/lib/api'
import { formatCount } from '@/lib/format'
import { DAY, hourlyActivity, statsByAgent } from '@/lib/stats'

export const Route = createFileRoute('/')({ component: Overview })

function Overview() {
  const { events, agents } = useLoadedState()
  const now = Date.now() / 1000
  const since = now - DAY

  const { signed, denied, lastSigned, hourly, byAgent, denials } = useMemo(() => {
    const recent = events.filter((e) => e.ts >= since)
    return {
      signed: recent.filter((e) => e.decision === 'allow').length,
      denied: recent.filter((e) => e.decision === 'deny').length,
      lastSigned: events.find((e) => e.decision === 'allow'),
      hourly: hourlyActivity(events, now),
      byAgent: statsByAgent(events, agents, since),
      denials: events.filter((e) => e.decision === 'deny').slice(0, 5),
    }
  }, [events, agents, since, now])

  const active = [...byAgent.values()].filter((s) => s.signed + s.denied > 0).length
  const total = signed + denied

  return (
    <div className="space-y-6">
      <PageHeader title="Overview" />

      <div className="grid gap-4 sm:grid-cols-2 xl:grid-cols-4">
        <StatCard
          label="Signed · 24h"
          icon={CircleCheck}
          value={formatCount(signed)}
          detail={
            total > 0 ? `${Math.round((signed / total) * 100)}% of requests` : 'No requests yet'
          }
        />
        <StatCard label="Denied · 24h" icon={ShieldX} value={formatCount(denied)} />
        <StatCard label="Active agents · 24h" icon={Bot} value={`${active} / ${agents.length}`} />
        <StatCard
          label="Last signature"
          icon={Clock}
          value={lastSigned ? <RelativeTime ts={lastSigned.ts} /> : '—'}
          detail={lastSigned ? `by ${lastSigned.agent}` : 'Nothing signed yet'}
        />
      </div>

      <Card>
        <CardHeader>
          <CardTitle>Requests per hour</CardTitle>
          <CardDescription>Last 24 hours</CardDescription>
        </CardHeader>
        <CardContent>
          <ActivityChart data={hourly} />
        </CardContent>
      </Card>

      <div className="grid gap-4 lg:grid-cols-5">
        <Card className="lg:col-span-2">
          <CardHeader>
            <CardTitle>Agents</CardTitle>
            <CardAction>
              <Button variant="ghost" size="sm" asChild>
                <Link to="/agents">
                  All agents <ArrowRight />
                </Link>
              </Button>
            </CardAction>
          </CardHeader>
          <CardContent className="space-y-5">
            {agents.map((agent) => {
              const stats = byAgent.get(agent.name)
              const usage = Math.min(100, (agent.used_last_minute / agent.max_per_minute) * 100)
              return (
                <div key={agent.name} className="space-y-2">
                  <div className="flex items-baseline justify-between gap-2 text-sm">
                    <Link
                      to="/audit"
                      search={{ agent: agent.name }}
                      className="font-medium hover:underline"
                    >
                      {agent.name}
                    </Link>
                    <span className="text-xs text-muted-foreground tabular-nums">
                      {stats?.signed ?? 0} signed · {stats?.denied ?? 0} denied
                    </span>
                  </div>
                  <Progress value={usage} aria-label={`${agent.name} rate limit use`} />
                  <div className="flex justify-between text-xs text-muted-foreground tabular-nums">
                    <span>
                      {stats?.lastSeen ? (
                        <>
                          Last seen <RelativeTime ts={stats.lastSeen} />
                        </>
                      ) : (
                        'Never seen'
                      )}
                    </span>
                    <span>
                      {agent.used_last_minute} / {agent.max_per_minute} per min
                    </span>
                  </div>
                </div>
              )
            })}
          </CardContent>
        </Card>

        <Card className="lg:col-span-3">
          <CardHeader>
            <CardTitle>Recent denials</CardTitle>
            <CardAction>
              <Button variant="ghost" size="sm" asChild>
                <Link to="/audit" search={{ decision: 'deny' }}>
                  View all <ArrowRight />
                </Link>
              </Button>
            </CardAction>
          </CardHeader>
          <CardContent>
            {denials.length > 0 ? (
              <EventsTable events={denials} compact />
            ) : (
              <Empty>
                <EmptyHeader>
                  <EmptyTitle>No denials</EmptyTitle>
                </EmptyHeader>
              </Empty>
            )}
          </CardContent>
        </Card>
      </div>
    </div>
  )
}
