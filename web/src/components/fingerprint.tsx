import { CopyButton } from '@/components/copy-button'
import { formatFingerprint } from '@/lib/format'

export function Fingerprint({ value }: { value: string }) {
  return (
    <span className="inline-flex items-center gap-1">
      <code className="font-mono text-xs break-all text-muted-foreground">
        {formatFingerprint(value)}
      </code>
      <CopyButton value={value} label="Copy fingerprint" />
    </span>
  )
}
