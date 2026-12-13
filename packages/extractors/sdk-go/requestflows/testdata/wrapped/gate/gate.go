// Package gate serves a status page in front of the next handler, which it keeps in a field.
package gate

import "net/http"

// Option configures a Handler.
type Option func(*Handler)

type Handler struct {
	next   http.Handler
	logged bool
}

// Logged is an Option.
func Logged(h *Handler) { h.logged = true }

// New wraps next.
func New(next http.Handler, options ...Option) *Handler {
	handler := &Handler{next: next}
	for _, option := range options {
		option(handler)
	}
	return handler
}

func (h *Handler) ServeHTTP(w http.ResponseWriter, r *http.Request) {
	if r.URL.Path == "/api/status" {
		return
	}
	h.next.ServeHTTP(w, r)
}
