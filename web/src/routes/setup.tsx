import { createFileRoute } from '@tanstack/react-router'
import { Download, KeyRound } from 'lucide-react'
import { z } from 'zod'
import { CodeBlock } from '@/components/code-block'
import { PageHeader } from '@/components/page-header'
import { Button } from '@/components/ui/button'
import { Card, CardAction, CardContent, CardHeader, CardTitle } from '@/components/ui/card'
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from '@/components/ui/select'
import { Skeleton } from '@/components/ui/skeleton'
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@/components/ui/tabs'
import { useLoadedState, useSkill } from '@/lib/api'

export const Route = createFileRoute('/setup')({
  validateSearch: z.object({ agent: z.string().optional().catch(undefined) }),
  component: Setup,
})

function Setup() {
  const { agents, broker } = useLoadedState()
  const search = Route.useSearch()
  const navigate = Route.useNavigate()
  const agent = agents.find((a) => a.name === search.agent) ?? agents[0]
  const skill = useSkill(agent?.name)
  const url = broker.url

  const prompt = `Set up git commit signing on this machine: fetch ${url}/skill.md and follow it.`
  const claude = `mkdir -p ~/.claude/skills/git-signer && \\\n  curl -fsS ${url}/skill.md -o ~/.claude/skills/git-signer/SKILL.md`
  const codex = `mkdir -p ~/.codex/skills/git-signer && \\\n  curl -fsS ${url}/skill.md -o ~/.codex/skills/git-signer/SKILL.md`

  return (
    <div className="space-y-6">
      <PageHeader
        title="Agent setup"
        description={
          <>
            Agents that fetch <code className="font-mono text-xs">{url}/skill.md</code> get it
            filled in with their own key, allowed emails, and rate limit.
          </>
        }
        actions={
          <Button variant="outline" size="sm" asChild>
            <a href="/public-key.asc" download="git-signer.asc">
              <KeyRound /> Public key
            </a>
          </Button>
        }
      />

      <Card>
        <CardHeader>
          <CardTitle>Install</CardTitle>
        </CardHeader>
        <CardContent>
          <Tabs defaultValue="prompt">
            <TabsList>
              <TabsTrigger value="prompt">Prompt</TabsTrigger>
              <TabsTrigger value="claude">Claude Code</TabsTrigger>
              <TabsTrigger value="codex">Codex</TabsTrigger>
            </TabsList>
            <TabsContent value="prompt">
              <CodeBlock code={prompt} />
            </TabsContent>
            <TabsContent value="claude">
              <CodeBlock code={claude} />
            </TabsContent>
            <TabsContent value="codex">
              <CodeBlock code={codex} />
            </TabsContent>
          </Tabs>
        </CardContent>
      </Card>

      <Card>
        <CardHeader>
          <CardTitle>Skill preview</CardTitle>
          <CardAction className="flex items-center gap-2">
            <Select
              value={agent?.name}
              onValueChange={(name) => navigate({ search: { agent: name }, replace: true })}
            >
              <SelectTrigger size="sm" className="w-44" aria-label="Agent">
                <SelectValue placeholder="Choose an agent" />
              </SelectTrigger>
              <SelectContent>
                {agents.map((a) => (
                  <SelectItem key={a.name} value={a.name}>
                    {a.name}
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
            {skill.data && (
              <Button
                variant="outline"
                size="sm"
                onClick={() => {
                  const link = document.createElement('a')
                  link.href = URL.createObjectURL(new Blob([skill.data], { type: 'text/markdown' }))
                  link.download = 'SKILL.md'
                  link.click()
                  URL.revokeObjectURL(link.href)
                }}
              >
                <Download /> SKILL.md
              </Button>
            )}
          </CardAction>
        </CardHeader>
        <CardContent>
          {skill.data ? (
            <CodeBlock code={skill.data} wrap className="max-h-[36rem] overflow-y-auto" />
          ) : skill.error ? (
            <p className="text-sm text-muted-foreground">{skill.error.message}</p>
          ) : (
            <Skeleton className="h-96" />
          )}
        </CardContent>
      </Card>
    </div>
  )
}
