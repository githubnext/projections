/** What release-provenance.mjs reads about a release tag: its commit, the branches it may be released from and the release environment's deployments of it. */
export interface ProvenanceFacts {
  tag: string
  commit: string
  /** Each branch, with the compare API's status of `commit...branch`. */
  branches: {name: string; status: string}[]
  /** The release environment's deployments of the commit, each with its newest status's state. */
  deployments: {ref: string; sha: string; state: string | undefined}[]
}
export declare const approvalEnvironment: string
export declare function provenanceProblems(facts: ProvenanceFacts): string[]
export declare function containingBranches(branches: ProvenanceFacts['branches']): string[]
export declare function approvalPending(facts: ProvenanceFacts): boolean
/** A path under the repository in GitHub's API, answered as parsed JSON. */
export type ProvenanceApi = (path: string) => Promise<unknown>
export declare function readFacts(tag: string, api: ProvenanceApi): Promise<ProvenanceFacts>
export declare function checkProvenance(
  tag: string,
  options: {api: ProvenanceApi; wait: (milliseconds: number) => Promise<unknown>; log: (message: string) => void},
): Promise<{facts: ProvenanceFacts; problems: string[]}>
