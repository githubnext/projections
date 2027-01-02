package pipeline

import (
	"reflect"
	"testing"

	"github.com/githubnext/projections/packages/extractors/sdk-go/extractor"
)

// recording is a context that records the facts of the stages that ran.
type recording struct {
	Facts
}

func writes(name string, facts ...[]string) Stage[recording] {
	return Stage[recording]{Name: name, Run: func(*recording) error { return nil }, Facts: facts}
}

func TestFluencyStatesADroppedStagesFactsUnrecorded(t *testing.T) {
	// With nothing recorded, every fact of api/v0 is unrecorded.
	levels, all, err := extractor.Fluency("api/v0", nil, nil)
	if err != nil || len(levels) != 1 || levels["api/v0"] < 1 || len(all) < 2 {
		t.Fatalf("Fluency = %v, %v, %v, want api/v0's level and its facts unrecorded", levels, all, err)
	}
	composed := Pipeline[recording]{writes("declarations", all[1:]...), writes("contracts", all[0])}.Without("contracts")
	var state recording
	if err := composed.Run(&state); err != nil {
		t.Fatal(err)
	}
	if !reflect.DeepEqual(state.Recorded(), all[1:]) {
		t.Fatalf("Recorded = %v, want the facts of the stage that ran", state.Recorded())
	}
	stated, unrecorded, err := extractor.Fluency("api/v0", nil, state.Recorded())
	if err != nil || !reflect.DeepEqual(stated, levels) || !reflect.DeepEqual(unrecorded, all[:1]) {
		t.Fatalf("Fluency = %v, %v, %v, want the dropped stage's fact %v unrecorded", stated, unrecorded, err, all[0])
	}
}

func TestFluencyFailsForAPathThatNamesNoFact(t *testing.T) {
	var state recording
	if err := (Pipeline[recording]{writes("declarations", []string{"contract", "nonsense"})}).Run(&state); err != nil {
		t.Fatal(err)
	}
	_, _, err := extractor.Fluency("api/v0", nil, state.Recorded())
	want := `["contract","nonsense"] names no fact of api/v0 or the vocabularies the extraction follows`
	if err == nil || err.Error() != want {
		t.Fatalf("Fluency = %v, want %q", err, want)
	}
}

func TestFluencyStatesNothingForASchemaWithoutFacts(t *testing.T) {
	levels, unrecorded, err := extractor.Fluency("graph/v0", nil, nil)
	if levels != nil || unrecorded != nil || err != nil {
		t.Fatalf("Fluency = %v, %v, %v, want nothing", levels, unrecorded, err)
	}
}
