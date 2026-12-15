package requestflows

import (
	"go/ast"
	"go/parser"
	"go/token"
	"testing"
)

func TestImplementationDigest(t *testing.T) {
	digest := func(source string) string {
		t.Helper()
		file, err := parser.ParseFile(token.NewFileSet(), "handler.go", "package api\n"+source, parser.SkipObjectResolution)
		if err != nil {
			t.Fatal(err)
		}
		return implementationDigest(file.Decls[0].(*ast.FuncDecl).Body)
	}
	before := digest(`func status() int { return lookup("pending", 1) }`)
	if before != digest(`
		func status(_ string) int {
			// Check the first entry.
			return lookup(
				"pending",
				1,
			)
		}`) {
		t.Error("signature, comments and layout changed the digest")
	}
	if before == digest(`func status() int { return lookup("pending", 2) }`) {
		t.Error("body edit with unchanged calls did not change the digest")
	}
}
