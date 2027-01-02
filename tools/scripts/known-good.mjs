#!/usr/bin/env node
// Whether a commit is known good (tools/cli/src/lib/last-known-good.ts): a full run of it passed on its first attempt
// and no run of it failed in any attempt. It exits 0 when it is, and 1 saying why not. The release approval
// (.github/workflows/release-approval.yml) asks it about a version commit's cut. GH_TOKEN and GITHUB_REPOSITORY.
//   node tools/scripts/known-good.mjs <commit>
import {commitVerdict} from '../cli/src/lib/last-known-good.ts'
import {ghCommitRuns} from '../cli/src/lib/last-known-good-github.ts'

const [commit] = process.argv.slice(2)
const repo = process.env.GITHUB_REPOSITORY
if (!commit || !repo) {
  console.error('Usage: GITHUB_REPOSITORY=owner/repo node tools/scripts/known-good.mjs <commit>')
  process.exit(2)
}
const verdict = commitVerdict(ghCommitRuns(repo, commit))
if (verdict.good) {
  console.log(`${commit} is known good: full runs ${verdict.passed.join(', ')} passed, and no run of it failed.`)
} else {
  console.log(`${commit} isn't known good: ${verdict.reason ?? 'unknown'}.`)
  process.exit(1)
}
