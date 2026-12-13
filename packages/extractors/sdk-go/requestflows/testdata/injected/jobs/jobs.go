// Package jobs runs work in the background and reports each job it finishes to a hook it is handed.
package jobs

import "context"

// Queue runs jobs.
type Queue struct {
	done func(ctx context.Context, event string) error
}

// NewQueue is an empty queue.
func NewQueue() *Queue { return &Queue{} }

// OnDone sets the hook the queue calls for each job it finishes.
func (q *Queue) OnDone(done func(ctx context.Context, event string) error) *Queue {
	q.done = done
	return q
}

// Enqueue runs a job and reports it.
func (q *Queue) Enqueue(ctx context.Context, name string) {
	go func() { _ = q.done(context.Background(), name) }()
}

// Options configure one run.
type Options struct {
	OnDone func(ctx context.Context, event string) error
}

// Run runs a job now and reports it.
func Run(ctx context.Context, name string, options Options) { _ = options.OnDone(ctx, name) }
