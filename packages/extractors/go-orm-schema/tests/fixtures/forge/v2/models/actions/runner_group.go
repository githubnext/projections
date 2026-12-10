package actions

import "example.com/forge/models/db"

// ActionRunnerGroup groups an owner's runners, so repositories can be granted a group.
type ActionRunnerGroup struct {
	ID                      int64  `xorm:"pk autoincr"`
	OwnerID                 int64  `xorm:"UNIQUE(owner_name) NOT NULL DEFAULT 0"`
	Name                    string `xorm:"VARCHAR(255) NOT NULL"`
	LowerName               string `xorm:"VARCHAR(255) UNIQUE(owner_name) NOT NULL"`
	IncludesAllRepositories bool   `xorm:"NOT NULL DEFAULT false"`
}

// ActionRunnerAccess grants a repository a runner group.
type ActionRunnerAccess struct {
	ID                  int64 `xorm:"pk autoincr"`
	ActionRunnerGroupID int64 `xorm:"UNIQUE(group_repo) NOT NULL"`
	RepositoryID        int64 `xorm:"UNIQUE(group_repo) NOT NULL"`
}

func (ActionRunnerAccess) TableName() string {
	return "action_runner_access"
}

func init() {
	db.RegisterModel(new(ActionRunnerGroup))
	db.RegisterModel(new(ActionRunnerAccess))
}
