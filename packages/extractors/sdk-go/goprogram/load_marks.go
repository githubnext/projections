package goprogram

import (
	"os"
	"path/filepath"
	"slices"
	"strings"
	"time"
)

// markUsed sets the modification time of each module version the packages come
// from to now when Go's module cache is the one the runner keeps (it lists
// GOMODCACHE in PROJECTIONS_TOOLCHAIN_CACHES): trimming it removes the least
// recently used versions first, and Go never marks the ones it reads. A module
// it can't mark is only trimmed sooner.
func markUsed(packages []*listed) {
	cache := os.Getenv("GOMODCACHE")
	if cache == "" || !slices.Contains(strings.Split(os.Getenv("PROJECTIONS_TOOLCHAIN_CACHES"), ","), "GOMODCACHE") {
		return
	}
	now := time.Now()
	marked := map[string]bool{}
	for _, pkg := range packages {
		if pkg.Module == nil || pkg.Module.Dir == "" || marked[pkg.Module.Dir] {
			continue
		}
		marked[pkg.Module.Dir] = true
		if relative, err := filepath.Rel(cache, pkg.Module.Dir); err == nil && relative != "." && relative != ".." && !strings.HasPrefix(relative, ".."+string(filepath.Separator)) {
			_ = os.Chtimes(pkg.Module.Dir, now, now)
		}
	}
}
