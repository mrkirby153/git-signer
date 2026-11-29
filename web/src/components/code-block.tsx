import { CopyButton } from '@/components/copy-button'
import { cn } from '@/lib/utils'

export function CodeBlock({
  code,
  wrap = false,
  className,
}: {
  code: string
  wrap?: boolean
  className?: string
}) {
  return (
    <div className={cn('group relative rounded-lg border bg-muted/50', className)}>
      <pre
        className={cn(
          'p-3 pr-12 font-mono text-xs leading-relaxed',
          wrap ? 'whitespace-pre-wrap [overflow-wrap:anywhere]' : 'overflow-x-auto',
        )}
      >
        <code>{code}</code>
      </pre>
      <div className="absolute top-1.5 right-1.5">
        <CopyButton value={code} />
      </div>
    </div>
  )
}
