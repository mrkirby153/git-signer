import type { Agent, AuditEvent } from '@/lib/api'

export const DAY = 86_400

export interface AgentStats {
  signed: number
  denied: number
  lastSeen: number | undefined
  lastDenial: AuditEvent | undefined
}

export function statsByAgent(events: AuditEvent[], agents: Agent[], since: number) {
  const stats = new Map<string, AgentStats>(
    agents.map((agent) => [
      agent.name,
      { signed: 0, denied: 0, lastSeen: undefined, lastDenial: undefined },
    ]),
  )
  // Events arrive newest first, so the first match is the latest.
  for (const event of events) {
    if (!event.agent) continue
    const entry = stats.get(event.agent)
    if (!entry) continue
    entry.lastSeen ??= event.ts
    if (event.decision === 'deny') entry.lastDenial ??= event
    if (event.ts < since) continue
    if (event.decision === 'allow') entry.signed += 1
    else entry.denied += 1
  }
  return stats
}

export interface HourBucket {
  hour: number
  signed: number
  denied: number
}

/** Hourly signed and denied counts for the 24 hours ending at the current hour. */
export function hourlyActivity(events: AuditEvent[], now: number): HourBucket[] {
  const currentHour = Math.floor(now / 3_600) * 3_600
  const first = currentHour - 23 * 3_600
  const buckets: HourBucket[] = Array.from({ length: 24 }, (_, i) => ({
    hour: first + i * 3_600,
    signed: 0,
    denied: 0,
  }))
  for (const event of events) {
    const index = Math.floor((event.ts - first) / 3_600)
    const bucket = buckets[index]
    if (!bucket) continue
    if (event.decision === 'allow') bucket.signed += 1
    else bucket.denied += 1
  }
  return buckets
}
