package extractor

import (
	"fmt"
	"os"
)

// Main runs an extractor: it reads the request on stdin, calls extract, adds what the subject checks found
// ([Request.Finish]) and writes the extraction to stdout. When any of it fails it writes "error: " and the
// message to stderr, with nothing on stdout, and exits with status 1. Call it from your main function:
//
//	func main() { extractor.Main(extract) }
func Main(extract func(*Request) (Extraction, error)) {
	if err := run(extract); err != nil {
		fmt.Fprintf(os.Stderr, "error: %v\n", err)
		os.Exit(1)
	}
}

func run(extract func(*Request) (Extraction, error)) error {
	request, err := ReadRequest(os.Stdin)
	if err != nil {
		return err
	}
	extraction, err := extract(request)
	if err != nil {
		return err
	}
	if extraction, err = request.Finish(extraction); err != nil {
		return err
	}
	_, err = Result(extraction)
	return err
}
