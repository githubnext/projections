---
section: fixes
---

- **The agent guides keep their prompts** (#PR). `projections help agents explore`, `install` and `ci` printed "Paste this into your coding agent, or follow the CLI steps below yourself:" (and step 4's "…show you the diff before editing anything:") with nothing after it, because the generator dropped the docs' copy-prompt blocks. They now appear as plain text blocks, and generating the guides fails if a sentence ends with a colon and nothing follows it.
- **Explore's TypeScript hint names the repository's package manager** (#PR). When the repository's own TypeScript isn't installed, a `typescript-public-api` candidate's `needs` says to run the install command for the package manager the repository uses (`bun install`, `pnpm install`, `yarn install`, `npm ci` or `npm install`, from its lockfile or `packageManager` field), not "npm ci, pnpm install".
