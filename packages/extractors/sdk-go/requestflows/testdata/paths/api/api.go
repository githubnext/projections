// Package api serves its routes by testing path segments, and lists its public routes in a table.
package api

import (
	"net/http"
	"strings"
)

// Route is one public route and the internal route it forwards to.
type Route struct {
	Method string
	Path   string
	Target string
}

// Routes are the public routes.
var Routes = []Route{
	{Method: "GET", Path: "/v1/stores/{store}", Target: "/shop/stores/{}"},
	{Method: "POST", Path: "/v1/stores/{store}/orders/refund", Target: "/shop/stores/{}/orders/refund"},
}

// Handler serves the API.
type Handler struct{}

func (h *Handler) ServeHTTP(w http.ResponseWriter, r *http.Request) {
	path := strings.Split(strings.TrimPrefix(r.URL.Path, "/shop/"), "/")
	switch {
	case len(path) == 2 && path[0] == "stores":
		h.store(w, r, path[1])
	case len(path) >= 4 && (path[0] == "stores" || path[0] == "malls") && path[2] == "orders":
		h.orders(w, r, path[1], path[2:])
	case ready(r):
		h.health(w)
	}
}

func ready(r *http.Request) bool { return r.Method == "GET" }

func (h *Handler) orders(w http.ResponseWriter, r *http.Request, store string, path []string) {
	if 2 == len(path) && path[1] == "refund" {
		h.refund(w, r, store)
	}
	if 3 < len(path) {
		h.missing(w)
	}
	switch path[1] {
	case "list", "all":
		h.list(w)
	default:
		h.missing(w)
	}
}

func (h *Handler) store(w http.ResponseWriter, r *http.Request, store string) {
	if r.Method == http.MethodGet {
		h.read(w, store)
		return
	}
	h.write(w, store)
}

func (h *Handler) read(w http.ResponseWriter, store string)                    {}
func (h *Handler) write(w http.ResponseWriter, store string)                   {}
func (h *Handler) refund(w http.ResponseWriter, r *http.Request, store string) {}
func (h *Handler) list(w http.ResponseWriter)                                  {}
func (h *Handler) missing(w http.ResponseWriter)                               {}
func (h *Handler) health(w http.ResponseWriter)                                {}
