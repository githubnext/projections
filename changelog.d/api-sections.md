---
section: renderers
---

- **The API renderer groups declarations into sections led by their subject** (#PR). Routes (a globe: OpenAPI operations and webhooks, Rails routes), the other declarations (Components for an OpenAPI document's schemas, parameters and responses, Declarations otherwise) and Security schemes (a key) each get a titled panel that counts its declarations. A schema's properties stay with their schema, and the Changes scope folds unchanged declarations within a section, never across two. A signature that is one long token, such as a Rails route's `reviews#create`, no longer loses its first characters or ends in an ellipsis when there is room for it. The renderer gallery gains a Rails routes scenario.
