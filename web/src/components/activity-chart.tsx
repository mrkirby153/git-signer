import { useMemo } from 'react'
import {
  Bar,
  BarChart,
  CartesianGrid,
  Rectangle,
  type RectangleProps,
  XAxis,
  YAxis,
} from 'recharts'
import {
  type ChartConfig,
  ChartContainer,
  ChartLegend,
  ChartLegendContent,
  ChartTooltip,
  ChartTooltipContent,
} from '@/components/ui/chart'
import type { HourBucket } from '@/lib/stats'

const config = {
  signed: { label: 'Signed', color: 'var(--signed)' },
  denied: { label: 'Denied', color: 'var(--denied)' },
} satisfies ChartConfig

const hourLabel = new Intl.DateTimeFormat(undefined, { hour: 'numeric' })
const hourRange = new Intl.DateTimeFormat(undefined, {
  weekday: 'short',
  hour: 'numeric',
  minute: '2-digit',
})

const TOP: [number, number, number, number] = [4, 4, 0, 0]

/** Rounds a segment's top only when no other segment is stacked above it. */
function segment(isTop: (bucket: HourBucket) => boolean) {
  return (props: RectangleProps & { payload?: HourBucket }) => (
    <Rectangle {...props} radius={props.payload && isTop(props.payload) ? TOP : 0} />
  )
}

const signedShape = segment((bucket) => bucket.denied === 0)
const deniedShape = segment(() => true)

export function ActivityChart({ data }: { data: HourBucket[] }) {
  const max = useMemo(() => Math.max(0, ...data.map((d) => d.signed + d.denied)), [data])

  return (
    <ChartContainer config={config} className="aspect-auto h-64 w-full">
      <BarChart data={data} margin={{ left: 0, right: 0, top: 8 }} barCategoryGap="20%">
        <CartesianGrid vertical={false} strokeOpacity={0.5} />
        <XAxis
          dataKey="hour"
          tickLine={false}
          axisLine={false}
          tickMargin={8}
          minTickGap={24}
          tickFormatter={(hour: number) => hourLabel.format(hour * 1000)}
        />
        <YAxis
          width={32}
          tickLine={false}
          axisLine={false}
          allowDecimals={false}
          domain={[0, max === 0 ? 4 : 'auto']}
        />
        <ChartTooltip
          cursor={{ fillOpacity: 0.4 }}
          content={
            <ChartTooltipContent
              labelFormatter={(_, payload) => {
                const hour = payload?.[0]?.payload?.hour
                return typeof hour === 'number' ? hourRange.format(hour * 1000) : ''
              }}
            />
          }
        />
        <ChartLegend content={<ChartLegendContent />} />
        <Bar
          dataKey="signed"
          stackId="decisions"
          fill="var(--color-signed)"
          stroke="var(--card)"
          strokeWidth={2}
          shape={signedShape}
          isAnimationActive={false}
        />
        <Bar
          dataKey="denied"
          stackId="decisions"
          fill="var(--color-denied)"
          stroke="var(--card)"
          strokeWidth={2}
          shape={deniedShape}
          isAnimationActive={false}
        />
      </BarChart>
    </ChartContainer>
  )
}
