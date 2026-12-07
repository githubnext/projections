```text
Enforces each projection's structural rules on one revision. A projection's rules live beside its definition,
in .github/projections/<id>.rules.yaml, and are read from the same revision as the extraction they judge:
  extract   the revision is extracted, as projections show does
  evaluate  every rule judges that one extraction: pass, violation, inconclusive or error
  match     violations are matched with the rules' exceptions; an entry that matches no violation is stale,
            and a budget above the violations it covers is loose
```

Each rule's enforcement is what its outcome means for the step: `fail` for a
required rule with an unexcepted violation, a rule that errs, or a stale or
loose exception; `warn` for an advisory rule's violation or an inconclusive
rule; `pass` otherwise.

Exit status: 0 when every projection passes or only warns, 1 when any fails
(with --strict, an inconclusive rule fails too). --json prints the
projections.enforce document, one projections.verification document per
projection.

--record rewrites the working tree's rules files from this evaluation, keeping
their comments and order: it removes stale exceptions, moves an entry whose IDs
the extraction declares renamed (the definition's correspondence) with its
reason, lowers loose budgets and records the extractor's identity version. --add
also appends an exact exception for each violation no entry matches, with an
empty reason to write.
