package extractor

import (
	"bytes"
	"encoding/json"
	"errors"
	"os"
	"path/filepath"
	"reflect"
	"strings"
	"testing"
)

// The extractor helpers' shared cases (packages/schemas/fixtures/extractor-helpers.json), which the TypeScript and
// Python helpers run too: each reads its request and either answers the accessors named or writes an extraction.
const helperCases = "../../../schemas/fixtures/extractor-helpers.json"

// Cases about values Go's types rule out, which an extractor written in Go can't give.
var notApplicable = map[string]string{
	"items-that-are-a-string":                                         "Extraction.Entities is a slice",
	"items-that-are-a-number":                                         "Extraction.Relationships is a slice",
	"items-that-are-null":                                             "a nil slice is no items",
	"a-listed-item-that-is-an-array":                                  "an item is a struct",
	"a-listed-item-that-is-null":                                      "an item is a struct",
	"a-keyed-item-that-is-a-string":                                   "an item is a struct",
	"a-keyed-item-with-another-id":                                    "items are listed, not keyed",
	"a-listed-item-without-an-id":                                     "an ID's zero value is the empty one",
	"an-id-that-is-a-number":                                          "ID is a string",
	"an-entity-without-a-label":                                       "Label is a string, and an empty label is allowed",
	"a-field-an-extraction-has-not":                                   "Extraction is a struct",
	"missing-inputs-that-are-not-an-array-are-left-for-the-runner":    "MissingInputs is a []string",
	"missing-inputs-that-are-not-all-strings-are-left-for-the-runner": "MissingInputs is a []string",
}

type helperCase struct {
	ID              string            `json:"id"`
	Stdin           json.RawMessage   `json:"stdin"`
	StdinText       *string           `json:"stdinText"`
	Files           []string          `json:"files"`
	Accessors       []string          `json:"accessors"`
	Checks          [][2]string       `json:"checks"`
	Result          json.RawMessage   `json:"result"`
	Warnings        []json.RawMessage `json:"warnings"`
	Fail            []json.RawMessage `json:"fail"`
	Report          json.RawMessage   `json:"report"`
	Expected        json.RawMessage   `json:"expected"`
	Error           *string           `json:"error"`
	ErrorStartsWith *string           `json:"errorStartsWith"`
}

func TestSharedHelperCases(t *testing.T) {
	text, err := os.ReadFile(helperCases)
	if os.IsNotExist(err) {
		t.Skip("the shared cases aren't here; these tests run in the Projections repository")
	}
	if err != nil {
		t.Fatalf("the shared cases: %v", err)
	}
	var fixture struct {
		Cases []helperCase `json:"cases"`
	}
	if err := json.Unmarshal(text, &fixture); err != nil {
		t.Fatal(err)
	}
	ran := 0
	for _, c := range fixture.Cases {
		t.Run(c.ID, func(t *testing.T) {
			if reason, ok := notApplicable[c.ID]; ok {
				t.Skip(reason)
			}
			ran++
			value, err := runCase(t, c)
			switch {
			case c.Error != nil:
				if err == nil || err.Error() != *c.Error {
					t.Fatalf("error %v, want %q", err, *c.Error)
				}
			case c.ErrorStartsWith != nil:
				if err == nil || !strings.HasPrefix(err.Error(), *c.ErrorStartsWith) {
					t.Fatalf("error %v, want one starting %q", err, *c.ErrorStartsWith)
				}
			default:
				if err != nil {
					t.Fatal(err)
				}
				want := c.Expected
				if c.Report != nil {
					want = c.Report
				}
				if got, want := decoded(t, portable(value)), decoded(t, want); !reflect.DeepEqual(got, want) {
					t.Fatalf("got %s, want %s", value, want)
				}
			}
		})
	}
	for id := range notApplicable {
		found := false
		for _, c := range fixture.Cases {
			found = found || c.ID == id
		}
		if !found {
			t.Errorf("notApplicable names %q, which the shared cases no longer have", id)
		}
	}
	if ran == 0 {
		t.Fatal("no shared case ran")
	}
}

