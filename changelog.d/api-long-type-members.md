---
section: fixes
---

- **The API renderer marks the changed member of a long type, not the whole type** (#PR). A signature too long to compare token by token, such as a type alias of a few thousand characters, was drawn as one removed line and one added line. It is now compared member by member (properties, parameters and union members, at every depth), so a one-property change marks only that property, inline.
