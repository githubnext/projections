// Package db holds the engine every model registers with.
package db

import (
	"xorm.io/xorm"
	"xorm.io/xorm/names"
)

var (
	x      *xorm.Engine
	tables []any
)

// RegisterModel registers a model, which SyncAllTables creates.
func RegisterModel(bean any) {
	tables = append(tables, bean)
}

// NewEngine connects and names tables and columns the forge's way.
func NewEngine(engine *xorm.Engine) error {
	x = engine
	x.SetMapper(names.GonicMapper{})
	return x.Sync(tables...)
}
