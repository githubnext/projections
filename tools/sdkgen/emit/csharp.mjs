// The .NET SDK's generated files (packages/extractors/sdk-dotnet/GitHubNext.Projections.Extractor/Contract): the
// contract's constants, as public `const`s, and the facts `Fluency.State` reads, its shared messages, as internal ones
// that `Messages.Say` fills, and the token estimator's weight tables. Written as `dotnet format` writes them, which
// CI's .NET job holds them to.
import {header, literal, pascal, weightsHeader} from '../contract.mjs'

const directory = 'packages/extractors/sdk-dotnet/GitHubNext.Projections.Extractor/Contract'
const namespace = 'GitHubNext.Projections.Extractor'

/** Text as XML documentation: `<`, `>` and `&` escaped, and Markdown's `code` as `<c>code</c>`. */
const xml = text =>
  text
    .replaceAll('&', '&amp;')
    .replaceAll('<', '&lt;')
    .replaceAll('>', '&gt;')
    .replaceAll(/\x60([^\x60]+)\x60/gu, '<c>$1</c>')

/** A `<summary>` documentation comment at `indent`, on one line as the other SDKs' generated comments are. */
const summary = (text, indent) => [`${indent}/// <summary>${xml(text)}</summary>`]

/** A constant's C# type: a string, or a whole number (every size fits an `int`). */
const csharpType = ({value}) => (typeof value === 'string' ? 'string' : 'int')

/** A generated file: the header, the SDK's namespace, and one static class with its members. */
const file = (lines, declaration, members, heading = header) => [
  `// ${heading}`,
  '',
  `namespace ${namespace};`,
  '',
  ...lines,
  declaration,
  '{',
  ...members.slice(0, members.at(-1) === '' ? -1 : undefined),
  '}',
  '',
]

export function csharp(contract, weights) {
  for (const [, table] of weights) {
    if (table.includes('"""')) throw new Error('a weight table holds three quotes in a row, which ends a C# raw string')
  }
  return {
    [`${directory}/Contract.cs`]: file(
      summary("The extractor SDK contract's constants and limits, which every SDK shares.", ''),
      'public static class Contract',
      [
        ...contract.constants.flatMap(constant => [
          ...summary(constant.description, '    '),
          `    public const ${csharpType(constant)} ${pascal(constant.name)} = ${literal(constant)};`,
          '',
        ]),
        ...summary(
          'Each fact of the domain schemas and vocabularies (docs/contracts/fluency.md), which `Fluency.State` reads: its owner, the fluency level that added it and its path under `data`, by owner and then path.',
          '    ',
        ),
        '    internal static readonly (string Owner, int Since, string[] Path)[] Facts =',
        '    [',
        ...contract.facts.map(
          ({owner, since, path}) => `        (${JSON.stringify(owner)}, ${since}, [${path.map(key => JSON.stringify(key)).join(', ')}]),`,
        ),
        '    ];',
      ],
    ),
    [`${directory}/Messages.cs`]: file(
      summary('The shared protocol messages, each with `{placeholder}`s that `Say` fills.', ''),
      'internal static partial class Messages',
      contract.messages.flatMap(message => [
        ...summary(`Said when ${message.when}.`, '    '),
        `    internal const string ${pascal(message.name)} = ${JSON.stringify(message.template)};`,
        '',
      ]),
    ),
    [`${directory}/TokenWeights.cs`]: file(
      summary("The token estimator's versions and their weight tables, which every SDK shares.", ''),
      'internal static class TokenWeights',
      [
        ...summary('Each token estimator version and its weight table, as JSON, oldest first.', '    '),
        '    internal static readonly (string Version, string Table)[] Tables =',
        '    [',
        ...weights.map(([version, table]) => `        (${JSON.stringify(version)}, """${table}"""),`),
        '    ];',
      ],
      weightsHeader,
    ),
  }
}
