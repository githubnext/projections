---
section: fixes
---

- **`jpa-schema` reads Java hexadecimal, octal and binary `int` literals as Java does**. A literal without `L` is a 32-bit two's complement `int`, so `0xFFFFFFFF` is -1, not 4294967295; one with `L` is a 64-bit `long`. An `int` literal wider than 32 bits, a decimal one past `int`'s range (`2147483648` without `-`) or a `_` that isn't between digits doesn't compile, so the extractor no longer evaluates it. Kotlin literals keep their digits' value, as Kotlin reads them.
