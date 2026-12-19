package flowstest

import (
	"testing"

	"github.com/githubnext/projections/packages/extractors/sdk-go/extractor"
)

func TestOnlyAFunctionsKindAndFoldsMayChange(t *testing.T) {
	was := extractor.Entity{ID: "func:a", Kind: "function", Label: "a", Data: map[string]any{"folds": []any{"x"}, "line": 1}}
	roleAndFolds := was
	roleAndFolds.Kind = "handler"
	roleAndFolds.Data = map[string]any{"folds": []any{"x", "y"}, "line": 1}
	if !rolesAndFolds(was, roleAndFolds) {
		t.Error("a new role and folds are the documented exception")
	}
	confidence := roleAndFolds
	confidence.Confidence = extractor.Inferred
	if rolesAndFolds(was, confidence) {
		t.Error("a changed confidence is no part of the exception")
	}
	renamed := roleAndFolds
	renamed.PreviousIDs = []string{"func:old"}
	if rolesAndFolds(was, renamed) {
		t.Error("changed previous IDs are no part of the exception")
	}
}
