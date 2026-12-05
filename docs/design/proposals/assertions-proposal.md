# Proposal: assertions

Status: **Shelved, and folded into
[structural verification](verification-proposal.md).** New users already have
three concepts to learn (extractor, comparator, renderer), and adding a fourth
would cost more in mental overhead than it pays back today. That trade-off is
now an open question in the structural verification proposal.

This proposal sketched rules that judge a single revision's extraction rather
than a comparison, kept in their own file instead of inside a comparator. That
idea, and the rest of what still holds, now lives in the structural verification
proposal under its vocabulary: you write **rules**, the projection step
**enforces** them, and what it finds are **violations**. The name "assertion"
was dropped because it suggests stopping execution.

Where the content went:

- The model (extractor, rules, comparator, renderer):
  [Rules judge one extraction](verification-proposal.md#rules-judge-one-extraction).
- The CEL rule sketch, now a `*.rules.yaml` file with `must` and `enforcement`
  in place of `assert` and `level`:
  [Rule format](verification-proposal.md#rule-format).
- Facts from the extractor and graph rules:
  [Shape of the feature](verification-proposal.md#shape-of-the-feature).
- Recorded exceptions for existing debt:
  [Exceptions](verification-proposal.md#exceptions).
- Worked examples, surfaces and open questions: the sections of the same names.

What was dropped: ratchets that flag only violations a change introduces, and CI
gates on a comparison's count of introduced violations. Rules judge one
extraction, never a change; the structural verification proposal explains why.
