// Package api serves the API, which writes to the database.
package api

import (
	"database/sql"
	"net/http"
)

type Handler struct{ db *sql.DB }

// NewHandler is the API.
func NewHandler(db *sql.DB) *Handler { return &Handler{db: db} }

func (h *Handler) ServeHTTP(w http.ResponseWriter, r *http.Request) {
	_, _ = h.db.ExecContext(r.Context(), "insert into hits default values")
}
