// The icons a graph card may show before its kind line (see `GraphCanvasProps.icon`): a fixed set of names, chosen
// from untrusted data, so no extraction ever supplies markup or a URL. The SDK's subjects (`subjectIconNames`) are drawn
// from the host's icon tokens, as every other kit icon is; the rest are Lucide icons drawn as SVG the kit owns. One name
// means one icon everywhere: a name in both sets is the subject's.
import {
  Activity,
  AppWindow,
  Binary,
  Blocks,
  BookOpen,
  Bot,
  Box,
  Boxes,
  Braces,
  Brain,
  Cable,
  ChartBar,
  Cloud,
  Code,
  CodeXml,
  Component,
  Container,
  Cpu,
  Database,
  FileCode,
  FileText,
  FlaskConical,
  Folder,
  FolderTree,
  Gauge,
  GitBranch,
  GitCompare,
  GitMerge,
  GitPullRequest,
  Globe,
  Hammer,
  HardDrive,
  KeyRound,
  Layers,
  LayoutDashboard,
  Library,
  ListTree,
  Lock,
  Mail,
  MessageSquare,
  Monitor,
  Palette,
  PanelRight,
  Pickaxe,
  Play,
  Plug,
  Puzzle,
  Rocket,
  Scan,
  ScanSearch,
  Search,
  Server,
  Shapes,
  Shield,
  Smartphone,
  Sparkles,
  SquareTerminal,
  Terminal,
  TestTube,
  User,
  Users,
  Webhook,
  Workflow,
  Wrench,
  Zap,
  type IconNode,
} from 'lucide'
import type {Entity} from '@githubnext/projections-schemas'
import {subjectIconNames, type SubjectIconName} from '@githubnext/projections-renderer-sdk/protocol'

/**
 * Each Lucide card icon's drawing (ISC license), by its Lucide name. Names the icon vocabulary has (`file`, `network`,
 * `package`, `route`, `settings`, `table`) aren't here: they draw the vocabulary's icon.
 */
const cardIconNodes = {
  activity: Activity,
  'app-window': AppWindow,
  binary: Binary,
  blocks: Blocks,
  'book-open': BookOpen,
  bot: Bot,
  box: Box,
  boxes: Boxes,
  braces: Braces,
  brain: Brain,
  cable: Cable,
  'chart-bar': ChartBar,
  cloud: Cloud,
  code: Code,
  'code-xml': CodeXml,
  component: Component,
  container: Container,
  cpu: Cpu,
  database: Database,
  'file-code': FileCode,
  'file-text': FileText,
  'flask-conical': FlaskConical,
  folder: Folder,
  'folder-tree': FolderTree,
  gauge: Gauge,
  'git-branch': GitBranch,
  'git-compare': GitCompare,
  'git-merge': GitMerge,
  'git-pull-request': GitPullRequest,
  globe: Globe,
  hammer: Hammer,
  'hard-drive': HardDrive,
  'key-round': KeyRound,
  layers: Layers,
  'layout-dashboard': LayoutDashboard,
  library: Library,
  'list-tree': ListTree,
  lock: Lock,
  mail: Mail,
  'message-square': MessageSquare,
  monitor: Monitor,
  palette: Palette,
  'panel-right': PanelRight,
  pickaxe: Pickaxe,
  play: Play,
  plug: Plug,
  puzzle: Puzzle,
  rocket: Rocket,
  scan: Scan,
  'scan-search': ScanSearch,
  search: Search,
  server: Server,
  shapes: Shapes,
  shield: Shield,
  smartphone: Smartphone,
  sparkles: Sparkles,
  'square-terminal': SquareTerminal,
  terminal: Terminal,
  'test-tube': TestTube,
  user: User,
  users: Users,
  webhook: Webhook,
  workflow: Workflow,
  wrench: Wrench,
  zap: Zap,
} as const satisfies Record<string, IconNode>

/** A card icon drawn from Lucide: a name in `cardIconNames` that isn't in the icon vocabulary. */
export type LucideCardIconName = keyof typeof cardIconNodes

/**
 * A card icon's name: a subject in the SDK's icon vocabulary (`subjectIconNames`, such as `package` or `job`), drawn
 * from the host's icon token, or one of the kit's Lucide icons (`terminal`, `cpu`). Validate untrusted input with
 * `isCardIconName`.
 */
export type CardIconName = SubjectIconName | 'settings' | LucideCardIconName

/** The card icons drawn from the host's icon tokens: the subjects, and `settings`, which the vocabulary also has. */
const vocabularyCardIcons: readonly string[] = [...subjectIconNames, 'settings']

/**
 * The icons a graph card can show before its kind line (`GraphCanvasProps.icon`), in name order: the SDK's subjects
 * (`route`, `package`, `job`, `schema`…) and `settings`, drawn as the host draws them, and Lucide icons by their Lucide
 * names (https://lucide.dev/icons) for other parts of a system (`terminal`, `cpu`, `globe`, `git-compare`…). A renderer
 * bundles only these; any other name draws nothing.
 */
export const cardIconNames = [...new Set([...vocabularyCardIcons, ...Object.keys(cardIconNodes)])].toSorted() as CardIconName[]

/** Whether a value names a card icon (`cardIconNames`). */
export function isCardIconName(value: unknown): value is CardIconName {
  return typeof value === 'string' && (Object.hasOwn(cardIconNodes, value) || vocabularyCardIcons.includes(value))
}

/** Whether a card icon is one of the kit's Lucide drawings; any other is the icon vocabulary's, its host token. */
export function isLucideCardIconName(name: CardIconName): name is LucideCardIconName {
  return Object.hasOwn(cardIconNodes, name)
}

/** The SVG elements a Lucide card icon draws, in Lucide's 24-unit box, each a tag and its attributes. */
export function cardIconNode(name: LucideCardIconName): IconNode {
  return cardIconNodes[name]
}

/**
 * A card icon's box, in card units: `size` square, `gap` before the kind line's text, and `ink`, Lucide's margin
 * inside its 24-unit box at that size, which the box is pulled left by so the glyph lines up with the text below it.
 */
export const cardIconMetrics = {size: 14, gap: 5, ink: (14 * 2) / 24} as const

/** The room a card icon takes before the kind line's text: its box and the gap after it. */
export const cardIconRoom = cardIconMetrics.size + cardIconMetrics.gap - cardIconMetrics.ink

/** A row's card icon in each revision, or undefined where it names none in `cardIconNames`. */
export function rowIcons(
  row: {before?: Entity | undefined; after?: Entity | undefined},
  icon: ((entity: Entity) => string | undefined) | undefined,
): [CardIconName | undefined, CardIconName | undefined] {
  const named = (entity: Entity | undefined) => {
    const name = entity && icon?.(entity)
    return isCardIconName(name) ? name : undefined
  }
  return [named(row.before), named(row.after)]
}

/** Whether a row shows an icon in either revision, so its kind line keeps room for one at every progress. */
export function hasIcon(row: {before?: Entity | undefined; after?: Entity | undefined}, icon?: (entity: Entity) => string | undefined) {
  return rowIcons(row, icon).some(Boolean)
}
