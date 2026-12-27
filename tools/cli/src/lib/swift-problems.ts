// Swift's diagnostics as problems, for the `swift` gate and `swift test`: the compiler's, a Swift Testing issue's and a
// crash's, so a failed run says where, not only how its output ended.
import {msbuildProblem} from './msbuild-problems.ts'
import type {Problem} from './problems.ts'

/**
 * A Swift diagnostic: the compiler's (`/repo/x/A.swift:12:5: error: message`), an issue Swift Testing recorded
 * (`✘ Test name() recorded an issue at ATests.swift:12:5: Expectation failed: …`, the file as `#fileID` names it), or a
 * fatal error that stopped the process (`Module/A.swift:12: Fatal error: message`). Its file is as Swift writes it.
 */
export function swiftProblem(line: string): Problem | undefined {
  const compiled = /^(\S.*?\.swift):(\d+):\d+: error: (.+)$/u.exec(line)
  if (compiled?.[1] !== undefined && compiled[3] !== undefined) {
    return {file: compiled[1], line: Number(compiled[2]), message: `error: ${compiled[3]}`}
  }
  const issue = /^✘ Test (.+?) recorded an issue at (\S+?\.swift):(\d+):\d+: (.+)$/u.exec(line)
  if (issue?.[2] !== undefined && issue[4] !== undefined) {
    return {file: issue[2], line: Number(issue[3]), message: `${issue[1]}: ${issue[4]}`}
  }
  const fatal = /^(\S+?\.swift):(\d+): Fatal error: (.*)$/u.exec(line)
  if (fatal?.[1] !== undefined && fatal[3] !== undefined) {
    return {file: fatal[1], line: Number(fatal[2]), message: `Fatal error: ${fatal[3]}`}
  }
  return undefined
}

/** A line MSBuild ({@link msbuildProblem}) or Swift ({@link swiftProblem}) wrote that names a problem and where it is. */
export function toolchainProblem(line: string): Problem | undefined {
  return msbuildProblem(line) ?? swiftProblem(line)
}
