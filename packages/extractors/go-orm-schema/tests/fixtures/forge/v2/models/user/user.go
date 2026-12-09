package user

import "example.com/forge/models/db"

// User is an account.
type User struct {
	ID        int64  `xorm:"pk autoincr"`
	LowerName string `xorm:"UNIQUE NOT NULL"`
	Name      string `xorm:"UNIQUE NOT NULL"`
	Email     string `xorm:"NOT NULL"`
	IsAdmin   bool   `xorm:"NOT NULL DEFAULT false"`
	// Repos is loaded on demand, never stored.
	Repos []any `xorm:"-"`
	db.Base `xorm:"extends"`
}

func init() {
	db.RegisterModel(new(User))
}
