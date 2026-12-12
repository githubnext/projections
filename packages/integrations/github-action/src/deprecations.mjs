// Warns about the Projections Action's deprecated inputs a workflow sets (deprecated.mjs), naming the
// command that replaces them with an example job. It reads only its own environment.
import {deprecatedInputs, deprecationWarnings} from './deprecated.mjs'

const environment = process.env
const variable = input => `INPUT_${input.toUpperCase().replaceAll('-', '_')}`
const values = Object.fromEntries(deprecatedInputs.map(entry => [entry.input, environment[variable(entry.input)] ?? entry.unset]))
for (const warning of deprecationWarnings(values)) console.log(warning)
