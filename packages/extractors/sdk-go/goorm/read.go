package goorm

// What a Go file says about its models: its package and imports, its struct types and their fields, the TableName()
// methods that name their tables, the calls that register models with an ORM, and the naming the ORM is configured
// with.

import (
	"strings"
)

// ORM is an ORM whose models this reads.
type ORM int

const (
	Xorm ORM = iota
	Gorm
)

// Name is the ORM's name, as the extraction writes it: `xorm` or `gorm`.
func (o ORM) Name() string {
	if o == Gorm {
		return "gorm"
	}
	return "xorm"
}

// registrations are the calls that register models, and the ORM each is: xorm's RegisterModel (Gitea's
// db.RegisterModel wraps it), Sync and Sync2, and GORM's AutoMigrate. Any call of one of these names is read as one,
// whatever it is called on.
var registrations = map[string]ORM{
	"RegisterModel": Xorm,
	"Sync":          Xorm,
	"Sync2":         Xorm,
	"AutoMigrate":   Gorm,
}

// MapperTarget is what an xorm mapper call names: tables, columns, or both.
type MapperTarget int

const (
	MapperTables MapperTarget = iota
	MapperColumns
	MapperBoth
)

// mapperCalls are the calls that set xorm's name mappers, and what each names.
var mapperCalls = map[string]MapperTarget{
	"SetMapper":       MapperBoth,
	"SetTableMapper":  MapperTables,
	"SetColumnMapper": MapperColumns,
}

// tableNameMethod is the method that names a model's table.
const tableNameMethod = "TableName"

// registry is the registration call that keeps the application's list of xorm models (a db.RegisterModel wrapper), as
// against the calls that create or alter tables (Sync, Sync2).
const registry = "RegisterModel"

// Field is a struct field: its names (none for an embedded field), its type as written, and its tag ("" for none).
type Field struct {
	Names []string
	Type  string
	Tag   string
	Line  int
}

// Struct is a struct type declaration.
type Struct struct {
	Name   string
	Fields []Field
	Line   int
}

// Registration is a model a call registers: its type, by its package qualifier when it names one
// (`repo_model.Repository`).
type Registration struct {
	Qualifier string
	Name      string
	ORM       ORM
	// Registry is whether the call is RegisterModel, which lists the application's models, rather than one that syncs
	// tables.
	Registry bool
	Line     int
}

// TableName is a TableName() method returning a string literal: the table and the method's line.
type TableName struct {
	Table string
	Line  int
}

// MapperCall is an xorm name mapper a call configures (`GonicMapper`, `SnakeMapper`, `SameMapper`), with what it names.
type MapperCall struct {
	Target MapperTarget
	Name   string
}

// File is one Go file's declarations.
type File struct {
	Path string
	// Directory is the repository-relative directory: its package's identity.
	Directory string
	// Imports are by the name the file uses: its alias, else the import path's last segment.
	Imports map[string]string
	Structs []Struct
	// TableNames are the TableName() methods returning a string literal, by receiver type.
	TableNames    map[string]TableName
	Registrations []Registration
	// UnnamedRegistries are the lines of RegisterModel calls whose arguments name no model as new(T), &T{} or T{} (a
	// slice or a variable): the code still keeps its list of models.
	UnnamedRegistries []int
	// Mappers are the xorm name mappers it configures, in order.
	Mappers []MapperCall
	// SingularTables is whether it configures GORM's naming with SingularTable: true.
	SingularTables bool
}

// ListsModels is whether it calls RegisterModel, keeping a list of its models, whether or not the call names them.
func (f File) ListsModels() bool {
	if len(f.UnnamedRegistries) > 0 {
		return true
	}
	for _, registration := range f.Registrations {
		if registration.Registry {
			return true
		}
	}
	return false
}

