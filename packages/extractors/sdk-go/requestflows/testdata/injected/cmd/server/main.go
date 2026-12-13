// Command server injects the audit log into the service.
package main

import (
	"context"
	"database/sql"
	"log"
	"net/http"

	"example.com/injected/audit"
	"example.com/injected/server"
)

func main() {
	var db *sql.DB
	service := server.New(server.Config{Audit: func(ctx context.Context, event string) error {
		return audit.Write(ctx, db, event)
	}})
	http.Handle("/jobs", service)
	http.HandleFunc("/report", service.Report)
	log.Fatal(http.ListenAndServe(":8080", nil))
}
