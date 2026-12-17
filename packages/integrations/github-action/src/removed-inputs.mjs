// Fails the step when a workflow still sets an input the Projections Action removed (removed.mjs), naming what
// replaces each with an example job. GitHub only warns about an input an action doesn't declare, so without this a
// removed input would be ignored. It reads only its own environment.
import {removedInputErrors, removedInputs} from './removed.mjs'

const environment = process.env
const variable = input => `INPUT_${input.toUpperCase().replaceAll('-', '_')}`
const values = Object.fromEntries(removedInputs.map(entry => [entry.input, environment[variable(entry.input)] ?? '']))
const errors = removedInputErrors(values, environment.INPUT_ARTIFACT_NAME)
for (const error of errors) console.log(error)
if (errors.length) process.exit(1)
