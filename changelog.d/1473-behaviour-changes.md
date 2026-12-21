---
section: behaviour-changes
---

- **`api-compatibility` can judge TypeScript changes it used to pass** (#1473). A type alias whose type changes was always `compatible` ("Its type is equivalent"), and an array becoming or stopping being `readonly` showed no change; both are now judged by the rules, so a check that passed can now report `breaking` (such as `alias-readonly`, a parameter losing `readonly`, or a return type or written property gaining it) or `unknown` (`parameter-rest`). Review the newly reported changes; the definitions need no edit.
