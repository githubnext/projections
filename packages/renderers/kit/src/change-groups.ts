// Groups of identical changes: the same change to items of one kind, such as one middleware call added to 40 routes,
// read as one and drawn as one card that counts them and opens in place, never hiding a change.
export {identicalChangeGroups} from './change-groups/rule.js'
export {foldIdenticalChanges, identicalGroupLabel} from './change-groups/fold.js'
export type {IdenticalFold, IdenticalFolded, IdenticalFoldOptions} from './change-groups/fold.js'
export {identicalGroupMinimum, identicalGroupPrefix, isIdenticalGroup} from './change-groups/model.js'
export type {ChangeGroup, IdenticalGroupOptions} from './change-groups/model.js'
