package pipeline

import "testing"

type names []string

// pass and fail are checks that always hold and never do.
func pass(*names) bool { return true }
func fail(*names) bool { return false }

func noop(*names) error { return nil }

func TestAReplacementKeepsEveryCheckTheStageItReplacesDeclares(t *testing.T) {
	stripped := MustGuarantee[names]("typescript-public-api", "internal-stripped")
	strip := Stage[names]{Name: "strip", Run: noop, Gives: []Guarantee[names]{stripped.Checked(pass), stripped.Checked(fail)}}
	wrapped := Stage[names]{Name: "wrapped", Run: noop, Gives: []Guarantee[names]{stripped}}
	if err := (Pipeline[names]{strip}).Replace("strip", wrapped).Run(&names{}); err == nil {
		t.Fatal("the replacement ran although a check it keeps doesn't hold")
	}
}

func TestAReplacementKeepsACheckDeclaredAfterAnUncheckedOne(t *testing.T) {
	stripped := MustGuarantee[names]("typescript-public-api", "internal-stripped")
	strip := Stage[names]{Name: "strip", Run: noop, Gives: []Guarantee[names]{stripped, stripped.Checked(fail)}}
	wrapped := Stage[names]{Name: "wrapped", Run: noop, Gives: []Guarantee[names]{stripped}}
	err := (Pipeline[names]{strip}).Replace("strip", wrapped).Run(&names{})
	want := "`wrapped` gives `typescript-public-api/guarantee/internal-stripped`, which doesn't hold once it has run"
	if err == nil || err.Error() != want {
		t.Fatalf("got %v, want %q", err, want)
	}
}

func TestAReplacementLeavesTheStageItWasGivenAsItWas(t *testing.T) {
	stripped := MustGuarantee[names]("typescript-public-api", "internal-stripped")
	strip := Stage[names]{Name: "strip", Run: noop, Gives: []Guarantee[names]{stripped.Checked(fail)}}
	wrapped := Stage[names]{Name: "wrapped", Run: noop, Gives: []Guarantee[names]{stripped}}
	_ = Pipeline[names]{strip}.Replace("strip", wrapped)
	if err := (Pipeline[names]{wrapped}).Run(&names{}); err != nil {
		t.Fatalf("the stage kept the check of one it replaced elsewhere: %v", err)
	}
}

func TestCheckingAGuaranteeAgainLeavesTheOneItCheckedAsItWas(t *testing.T) {
	// Three checks, so the slice that holds them has room for a fourth.
	checked := MustGuarantee[names]("prisma", "tables-read").Checked(pass).Checked(pass).Checked(pass)
	holds := checked.Checked(pass)
	_ = checked.Checked(fail)
	if !holds.holds(&names{}) {
		t.Fatal("checking a guarantee again changed one checked from it before")
	}
}
