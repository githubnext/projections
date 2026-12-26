package extractor

import (
	"fmt"
	"io"
	"os"
	"path/filepath"
)

// Publishing the extractor's one document, the extraction or a failure report (.decisions/0070-extractor-result-file.md):
// to the file the request names in `result`, written beside it and renamed to it once, so nothing else the process
// prints can mix with it; else to stdout, as the runner reads it from an extractor that doesn't publish one.

// resultFileMode is the mode of the result file: read and written by its owner alone.
const resultFileMode = 0o600

// resultTarget is where the runner asked for the document, once [ReadRequest] read a request naming a file. Held by
// resultOnce, as the document it publishes is.
var resultTarget *ResultFile

// publishTo records where to publish the document, when result names a file the SDK can publish to.
func publishTo(result *ResultFile) {
	if result == nil || !filepath.IsAbs(result.File) || result.MaxBytes < 1 {
		return
	}
	resultOnce.Lock()
	defer resultOnce.Unlock()
	target := *result
	resultTarget = &target
}

// publish writes document, the one document, whole: to the request's result file, written to `<file>.tmp` (which
// must not exist), closed, then renamed to it; else to stdout. Called holding resultOnce.
func publish(stdout io.Writer, document []byte) error {
	if resultTarget == nil {
		_, err := stdout.Write(document)
		return err
	}
	temporary := resultTarget.File + ".tmp"
	file, err := os.OpenFile(temporary, os.O_WRONLY|os.O_CREATE|os.O_EXCL, resultFileMode)
	if err != nil {
		return err
	}
	if _, err := file.Write(document); err != nil {
		_ = file.Close()
		return err
	}
	if err := file.Close(); err != nil {
		return err
	}
	return os.Rename(temporary, resultTarget.File)
}

// Log writes args to stderr, the run's log, as [fmt.Println] formats them. The way to write diagnostics: stdout isn't
// the extraction's any more, but stderr is always the log. A warning that should be shown with the projection is
// [Request.Warn]'s, which reports it in the extraction.
func Log(args ...any) {
	fmt.Fprintln(os.Stderr, args...)
}
