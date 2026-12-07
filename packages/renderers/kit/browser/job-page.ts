// The job page's script (jobs.spec.ts bundles it): background jobs as a renderer draws them with the kit alone, job cards
// in a `CardGrid` in a `Group`, each with its payload as `Facts` in the code font (field names as long as
// `stripeSubscriptionId`) and the jobs it enqueues as relationship rows named for them. Some jobs' own names hold status
// words ("Send Recipient Removed Email"); one job is removed. The renderer checks' measures run on the page.
import {createElement as h} from 'react'
import {flushSync} from 'react-dom'
import {createRoot} from 'react-dom/client'
import {clippedContent} from '../../testing/src/measure/overflow.js'
import {wordBreaks} from '../../testing/src/measure/text-breaks.js'
import {paneMarks} from '../../testing/src/measure/pane-marks.js'
import {CardGrid, ContentView, EntityCard, Group, RelationshipItem, RelationshipList} from '../src/react/layout-components.js'
import {Fact, Facts} from '../src/react/facts.js'
import '../react.css'

declare global {
  var showJobs: (width: number, removed: boolean) => void
  var jobClipping: () => string[]
  var jobBreaks: () => ReturnType<typeof wordBreaks>
  var jobMarks: () => ReturnType<typeof paneMarks>
}

const jobs = [
  {
    id: 'job:internal.backport-subscription-claims',
    label: 'Backport Subscription Claims',
    payload: {subscriptionClaimId: 'string', stripeSubscriptionId: 'string', isTeamSubscription: 'boolean'},
    enqueues: [{id: 'enqueues:backport->job:send.recipient.removed.email', target: 'Send Recipient Removed Email'}],
  },
  {
    id: 'job:send.recipient.removed.email',
    label: 'Send Recipient Removed Email',
    payload: {documentId: 'number', recipientId: 'number'},
    enqueues: [],
  },
  {
    // A name that starts with a status word, before a segment long enough to be set whole (`BreakableText`).
    id: 'job:removed.administrator.notifications',
    label: 'Removed AdministratorNotifications',
    payload: {id: 'string'},
    enqueues: [],
  },
  {
    id: 'job:send.admin.recipient.removed.emails',
    label: 'Send Admin Recipient Removed Emails',
    payload: {requestMetadata: 'object', notifyRecipients: 'boolean'},
    enqueues: [],
  },
]

const container = document.getElementById('root')
if (!container) throw new Error('The page has no #root')
const root = createRoot(container)
const select = () => undefined

globalThis.showJobs = (width, removed) => {
  const card = (job: (typeof jobs)[number], index: number) => {
    // The last job is removed, when asked: marked so, its status in its footer band.
    const gone = removed && index === jobs.length - 1
    return h(
      EntityCard,
      {
        key: job.id,
        id: job.id,
        label: job.label,
        kind: 'Job',
        selected: false,
        onSelect: select,
        ...(gone ? {change: {status: 'removed' as const}, emphasis: 1, mark: {status: 'removed' as const}} : {}),
      },
      h(Facts, {
        label: `${job.label} payload`,
        labelFont: 'code',
        valueFont: 'code',
        children: Object.entries(job.payload).map(([name, type]) => h(Fact, {key: name, label: name, children: type})),
      }),
      job.enqueues.length > 0 &&
        h(RelationshipList, {
          children: job.enqueues.map(link =>
            h(RelationshipItem, {key: link.id, id: link.id, selected: false, onSelect: select, children: `enqueues ${link.target}`}),
          ),
        }),
    )
  }
  flushSync(() => {
    root.render(
      h(
        'div',
        {className: 'pk', 'data-mode': 'comparison', style: {width}},
        h(ContentView, {children: h(Group, {title: 'Jobs', children: h(CardGrid, {label: 'Jobs', children: jobs.map(card)})})}),
      ),
    )
  })
}

globalThis.jobClipping = () => clippedContent()
globalThis.jobBreaks = () => wordBreaks()
globalThis.jobMarks = () => paneMarks()
