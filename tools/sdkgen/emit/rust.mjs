// The Rust SDK's generated module (packages/extractors/sdk/src/contract.rs): the contract's constants. Written as
// rustfmt writes them, which CI's format check holds it to, and the domain schemas' facts (docs/contracts/fluency.md) as
// a typed table. The Rust SDK uses the token estimator's crate itself, so it has no weight tables.
import {constantName, header, isText, literal, screaming} from '../contract.mjs'

/** The widest line rustfmt leaves as it is (rustfmt.toml's max_width). */
const MAX_WIDTH = 140

/**
 * A string constant in the messages module, as rustfmt writes it: broken after `=` when too wide for a line, unless the
 * string is too wide for its own line too.
 */
function messageConstant(name, text) {
  const line = `    pub const ${name}: &str = ${text};`
  const broken = `        ${text};`
  return line.length <= MAX_WIDTH || broken.length > MAX_WIDTH ? [line] : [`    pub const ${name}: &str =`, broken]
}

export function rust(contract) {
  return {
    'packages/extractors/sdk/src/contract.rs': [
      `// ${header}`,
      "//! The extractor SDK contract's constants and limits, which every SDK shares",
      '//! (packages/schemas/fixtures/sdk/contract.json).',
      '',
      ...contract.constants.flatMap(constant => [
        `/// ${constant.description}`,
        `pub const ${constantName('rust', constant.name)}: ${isText(constant) ? '&str' : 'usize'} = ${literal(constant)};`,
      ]),
      '',
      '/// The shared protocol messages, each with `{placeholder}`s the SDK fills.',
      'pub mod messages {',
      ...contract.messages.flatMap(message => [
        `    /// Said when ${message.when}.`,
        ...messageConstant(screaming(message.name), JSON.stringify(message.template)),
      ]),
      '}',
      '',
      '/// One fact of a domain schema or vocabulary: its owner, the fluency level that added it and its path under `data`.',
      '#[derive(Debug, Clone, Copy, PartialEq, Eq)]',
      'pub struct Fact {',
      '    /// The schema or vocabulary that declares it.',
      "    pub owner: &'static str,",
      '    /// The fluency level that added it.',
      '    pub since: u32,',
      '    /// Its keys under `data`, passing through lists of values.',
      "    pub path: &'static [&'static str],",
      '}',
      '',
      '/// Each fact of the domain schemas and vocabularies (docs/contracts/fluency.md), by owner and then path.',
      'pub const FACTS: &[Fact] = &[',
      ...contract.facts.flatMap(fact => [
        '    Fact {',
        `        owner: ${JSON.stringify(fact.owner)},`,
        `        since: ${fact.since},`,
        `        path: &[${fact.path.map(key => JSON.stringify(key)).join(', ')}],`,
        '    },',
      ]),
      '];',
      '',
    ],
  }
}
