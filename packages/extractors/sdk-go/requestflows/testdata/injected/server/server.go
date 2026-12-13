// Package server serves jobs, with the audit hook its configuration injects.
package server

import (
	"context"
	"net/http"

	"example.com/injected/jobs"
)

// Config is what the server is built with.
type Config struct {
	Audit func(ctx context.Context, event string) error
}

// Service enqueues jobs.
type Service struct {
	audit func(ctx context.Context, event string) error
}

// New builds the service from its configuration.
func New(config Config) *Service { return &Service{audit: config.Audit} }

func (s *Service) queue() *jobs.Queue { return jobs.NewQueue().OnDone(s.audit) }

func (s *Service) ServeHTTP(w http.ResponseWriter, r *http.Request) {
	s.queue().Enqueue(r.Context(), r.URL.Path)
}

// Report runs a report now, handing the audit hook over in the run's options.
func (s *Service) Report(w http.ResponseWriter, r *http.Request) {
	jobs.Run(r.Context(), "report", jobs.Options{OnDone: s.audit})
}
