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
func (s *Server) Run(ctx context.Context, call tools.Call) error {
	if tools.Writes(call.Name) && ctx.Err() == nil {
		s.audit(ctx, call.Name)
	}
	switch {
	case call.Name == tools.SearchTool:
		return s.search(ctx)
	case call.Name == tools.PublishTool:
		return s.publish(ctx)
	case call.Arguments == "":
		return s.validate(ctx)
	}
	return nil
}

func (s *Server) validate(ctx context.Context) error { return ctx.Err() }

func (s *Server) audit(ctx context.Context, name string) {
	_, _ = s.db.ExecContext(ctx, "insert into audit (tool) values ($1)", name)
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

// Start starts the server's background work.
func (s *Server) Start(ctx context.Context) {
	go s.sweep(ctx)
}

func (s *Server) sweep(ctx context.Context) {
	_, _ = s.db.ExecContext(ctx, "delete from posts where expired")
}
