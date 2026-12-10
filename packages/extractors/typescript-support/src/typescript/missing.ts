// Why a module the sources import didn't resolve, so a failure says what would make it resolve: installing the
// repository's dependencies supplies only an installed package, never a generated client or a file the sources
// import by path.
import ts from 'typescript'
import {
  TS_CANNOT_FIND_MODULE,
  TS_CANNOT_FIND_MODULE_RESOLUTION,
  TS_NO_DECLARATION_FILE,
  TS_NO_EXPORTED_MEMBER,
  TS_NO_EXPORTED_MEMBER_DEFAULT,
  TS_NO_EXPORTED_MEMBER_NAMED,
} from '../constants.js'

/** Cannot find module, its declarations, or its types. */
const UNRESOLVED_MODULE = new Set([TS_CANNOT_FIND_MODULE, TS_CANNOT_FIND_MODULE_RESOLUTION, TS_NO_DECLARATION_FILE])
/**
 * A module has no exported member (TS2305), or not one of that name (TS2724, a suggested name; TS2614, a default
 * export): what an installed client package gives before its client is generated, as `@prisma/client` does.
 */
const MISSING_MEMBER = new Set([TS_NO_EXPORTED_MEMBER, TS_NO_EXPORTED_MEMBER_DEFAULT, TS_NO_EXPORTED_MEMBER_NAMED])

/**
 * Packages whose types are generated into `node_modules` after installing: the modules, what they are and the step
 * that generates them. Installed but not generated, they don't resolve, or resolve without the members sources import.
 */
const GENERATED_CLIENTS: readonly {modules: RegExp; client: string; step: string}[] = [
  {modules: /^(?:@prisma\/client|\.prisma\/client)(?:\/|$)/u, client: 'the Prisma client', step: '`prisma generate`'},
]

/** What a module that didn't resolve needs, as why and what to do: `because, so action`. */
export interface MissingModule {
  because: string
  action: string
}

const DEPENDENCIES: MissingModule = {because: "some modules didn't resolve", action: "install the repository's dependencies"}
const FILES: MissingModule = {
  because: 'modules the sources import by path are missing',
  action: 'generate or build them in a prepare step (`.github/projections/environment.json`)',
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
 * What a module an error says didn't resolve needs: a generated client's generating step (even when it resolved
 * without the members the sources import), a file imported by path its generating or building step, and any other
 * module an install. Undefined for an error about something else.
 */
function missingModule(error: ts.Diagnostic): MissingModule | undefined {
  const unresolved = UNRESOLVED_MODULE.has(error.code)
  if (!unresolved && !MISSING_MEMBER.has(error.code)) return undefined
  const specifier = moduleAt(error)
  const generated = specifier === undefined ? undefined : GENERATED_CLIENTS.find(item => item.modules.test(specifier))
  if (generated) {
    return {
      because: `${generated.client} isn't generated`,
      action: `run ${generated.step} in a prepare step (\`.github/projections/environment.json\`)`,
    }
  }
  if (!unresolved) return undefined
  if (specifier !== undefined && byPath(specifier)) return FILES
  return DEPENDENCIES
}

/** What the modules the errors say didn't resolve need, each once, in the order the errors first say so. */
export function missingModules(errors: readonly ts.Diagnostic[]): MissingModule[] {
  const needs = new Map<string, MissingModule>()
  for (const error of errors) {
    const need = missingModule(error)
    if (need && !needs.has(need.because)) needs.set(need.because, need)
  }
  return [...needs.values()]
}
