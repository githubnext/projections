package actions

import "example.com/forge/models/db"

// ActionRunner runs a repository's or an owner's jobs.
type ActionRunner struct {
	ID           int64  `xorm:"pk autoincr"`
	UUID         string `xorm:"CHAR(36) UNIQUE"`
	Name         string `xorm:"VARCHAR(255)"`
	OwnerID      int64  `xorm:"index"`
	RepositoryID int64  `xorm:"index"`
	TokenHash    string `xorm:"UNIQUE"`
}

func init() {
	db.RegisterModel(new(ActionRunner))
}
