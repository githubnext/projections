package extractor

// Paths as a definition declares them (an input, a subject anchor or a glob anchor): `/` is their only separator on
// every system, and their `.` and `..` steps are resolved by their text, as the Rust SDK's `declared` and `lexical`
// do (decision 0218).

import (
	"errors"
	"slices"
	"strings"
)

// declared fails, with the shared words saying to use `/`, when path, a path as a definition declares it (an input, a
// subject anchor or a glob anchor), holds a `\`. A declared path has `/` as its only separator on every system, so a
// `\` is refused rather than read as a separator on Windows and a file-name character elsewhere. A file the revision
// lists may still hold one in its name where the system allows it.
func declared(path string) error {
	if strings.ContainsRune(path, '\\') {
		return errors.New(say(messagePathBackslash, "path", path))
	}
	return nil
}

// hasDotSteps is whether pattern has a `.` or `..` step, which a declared path and a glob anchor resolve by their text.
func hasDotSteps(pattern string) bool {
	return slices.ContainsFunc(strings.Split(pattern, "/"), func(step string) bool { return step == "." || step == ".." })
}

// lexical is pattern, a path or glob in the project, with its `.` and empty steps dropped and each `..` resolved
// against the step before it, by their text alone; the `..` steps that climb out of the project stay at its start.
func lexical(pattern string) string {
	var steps []string
	for _, step := range strings.Split(pattern, "/") {
		switch {
		case step == "" || step == ".":
		case step == ".." && len(steps) > 0 && steps[len(steps)-1] != "..":
			steps = steps[:len(steps)-1]
		default:
			steps = append(steps, step)
		}
	}
	return strings.Join(steps, "/")
}

// DeclaredPath is declared, a path the definition declares (an input naming a file or folder to read), as a path in the
// project to read it by, with its `.` and `..` steps resolved by their text: it may leave the project, never the
// repository. One that holds a `\` is an error saying to use `/`, on every system, as is one that is absolute or climbs
// above the repository. It is the Rust SDK's Context::declared_path: request.ReadText(path) with the path it returns.
// Read a file the revision lists ([Request.Files]) by its path as listed instead, which may hold a `\` where the system
// allows one.
func (r *Request) DeclaredPath(declaredPath string) (string, error) {
	if err := declared(declaredPath); err != nil {
		return "", err
	}
	if _, err := repositoryPath(r.Project(), declaredPath); err != nil {
		return "", err
	}
	return lexical(declaredPath), nil
}

// anchorPath is the anchor name, as anchor gave it, as a repository path of the project, its `.` and `..` steps
// resolved by their text: an error when it leaves the repository.
func (r *Request) anchorPath(anchor, name string) (string, error) {
	path, err := repositoryPath(r.Project(), name)
	if err != nil {
		return "", errors.New(say(messageAnchorOutsideProject, "anchor", quoted(anchor)))
	}
	return path, nil
}

// globAnchor is the glob anchor pattern as the extraction names it ([anchorName]), with its `.` and `..` steps resolved
// by their text, as a declared path's are, so it names what it selects: an error when it climbs above the repository
// or resolves to nothing. It is checked as written, before its steps are dropped, so one they would hide (a NUL, or a
// drive on Windows) is still refused.
func (r *Request) globAnchor(pattern string) (string, error) {
	name, err := anchorName(pattern, true)
	if err != nil {
		return "", err
	}
	if strings.ContainsRune(pattern, 0) {
		return "", errors.New(say(messageAnchorOutsideProject, "anchor", quoted(pattern)))
	}
	if !hasDotSteps(pattern) {
		return name, nil
	}
	if _, err := r.anchorPath(pattern, pattern); err != nil {
		return "", err
	}
	resolved := lexical(pattern)
	if resolved == "" {
		return "", errors.New(say(messageAnchorInvalid, "anchor", quoted(pattern)))
	}
	return resolved, nil
}

// holds is whether path (repository-relative, in the scope or one its globs hold) is the repository, the project, or one
// of the revision's own files within the scope or a folder holding some, as the Rust SDK's repository files are.
func (r *Request) holds(path string) (bool, error) {
	if path == "" || path == r.Project() {
		return true, nil
	}
	files, err := r.revisionFiles()
	if err != nil {
		return false, err
	}
	scope := r.Repository.Scope
	inside := path + "/"
	for file := range files {
		if (file == path || strings.HasPrefix(file, inside)) && (scope == nil || withinScope(scope, file)) {
			return true, nil
		}
	}
	return false, nil
}

// withinScope is whether path (repository-relative) is one of scope's entries or inside one.
func withinScope(scope []string, path string) bool {
	return slices.ContainsFunc(scope, func(entry string) bool { return path == entry || strings.HasPrefix(path, entry+"/") })
}
