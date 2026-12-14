// Package server serves the tools and a health route.
package server

import (
	"context"
	"database/sql"
	"net/http"

	"example.com/edge/tools"
)

type Server struct {
	db       *sql.DB
	archiver Archiver
}

// Archiver archives what a tool asks it to.
type Archiver interface {
	Archive(ctx context.Context) error
}

type dbArchiver struct{ db *sql.DB }

func (a dbArchiver) Archive(ctx context.Context) error {
	_, err := a.db.ExecContext(ctx, "update posts set archived = true")
	return err
}

// New wires the server.
func New(db *sql.DB) *Server { return &Server{db: db, archiver: dbArchiver{db}} }

// batch runs a tool for each of a list's items.
func batch[T any](ctx context.Context, s *Server, items []T) error {
	for range items {
		if err := s.publish(ctx); err != nil {
			return err
		}
	}
	return nil
}

func (s *Server) sync(ctx context.Context) error {
	if _, err := s.db.QueryContext(ctx, "select id from posts"); err != nil {
		return err
	}
	_, err := s.db.ExecContext(ctx, "update posts set synced = true")
	return err
}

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
	case call.Name == "archive-all":
		return s.archiver.Archive(ctx)
	case call.Name == "batch":
		return batch[string](ctx, s, []string{call.Arguments})
	case call.Name == "sync":
		return s.sync(ctx)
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
	go func() {
		_, _ = s.db.ExecContext(ctx, "vacuum")
		s.sweep(ctx)
	}()
}

func (s *Server) sweep(ctx context.Context) {
	_, _ = s.db.ExecContext(ctx, "delete from posts where expired")
}
