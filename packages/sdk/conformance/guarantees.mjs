// The TypeScript SDK's conformance driver's guarantees family (decision 0231), which driver.mjs answers with.
import {checked, Context, guarantee, Pipeline} from '../src/extractor/pipeline.ts'

/**
 * A guarantees case (decision 0231): a guarantee's value, or a pipeline whose stages, each a name or `{name, gives,
 * needs, checks}`, record their names as a composition case's do; a guarantee a stage `checks` holds once the stage it
 * names has run.
 */
export async function guarantees(testCase) {
  if (testCase.guarantee) return {value: guarantee(...testCase.guarantee)}
  const given = (spec, value) => {
    const stage = spec.checks?.[value]
    return stage === undefined ? value : checked(value, context => context.analysis.includes(stage))
  }
  const stage = spec => {
    const name = typeof spec === 'string' ? spec : spec.name
    return {
      name,
      run: context => {
        if (name === 'fails') throw new Error('the stage `fails` ran')
        context.analysis.push(name)
      },
      gives: (spec.gives ?? []).map(value => given(spec, value)),
      needs: spec.needs ?? [],
    }
  }
  let pipeline = new Pipeline(testCase.stages.map(stage))
  for (const [operation, name, argument] of testCase.operations) {
    if (operation === 'replace') pipeline = pipeline.replace(name, stage(argument))
    else if (operation === 'without') pipeline = pipeline.without(name)
    else pipeline = pipeline[operation](name, ...argument.map(stage))
  }
  if (!testCase.run) {
    pipeline.check()
    return {value: pipeline.stages.map(each => each.name)}
  }
  const context = new Context([], [])
  await pipeline.run(context)
  return {value: context.analysis}
}
