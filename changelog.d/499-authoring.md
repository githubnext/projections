---
section: authoring
---

- **`projections explore` proposes one `openapi-spec` projection per API** (#499). Documents with the same title and the same operations (each method and path, under its base path) describe one API, such as a Swagger 2.0 source and the OpenAPI 3 document generated from it, which would sweep identically. Explore proposes the source (Swagger 2.0 before OpenAPI 3, then a document outside generated or build output, then the shorter path) and names the others in `basis.sameApi`. A document whose path items are `$ref`s, which explore doesn't follow, is proposed on its own.
- **`openapi-spec` keeps the `x-` extensions you name** (#499). The new `extensions` input lists the vendor extensions to keep, each a name (`x-permission`) or a prefix ending in `*` (`x-acme-*`); the `api` renderer draws each as an attribute after the declaration's signature, so a lifecycle state or a permission an extension records shows, and its changes do. Without it, extensions are left out as before.
