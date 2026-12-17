// The Rust SDK's generated module (packages/extractors/sdk/src/contract.rs): the contract's constants. Written as
// rustfmt writes them, which CI's format check holds it to. The Rust SDK uses the token estimator's crate itself, so
// it has no weight tables.
import {constantName, header, isText, literal} from '../contract.mjs'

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
    ],
  }
}
