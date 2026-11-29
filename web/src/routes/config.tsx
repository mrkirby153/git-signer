import { useQuery } from '@tanstack/react-query'
import { createFileRoute, useBlocker } from '@tanstack/react-router'
import { CircleCheck, CircleX, LoaderCircle, RotateCcw, Save } from 'lucide-react'
import { useCallback, useEffect, useState } from 'react'
import { toast } from 'sonner'
import { PageHeader } from '@/components/page-header'
import { RelativeTime } from '@/components/relative-time'
import { TomlEditor } from '@/components/toml-editor'
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert'
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from '@/components/ui/alert-dialog'
import { Button } from '@/components/ui/button'
import { Skeleton } from '@/components/ui/skeleton'
import {
  ApiError,
  type ConfigFile,
  configQuery,
  useLoadedState,
  useSaveConfig,
  validateConfig,
} from '@/lib/api'

export const Route = createFileRoute('/config')({ component: ConfigPage })

type Validation =
  | { status: 'idle' }
  | { status: 'checking' }
  | { status: 'valid' }
  | { status: 'invalid'; message: string }

function ConfigPage() {
  const config = useQuery(configQuery)

  if (config.data) return <Editor file={config.data} onReload={() => config.refetch()} />
  if (config.error) {
    return (
      <Alert variant="destructive">
        <AlertTitle>Could not load the config</AlertTitle>
        <AlertDescription>{config.error.message}</AlertDescription>
      </Alert>
    )
  }
  return <Skeleton className="h-[70vh]" />
}

function Editor({ file, onReload }: { file: ConfigFile; onReload: () => void }) {
  const { configChanges } = useLoadedState()
  const save = useSaveConfig()
  const [draft, setDraft] = useState(file.text)
  const [validation, setValidation] = useState<Validation>({ status: 'idle' })
  const [conflict, setConflict] = useState(false)
  const dirty = draft !== file.text

  // A newly loaded file replaces the draft, e.g. after saving or reloading.
  useEffect(() => {
    setDraft(file.text)
    setConflict(false)
  }, [file.text])

  useEffect(() => {
    if (!dirty) {
      setValidation({ status: 'idle' })
      return
    }
    setValidation({ status: 'checking' })
    let current = true
    const timer = setTimeout(async () => {
      try {
        const message = await validateConfig(draft, file.version)
        if (current) setValidation(message ? { status: 'invalid', message } : { status: 'valid' })
      } catch (error) {
        if (current) {
          setValidation({ status: 'invalid', message: (error as Error).message })
        }
      }
    }, 400)
    return () => {
      current = false
      clearTimeout(timer)
    }
  }, [draft, dirty, file.version])

  const canSave = dirty && file.writable && validation.status === 'valid' && !save.isPending

  const onSave = useCallback(() => {
    if (!canSave) return
    save.mutate(
      { text: draft, baseVersion: file.version },
      {
        onSuccess: () => toast.success('Config saved and applied'),
        onError: (error) => {
          if (error instanceof ApiError && error.status === 409) setConflict(true)
          else toast.error(error.message)
        },
      },
    )
  }, [canSave, draft, file.version, save])

  const blocker = useBlocker({
    shouldBlockFn: () => dirty,
    enableBeforeUnload: () => dirty,
    withResolver: true,
  })

  const lastChange = configChanges[0]

  return (
    <div className="space-y-6">
      <PageHeader
        title="Config"
        description={
          <>
            <code className="font-mono text-xs">{file.path}</code>
            {lastChange && (
              <>
                {' '}
                · Last changed <RelativeTime ts={lastChange.ts} />
                {lastChange.by ? ` by ${lastChange.by}` : ' on the host'}
              </>
            )}
          </>
        }
        actions={
          <div className="flex gap-2">
            {dirty && (
              <Button variant="ghost" size="sm" onClick={() => setDraft(file.text)}>
                <RotateCcw /> Revert
              </Button>
            )}
            <Button size="sm" onClick={onSave} disabled={!canSave}>
              {save.isPending ? <LoaderCircle className="animate-spin" /> : <Save />} Save
            </Button>
          </div>
        }
      />

      {!file.writable && (
        <Alert>
          <AlertTitle>Read-only</AlertTitle>
          <AlertDescription>
            The broker can't write this file. Mount it read-write to edit it here.
          </AlertDescription>
        </Alert>
      )}
      {file.version !== file.running_version && (
        <Alert>
          <AlertTitle>The file differs from the running config</AlertTitle>
          <AlertDescription>
            It was edited on the host and not reloaded yet. Saving applies the file as shown here.
          </AlertDescription>
        </Alert>
      )}
      {conflict && (
        <Alert variant="destructive">
          <AlertTitle>Someone else saved the config</AlertTitle>
          <AlertDescription className="flex flex-wrap items-center gap-3">
            Loading their version discards your edits.
            <Button variant="outline" size="sm" onClick={onReload}>
              Load latest
            </Button>
          </AlertDescription>
        </Alert>
      )}

      <TomlEditor value={draft} onChange={setDraft} onSave={onSave} readOnly={!file.writable} />

      <ValidationStatus validation={validation} />

      <AlertDialog open={blocker.status === 'blocked'}>
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>Discard unsaved changes?</AlertDialogTitle>
            <AlertDialogDescription>Your edits to the config will be lost.</AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel onClick={() => blocker.reset?.()}>Keep editing</AlertDialogCancel>
            <AlertDialogAction variant="destructive" onClick={() => blocker.proceed?.()}>
              Discard
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </div>
  )
}

function ValidationStatus({ validation }: { validation: Validation }) {
  switch (validation.status) {
    case 'idle':
      return null
    case 'checking':
      return (
        <p className="flex items-center gap-2 text-sm text-muted-foreground">
          <LoaderCircle className="size-4 animate-spin" aria-hidden /> Checking…
        </p>
      )
    case 'valid':
      return (
        <p className="flex items-center gap-2 text-sm text-muted-foreground">
          <CircleCheck className="size-4 text-signed" aria-hidden /> Valid. Saving applies it
          immediately, without a restart.
        </p>
      )
    case 'invalid':
      return (
        <div className="flex gap-2 rounded-lg border border-denied/30 bg-denied/5 p-3 text-sm">
          <CircleX className="mt-0.5 size-4 shrink-0 text-denied" aria-hidden />
          <pre className="min-w-0 font-mono text-xs whitespace-pre-wrap [overflow-wrap:anywhere]">
            {validation.message}
          </pre>
        </div>
      )
  }
}