// Declares is which registrations declare models. Code that keeps a list of its xorm models (RegisterModel) names
// them there, and syncs that list; an xorm Sync or Sync2 call naming a type directly is then a schema change (a
// migration syncing its snapshot of a table), not a model. Without such a list, every registration declares one;
// GORM's AutoMigrate, which no such list covers, always does.
func Declares(files []File) func(Registration) bool {
	listed := false
	for _, file := range files {
		listed = listed || file.ListsModels()
	}
	return func(registration Registration) bool {
		return registration.Registry || registration.ORM == Gorm || !listed
	}
}

// Read is what the Go source at path declares.
func Read(path, source string) File {
	tokens := tokenize(source)
	directory := ""
	if slash := strings.LastIndexByte(path, '/'); slash >= 0 {
		directory = path[:slash]
	}
	file := File{Path: path, Directory: directory, Imports: map[string]string{}, TableNames: map[string]TableName{}}
	for index := 0; index < len(tokens); {
		current := tokens[index]
		name := current.ident()
		switch {
		case name == "import":
			index = imports(tokens, index+1, file.Imports)
		case name == "type":
			index = types(tokens, index+1, &file.Structs)
		// An interface type's methods are declared, not called.
		case name == "interface" && followedBy(tokens, index, '{'):
			index = closing(tokens, index+1)
		case name == "func":
			if receiver, table, ok := tableName(tokens, index+1); ok {
				file.TableNames[receiver] = table
			}
			index = declaredName(tokens, index+1)
		case name != "" && isCall(tokens, index):
			if orm, ok := registrations[name]; ok {
				models := registered(tokens, index+2, orm, name == registry)
				if name == registry && len(models) == 0 {
					file.UnnamedRegistries = append(file.UnnamedRegistries, current.line)
				}
				file.Registrations = append(file.Registrations, models...)
			} else if target, ok := mapperCalls[name]; ok {
				for _, mapper := range mappers(tokens, index+2) {
					file.Mappers = append(file.Mappers, MapperCall{target, mapper})
				}
			}
			index++
		case name == "SingularTable" && isTrueField(tokens, index):
			file.SingularTables = true
			index++
		default:
			index++
		}
	}
	return file
}

// RegistersModels is whether Go source registers a model with xorm or GORM, as this library reads registrations:
// explore proposes the built-in only where some file does.
func RegistersModels(source string) bool {
	file := Read("", source)
	return len(file.Registrations) > 0 || len(file.UnnamedRegistries) > 0
}

// followedBy is whether the token after index is the punctuation character.
func followedBy(tokens []token, index int, character rune) bool {
	next, ok := tokenAt(tokens, index+1)
	return ok && next.is(character)
}

// declaredName is the index after a function declaration's name, from the token after `func` at index (past a
// method's receiver), so the name declared (a RegisterModel wrapper's own) isn't read as a call; index itself for a
// function literal.
func declaredName(tokens []token, index int) int {
	name := index
	if first, ok := tokenAt(tokens, index); ok && first.is('(') {
		name = closing(tokens, index)
	}
	if declared, ok := tokenAt(tokens, name); ok && declared.ident() != "" && isCall(tokens, name) {
		return name + 1
	}
	return index
}

// isCall is whether the identifier at index is called: an opening parenthesis follows it.
func isCall(tokens []token, index int) bool {
	return followedBy(tokens, index, '(')
}

// isTrueField is whether SingularTable at index is set to true in a composite literal.
func isTrueField(tokens []token, index int) bool {
	value, ok := tokenAt(tokens, index+2)
	return followedBy(tokens, index, ':') && ok && value.isIdent("true")
}

// closing is the index after the token closing the group that opens at index (`(`, `[` or `{`).
func closing(tokens []token, index int) int {
	depth := 0
	for at := index; at < len(tokens); at++ {
		switch {
		case tokens[at].opens():
			depth++
		case tokens[at].closes():
			depth = max(depth-1, 0)
			if depth == 0 {
				return at + 1
			}
		}
	}
	return len(tokens)
}

// span is tokens[from:to], empty when to doesn't reach past from.
func span(tokens []token, from, to int) []token {
	if to <= from || from >= len(tokens) {
		return nil
	}
	return tokens[from:min(to, len(tokens))]
}
