import {checkStatus, type CheckStepSummary} from '../test-items.ts'
import type {Watched} from './state.js'

/** Why a projection's checks don't run in Restricted Mode on a CLI that can't only validate. */
const restricted = "Restricted Mode runs none of this repository's code: trust the workspace to run its projections' tests"

/** A step as the check and test tools report it, with a structural rules step's problems. */
export type ReportedStep = CheckStepSummary & {problems?: unknown}

/** One tool's steps for one projection, through the tools layer. */
async function reportedSteps(
  watched: Pick<Watched, 'lease'>,
  tool: 'check' | 'test',
  input: Record<string, unknown>,
  signal: AbortSignal,
): Promise<ReportedStep[]> {
  const runner = await watched.lease.current()
  const result = await runner.callTool(tool, input, signal)
  const report = result.structuredContent as {projections?: {steps?: Partial<ReportedStep>[]}[]} | undefined
  const listed = report?.projections?.[0]?.steps
  if (!listed) throw new Error(result.content.map(part => part.text ?? '').join('\n') || `The ${tool} reported nothing`)
  return listed.map(step => {
    const said = Boolean(step.message)
    return {
      id: step.id ?? '',
      title: step.title ?? step.id ?? '',
      status: checkStatus(step.status),
      ...(said ? {message: String(step.message)} : {}),
      ...(step.problems !== undefined ? {problems: step.problems} : {}),
    }
  })
}

/**
 * A projection's steps: `projections check --static`'s validation, then `projections test`'s tests without a browser
 * (decision 0225). A step both report (the definition, the renderer) is the test's, which also builds the renderer.
 */
export async function checkSteps(
  watched: Pick<Watched, 'lease'>,
  projection: string,
  signal: AbortSignal,
  trusted = true,
): Promise<ReportedStep[]> {
  // A CLI from before the split (a same-minor build from projections.cliPath, say) has no test tool, and its check tool
  // takes no scope: it checks as it always did, which runs the projection's code.
  const runner = await watched.lease.current()
  const split = (await runner.tools(signal)).some(tool => tool.name === 'test')
  // In Restricted Mode, VS Code runs none of the repository's code: validation only, which runs nothing.
  if (!trusted && !split) throw new Error(restricted)
  if (!split) return reportedSteps(watched, 'check', {projections: [projection]}, signal)
  const validated = await reportedSteps(watched, 'check', {projections: [projection], scope: 'static'}, signal)
  if (!trusted) return validated
  const tested = await reportedSteps(watched, 'test', {projections: [projection], browser: false}, signal)
  const ids = new Set(tested.map(step => step.id))
  return [...validated.filter(step => !ids.has(step.id)), ...tested]
}