// runCase is what this package does with a case: the accessors' values, the checks' answers or the extraction, as
// JSON. A case's files are written to a fresh directory that becomes its request's repository.root.
func runCase(t *testing.T, c helperCase) ([]byte, error) {
	input := []byte(c.Stdin)
	if c.StdinText != nil {
		input = []byte(*c.StdinText)
	}
	request, err := ReadRequest(bytes.NewReader(input))
	if err != nil {
		return nil, err
	}
	if c.Files != nil {
		request.Repository.Root = t.TempDir()
		for _, name := range c.Files {
			path := filepath.Join(request.Repository.Root, filepath.FromSlash(name))
			if err := os.MkdirAll(filepath.Dir(path), 0o755); err != nil {
				t.Fatal(err)
			}
			if err := os.WriteFile(path, nil, 0o600); err != nil {
				t.Fatal(err)
			}
		}
	}
	if c.Accessors != nil {
		values := map[string]any{}
		for _, name := range c.Accessors {
			if values[name], err = accessor(request, name); err != nil {
				return nil, err
			}
		}
		return json.Marshal(values)
	}
	checked := []bool{}
	for _, check := range c.Checks {
		var answer bool
		switch check[0] {
		case "subjectExists":
			answer, err = request.SubjectExists(check[1])
		case "subjectMatches":
			answer, err = request.SubjectMatches(check[1])
		default:
			t.Fatalf("no check %s", check[0])
		}
		if err != nil {
			return nil, err
		}
		checked = append(checked, answer)
	}
	for _, warning := range c.Warnings {
		if err := request.Warn(diagnostic(t, warning)); err != nil {
			return nil, err
		}
	}
	if c.Fail != nil {
		var summary string
		if err := json.Unmarshal(c.Fail[0], &summary); err != nil {
			t.Fatal(err)
		}
		var first *Diagnostic
		if len(c.Fail) > 1 {
			located := diagnostic(t, c.Fail[1])
			first = &located
		}
		var failed *Failed
		if err := Fail(summary, first); !errors.As(err, &failed) {
			return nil, err
		}
		return FailureReport(failed, request), nil
	}
	if c.Result == nil {
		return json.Marshal(checked)
	}
	extraction, err := fromFixture(c.Result)
	if err != nil {
		return nil, err
	}
	if extraction, err = request.Finish(extraction); err != nil {
		return nil, err
	}
	var out bytes.Buffer
	if _, err := Write(&out, extraction); err != nil {
		return nil, err
	}
	return out.Bytes(), nil
}

// diagnostic is a case's warning or first error: a message, or a diagnostic's fields.
func diagnostic(t *testing.T, given json.RawMessage) Diagnostic {
	var message string
	if json.Unmarshal(given, &message) == nil {
		return Diagnostic{Message: message}
	}
	var located Diagnostic
	if err := json.Unmarshal(given, &located); err != nil {
		t.Fatal(err)
	}
	return located
}

// accessor answers the fixture's accessor, by its TypeScript name.
func accessor(r *Request, name string) (any, error) {
	switch name {
	case "project":
		return r.Project(), nil
	case "repositoryRoot":
		return r.RepositoryRoot()
	case "root":
		return r.Root()
	case "checkout":
		if checkout, ok := r.Checkout(); ok {
			return checkout, nil
		}
		return nil, nil
	case "cacheDirectory":
		if directory, ok := r.CacheDirectory(); ok {
			return directory, nil
		}
		return nil, nil
	case "id":
		return r.ID(), nil
	case "definition":
		return r.Definition(), nil
	case "inputs":
		return r.Inputs(), nil
	case "upstream":
		if r.Upstream == nil {
			return map[string]Extraction{}, nil
		}
		return r.Upstream, nil
	case "trusted":
		return r.Trusted(), nil
	}
	panic("no accessor " + name)
}

// fromFixture is the extraction a case's result describes, its items keyed by ID listed with those IDs, as an
// extractor written in Go would build it.
func fromFixture(result json.RawMessage) (Extraction, error) {
	var fields map[string]json.RawMessage
	if err := json.Unmarshal(result, &fields); err != nil {
		return Extraction{}, err
	}
	for _, name := range []string{"entities", "relationships"} {
		var keyed map[string]map[string]any
		if json.Unmarshal(fields[name], &keyed) != nil || keyed == nil {
			continue
		}
		listed := []map[string]any{}
		for id, item := range keyed {
			item["id"] = id
			listed = append(listed, item)
		}
		fields[name], _ = json.Marshal(listed)
	}
	text, _ := json.Marshal(fields)
	var extraction Extraction
	err := json.Unmarshal(text, &extraction)
	return extraction, err
}

// portable writes Windows separators as /, as the fixtures do.
func portable(text []byte) []byte {
	return bytes.ReplaceAll(text, []byte(`\\`), []byte("/"))
}

func decoded(t *testing.T, text []byte) any {
	t.Helper()
	var value any
	if err := json.Unmarshal(text, &value); err != nil {
		t.Fatalf("%s: %v", text, err)
	}
	return value
}
