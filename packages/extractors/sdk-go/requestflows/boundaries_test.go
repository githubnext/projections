package requestflows

import "testing"

func TestBoundaryCategories(t *testing.T) {
	for kind, want := range map[string]string{
		"web-service": "http", "database": "database", "cache": "cache", "storage": "storage",
		"cloud-service": "service", "queue": "service", "unknown": "service",
	} {
		if got := boundaryCategory(kind); got != want {
			t.Errorf("boundary for %q: got %q, want %q", kind, got, want)
		}
	}
}
