"""The fit: each family's costs by non-negative least squares, the derived columns and the ranges."""

import math
from collections import Counter

from settings import TABLES, SCRIPTS, MIN_PIECE_COST, ADD_ON_TABLES, MIN_BEYOND, MIN_TABLE_PIECES, WELL_COVERED_SCRIPTS, UNMEASURED_LENGTHS, CLASS_WEIGHTS, MIN_SAMPLES, MIN_SCRIPT_SAMPLES, MAX_LENGTHS, REGULARIZATION, SPELLED_TABLES, RANGE_QUANTILES


def table_lengths(train):
    """How many length entries each table gets."""
    seen = Counter()
    for d in train:
        for _, terms in d["pieces"]:
            for table, length in terms:
                seen[(table, length)] += 1
    lengths = {}
    for table in TABLES:
        n = 1
        minimum = MIN_SCRIPT_SAMPLES if table in SCRIPTS else MIN_SAMPLES
        while n < MAX_LENGTHS and seen[(table, n + 1)] >= minimum:
            n += 1
        lengths[table] = n
    return lengths


def feature_index(lengths):
    """The column of each (table, length) entry and each table's per-character `beyond`."""
    index = {}
    for table in TABLES:
        for n in range(1, lengths[table] + 1):
            index[(table, n)] = len(index)
        index[(table, "beyond")] = len(index)
    return index


def add_term(row, index, lengths, table, length, weight=1.0):
    last = lengths[table]
    if length <= last:
        row[index[(table, length)]] += weight
    else:
        row[index[(table, last)]] += weight
        row[index[(table, "beyond")]] += weight * (length - last)


def fit_family(family, documents, counts, lengths, regularization=REGULARIZATION):
    """Per piece, then per document toward the per-piece costs; both non-negative least squares."""
    import numpy
    from scipy.optimize import nnls

    index = feature_index(lengths)
    train = [d for d in documents if not d["test"]]
    frequency = Counter()
    terms_of = {}
    for d in train:
        for text, terms in d["pieces"]:
            frequency[text] += 1
            terms_of[text] = terms
    texts = sorted(frequency)
    rows = numpy.zeros((len(texts), len(index)))
    targets = numpy.zeros(len(texts))
    for r, text in enumerate(texts):
        for table, length in terms_of[text]:
            add_term(rows[r], index, lengths, table, length)
        weight = math.sqrt(frequency[text])
        rows[r] *= weight
        targets[r] = counts[family][text] * weight
    bounds = lower_bounds(index)
    unmeasured = unmeasured_tables(train)
    prior = solve(nnls, rows, targets, bounds)

    # Per document, relative error, each class weighing the same; held to the prior per column.
    weights = balance_weights(train)
    doc_rows = numpy.zeros((len(train), len(index)))
    doc_targets = numpy.ones(len(train))
    for r, d in enumerate(train):
        for _, terms in d["pieces"]:
            for table, length in terms:
                add_term(doc_rows[r], index, lengths, table, length)
        balance = math.sqrt(weights[r] * len(train))
        doc_rows[r] *= balance / d["actual"][family]
        doc_targets[r] = balance
    strength = math.sqrt(regularization)
    stacked = numpy.vstack([doc_rows, strength * numpy.eye(len(index))])
    stacked_targets = numpy.concatenate([doc_targets, strength * prior])
    fitted = solve(nnls, stacked, stacked_targets, bounds)
    return column_of(fitted, index, lengths, unmeasured)


def balance_weights(train):
    """Each document's weight in the per-document fit: every class weighs the same (or its CLASS_WEIGHTS), and within
    a class every language (a code class's programming language, another language's script) weighs the same."""
    groups = Counter((d["class"], d["language"]) for d in train)
    per_class = Counter(cls for cls, _ in groups)
    weight = lambda d: CLASS_WEIGHTS.get(d["class"], 1)  # noqa: E731
    return [weight(d) / (len(per_class) * per_class[d["class"]] * groups[(d["class"], d["language"])]) for d in train]


def lower_bounds(index):
    """The least each weight may be: MIN_PIECE_COST for a whole piece's lengths, MIN_BEYOND for each character past
    them, nothing for what only adds to a piece."""
    import numpy

    bounds = numpy.zeros(len(index))
    for (table, length), column in index.items():
        if length == "beyond":
            bounds[column] = MIN_BEYOND
        elif table not in ADD_ON_TABLES:
            bounds[column] = MIN_PIECE_COST
    return bounds


