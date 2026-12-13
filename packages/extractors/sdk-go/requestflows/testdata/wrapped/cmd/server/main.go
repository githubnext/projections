// Command server wires the API behind the gate handler, built by a function that returns two handlers.
package main

import (
	"database/sql"
	"net/http"

	"example.com/wrapped/api"
	"example.com/wrapped/gate"
)

// Routes are the handlers the server mounts.
type Routes struct{ Public http.Handler }

func split(next http.Handler) (status, gated http.Handler) {
	return http.NotFoundHandler(), gate.New(next, gate.Logged)
}

func mount(mux *http.ServeMux, routes []Routes) {
	public := routes[0].Public
	mux.Handle("/api/", public)
}

func main() {
	var db *sql.DB
	_, gated := split(api.NewHandler(db))
	mux := http.NewServeMux()
	mount(mux, []Routes{{Public: gated}})
	_ = http.ListenAndServe(":8080", mux)
}
