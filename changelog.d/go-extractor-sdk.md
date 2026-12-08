---
section: authoring
---

- **A Go SDK for extractors** (#go-extractor-sdk). `github.com/githubnext/projections/packages/extractors/sdk-go/extractor` does for Go what `@githubnext/projections-sdk/extractor` does for JavaScript: `extractor.Main` reads the request and writes the extraction your function returns, with `protocolVersion` and `schema` filled in, items checked and sorted in the Engine's order, and `Request.Root`, `Files` and `Inputs` to read the revision; `SubjectExists` and `SubjectMatches` report the subject's `presence`, and `NewBasis`, `BasisDigest` and `LoadGenerations` handle [generated values](docs/design/generated-values.md). It uses only the standard library, runs the helpers' shared cases, and each release tags it `packages/extractors/sdk-go/<version>`, so `go get github.com/githubnext/projections/packages/extractors/sdk-go@latest` installs it. See [the guide](packages/extractors/sdk-go/README.md) and [its API](docs/reference/go-extractor-sdk.md).
