package goprogram

import (
	"errors"
	"go/token"
	"go/types"
	"os"
	"path/filepath"
	"strings"
	"testing"

	"github.com/githubnext/projections/packages/extractors/sdk-go/extractor"
)

// The compiler quotes the source: the log names every problem, but the failure an extractor reports is its own words,
// with the first problem as its first error.
func TestPackagesThatDontTypeCheckReportTheLoadersWords(t *testing.T) {
	err := error(&toolError{
		text:    "Go package loading/type checking failed:\n./broken.go:3:17: cannot use \"many\" as int value\n./other.go:1:1: x",
		summary: "Go package loading/type checking failed",
		first:   `./broken.go:3:17: cannot use "many" as int value`,
	})
	if !strings.Contains(err.Error(), "./other.go:1:1: x") {
		t.Errorf("the log lacks a problem: %s", err)
	}
	var failed *extractor.Failed
	if !errors.As(err, &failed) || failed.Summary != "Go package loading/type checking failed" {
		t.Fatalf("reported %+v", failed)
	}
	if failed.First == nil || !strings.Contains(failed.First.Message, "broken.go") {
		t.Errorf("the first error is %+v", failed.First)
	}
}

// Sources that don't parse or type-check quote themselves too: they report the loader's words as listing does.
func TestSourcesThatDontParseOrTypeCheckReportTheLoadersWords(t *testing.T) {
	for name, source := range map[string]string{"parse": "package p\nfunc (", "type": "package p\nvar x int = \"many\"\n"} {
		dir := t.TempDir()
		if err := os.WriteFile(filepath.Join(dir, "p.go"), []byte(source), 0o600); err != nil {
			t.Fatal(err)
		}
		pkg := &listed{ImportPath: "example.com/p", Dir: dir, CompiledGoFiles: []string{"p.go"}}
		_, _, err := check(token.NewFileSet(), pkg, types.SizesFor("gc", "amd64"), &types.Info{}, nil)
		var failed *extractor.Failed
		if !errors.As(err, &failed) || failed.Summary != "Go package loading/type checking failed" || failed.First == nil {
			t.Errorf("%s: reported %+v for %v", name, failed, err)
		}
	}
}

// When go itself fails, what it wrote is the log's: the reported failure names the command.
func TestAGoCommandThatFailsReportsItsName(t *testing.T) {
	_, err := goCommand(t.TempDir(), "list", "-json", "--", "./definitely-missing-package")
	var failed *extractor.Failed
	if err == nil || !errors.As(err, &failed) || failed.Summary != "go list failed" {
		t.Fatalf("reported %+v for %v", failed, err)
	}
	if failed.First == nil || failed.First.Message == "" || !strings.Contains(err.Error(), failed.First.Message) {
		t.Errorf("the first error %+v isn't the start of what go said: %v", failed.First, err)
	}
}
