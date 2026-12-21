import {test} from 'node:test'
import {RuleTester} from 'eslint'
import tseslint from 'typescript-eslint'
import {controlsPlugin} from './controls-rule.mjs'

RuleTester.describe = (_name, run) => run()
RuleTester.it = (name, run) => test(name, run)
RuleTester.itOnly = RuleTester.it
const tester = new RuleTester({languageOptions: {parser: tseslint.parser, parserOptions: {ecmaFeatures: {jsx: true}}}})

tester.run('controls/still-aware', controlsPlugin.rules['still-aware'], {
  valid: [
    // The kit's Control, which draws its still form in a still image.
    'const a = <Control still="3 unchanged fields" onClick={open}>Show 3 unchanged fields</Control>',
    // A button of its own inside Interactive, however deep.
    'const a = <Interactive still={<span>3</span>}><div><button onClick={open}>Show 3</button></div></Interactive>',
    'const a = <sdk.Interactive><button onClick={open}>Show all</button></sdk.Interactive>',
    // A still form inside an outer Interactive's children, which a still image doesn't draw.
    'const a = <Interactive><Interactive still={<button onClick={open}>Open</button>} /></Interactive>',
    'const a = <Interactive><Control still={<button onClick={open}>Open</button>}>Open</Control></Interactive>',
    // An Interactive inside a still form protects what it holds.
    'const a = <Interactive still={<Interactive><button onClick={open}>Show all</button></Interactive>}><span /></Interactive>',
    // An item drawn as its own button, which selects it.
    'const a = <button data-entity-id={id} onClick={() => onSelect(id)}>{label}</button>',
    'const a = <button aria-pressed={selected} onClick={() => onSelect(id)}>{label}</button>',
    'const a = <button {...selectControl(selected)} onClick={() => onSelect(id)}>{label}</button>',
    'const a = <button {...select} onClick={() => onSelect(id)}>{label}</button>',
    // A button that does nothing on a click (a form's submit), and other elements.
    'const a = <button type="submit">Save</button>',
    'const a = <div onClick={open}>Show all</div>',
  ],
  invalid: [
    {code: 'const a = <button onClick={open}>Show all</button>', errors: [{messageId: 'bare'}]},
    // Interactive beside it, not around it.
    {code: 'const a = <><Interactive /><button onClick={open}>Show all</button></>', errors: [{messageId: 'bare'}]},
    // In a still form, which a still image draws, however deep.
    {
      code: 'const a = <Interactive still={<div><button onClick={open}>Show all</button></div>}><span /></Interactive>',
      errors: [{messageId: 'bare'}],
    },
    {code: 'const a = <Control still={<button onClick={open}>Show all</button>}>Show all</Control>', errors: [{messageId: 'bare'}]},
    // Spread attributes that don't say selection.
    {code: 'const a = <button {...rest} onClick={open}>Sort</button>', errors: [{messageId: 'bare'}]},
  ],
})
