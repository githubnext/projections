---
section: behaviour-changes
---

- **`typescript-public-api` writes types as the source names them: aliases at any depth, without default type arguments** (#733). A signature naming a generic type without its type arguments, such as `children: React.ReactElement`, wrote out its parameters' defaults, and in them spread `JSXElementConstructor<any>`, an `@types/react` alias, into the call and construct signatures it stands for: about 400 characters per mention, burying the change in 28 of react-router's signatures. Trailing type arguments equal to their defaults are now left out (`children: ReactElement`), an argument other than its default stays (`ReactElement<Props>`), and a union an alias spelled by name stands for stays named inside another union (`JSXElementConstructor<any> | string`). Signatures that held either change once: comparing an extraction made before this release with one made after shows them modified, so re-extract both sides.
