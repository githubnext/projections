package extractor

import (
	"encoding/json"
	"os"
	"reflect"
	"regexp"
	"slices"
	"strconv"
	"strings"
	"testing"
)

// These tests hold the package to the sources the other SDKs and the Engine share, so it can't drift from them. They
// read the repository around the module and are skipped where it isn't there, as in the module cache.
const packages = "../../../"

func source(t *testing.T, path string) string {
	t.Helper()
	text, err := os.ReadFile(packages + path)
	if os.IsNotExist(err) {
		t.Skipf("%s isn't here; these tests run in the Projections repository", path)
	}
	if err != nil {
		t.Fatal(err)
	}
	return string(text)
}

// constant is the value a source assigns to name, as written: `NAME = 16` in Go, `const NAME = 16` in TypeScript or
// `pub const NAME: usize = 16;` in Rust.
func constant(t *testing.T, path, name string) string {
	t.Helper()
	pattern := regexp.MustCompile(`\b` + name + `\b(?::\s*\w+)?\s*=\s*([^;\n]+)`)
	match := pattern.FindStringSubmatch(source(t, path))
	if match == nil {
		t.Fatalf("%s no longer assigns %s", path, name)
	}
	return strings.Trim(strings.TrimSpace(match[1]), `'"`)
}

func TestConstantsMatchTheOtherSDKsAndTheEngine(t *testing.T) {
	for _, check := range []struct {
		path, name string
		want       string
	}{
		{"sdk/src/extractor/result.ts", "PROTOCOL_VERSION", strconv.Itoa(ProtocolVersion)},
		{"sdk/src/extractor/result.ts", "DEFAULT_SCHEMA", DefaultSchema},
		{"sdk/src/extractor.ts", "MAX_BASIS_PARTS", strconv.Itoa(MaxBasisParts)},
		{"sdk/src/extractor.ts", "MAX_BASIS_PART_BYTES", strconv.Itoa(MaxBasisPartBytes)},
		{"engine/src/volatility/mod.rs", "MAX_BASIS_PARTS", strconv.Itoa(MaxBasisParts)},
		{"engine/src/volatility/mod.rs", "MAX_BASIS_PART_BYTES", strconv.Itoa(MaxBasisPartBytes)},
	} {
		if got := constant(t, check.path, check.name); got != check.want {
			t.Errorf("%s has %s = %s; this package has %s", check.path, check.name, got, check.want)
		}
	}
}

type schema struct {
	Properties map[string]json.RawMessage `json:"properties"`
	Defs       map[string]schema          `json:"$defs"`
	Const      json.RawMessage            `json:"const"`
}

func readSchema(t *testing.T, name string) schema {
	t.Helper()
	var s schema
	if err := json.Unmarshal([]byte(source(t, "schemas/schemas/"+name+"/v0.json")), &s); err != nil {
		t.Fatal(err)
	}
	return s
}

func (s schema) property(t *testing.T, name string) schema {
	t.Helper()
	var p schema
	if err := json.Unmarshal(s.Properties[name], &p); err != nil {
		t.Fatalf("property %s: %v", name, err)
	}
	return p
}

// fields is the JSON names of a struct's fields.
func fields(v any) []string {
	var names []string
	kind := reflect.TypeOf(v)
	for i := range kind.NumField() {
		if name, _, _ := strings.Cut(kind.Field(i).Tag.Get("json"), ","); name != "" && name != "-" {
			names = append(names, name)
		}
	}
	slices.Sort(names)
	return names
}

func properties(s schema) []string {
	var names []string
	for name := range s.Properties {
		names = append(names, name)
	}
	slices.Sort(names)
	return names
}

func TestTypesHaveTheSchemasFields(t *testing.T) {
	extraction := readSchema(t, "extraction")
	request := readSchema(t, "extractor-request")
	repository := request.property(t, "repository")
	revision := readSchema(t, "extraction-document").Defs["revision"]
	for _, check := range []struct {
		name   string
		value  any
		schema schema
	}{
		{"extraction", document{}, extraction},
		{"entity", Entity{}, extraction.Defs["entity"]},
		{"relationship", Relationship{}, extraction.Defs["relationship"]},
		{"evidence", Evidence{}, extraction.Defs["evidence"]},
		{"evidence location", Location{}, extraction.Defs["evidence"].property(t, "location")},
		{"volatile", Volatile{}, extraction.Defs["volatile"]},
		{"tolerance", Tolerance{}, extraction.Defs["tolerance"]},
		{"request", Request{}, request},
		{"projection", Projection{}, request.property(t, "projection")},
		{"repository", Repository{}, repository},
		{"git", GitObjects{}, repository.property(t, "git")},
		{"file list", FileList{}, repository.property(t, "files")},
		{"revision", Revision{}, revision},
		{"capabilities", Capabilities{}, request.property(t, "capabilities")},
		{"generations", GenerationSnapshot{}, request.property(t, "generations")},
	} {
		got := fields(check.value)
		if check.name == "extraction" {
			// Warnings travel beside the extraction, and the runner takes them off before the Engine reads it
			// (docs/contracts/extractors.md#failures-and-warnings): the extraction's schema doesn't have them.
			got = slices.DeleteFunc(got, func(name string) bool { return name == "warnings" })
		}
		if want := properties(check.schema); !slices.Equal(got, want) {
			t.Errorf("%s has fields %v; the schema has %v", check.name, got, want)
		}
	}
	for _, s := range []schema{extraction, request} {
		if got := string(s.property(t, "protocolVersion").Const); got != strconv.Itoa(ProtocolVersion) {
			t.Errorf("the schema's protocolVersion is %s, not %d", got, ProtocolVersion)
		}
	}
}
