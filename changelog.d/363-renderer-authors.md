---
section: renderer-authors
---

- **The kit's `base.css` brings the token set's fonts** (#363). It imports `@githubnext/projections/renderer/fonts.css`, which declares Projections Sans and Projections Mono, and a renderer bundle inlines them as data URLs (about 95 kB) with their licenses in `THIRD_PARTY_NOTICES.txt`. A renderer without the kit can import `fonts.css` itself. `connectRenderer` now posts `ready` once those faces have loaded (at most 3 seconds), so text is first laid out and measured in them.
