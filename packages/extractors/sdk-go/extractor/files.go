package extractor

import (
	"bytes"
	"io/fs"
	"os"
	"os/exec"
	"path/filepath"
	"slices"
	"strings"
)

// Files is the project's files in the examined revision: project-relative, /-separated and in byte order, only
// those in Repository.Scope when it declares one. In a checkout (the working tree in place, or a workspace) they are
// what Git lists, tracked files and untracked ones it doesn't ignore, so installed dependencies and build output are
// left out; in a copy (materialized, which has no .git) they are every file under the root. List the revision's
// files with this rather than walking the root or running git ls-files yourself, which fails in a copy.
func (r *Request) Files() ([]string, error) {
	// Listed from the repository's root, so a revision from before a nested project existed has no files in it.
	root, err := r.RepositoryRoot()
	if err != nil {
		return nil, err
	}
	var names []string
	if r.Repository.Mode == "materialized" {
		names, err = walk(root)
	} else {
		names, err = listed(root)
	}
	if err != nil {
		return nil, err
	}
	prefix := ""
	if project := r.Project(); project != "" {
		prefix = project + "/"
	}
	scope := r.Repository.Scope
	inScope := func(path string) bool {
		if scope == nil {
			return true
		}
		for _, entry := range scope {
			if path == entry || strings.HasPrefix(path, entry+"/") {
				return true
			}
		}
		return false
	}
	files := []string{}
	for _, name := range names {
		if strings.HasPrefix(name, prefix) && inScope(name) {
			files = append(files, name[len(prefix):])
		}
	}
	slices.Sort(files)
	return slices.Compact(files), nil
}

// walk is the files and symlinks under directory, /-separated and relative to it, without following symlinked
// directories.
func walk(directory string) ([]string, error) {
	var names []string
	err := filepath.WalkDir(directory, func(path string, entry fs.DirEntry, err error) error {
		if err != nil {
			return err
		}
		if entry.Type().IsRegular() || entry.Type()&fs.ModeSymlink != 0 {
			relative, err := filepath.Rel(directory, path)
			if err != nil {
				return err
			}
			names = append(names, filepath.ToSlash(relative))
		}
		return nil
	})
	return names, err
}

// listed is what Git lists in the checkout directory, relative to it: tracked files and untracked ones it doesn't
// ignore.
func listed(directory string) ([]string, error) {
	command := exec.Command("git", "-c", "core.fsmonitor=false", "ls-files", "-z", "--cached", "--others", "--exclude-standard")
	command.Dir = directory
	var stderr bytes.Buffer
	command.Stderr = &stderr
	output, err := command.Output()
	if err != nil {
		if message := strings.TrimSpace(stderr.String()); message != "" {
			return nil, &gitError{message: message, err: err}
		}
		return nil, err
	}
	var names []string
	// A tracked file deleted from the working tree is listed too, and a nested repository as name/.
	for _, name := range strings.Split(string(output), "\x00") {
		if name == "" || strings.HasSuffix(name, "/") {
			continue
		}
		info, err := os.Lstat(filepath.Join(directory, filepath.FromSlash(name)))
		if err == nil && (info.Mode().IsRegular() || info.Mode()&fs.ModeSymlink != 0) {
			names = append(names, name)
		}
	}
	return names, nil
}

type gitError struct {
	message string
	err     error
}

func (e *gitError) Error() string { return "git ls-files: " + e.message }
func (e *gitError) Unwrap() error { return e.err }
