package extractor_test

import (
	"os"

	"github.com/githubnext/projections/packages/extractors/sdk-go/extractor"
)

func ExampleWrite() {
	_, err := extractor.Write(os.Stdout, extractor.Extraction{
		Entities: []extractor.Entity{
			{ID: "team:b", Kind: "team", Label: "B"},
			{ID: "team:a", Kind: "team", Label: "A", Data: map[string]any{"size": 3}},
		},
		Relationships: []extractor.Relationship{{ID: "owns:a>b", Kind: "owns", From: "team:a", To: "team:b"}},
	})
	if err != nil {
		panic(err)
	}
	// Output:
	// {"protocolVersion":0,"schema":"graph/v0","entities":[{"id":"team:a","kind":"team","label":"A","data":{"size":3}},{"id":"team:b","kind":"team","label":"B"}],"relationships":[{"id":"owns:a>b","kind":"owns","from":"team:a","to":"team:b"}]}
}

func ExampleNewBasis() {
	basis, err := extractor.NewBasis(map[string]any{
		"input":  "class Cart {}",
		"prompt": "Summarize.",
		"model":  "fake-summarizer@1",
	})
	if err != nil {
		panic(err)
	}
	os.Stdout.WriteString(extractor.BasisDigest(basis) + "\n")
	// Output:
	// sha256:02c585f6060308c569e5b1258bb4fa5198e1dc491f9424f3687c5d58b2a8d8d9
}
