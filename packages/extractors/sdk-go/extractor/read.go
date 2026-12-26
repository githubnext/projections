package extractor

// Reading a file of the examined revision: never through a symlink, only within the declared scope and only when it is
// one of the revision's own files, from the directory the runner gives or from Git's objects, as every SDK reads one.

import (
	"errors"
	"fmt"
	"io"
	"io/fs"
	"os"
	"path/filepath"
	"runtime"
	"strings"
	"sync"
	"unicode/utf8"
)

// maxReadBytes is the most [Request.ReadText] reads: 32 MiB, as the Rust, Python and C# SDKs read.
const maxReadBytes = 32 * 1024 * 1024

// objectsLock is held while a request opens its Git objects, so goroutines asking at once share one reader.
var objectsLock sync.Mutex

// ReadBytes is the bytes of relative, a file of the revision (a path in the project, `/`-separated), at most max. It is
// never read through a symlink, and only when it is one of the revision's own files ([Request.Files], with the build
// outputs the definition declares): within the declared scope, and among its files (a file Git ignores in a checkout
// isn't one). A commit the runner gives as Git objects (Repository.Mode `git-objects`), with nothing on disk, is read
// from those objects, where a symbolic link is listed but never read and a submodule isn't a file. The error says why a
// path is refused, or why the file can't be read, such as holding more than max bytes.
func (r *Request) ReadBytes(relative string, max int) ([]byte, error) {
	normalized, err := repositoryPath(r.Project(), relative)
	if err != nil {
		return nil, err
	}
	if scope := r.Repository.Scope; scope != nil && !inDeclaredScope(scope, normalized) {
		return nil, fmt.Errorf("The extractor read %s, outside its declared scope (%s); declare it in the definition's scope",
			normalized, strings.Join(scope, ", "))
	}
	objects := r.Repository.Mode == gitObjectsMode
	var root string
	if !objects {
		if root, err = r.RepositoryRoot(); err != nil {
			return nil, err
		}
		// A symlink is refused before the listing is read, so the refusal says why; Git objects refuse one when read.
		if err := beneath(root, normalized, relative); err != nil {
			return nil, err
		}
	}
	revision, err := r.revisionFiles()
	if err != nil {
		return nil, err
	}
	if !revision[normalized] {
		return nil, fmt.Errorf("%s is not a file of the examined revision (it doesn't exist, or Git ignores it)", normalized)
	}
	if objects {
		reader, err := r.gitObjects()
		if err != nil {
			return nil, err
		}
		return reader.read(normalized, max)
	}
	return readBeneath(root, normalized, max)
}

// ReadText is relative, a UTF-8 file of the revision (a path in the project, at most 32 MiB), read as
// [Request.ReadBytes] reads it. A leading byte order mark is kept; a file that isn't UTF-8 is an error.
func (r *Request) ReadText(relative string) (string, error) {
	data, err := r.ReadBytes(relative, maxReadBytes)
	if err != nil {
		return "", err
	}
	if !utf8.Valid(data) {
		return "", fmt.Errorf("Cannot read UTF-8 extractor input %s", relative)
	}
	return string(data), nil
}

// gitObjects is the examined commit's Git objects, in `git-objects` mode (Repository.Git), opened once, whichever
// goroutine asks first.
func (r *Request) gitObjects() (*gitObjects, error) {
	objectsLock.Lock()
	defer objectsLock.Unlock()
	if r.objects == nil {
		if r.Repository.Git == nil {
			return nil, errors.New("A git-objects request names no repository.git")
		}
		objects, err := openGitObjects(r.Repository.Git.Directory, r.Repository.Git.Tree)
		if err != nil {
			return nil, err
		}
		r.objects = objects
	}
	return r.objects, nil
}

// revisionFiles is the revision's own files, repository-relative, with the build outputs the definition declares: what
// [Request.Files] lists, before it narrows them to the project and the scope. Listed once.
func (r *Request) revisionFiles() (map[string]bool, error) {
	if r.revision != nil {
		return r.revision, nil
	}
	names, err := r.revisionNames()
	if err != nil {
		return nil, err
	}
	revision := make(map[string]bool, len(names))
	for _, name := range names {
		if normalized, err := repositoryPath("", name); err == nil {
			revision[normalized] = true
		}
	}
	r.revision = revision
	return revision, nil
}

// revisionNames is the revision's own files, repository-relative, with the build outputs the definition declares.
func (r *Request) revisionNames() ([]string, error) {
	var names []string
	var err error
	switch {
	case r.Repository.Files != nil && r.Repository.Files.File != "":
		names, err = listedBefore(r.Repository.Files.File)
	case r.Repository.Mode == gitObjectsMode:
		var objects *gitObjects
		if objects, err = r.gitObjects(); err == nil {
			names = objects.files()
		}
	default:
		root, rootErr := r.RepositoryRoot()
		if rootErr != nil {
			return nil, rootErr
		}
		if r.Repository.Mode == "materialized" {
			names, err = walk(root)
		} else {
			names, err = listed(root)
		}
	}
	if err != nil {
		return nil, err
	}
	return append(names, r.Repository.BuildOutputs...), nil
}

