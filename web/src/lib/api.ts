import { queryOptions, useMutation, useQuery, useQueryClient } from '@tanstack/react-query'

export type Decision = 'allow' | 'deny'

export interface AuditEvent {
  ts: number
  peer: string
  payload_sha256: string
  decision: Decision
  reason?: string
  node?: string
  tags?: string[]
  login?: string | null
  agent?: string
  kind?: 'commit' | 'tag'
  target?: string
  email?: string
  object_ts?: number
  key?: string
}

export interface Agent {
  name: string
  nodes: string[]
  tags: string[]
  key: string
  emails: string[]
  git_name: string | null
  max_per_minute: number
  used_last_minute: number
}

export interface BrokerState {
  me: { node: string; login: string | null }
  broker: {
    url: string
    listen: string
    started_at: number
    keys: string[]
    max_clock_skew_secs: number
    audit_log: string
  }
  agents: Agent[]
  /** Signing requests, newest first. */
  events: AuditEvent[]
  /** Config changes, newest first. */
  configChanges: ConfigChange[]
  events_truncated: boolean
}

export interface ConfigChange {
  ts: number
  event: 'config'
  source: 'dashboard' | 'sighup'
  by?: string
  version: string
}

type RawState = Omit<BrokerState, 'events' | 'configChanges'> & {
  events: (AuditEvent | ConfigChange)[]
}

export interface ConfigFile {
  path: string
  text: string
  version: string
  running_version: string
  writable: boolean
}

export class ApiError extends Error {
  readonly status: number

  constructor(status: number, message: string) {
    super(message)
    this.status = status
  }
}

async function request(path: string, init?: RequestInit): Promise<Response> {
  const response = await fetch(path, {
    ...init,
    headers: { accept: 'application/json', 'content-type': 'application/json' },
  })
  if (!response.ok) {
    const body = await response.json().catch(() => null)
    throw new ApiError(response.status, body?.error ?? `${response.status} ${response.statusText}`)
  }
  return response
}

export const stateQuery = queryOptions({
  queryKey: ['state'],
  queryFn: async (): Promise<BrokerState> => {
    const raw: RawState = await (await request('/api/state?limit=5000')).json()
    return {
      ...raw,
      events: raw.events.filter((e): e is AuditEvent => 'decision' in e),
      configChanges: raw.events.filter((e): e is ConfigChange => 'event' in e),
    }
  },
  refetchInterval: 5_000,
  retry: (count, error) => !(error instanceof ApiError && error.status === 403) && count < 3,
})

export function useBrokerState() {
  return useQuery(stateQuery)
}

/** Broker state for routes rendered inside `StateGate`, which waits for it to load. */
export function useLoadedState(): BrokerState {
  const { data } = useBrokerState()
  if (!data) throw new Error('useLoadedState used outside StateGate')
  return data
}

export function useSkill(agent: string | undefined) {
  return useQuery({
    queryKey: ['skill', agent],
    enabled: agent !== undefined,
    queryFn: async () =>
      (await request(`/skill.md?agent=${encodeURIComponent(agent ?? '')}`)).text(),
  })
}

/** A stable key for an audit record, which has no id of its own. */
export function eventKey(event: AuditEvent): string {
  return `${event.ts}:${event.peer}:${event.payload_sha256}`
}

export const configQuery = queryOptions({
  queryKey: ['config'],
  queryFn: async (): Promise<ConfigFile> => (await request('/api/config')).json(),
})

/** Checks a config without saving it. Resolves to the error message, or null when valid. */
export async function validateConfig(text: string, baseVersion: string): Promise<string | null> {
  const response = await request('/api/config', {
    method: 'PUT',
    body: JSON.stringify({ text, base_version: baseVersion, dry_run: true }),
  })
  const result: { valid: boolean; error?: string } = await response.json()
  return result.valid ? null : (result.error ?? 'invalid config')
}

export function useSaveConfig() {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: async ({ text, baseVersion }: { text: string; baseVersion: string }) =>
      (
        await request('/api/config', {
          method: 'PUT',
          body: JSON.stringify({ text, base_version: baseVersion }),
        })
      ).json() as Promise<{ version: string }>,
    onSuccess: () => queryClient.invalidateQueries(),
  })
}
