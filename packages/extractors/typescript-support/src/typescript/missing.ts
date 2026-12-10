// Why a module the sources import didn't resolve, so a failure says what would make it resolve: installing the
// repository's dependencies supplies only an installed package, never a generated client, a file the sources import
// by path or declarations a JavaScript module doesn't have.
import ts from 'typescript'
import {
  TS_CANNOT_FIND_MODULE,
  TS_CANNOT_FIND_MODULE_RESOLUTION,
  TS_NO_DECLARATION_FILE,
  TS_NO_EXPORTED_MEMBER,
  TS_NO_EXPORTED_MEMBER_DEFAULT,
  TS_NO_EXPORTED_MEMBER_NAMED,
} from '../constants.js'

/** Cannot find module, or its declarations. */
const UNRESOLVED_MODULE = new Set([TS_CANNOT_FIND_MODULE, TS_CANNOT_FIND_MODULE_RESOLUTION])
/**
 * A module has no exported member (TS2305), or not one of that name (TS2724, a suggested name; TS2614, a default
 * export): what an installed client package gives before its client is generated, as `@prisma/client` does.
 */
const MISSING_MEMBER = new Set([TS_NO_EXPORTED_MEMBER, TS_NO_EXPORTED_MEMBER_DEFAULT, TS_NO_EXPORTED_MEMBER_NAMED])

/** A package whose types are generated into `node_modules` after it is installed. */
interface GeneratedClient {
  /** The modules the sources import it by, the package's and the generated output's. */
  modules: RegExp
  /** The installed package's own modules: when one of these doesn't resolve, the package isn't installed. */
  installed: RegExp
  /** A compiler file name of the generated output: a program that loaded one has the client generated. */
  output: RegExp
  /** What it is, as a sentence names it. */
  client: string
  /** The step that generates it. */
  step: string
}

/**
 * The generated clients known. Installed but not generated, they don't resolve, or resolve without the members the
 * sources import; a program that loaded their generated output has them generated, so a missing member is the
 * source's own mistake.
 */
const GENERATED_CLIENTS: readonly GeneratedClient[] = [
  {
    modules: /^(?:@prisma\/client|\.prisma\/client)(?:\/|$)/u,
    installed: /^@prisma\/client(?:\/|$)/u,
    output: /\/node_modules\/\.prisma\/client\//u,
    client: 'the Prisma client',
    step: '`prisma generate`',
  },
]

/** What a module that didn't resolve needs, as why and what to do: `because, so action`. */
export interface MissingModule {
  because: string
  action: string
}

const PREPARE_STEP = 'a prepare step (`.github/projections/environment.json`)'
const DEPENDENCIES: MissingModule = {because: "some modules didn't resolve", action: "install the repository's dependencies"}
const FILES: MissingModule = {
  because: 'modules the sources import by path are missing',
  action: `generate or build them in ${PREPARE_STEP}`,
}
const DECLARATIONS: MissingModule = {
  because: 'modules resolved to JavaScript without type declarations',
  action: 'install their `@types` packages, declare them in a `.d.ts` file or set `allowJs`',
}

/** The module a diagnostic is about: the string literal it is at, else the import or export declaration it is in. */
function moduleAt({file, start, length}: ts.Diagnostic): string | undefined {
  if (!file || start === undefined) return undefined
  const literal = /^(['"])(.*)\1$/su.exec(file.text.slice(start, start + (length ?? 0)))
  if (literal) return literal[2]
  const statement = file.statements.find(item => item.getStart(file) <= start && start < item.end)
  const specifier =
    statement && (ts.isImportDeclaration(statement) || ts.isExportDeclaration(statement)) ? statement.moduleSpecifier : undefined
  return specifier && ts.isStringLiteral(specifier) ? specifier.text : undefined
}

/** Whether a specifier names a file by its path (`./generated/types`), which no install supplies. */
const byPath = (specifier: string): boolean => /^\.{1,2}(?:\/|$)/u.test(specifier) || specifier.startsWith('/')

/**
 * The generated client a specifier names that isn't generated: one whose installed package resolved (else installing
 * is the need) and whose generated output none of the programs loaded.
 */
function ungenerated(specifier: string, unresolved: boolean, generated: (client: GeneratedClient) => boolean) {
  const client = GENERATED_CLIENTS.find(item => item.modules.test(specifier))
  if (!client || (unresolved && client.installed.test(specifier)) || generated(client)) return undefined
  return client
}

/**
 * What a module an error says didn't resolve needs: declarations for a JavaScript module without them, a generated
 * client's generating step (even when it resolved without the members the sources import), a file imported by path
 * its generating or building step, and any other module an install. Undefined for an error about something else.
 */
function missingModule(error: ts.Diagnostic, generated: (client: GeneratedClient) => boolean): MissingModule | undefined {
  if (error.code === TS_NO_DECLARATION_FILE) return DECLARATIONS
  const unresolved = UNRESOLVED_MODULE.has(error.code)
  if (!unresolved && !MISSING_MEMBER.has(error.code)) return undefined
  const specifier = moduleAt(error)
  const client = specifier === undefined ? undefined : ungenerated(specifier, unresolved, generated)
  if (client) return {because: `${client.client} isn't generated`, action: `run ${client.step} in ${PREPARE_STEP}`}
  if (!unresolved) return undefined
  if (specifier !== undefined && byPath(specifier)) return FILES
  return DEPENDENCIES
}

/**
 * What the modules the errors say didn't resolve need, each once, in the order the errors first say so. `programs`
 * are those the errors are of, which say whether a generated client is generated.
 */
export function missingModules(errors: readonly ts.Diagnostic[], programs: readonly ts.Program[]): MissingModule[] {
  const known = new Map<GeneratedClient, boolean>()
  const generated = (client: GeneratedClient): boolean => {
    const loaded = known.get(client) ?? programs.some(program => program.getSourceFiles().some(file => client.output.test(file.fileName)))
    known.set(client, loaded)
    return loaded
  }
  const needs = new Map<string, MissingModule>()
  for (const error of errors) {
    const need = missingModule(error, generated)
    if (need && !needs.has(need.because)) needs.set(need.because, need)
  }
  return [...needs.values()]
}
