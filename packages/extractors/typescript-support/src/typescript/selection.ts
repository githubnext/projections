// Which tsconfig files a TypeScript program is built from.

/** The tsconfig files a program is built from, and the one each entry point belongs to (see `buildPrograms`). */
export interface Selection {
  configs: string[]
  owners?: Map<string, string> | undefined
  adopt?: boolean
}
