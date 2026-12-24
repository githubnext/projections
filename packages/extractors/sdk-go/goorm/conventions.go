package goorm

// The built-in's conventions (inputs.conventions, docs/contracts/conventions.md): the shared database `naming`
// convention for the tables the ORM names, as GORM's NamingStrategy{TablePrefix} or a naming function of the team's
// own does. A table a TableName() method names keeps its name.
//
// The convention builds a stage this library exports ([NamingTables]), so a team that outgrows it moves it into a
// custom extractor of its own without changing the extraction. [StageConventions], in the default composition, runs
// the definition's.

import (
	"fmt"
	"slices"
	"strings"
	"unicode/utf8"

	"github.com/githubnext/projections/packages/extractors/sdk-go/extractor"
)

// StageTables is the name of the stage the naming.tables convention builds.
const StageTables = "go-orm-schema/conventions.naming.tables"

// The names of the conventions' shape: the input that holds them, the section the built-in reads and its rules'
// fields.
const (
	conventionsInput = "conventions"
	namingSection    = "naming"
	tablesRule       = "tables"
	columnsRule      = "columns"
	prefixField      = "prefix"
	suffixField      = "suffix"
	caseField        = "case"
	nameField        = "name"
)

// columnsUnread is why the built-in doesn't read a naming rule for columns.
const columnsUnread = "`go-orm-schema` applies `naming` to tables only: its columns are named by their tags or the ORM's own naming"

// The summaries of the conventions' failures: the built-in's own words, with the problems as the first error.
const (
	// invalidConventions is the summary of a definition whose conventions aren't valid.
	invalidConventions = "inputs.conventions isn't valid: fix the convention the first error names"
	// failedConvention is the summary of a convention that failed while it was drawn.
	failedConvention = "A convention failed on an item it draws on: fix its hook, as the first error says"
)

// Problem is one thing wrong with a definition's conventions: where, as a JSON pointer into the definition, and what.
type Problem struct {
	Pointer string
	Message string
}

// Problems are everything wrong with a definition's conventions, in the order found.
type Problems []Problem

func (p *Problems) push(pointer, message string) {
	*p = append(*p, Problem{pointer, message})
}

// String is each problem on a line: its pointer, then what's wrong there.
func (p Problems) String() string {
	lines := make([]string, len(p))
	for i, problem := range p {
		lines[i] = problem.Pointer + ": " + problem.Message
	}
	return strings.Join(lines, "\n")
}

// Invalid is the failure the built-in reports for conventions with these problems, the definition's or those given to
// its stages by hand: a summary in its own words, the problems the first error.
func (p Problems) Invalid() error {
	return extractor.Fail(invalidConventions, &extractor.Diagnostic{Message: p.String()})
}

// FailedOn is the failure the built-in reports for a convention that failed while it drew it on an item (on, such as
// "the table of `models.User`") declared at path, line line.
func (p Problems) FailedOn(on, path string, line int) error {
	first := &extractor.Diagnostic{Message: fmt.Sprintf("%s (on %s)", p, on)}
	if path != "" {
		first.Path, first.Line = path, line
	}
	return extractor.Fail(failedConvention, first)
}

// pointer is pointer with key appended, escaped as RFC 6901 says.
func pointer(pointer, key string) string {
	return pointer + "/" + strings.ReplaceAll(strings.ReplaceAll(key, "~", "~0"), "/", "~1")
}

// conventionsRoot is where a definition's conventions are: /inputs/conventions.
func conventionsRoot() string {
	return pointer("/inputs", conventionsInput)
}

// tablesPointer is where the definition's table naming rule is.
func tablesPointer() string {
	return pointer(pointer(conventionsRoot(), namingSection), tablesRule)
}

// CompileHook makes the rule of a naming hook, a CEL expression that sees `logical` (the Go type's name) and `name`
// (the ORM's name) and returns the table's name, or null for the ORM's; at is where the definition holds it. Without
// one set, a hook is a problem at at.
var CompileHook func(source, at string) (Rule, Problems)

// ReadConventions is the definition's table naming rule, read from its inputs and checked: nil without one, else every
// problem, each at its pointer into the definition.
func ReadConventions(inputs map[string]any) (Rule, Problems) {
	var problems Problems
	value, ok := inputs[conventionsInput]
	if !ok {
		return nil, nil
	}
	sections, ok := value.(map[string]any)
	if !ok {
		problems.push(conventionsRoot(), "Expected an object of conventions, each section by its name")
		return nil, problems
	}
	for _, name := range sortedKeys(sections) {
		if name != namingSection {
			problems.push(pointer(conventionsRoot(), name),
				fmt.Sprintf("`%s` has no `%s` convention; its conventions are `%s`", Extractor, name, namingSection))
		}
	}
	var rule Rule
	if section, ok := sections[namingSection]; ok {
		rule = readNaming(section, pointer(conventionsRoot(), namingSection), &problems)
	}
	if len(problems) > 0 {
		return nil, problems
	}
	return rule, nil
}

