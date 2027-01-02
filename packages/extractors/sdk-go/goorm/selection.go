package goorm

// The sources inputs.paths selects and inputs.exclude leaves out, named as the request declares them.

import (
	pathpkg "path"
	"strings"

	"github.com/githubnext/projections/packages/extractors/sdk-go/extractor"
)

// under is whether path is directory, or inside it, both repository-relative ("" for the repository's root).
func under(path, directory string) bool {
	return directory == "" || path == directory || strings.HasPrefix(path, directory+"/")
}

// inRepository is given, the paths an input name declares (nil for none), each repository-relative with its `.` and
// `..` steps resolved by their text, as [extractor.Request.SubjectExists] resolves the anchor it names, so
// `src/../models` selects what it found. One the request refuses ([extractor.Request.DeclaredPath]), such as one with a
// `\`, is the input's failure.
func inRepository(request *extractor.Request, name string, given []string) ([]string, error) {
	if given == nil {
		return nil, nil
	}
	resolved := make([]string, 0, len(given))
	for _, entry := range given {
		declared, err := request.DeclaredPath(entry)
		if err != nil {
			return nil, invalidPaths(name, err.Error())
		}
		// Join cleans the path; the repository's root is "" (Join gives "." when `..` climbs to it from the project).
		joined := pathpkg.Join(request.Project(), declared)
		if joined == "." {
			joined = ""
		}
		resolved = append(resolved, joined)
	}
	return resolved, nil
}
