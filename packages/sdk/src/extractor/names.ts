// The names an extractor uses: its namespace, the prefix of the IDs it adds (`shop:audit`), and its stage names, the
// namespace, a slash and the stage's own name (`shop/audit`), exported as constants so a team's pipeline puts its
// stages before or after the extractor's by name.

/** A namespace or a stage's own name: lowercase words joined by hyphens, starting with a letter (`soft-delete`). */
export const NAME = /^[a-z][a-z0-9]*(?:-[a-z0-9]+)*$/u

/**
 * A stage's name: its extractor's namespace, a slash and the stage's own name (`prisma/tables`). Names are public API,
 * so an extractor exports each one as a constant (see {@link stageNames}), and the namespace keeps two extractors'
 * stages apart when a pipeline composes both.
 */
export type StageName = `${string}/${string}`

/** Stage names, each its namespace and key as written: `stageNames('shop', {AUDIT: 'audit'}).AUDIT` is `'shop/audit'`. */
export type StageNames<Prefix extends string, Keys extends Readonly<Record<string, string>>> = {
  readonly [Key in keyof Keys]: `${Prefix}/${Keys[Key]}`
}

/**
 * An extractor's stage names, to export as constants: each of `keys` under `namespace`, so
 * `stageNames('prisma', {TABLES: 'tables'})` is `{TABLES: 'prisma/tables'}`, typed as written. Fails on a namespace or
 * key that isn't lowercase words joined by hyphens.
 */
export function stageNames<const Prefix extends string, const Keys extends Readonly<Record<string, string>>>(
  namespace: Prefix,
  keys: Keys,
): StageNames<Prefix, Keys> {
  if (!NAME.test(namespace)) throw new RangeError(`Invalid stage namespace ${JSON.stringify(namespace)}`)
  // Made as own properties, so a constant named `__proto__` is one too.
  const names = Object.fromEntries(
    Object.entries(keys).map(([constant, key]) => {
      if (!NAME.test(key)) throw new RangeError(`Invalid stage name ${JSON.stringify(key)} for ${constant}`)
      return [constant, `${namespace}/${key}`]
    }),
  )
  // eslint-disable-next-line @typescript-eslint/no-unsafe-type-assertion -- Each key above is `namespace/key`, as the type says.
  return Object.freeze(names) as StageNames<Prefix, Keys>
}

/** An extractor's prefix for the IDs it adds; built-ins reserve their own prefixes. */
export class Namespace {
  /** The namespace: lowercase words joined by hyphens. */
  readonly name: string

  /** The namespace `name`; throws when it isn't lowercase words joined by hyphens, or is one of `reserved`. */
  constructor(name: string, reserved: readonly string[]) {
    if (!NAME.test(name)) throw new RangeError(`Invalid namespace ${JSON.stringify(name)}`)
    if (reserved.includes(name)) throw new RangeError(`Namespace ${JSON.stringify(name)} is reserved by the built-in`)
    this.name = name
  }

  /** The ID `<namespace>:<key>`; throws on an empty key. */
  id(key: string): string {
    if (typeof key !== 'string' || !key) throw new RangeError(`Namespace ${this.name} needs a nonempty key`)
    return `${this.name}:${key}`
  }
}
