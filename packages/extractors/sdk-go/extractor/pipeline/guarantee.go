package pipeline

import (
	"errors"
	"regexp"
	"slices"
)

// guaranteeWord is a guarantee's extractor or name, as a stage's namespace and name are: lowercase words joined by
// hyphens, the first starting with a letter.
var guaranteeWord = regexp.MustCompile(`^[a-z][a-z0-9]*(-[a-z0-9]+)*$`)

// Guarantee is what a stage promises the stages after it, which they may need (decision 0231): a value,
// <extractor>/guarantee/<name>, and optionally a check of the state that says whether the promise holds. A library
// exports its guarantees beside its stages' names, each documented with what holds once it's given, and names each
// for that state (internal-stripped, not strip):
//
//	// InternalStripped holds once no internal declaration is left.
//	var InternalStripped = pipeline.MustGuarantee[Context]("typescript-public-api", "internal-stripped")
//
// Its value never equals a stage's name.
type Guarantee[State any] struct {
	value string
	// checks are its checks, each of which must hold: none, one, or those of the stage a replacement keeps them from.
	checks []func(*State) bool
}

// NewGuarantee is the guarantee name of the extractor extractor, each lowercase words joined by hyphens and starting
// with a letter (typescript-public-api, internal-stripped), as a stage's namespace and name are, without a check. It
// fails, with the SDK contract's words, when one isn't.
func NewGuarantee[State any](extractor, name string) (Guarantee[State], error) {
	if !guaranteeWord.MatchString(extractor) || !guaranteeWord.MatchString(name) {
		return Guarantee[State]{}, errors.New(say(messageGuaranteeName, "extractor", extractor, "name", name))
	}
	return Guarantee[State]{value: extractor + "/guarantee/" + name}, nil
}

// MustGuarantee is [NewGuarantee], for a guarantee a library names once: a name that isn't valid is a bug in it, so it
// panics, saying why.
func MustGuarantee[State any](extractor, name string) Guarantee[State] {
	guarantee, err := NewGuarantee[State](extractor, name)
	if err != nil {
		panic(err)
	}
	return guarantee
}

// Checked is g, checked: once a stage that gives it has run, check says whether its promise holds of the state, which
// it doesn't change, and the stage fails when it doesn't. Give one where it's cheap and meaningful. Checked again, each
// check must hold.
func (g Guarantee[State]) Checked(check func(*State) bool) Guarantee[State] {
	g.checks = append(slices.Clip(g.checks), check)
	return g
}

// Value is its value: <extractor>/guarantee/<name>.
func (g Guarantee[State]) Value() string {
	return g.value
}

// holds is whether each of its checks finds its promise holds of state.
func (g Guarantee[State]) holds(state *State) bool {
	for _, check := range g.checks {
		if !check(state) {
			return false
		}
	}
	return true
}

// gives is whether the stage gives the guarantee whose value is value.
func (s Stage[State]) gives(value string) bool {
	return slices.ContainsFunc(s.Gives, func(given Guarantee[State]) bool { return given.value == value })
}

// Gave is what a pipeline does once the stage has run over state: it fails, with the SDK contract's words, when a
// guarantee the stage gives has a check that finds its promise doesn't hold. [Pipeline.Run] calls it after each stage;
// a library that runs its stages itself calls it after each, once its Run has succeeded.
func (s Stage[State]) Gave(state *State) error {
	for _, given := range s.Gives {
		if !given.holds(state) {
			return errors.New(say(messageGuaranteeBroken, "stage", s.Name, "guarantee", given.value))
		}
	}
	return nil
}

// keeping is s, in place of replaced: each guarantee it gives without a check keeps every check replaced declares of
// it, all of which must hold, so a wrapper that skips the stage it wraps is still found out. It fails, with the SDK
// contract's words, when s doesn't give each guarantee replaced gave.
func (s Stage[State]) keeping(replaced Stage[State]) (Stage[State], error) {
	s.Gives = slices.Clone(s.Gives)
	for at, given := range s.Gives {
		if len(given.checks) > 0 {
			continue
		}
		for _, old := range replaced.Gives {
			if old.value == given.value {
				s.Gives[at].checks = append(slices.Clip(s.Gives[at].checks), old.checks...)
			}
		}
	}
	for _, given := range replaced.Gives {
		if !s.gives(given.value) {
			return s, errors.New(say(messageGuaranteeDropped, "stage", s.Name, "replaced", replaced.Name, "guarantee", given.value))
		}
	}
	return s, nil
}

// unmet is what's wrong when a stage needs a guarantee no stage before it gives: the first such need, in the order the
// stages run, naming the first stage after it that gives it, if one does.
func (p Pipeline[State]) unmet() error {
	stages := slices.DeleteFunc(slices.Clone(p), func(stage Stage[State]) bool { return stage.failure != nil })
	for at, stage := range stages {
		for _, need := range stage.Needs {
			if slices.ContainsFunc(stages[:at], func(earlier Stage[State]) bool { return earlier.gives(need.value) }) {
				continue
			}
			later := slices.IndexFunc(stages[at+1:], func(later Stage[State]) bool { return later.gives(need.value) })
			if later < 0 {
				return errors.New(say(messageGuaranteeNotGiven, "stage", stage.Name, "guarantee", need.value))
			}
			giver := stages[at+1+later].Name
			return errors.New(say(messageGuaranteeGivenLater, "stage", stage.Name, "guarantee", need.value, "giver", giver))
		}
	}
	return nil
}
