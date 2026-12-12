// Package server serves the tools and a health route.
package server

import (
	"context"
	"database/sql"
	"net/http"

	"example.com/tools/tools"
)

type Server struct{ db *sql.DB }

// Run dispatches a tool call by its name.
func (s *Server) Run(ctx context.Context, name string) error {
	switch {
	case name == tools.SearchTool:
		return s.search(ctx)
	case name == tools.PublishTool:
		return s.publish(ctx)
	}
	return nil
}

func (s *Server) search(ctx context.Context) error {
	_, err := s.db.QueryContext(ctx, "select title from posts")
	return err
}

func (s *Server) publish(ctx context.Context) error {
	_, err := s.db.ExecContext(ctx, "insert into posts (title) values ('x')")
	return err
}

// Routes registers the server's routes.
func (s *Server) Routes(mux *http.ServeMux) {
	mux.HandleFunc("GET /health", s.health)
}

func (s *Server) health(w http.ResponseWriter, r *http.Request) {}
