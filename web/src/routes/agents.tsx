import { createFileRoute, Link } from '@tanstack/react-router'
import { ScrollText, Wrench } from 'lucide-react'
import { useMemo } from 'react'
import { Fingerprint } from '@/components/fingerprint'
import { PageHeader } from '@/components/page-header'
import { RelativeTime } from '@/components/relative-time'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import {
  Card,
  CardContent,
  CardDescription,
  CardFooter,
  CardHeader,
  CardTitle,
} from '@/components/ui/card'
import { Progress } from '@/components/ui/progress'
import { Separator } from '@/components/ui/separator'
import { useLoadedState } from '@/lib/api'
import { DAY, statsByAgent } from '@/lib/stats'

export const Route = createFileRoute('/agents')({ component: Agents })

function Agents() {
  const { agents, events } = useLoadedState()
  const since = Date.now() / 1000 - DAY
  const stats = useMemo(() => statsByAgent(events, agents, since), [events, agents, since])

  return (
    <div className="space-y-6">
      <PageHeader
        title="Agents"
        description="From the broker config. The first matching rule wins."
      />
      <div className="grid gap-4 lg:grid-cols-2">
        {agents.map((agent, index) => {
          const s = stats.get(agent.name)
          const usage = Math.min(100, (agent.used_last_minute / agent.max_per_minute) * 100)
          return (
            <Card key={agent.name}>
              <CardHeader>
                <CardTitle className="flex items-center gap-2">
                  {agent.name}
                  <Badge variant="secondary" className="font-normal">
                    rule {index + 1}
                  </Badge>
                </CardTitle>
                <CardDescription>
                  {s?.lastSeen ? (
                    <>
                      Last request <RelativeTime ts={s.lastSeen} />
                    </>
                  ) : (
                    'No requests yet'
                  )}
                </CardDescription>
              </CardHeader>
              <CardContent className="space-y-4 text-sm">
                <dl className="grid grid-cols-[6rem_1fr] gap-x-3 gap-y-3">
                  <dt className="text-muted-foreground">Matches</dt>
                  <dd className="flex flex-wrap gap-1">
                    {agent.nodes.map((node) => (
                      <Badge key={node} variant="outline" className="font-mono">
                        {node}
                      </Badge>
                    ))}
                    {agent.tags.map((tag) => (
                      <Badge key={tag} variant="outline" className="font-mono">
                        {tag}
                      </Badge>
                    ))}
                  </dd>
                  <dt className="text-muted-foreground">Commits as</dt>
                  <dd>
                    {agent.git_name ?? agent.name}{' '}
                    <span className="text-muted-foreground">&lt;{agent.emails[0]}&gt;</span>
                  </dd>
                  {agent.emails.length > 1 && (
                    <>
                      <dt className="text-muted-foreground">Also allowed</dt>
                      <dd className="flex flex-col gap-0.5">
                        {agent.emails.slice(1).map((email) => (
                          <span key={email}>{email}</span>
                        ))}
                      </dd>
                    </>
                  )}
                  <dt className="text-muted-foreground">Key</dt>
                  <dd>
                    <Fingerprint value={agent.key} />
                  </dd>
                </dl>
                <Separator />
                <div className="grid grid-cols-3 gap-4 text-center">
                  <div>
                    <div className="text-2xl font-semibold tabular-nums">{s?.signed ?? 0}</div>
                    <div className="text-xs text-muted-foreground">Signed · 24h</div>
                  </div>
                  <div>
                    <div className="text-2xl font-semibold tabular-nums">{s?.denied ?? 0}</div>
                    <div className="text-xs text-muted-foreground">Denied · 24h</div>
                  </div>
                  <div>
                    <div className="text-2xl font-semibold tabular-nums">
                      {agent.used_last_minute}
                      <span className="text-base text-muted-foreground">
                        /{agent.max_per_minute}
                      </span>
                    </div>
                    <div className="text-xs text-muted-foreground">Last minute</div>
                  </div>
                </div>
                <Progress value={usage} aria-label={`${agent.name} rate limit use`} />
                {s?.lastDenial && (
                  <p className="text-xs text-muted-foreground">
                    Last denial <RelativeTime ts={s.lastDenial.ts} />: {s.lastDenial.reason}
                  </p>
                )}
              </CardContent>
              <CardFooter className="gap-2">
                <Button variant="outline" size="sm" asChild>
                  <Link to="/audit" search={{ agent: agent.name }}>
                    <ScrollText /> Activity
                  </Link>
                </Button>
                <Button variant="outline" size="sm" asChild>
                  <Link to="/setup" search={{ agent: agent.name }}>
                    <Wrench /> Setup skill
                  </Link>
                </Button>
              </CardFooter>
            </Card>
          )
        })}
      </div>
    </div>
  )
}
