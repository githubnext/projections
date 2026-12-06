---
section: fixes
---

- **`jpa-schema` doesn't wrap a sum at 32 bits for a constant declared with a type alias**. A Kotlin constant whose type is a `typealias` (`typealias Id = Long`), which the extractor doesn't resolve, kept its literal's `Int` width, so `"t" + (WIDE + 1)` with `const val WIDE: Id = 2147483647` named `t-2147483648` instead of `t2147483648`. An integer constant whose declared type isn't a known integer type is now read as a `Long`.
