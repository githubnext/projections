import Type, {type Static} from 'typebox'
import {
  maxCatalogEntries,
  maxCatalogKeyLength,
  maxCatalogNounWordLength,
  maxCatalogTextLength,
  maxGrammarNameLength,
  maxGrammarNames,
} from '../constants.js'
import {Closed, define, Dictionary, NonBlank} from './support.js'

const document = 'definition-catalog'

/**
 * A BCP 47 locale tag a catalog is named by, as `<locale>.json`: a language of two or three letters, then optionally a
 * script, a region, variants (none twice), extensions other than `-t-` and a private use (`en`, `pt-BR`,
 * `zh-Hant-TW`, `de-DE-1996`, `en-u-nu-latn`). The definition catalog schema's `$defs/locale`; the CLI also refuses a
 * variant repeated in another case and an extension's finer grammar, as `Intl.Locale` does.
 */
export const LocaleTag = define(
  document,
  'locale',
  Type.String({
    pattern:
      // A variant said twice, looked for only before the first singleton: an extension or private use may repeat a subtag.
      '^(?!(?:[A-Za-z0-9]{2,8}-)*([A-Za-z0-9]{5,8}|[0-9][A-Za-z0-9]{3})-(?:[A-Za-z0-9]{4,8}-)*\\1(?:-|$))' +
      '[A-Za-z]{2,3}(-[A-Za-z]{4})?(-([A-Za-z]{2}|[0-9]{3}))?(-([A-Za-z0-9]{5,8}|[0-9][A-Za-z0-9]{3}))*' +
      '(-[0-9A-SU-WYZa-su-wyz](-[A-Za-z0-9]{2,8})+)*(-[Xx](-[A-Za-z0-9]{1,8})+)?$',
    description:
      'A BCP 47 locale tag: a language, then optionally a script, a region, variants and extensions (`pt-BR`, `zh-Hant-TW`, `en-u-nu-latn`).',
  }),
)

const NounWord = NonBlank({maxLength: maxCatalogNounWordLength})
const GrammarName = Type.String({minLength: 1, maxLength: maxGrammarNameLength})
const GrammarNames = {maxProperties: maxGrammarNames, propertyNames: {minLength: 1, maxLength: maxGrammarNameLength}}

/** The JSON Schema of a catalog noun's forms by plural category, the definition catalog schema's `$defs/nounForms`. */
export const NounFormsSchema = define(
  document,
  'nounForms',
  Closed(
    {
      zero: Type.Optional(NounWord),
      one: Type.Optional(NounWord),
      two: Type.Optional(NounWord),
      few: Type.Optional(NounWord),
      many: Type.Optional(NounWord),
      other: NounWord,
    },
    {
      description:
        "A noun's forms keyed by CLDR's plural categories for its language (`zero`, `one`, `two`, `few`, `many`, `other`); `other` is required.",
    },
  ),
)

const Cases = Dictionary(NounFormsSchema, {
  description:
    'Its forms in each other case its language\'s messages use, by the case\'s name (`{"accusative": {"one": "Kunden", "other": "Kunden"}}`); a case it doesn\'t list says `forms`.',
  ...GrammarNames,
})

/** The JSON Schema of one set of a catalog noun's forms, the definition catalog schema's `$defs/nounVariant`. */
export const NounVariantSchema = define(
  document,
  'nounVariant',
  Closed(
    {forms: NounFormsSchema, cases: Type.Optional(Cases)},
    {description: "One set of a noun's forms: by plural category (the nominative, where the language has cases), and by case."},
  ),
)

/** The JSON Schema of a catalog's noun, the definition catalog schema's `$defs/noun`. */
export const CatalogNounSchema = define(
  document,
  'noun',
  Closed(
    {
      forms: NounFormsSchema,
      cases: Type.Optional(Cases),
      gender: Type.Optional(
        Type.String({
          minLength: 1,
          maxLength: maxGrammarNameLength,
          description: "Its grammatical gender, as its language's messages name it (`masculine`, `feminine`, `neuter`).",
        }),
      ),
      variants: Type.Optional(
        Dictionary(NounVariantSchema, {
          description:
            "Other named sets of its forms, such as a Swedish definite noun (`:kit:noun variant=definite`); a variant it doesn't list says `forms`.",
          ...GrammarNames,
        }),
      ),
      traits: Type.Optional(
        Dictionary(GrammarName, {
          description: 'Other properties its language\'s messages select on, by name, such as `{"animacy": "animate"}` (`:kit:trait`).',
          ...GrammarNames,
        }),
      ),
    },
    {
      description:
        'A noun with the grammar its language\'s messages need: `{"forms": {"one": "flujo de trabajo", "other": "flujos de trabajo"}, "gender": "masculine"}`.',
    },
  ),
)

const Entry = Type.Union([Type.String({maxLength: maxCatalogTextLength}), CatalogNounSchema])
const DefinitionText = Type.Union([NonBlank({maxLength: maxCatalogTextLength}), CatalogNounSchema])

/**
 * The JSON Schema of a `DefinitionCatalog`, the root of the published `definition-catalog/v0.json`: one language's words
 * for a definition (`.github/projections/<id>/messages/<locale>.json`), by key. A key that starts with `/` is a JSON
 * Pointer to a definition's text (`/title`, `/description`, `/presentation/noun`, `/presentation/kinds/<kind>/noun`,
 * `/presentation/kinds/<kind>/fields/<field>/phrase`), worded as non-blank text or, for a noun, as a noun; any other key
 * is a message ID of the kit or a renderer that the definition rewords for its own projection.
 */
export const DefinitionCatalogSchema = define(
  document,
  undefined,
  Type.Unsafe<Record<string, Static<typeof Entry>>>({
    type: 'object',
    description:
      "One language's words for a projection definition (`messages/pt-BR.json` beside `projection.json`). A key that starts with `/` is a JSON Pointer to the definition's own text, worded as text or, for a noun, as a noun: `/title`, `/description`, `/presentation/noun`, a kind's `noun` or a field's `phrase`. Any other key is a message ID of the kit or a renderer, reworded.",
    maxProperties: maxCatalogEntries,
    propertyNames: {minLength: 1, maxLength: maxCatalogKeyLength, pattern: '^([^/][\\s\\S]*|(/([^~/]|~[01])*)+)$'},
    patternProperties: {'^/': DefinitionText},
    additionalProperties: Entry,
  }),
)