// CheckConventions is what's wrong with the definition's conventions, as it loads.
func CheckConventions(inputs map[string]any) Problems {
	_, problems := ReadConventions(inputs)
	return problems
}

func sortedKeys(object map[string]any) []string {
	keys := make([]string, 0, len(object))
	for key := range object {
		keys = append(keys, key)
	}
	slices.Sort(keys)
	return keys
}

// only pushes a problem for each field object, at at, has beyond allowed.
func only(object map[string]any, allowed []string, at string, problems *Problems) {
	expected := make([]string, len(allowed))
	for i, name := range allowed {
		expected[i] = "`" + name + "`"
	}
	for _, key := range sortedKeys(object) {
		if !slices.Contains(allowed, key) {
			problems.push(pointer(at, key), fmt.Sprintf("Unknown field `%s`; expected %s", key, strings.Join(expected, ", ")))
		}
	}
}

// readNaming reads the naming section at at: a rule for tables, and why one for columns isn't read.
func readNaming(value any, at string, problems *Problems) Rule {
	sections, ok := value.(map[string]any)
	if !ok {
		problems.push(at, fmt.Sprintf("Expected an object with `%s`, `%s` or both", tablesRule, columnsRule))
		return nil
	}
	if _, ok := sections[columnsRule]; ok {
		problems.push(pointer(at, columnsRule), columnsUnread)
	}
	only(sections, []string{tablesRule, columnsRule}, at, problems)
	if tables, ok := sections[tablesRule]; ok {
		return readRule(tables, pointer(at, tablesRule), problems)
	}
	return nil
}

// readRule reads a naming rule at at: `prefix`, `suffix` and `case`, or `name`, a hook.
func readRule(value any, at string, problems *Problems) Rule {
	fields, ok := value.(map[string]any)
	if !ok {
		problems.push(at, fmt.Sprintf("Expected an object with `%s`, `%s` and `%s`, or `%s`", prefixField, suffixField, caseField, nameField))
		return nil
	}
	only(fields, []string{prefixField, suffixField, caseField, nameField}, at, problems)
	if source, ok := fields[nameField]; ok {
		for _, key := range []string{prefixField, suffixField, caseField} {
			if _, declared := fields[key]; declared {
				problems.push(at, fmt.Sprintf("A naming rule is `%s` alone, or `%s`, `%s` and `%s`", nameField, prefixField, suffixField, caseField))
				return nil
			}
		}
		return readHook(source, pointer(at, nameField), problems)
	}
	before := len(*problems)
	text := func(key string) string {
		value, ok := fields[key]
		if !ok {
			return ""
		}
		if text, ok := value.(string); ok && affix(text) {
			return text
		}
		problems.push(pointer(at, key), affixProblem())
		return ""
	}
	prefix, suffix := text(prefixField), text(suffixField)
	rule := DeclaredRule{Prefix: prefix, Suffix: suffix}
	if value, ok := fields[caseField]; ok {
		name, _ := value.(string)
		if rule.Case, ok = caseNamed(name); !ok {
			problems.push(pointer(at, caseField), "Expected `snake`, `camel` or `pascal`")
		}
	}
	if len(fields) == 0 {
		problems.push(at, fmt.Sprintf("Expected `%s`, `%s` and `%s`, or `%s`", prefixField, suffixField, caseField, nameField))
	}
	if len(*problems) != before {
		return nil
	}
	return rule
}

// readHook reads a naming hook's source at at, and compiles it with [CompileHook].
func readHook(value any, at string, problems *Problems) Rule {
	source, ok := value.(string)
	switch {
	case !ok:
		problems.push(at, "Expected a CEL expression, as a string")
		return nil
	case strings.TrimSpace(source) == "":
		problems.push(at, "Expected a CEL expression, not an empty string")
		return nil
	case utf8.RuneCountInString(source) > maxHookLength:
		problems.push(at, fmt.Sprintf("A hook is at most %d characters", maxHookLength))
		return nil
	case CompileHook == nil:
		problems.push(at, "This build of go-orm-schema doesn't run naming hooks: name tables with `prefix`, `suffix` and `case`")
		return nil
	}
	rule, compiled := CompileHook(source, at)
	*problems = append(*problems, compiled...)
	return rule
}
