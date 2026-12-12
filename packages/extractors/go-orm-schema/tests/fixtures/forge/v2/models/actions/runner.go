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
	// The group it belongs to; 0 for none.
	ActionRunnerGroupID int64 `xorm:"index NOT NULL DEFAULT 0"`
}

func init() {
	db.RegisterModel(new(ActionRunner))
}
