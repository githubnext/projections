package extractor

// Finding a tool named without a path as the tool's own environment would, as Rust, Node and Python do on POSIX: on
// its PATH (and with its PATHEXT on Windows), never the extractor's, which os/exec would search.

import (
	"os"
	"os/exec"
	"path/filepath"
	"runtime"
	"strings"
)

// windowsExtensions is what Windows tries after a name without an extension when PATHEXT doesn't say.
const windowsExtensions = ".com;.exe;.bat;.cmd"

// resolved is the program tool names: tool itself when it has a path separator, else the first executable file of that
// name in a directory on environment's PATH, or an [exec.Error] when there's none.
func resolved(tool string, environment map[string]string) (string, error) {
	if strings.ContainsRune(tool, '/') || strings.ContainsRune(tool, os.PathSeparator) || filepath.VolumeName(tool) != "" {
		return tool, nil
	}
	for _, directory := range filepath.SplitList(variable(environment, "PATH")) {
		if directory == "" {
			continue
		}
		for _, candidate := range candidates(filepath.Join(directory, tool), environment) {
			if executable(candidate) {
				return candidate, nil
			}
		}
	}
	return "", &exec.Error{Name: tool, Err: exec.ErrNotFound}
}

// variable is environment's variable name, in any case on Windows, as Windows reads names.
func variable(environment map[string]string, name string) string {
	if value, ok := environment[name]; ok || runtime.GOOS != "windows" {
		return value
	}
	for key, value := range environment {
		if strings.EqualFold(key, name) {
			return value
		}
	}
	return ""
}

// candidates are the files path may name: on Windows, without an extension, path with each of environment's PATHEXT.
func candidates(path string, environment map[string]string) []string {
	if runtime.GOOS != "windows" || filepath.Ext(path) != "" {
		return []string{path}
	}
	extensions := variable(environment, "PATHEXT")
	if extensions == "" {
		extensions = windowsExtensions
	}
	var named []string
	for _, extension := range strings.Split(strings.ToLower(extensions), ";") {
		if extension != "" {
			named = append(named, path+extension)
		}
	}
	return named
}

// executable is whether path is a file that can run: on Unix, one with an execute bit.
func executable(path string) bool {
	info, err := os.Stat(path)
	if err != nil || info.IsDir() {
		return false
	}
	return runtime.GOOS == "windows" || info.Mode()&0o111 != 0
}
