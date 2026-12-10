package extractor

import (
	"errors"
	"fmt"
	"os"
)

// Main runs an extractor: it reads the request on stdin, calls extract, adds what the subject checks found and the
// warnings it reported ([Request.Finish]) and writes the extraction to stdout. When any of it fails it writes "error: "
// and the message to stderr and exits with status 1; when the error is a [Failed] ([Fail]), it first writes the
// failure report to stdout, so the runner names its first error. Call it from your main function:
//
//	func main() { extractor.Main(extract) }
func Main(extract func(*Request) (Extraction, error)) {
	request, err := run(extract)
	if err != nil {
		var failed *Failed
		if errors.As(err, &failed) {
			_, _ = os.Stdout.Write(FailureReport(failed, request))
		}
		fmt.Fprintf(os.Stderr, "error: %v\n", err)
		os.Exit(1)
	}
}

func run(extract func(*Request) (Extraction, error)) (*Request, error) {
	request, err := ReadRequest(os.Stdin)
	if err != nil {
		return nil, err
	}
	extraction, err := extract(request)
	if err != nil {
		return request, err
	}
	if extraction, err = request.Finish(extraction); err != nil {
		return request, err
	}
	_, err = Result(extraction)
	return request, err
}
