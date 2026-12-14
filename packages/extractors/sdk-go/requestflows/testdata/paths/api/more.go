package api

import "net/http"

// Mall is a row of a table of pointers.
type Mall struct {
	Name string
	Path string
}

// Malls are held by pointer, their literals elided.
var Malls = []*Mall{{Name: "north", Path: "/malls/north"}}

func (h *Handler) allowed(r *http.Request) bool { return r.URL.Query().Has("ok") }

// listing has two switches: a tagless one whose default runs for anything but an allowed GET, and one on the method
// whose GET case falls through into HEAD's.
func (h *Handler) listing(w http.ResponseWriter, r *http.Request) {
	switch {
	case r.Method == http.MethodGet && h.allowed(r):
		h.one(w)
	default:
		h.all(w)
	}
	switch r.Method {
	case http.MethodGet:
		h.one(w)
		fallthrough
	case http.MethodHead:
		h.headers(w)
	}
}

// branches hands the rest of the path on from two branches that agree on its length but not its head.
func (h *Handler) branches(w http.ResponseWriter, r *http.Request, path []string) {
	switch {
	case len(path) >= 2 && path[0] == "stores":
		h.shelves(w, path[1:])
	case len(path) >= 2 && path[0] == "malls":
		h.shelves(w, path[1:])
	}
}

func (h *Handler) shelves(w http.ResponseWriter, path []string) {
	if len(path) == 2 && path[1] == "count" {
		h.headers(w)
	}
}

func (h *Handler) one(w http.ResponseWriter)     {}
func (h *Handler) all(w http.ResponseWriter)     {}
func (h *Handler) headers(w http.ResponseWriter) {}