// segmentSeparator is whether c separates a path's segments: `\` only on Windows; elsewhere it is a character of a
// file's name, as Git and the file system treat it.
func segmentSeparator(c rune) bool {
	return c == '/' || (runtime.GOOS == "windows" && c == '\\')
}

// leavesAtOnce is whether path holds a NUL or starts at a root, or on Windows holds a `:` anywhere: a drive, or an
// alternate data stream.
func leavesAtOnce(path string) bool {
	return strings.ContainsRune(path, 0) || (path != "" && segmentSeparator(rune(path[0]))) ||
		(runtime.GOOS == "windows" && strings.ContainsRune(path, ':'))
}

// repositoryPath is relative, a path in the project project (repository-relative, "" for the repository's root), as a
// repository-relative `/`-separated path, joined lexically: `.` and empty segments drop, and each `..` climbs one
// directory, out of the project if it must, but never out of the repository.
func repositoryPath(project, relative string) (string, error) {
	outside := fmt.Errorf("Path must stay within the repository: %s", relative)
	if leavesAtOnce(project) || leavesAtOnce(relative) {
		return "", outside
	}
	var parts []string
	for _, part := range append(strings.FieldsFunc(project, segmentSeparator), strings.FieldsFunc(relative, segmentSeparator)...) {
		switch part {
		case ".":
		case "..":
			if len(parts) == 0 {
				return "", outside
			}
			parts = parts[:len(parts)-1]
		default:
			parts = append(parts, part)
		}
	}
	return strings.Join(parts, "/"), nil
}

// inDeclaredScope is whether normalized, or a directory holding it, is one of scope's entries (each repository-relative
// and `/`-separated).
func inDeclaredScope(scope []string, normalized string) bool {
	entries := map[string]bool{}
	for _, entry := range scope {
		if path, err := repositoryPath("", entry); err == nil {
			entries[path] = true
		}
	}
	parts := strings.Split(normalized, "/")
	for end := 1; end <= len(parts); end++ {
		if entries[strings.Join(parts[:end], "/")] {
			return true
		}
	}
	return false
}

// beneath checks that normalized (repository-relative) names a file under root reached through directories alone:
// every parent is a directory, none is a symlink, and the path itself exists and isn't one. given is the path as the
// extractor gave it, which its errors name.
func beneath(root, normalized, given string) error {
	segments := strings.Split(normalized, "/")
	if normalized == "" {
		return fmt.Errorf("Cannot access extractor input %s", given)
	}
	cursor := root
	for index, segment := range segments {
		cursor = filepath.Join(cursor, segment)
		info, err := os.Lstat(cursor)
		if err != nil {
			return fmt.Errorf("Cannot access extractor input %s", given)
		}
		if info.Mode()&fs.ModeSymlink != 0 || reparsePoint(info) {
			return fmt.Errorf("Extractor input may not traverse symlinks: %s", given)
		}
		if index+1 < len(segments) && !info.IsDir() {
			return fmt.Errorf("Extractor input parent must be a directory: %s", given)
		}
	}
	return nil
}

// reparsePoint is whether info, as Lstat saw it, is a Windows reparse point Go doesn't call a symlink, such as a
// junction: it reaches another directory as a symlink does.
func reparsePoint(info fs.FileInfo) bool {
	return runtime.GOOS == "windows" && info.Mode()&fs.ModeIrregular != 0
}

// readBeneath is the bytes of the regular file normalized (repository-relative) under root, at most max, opened within
// root, so even a symlink swapped in after the path was checked never reaches outside it.
func readBeneath(root, normalized string, max int) ([]byte, error) {
	path := filepath.Join(root, filepath.FromSlash(normalized))
	within, err := os.OpenRoot(root)
	if err != nil {
		return nil, fmt.Errorf("Cannot open %s: %w", path, err)
	}
	defer within.Close()
	file, err := within.Open(filepath.FromSlash(normalized))
	if err != nil {
		return nil, fmt.Errorf("Cannot open %s: %w", path, err)
	}
	defer file.Close()
	info, err := file.Stat()
	if err != nil || !info.Mode().IsRegular() {
		return nil, fmt.Errorf("Not a regular file: %s", path)
	}
	if info.Size() > int64(max) {
		return nil, fmt.Errorf("%s exceeds %d bytes", path, max)
	}
	// Read to the end, a byte past the bound at most: the file may grow while it is read.
	data, err := io.ReadAll(io.LimitReader(file, int64(max)+1))
	if err != nil {
		return nil, fmt.Errorf("Cannot read %s: %w", path, err)
	}
	if len(data) > max {
		return nil, fmt.Errorf("%s exceeded %d bytes while reading", path, max)
	}
	return data, nil
}
