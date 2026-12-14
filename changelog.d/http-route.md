---
section: kit
---

- **`HttpRoute` and `HttpMethod` draw a route as the request it answers** (#TBD). A route's method is a pill (neutral, or with `tint` colored by what the request does: writes indigo, deletes pink), then its path in the code font, cut short where it doesn't fit. The pill never takes its item's change hue: in a removed item its method is struck through and muted with the text around it, and a changed method is drawn as its old pill struck through, an arrow, then its new one. `parseHttpRoute` splits a label such as `GET /api/orders/{id}` into its method and path. See [HTTP routes](docs/guides/renderer-kit-components.md#http-routes).
