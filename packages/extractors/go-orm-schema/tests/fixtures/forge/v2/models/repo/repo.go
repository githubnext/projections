package repo

import (
	"example.com/forge/models/db"
	user_model "example.com/forge/models/user"
)

// Repository is a Git repository.
type Repository struct {
	ID        int64  `xorm:"pk autoincr"`
	OwnerID   int64  `xorm:"UNIQUE(s) index"`
	LowerName string `xorm:"UNIQUE(s) INDEX NOT NULL"`
	Name      string `xorm:"INDEX NOT NULL"`
	IsPrivate bool   `xorm:"INDEX"`
	Owner     *user_model.User `xorm:"-"`
	db.Base   `xorm:"extends"`
}

// Star is a user's star on a repository.
type Star struct {
	ID           int64 `xorm:"pk autoincr"`
	UserID       int64 `xorm:"UNIQUE(s)"`
	RepositoryID int64 `xorm:"UNIQUE(s)"`
}

func init() {
	db.RegisterModel(new(Repository))
	db.RegisterModel(new(Star))
}
