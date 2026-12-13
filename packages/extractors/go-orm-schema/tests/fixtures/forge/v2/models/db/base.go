package db

import "example.com/forge/modules/timeutil"

// Base is the columns every audited model shares.
type Base struct {
	CreatedUnix timeutil.TimeStamp `xorm:"INDEX created"`
	UpdatedUnix timeutil.TimeStamp `xorm:"INDEX updated"`
}
