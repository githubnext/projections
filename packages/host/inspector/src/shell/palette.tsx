import {useEffect, useId, useLayoutEffect, useMemo, useRef, useState} from 'react'
import {ScopedRoot, cn} from '@githubnext/projections-host/ui/components'
import {CornerDownLeft, Search} from 'lucide-react'

/** Something a person can do from the command palette (and its shortcut, if any). */
export interface Command {
  id: string
  label: string
  /** Heading the command is listed under, for example `Extraction` or `View`. */
  group: string
  /** Shown beside the label and handled by the shell, for example `⌘O`. Single letters with ⌘ / Ctrl. */
  shortcut?: string
  /** Extra words that find the command. */
  keywords?: string
  disabled?: boolean
  run: () => void
}

function matches(command: Command, query: string): boolean {
  const haystack = `${command.group} ${command.label} ${command.keywords ?? ''}`.toLowerCase()
  return query
    .toLowerCase()
    .split(/\s+/u)
    .filter(Boolean)
    .every(word => haystack.includes(word))
}

/**
 * The command palette: a modal list filtered as you type. Arrow keys move,
 * Enter runs, Escape closes; focus returns to where it was.
 */
export function CommandPalette({
  open,
  onClose,
  commands,
  colorMode,
}: {
  open: boolean
  onClose: () => void
  commands: readonly Command[]
  colorMode: 'light' | 'dark'
}) {
  const [query, setQuery] = useState('')
  const [index, setIndex] = useState(0)
  const input = useRef<HTMLInputElement>(null)
  const dialog = useRef<HTMLDivElement>(null)
  const returnFocus = useRef<Element | null>(null)
  const id = useId()
  const shown = useMemo(() => commands.filter(command => !command.disabled && matches(command, query)), [commands, query])

  // Each opening starts with an empty query.
  const [opened, setOpened] = useState(open)
  if (opened !== open) {
    setOpened(open)
    if (open) {
      setQuery('')
      setIndex(0)
    }
  }
  // A modal takes focus in the commit that shows it, before the browser handles another event: keys typed straight
  // after the shortcut (⌘K, then a query, then Escape) belong to the palette. A frame later is too late: they reach the
  // page behind it, and the palette stays open with an empty query.
  useLayoutEffect(() => {
    if (!open) return undefined
    // Opened over a menu (the shortcut while Settings is open), the palette closes it first, as Escape would: two
    // modals would each take focus back from the other. Closed, the palette returns focus to the menu's button.
    let trigger: Element | null = null
    for (const menu of document.querySelectorAll('[role="menu"][data-state="open"]')) {
      if (menu.contains(document.activeElement)) trigger = document.getElementById(menu.getAttribute('aria-labelledby') ?? '')
      menu.dispatchEvent(new KeyboardEvent('keydown', {key: 'Escape', cancelable: true}))
    }
    returnFocus.current = trigger ?? document.activeElement
    const focusInput = () => input.current?.focus()
    focusInput()
    // A modal keeps focus while it is open. A menu that closed just before it opened returns focus to its button a task
    // after it unmounts, which can be after the palette took focus. Never from inside its own focus: whatever else
    // holds focus as firmly wins, rather than the two taking it back from each other without end.
    let taking = false
    const keep = (event: FocusEvent) => {
      if (taking || (event.target instanceof Node && dialog.current?.contains(event.target))) return
      taking = true
      focusInput()
      taking = false
    }
    document.addEventListener('focusin', keep)
    return () => {
      document.removeEventListener('focusin', keep)
      ;(returnFocus.current as HTMLElement | null)?.focus()
    }
  }, [open])
  useEffect(() => {
    document.getElementById(`${id}-option-${index}`)?.scrollIntoView({block: 'nearest'})
  }, [id, index])

  if (!open) return null
  const run = (command: Command | undefined) => {
    if (!command) return
    onClose()
    // Run after the palette closes, so commands that move focus keep it.
    setTimeout(command.run, 0)
  }
  return (
    <ScopedRoot colorMode={colorMode} className="pi-palette">
      <div
        role="presentation"
        className="pj:fixed pj:inset-0 pj:z-[100] pj:flex pj:items-start pj:justify-center pj:bg-black/40 pj:px-3 pj:pt-[12vh]"
        onMouseDown={event => {
          if (event.target === event.currentTarget) onClose()
        }}
      >
        <div
          ref={dialog}
          role="dialog"
          aria-modal="true"
          aria-label="Command palette"
          className="pj:flex pj:max-h-[60vh] pj:w-full pj:max-w-xl pj:flex-col pj:overflow-hidden pj:rounded-lg pj:border pj:bg-popover pj:text-popover-foreground pj:shadow-pop pj:inset-shadow-bevel"
        >
          <div className="pj:flex pj:items-center pj:gap-2 pj:border-b pj:px-3">
            <Search aria-hidden="true" className="pj:h-4 pj:w-4 pj:shrink-0 pj:text-muted-foreground" />
            <input
              ref={input}
              role="combobox"
              aria-expanded="true"
              aria-controls={`${id}-list`}
              aria-activedescendant={shown.length ? `${id}-option-${index}` : undefined}
              aria-label="Command"
              placeholder="Type a command"
              value={query}
              onChange={event => {
                setQuery(event.target.value)
                setIndex(0)
              }}
              onKeyDown={event => {
                if (event.key === 'Escape') {
                  event.preventDefault()
                  onClose()
                } else if (event.key === 'ArrowDown') {
                  event.preventDefault()
                  setIndex(value => Math.min(shown.length - 1, value + 1))
                } else if (event.key === 'ArrowUp') {
                  event.preventDefault()
                  setIndex(value => Math.max(0, value - 1))
                } else if (event.key === 'Enter') {
                  event.preventDefault()
                  run(shown[index])
                } else if (event.key === 'Tab') event.preventDefault()
              }}
              autoComplete="off"
              spellCheck={false}
              data-focus-ring="none"
              className="pj:h-11 pj:w-full pj:bg-transparent pj:text-sm pj:placeholder:text-muted-foreground pj:focus:outline-hidden"
            />
          </div>
          <div id={`${id}-list`} role="listbox" aria-label="Commands" className="pj:min-h-0 pj:flex-1 pj:overflow-y-auto pj:p-1">
            {!shown.length && (
              <div className="pj:px-3 pj:py-6 pj:text-center pj:text-sm pj:text-muted-foreground">No matching command.</div>
            )}
            {shown.map((command, position) => {
              // A group's heading goes over its first command.
              const heading = command.group !== (shown[position - 1]?.group ?? '') ? command.group : undefined
              return [
                heading && (
                  <div key={`group-${heading}`} className="pj:px-2 pj:pb-1 pj:pt-2 pj:text-[11px] pj:font-medium pj:text-muted-foreground">
                    {heading}
                  </div>
                ),
                // eslint-disable-next-line jsx-a11y/click-events-have-key-events, jsx-a11y/interactive-supports-focus -- options are chosen with the keys through the command field, which keeps focus (`aria-activedescendant`), and with a click.
                <div
                  key={command.id}
                  id={`${id}-option-${position}`}
                  role="option"
                  aria-selected={position === index}
                  data-command={command.id}
                  onMouseMove={() => setIndex(position)}
                  onClick={() => run(command)}
                  className={cn(
                    'pj:flex pj:cursor-pointer pj:items-center pj:gap-2 pj:rounded-md pj:px-2 pj:py-1.5 pj:text-sm',
                    position === index && 'pj:bg-accent pj:text-accent-foreground',
                  )}
                >
                  <span className="pj:min-w-0 pj:flex-1 pj:truncate">{command.label}</span>
                  {command.shortcut && (
                    <kbd className="pj:rounded-sm pj:border pj:bg-background pj:px-1.5 pj:font-mono pj:text-[10px] pj:text-muted-foreground">
                      {command.shortcut}
                    </kbd>
                  )}
                  {position === index && <CornerDownLeft aria-hidden="true" className="pj:h-3.5 pj:w-3.5 pj:text-muted-foreground" />}
                </div>,
              ]
            })}
          </div>
        </div>
      </div>
    </ScopedRoot>
  )
}