def unmeasured_tables(train):
    """Scripts' tables too few training pieces read to fit, and `other`'s."""
    pieces = Counter(table for d in train for _, terms in d["pieces"] for table, _ in terms)
    return {table for table in SCRIPTS if table == "other" or pieces[table] < MIN_TABLE_PIECES}


def solve(nnls, rows, targets, bounds):
    """Least squares with each weight at least its bound: non-negative least squares over how far each is above it.
    NumPy on Apple's Accelerate warns of overflow in matrix products that are finite (numpy/numpy#26843), so the
    warnings are silenced and the answer is checked instead."""
    import numpy

    with numpy.errstate(all="ignore"):
        above, _ = nnls(rows, targets - rows @ bounds, maxiter=50 * len(bounds))
    weights = above + bounds
    if not numpy.isfinite(weights).all():
        raise SystemExit("the fit diverged")
    return weights


def column_of(weights, index, lengths, unmeasured=()):
    """Fitted weights as a weights.json column, in milli-tokens; an unmeasured script's table is the `other` one's."""
    tables = {}
    for table in TABLES:
        costs = [milli(weights[index[(table, n)]]) for n in range(1, lengths[table] + 1)]
        beyond = milli(weights[index[(table, "beyond")]])
        if table in SPELLED_TABLES:
            beyond = max(beyond, costs[-1] // len(costs))
        tables[table] = {"lengths": costs, "beyond": beyond}
    per_letter = unmeasured_letter_cost(tables, unmeasured)
    for table in unmeasured:
        tables[table] = {"lengths": [per_letter * n for n in range(1, UNMEASURED_LENGTHS + 1)], "beyond": per_letter}
    return {"tables": tables}


def unmeasured_letter_cost(tables, unmeasured):
    """What a letter of an unmeasured script costs, in milli-tokens: the average, over the measured scripts
    tokenizers don't cover well, of what each letter of their longest fitted word costs."""
    measured = [t for t in SCRIPTS if t not in unmeasured and t not in WELL_COVERED_SCRIPTS]
    per_letter = [tables[t]["lengths"][-1] / len(tables[t]["lengths"]) for t in measured]
    return int(round(sum(per_letter) / len(per_letter)))


def milli(tokens):
    return max(0, int(round(tokens * 1000)))


def cost(costs, length):
    """Costs::cost in packages/tokens/src/weights.rs."""
    entries = costs["lengths"]
    if length == 0:
        return 0
    if length <= len(entries):
        return entries[length - 1]
    return entries[-1] + costs["beyond"] * (length - len(entries))


def milli_estimate(column, document):
    return sum(cost(column["tables"][t], n) for _, terms in document["pieces"] for t, n in terms)


def estimate(column, document, columns=None):
    """estimate_with in packages/tokens/src/lib.rs: a column with `spans` takes the lowest and highest ends of those
    families' ranges."""
    rounded = (milli_estimate(column, document) + 500) // 1000
    value = 0 if not document["text"] else max(1, rounded)
    if "spans" in column:
        ends = [estimate(columns[f], document) for f in column["spans"]]
        return value, min(e[1] for e in ends), max(e[2] for e in ends)
    low, high = column["range"]["low"], column["range"]["high"]
    return value, max(1 if value else 0, value * low // 1000), -(-value * high // 1000)


def average_columns(columns, lengths):
    tables = {}
    for table in TABLES:
        tables[table] = {
            "lengths": [int(round(sum(c["tables"][table]["lengths"][n] for c in columns) / len(columns))) for n in range(lengths[table])],
            "beyond": int(round(sum(c["tables"][table]["beyond"] for c in columns) / len(columns))),
        }
    return {"tables": tables}


def quantile(values, q):
    values = sorted(values)
    position = q * (len(values) - 1)
    low = math.floor(position)
    high = min(low + 1, len(values) - 1)
    return values[low] + (values[high] - values[low]) * (position - low)


def ratio_range(ratios):
    return {"low": math.floor(quantile(ratios, RANGE_QUANTILES[0]) * 1000), "high": math.ceil(quantile(ratios, RANGE_QUANTILES[1]) * 1000)}


def unbounded(column):
    return dict(column, range={"low": 1000, "high": 1000})


def measured_range(column, train, family):
    ratios = [d["actual"][family] / estimate(unbounded(column), d)[0] for d in train]
    return ratio_range(ratios)
