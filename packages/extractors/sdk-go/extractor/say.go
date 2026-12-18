package extractor

import (
	"fmt"
	"strings"
)

// say is a shared message (the SDK contract's, in contract.go) with each {placeholder} filled: pairs holds each
// placeholder's name and then its value, as the TypeScript and Python SDKs fill them.
func say(template string, pairs ...string) string {
	replacements := make([]string, 0, len(pairs))
	for i := 0; i+1 < len(pairs); i += 2 {
		replacements = append(replacements, "{"+pairs[i]+"}", pairs[i+1])
	}
	return strings.NewReplacer(replacements...).Replace(template)
}

// sayWrapping is say as an error that wraps err where the message says {error}.
func sayWrapping(template string, err error, pairs ...string) error {
	before, after, _ := strings.Cut(say(template, pairs...), "{error}")
	return fmt.Errorf("%s%w%s", before, err, after)
}
