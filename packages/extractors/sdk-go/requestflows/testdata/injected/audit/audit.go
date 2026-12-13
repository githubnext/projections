// Package audit writes the audit log.
package audit

import (
	"context"
	"database/sql"
)

// Write records event in the audit log.
func Write(ctx context.Context, db *sql.DB, event string) error {
	_, err := db.ExecContext(ctx, "INSERT INTO audit (event) VALUES (?)", event)
	return err
}
