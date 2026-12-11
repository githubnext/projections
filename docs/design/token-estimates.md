# Token estimates

Status: **decided; implemented.** Projections estimates how many tokens a
language model counts in a text, without shipping a tokenizer.

## Why

How big a prompt, a tool definition or a skill is, in tokens, is a common thing
to want to see and to hold a line on. Real tokenizers answer exactly, but each
is megabytes of vocabulary, and every model family has its own: OpenAI's o200k
and cl100k, Gemini's SentencePiece model, and Claude's, which isn't published at
all. Dividing the character count by four is small but wrong in the ways that
matter: it misses code by 10%, other languages by a fifth or more, CJK text by
60% and emoji by a third.

## How it estimates

The estimator does what a byte-pair tokenizer does first, and stops before it
needs a vocabulary:

1. **Classify** each character: ASCII by fixed rules, any other code point by
   the version's table of ranges (punctuation, blank, line break, CJK, emoji, or
   a letter of one of its scripts), so every port classifies alike whatever
   version of Unicode its language ships.
2. **Pre-tokenize** the way OpenAI's o200k pattern does: words with their
   leading space, identifiers split where their case changes (`parse|Config`,
   `HTTPServer`) or at an underscore (`snake|_case`), digit runs, punctuation
   runs with the line breaks after them (`;\n`), whitespace runs, CJK runs and
   emoji runs.
3. **Cost** each piece from a small table per family: by its class and its
   length. A word on the version's list of common words (one token in every
   tokenizer measured, such as `the`, `public` or `String`) costs one `common`
   term. A word with letters beyond ASCII costs by its script's table, as a word
   of that language; of several scripts, the one the table lists last, so a word
   with a Ukrainian letter costs as Ukrainian rather than Russian. Any other
   word costs by its shape: lowercase, capitalized or uppercase. A piece longer
   than its table's last entry costs that entry plus a fitted amount per
   character.
4. **Sum and round**, in integer thousandths of a token, so every port gets the
   same answer, and give a **range**: where 90% of that family's real counts
   fell around the estimate, `low` to `high`.

A text with anything in it is at least one token.

## Versions

Every estimator is a version, `1`, `2`, …, and **a version never changes**. A
version is one weight table, `weights/<version>.json`, with everything that
decides an estimate: the pre-tokenizer it names, its character classes and
scripts, its common words and its costs. Recalibrating makes a new version,
shipped beside the old ones, so an estimate made with version 1 is the same in
every release of the CLI and every SDK. `tests/versions.rs` pins each table's
SHA-256, and the shared cases pin each version's answers.

What uses an estimate names its version, so nothing estimates with an implicit
"latest": an extractor's definition, a rules file and an SDK call all say which
version they mean. Upgrading is an edit like any other: change the version where
it's named, and the comparison shows that change beside the estimates it moved.
Only ad-hoc estimates by hand default to the newest version, and say which they
used.

## Families

| Family    | What it estimates                                                                                                 |
| --------- | ----------------------------------------------------------------------------------------------------------------- |
| `typical` | Each version's default: any current model. The average of `o200k`, `claude` and `gemini`; its range spans theirs. |
| `o200k`   | OpenAI's o200k_base encoding (GPT-4o, GPT-4.1, the o-series, GPT-5).                                              |
| `cl100k`  | OpenAI's cl100k_base encoding (GPT-4, GPT-3.5 Turbo, text-embedding-3).                                           |
| `claude`  | Claude 4.7 and later, every Claude 5 model included, measured with Anthropic's token-counting endpoint.           |
| `gemini`  | Gemini, measured with the Gemma 3 tokenizer Google's SDK counts Gemini tokens with locally.                       |

## Where it lives

The [`projections-tokens`](../../packages/tokens/README.md) crate is the
reference implementation, and its weight tables are the only place weights are
written.
[`token-estimates.json`](../../packages/schemas/fixtures/token-estimates.json)
holds the crate's answers to a set of shared cases, pieces included for the
short ones, so a port in another language can be held to the same answers.

`projections tokens [FILE]` estimates a file or standard input by hand, for a
family (`--family`) or every one (`--all`), as text or JSON (`--json`). It
defaults to the newest version, the one place an estimate does, and always names
the version it used; `--estimator` picks another.

## Calibration

A version's weights are fitted in development only, by
[`tools/scripts/tokens/calibrate.py`](../../tools/scripts/tokens/calibrate.py),
and nothing it downloads or counts is committed. It installs tiktoken (o200k and
cl100k) and Gemma 3's SentencePiece model in a virtual environment under
`target/`, counts Claude's tokens with Anthropic's free token-counting endpoint
(it needs an API key, read from a local file at run time, and caches every count
under `target/`), and assembles a corpus: this repository's own files
(documentation, code in a dozen languages, JSON, JSON Schema and YAML), three
public-domain books from Project Gutenberg, translations of the Universal
Declaration of Human Rights in 48 languages, and
[synthetic text](../../tools/scripts/tokens/synthetic.json) mixing languages,
scripts and emoji.

It splits every document with the crate's own pre-tokenizer, picks the common
words, counts every piece and every document with each tokenizer (Claude only
its most frequent pieces, each after a short context, since alone its message
template counts a leading space as a token of its own), and fits each family's
costs by non-negative least squares: per piece first, then per document, held
toward the per-piece costs, so that what a tokenizer merges across pieces is
accounted for. Every class weighs the same in the fit, and within a class every
programming language or script does. One document in four is held out, and the
error on those is reported below.

Three rules keep an estimate sensible on text unlike the corpus:

- **Every piece costs something.** A whole piece costs at least half a token at
  any length, and each character past a table's longest entry adds at least
  1/128 of a token (about the longest whitespace token there is), so an estimate
  always grows with its text.
- **Long runs are measured.** Synthetic runs of one blank or punctuation
  character, up to 600 long, say what long runs cost. They weigh a quarter of a
  class in the per-document fit, since no prompt is made of them, and are
  reported below as a check rather than a class.
- **An unmeasured script costs like the scripts tokenizers cover least.** A
  script with too little text in the corpus (Odia, or `other`, any script no
  range names) costs, per letter, the average of the measured scripts beyond
  Latin, Greek and Cyrillic.

To calibrate a new version:

```sh
PIP_INDEX_URL=<your index> python3 tools/scripts/tokens/calibrate.py --estimator 2
```

It refuses a version `main` already has. It writes `weights/<version>.json` and
the section below; add the version to `VERSIONS` in `src/lib.rs` and its digest
to `tests/versions.rs`, add cases for it to the shared cases, and run
`cargo run -p projections-tokens --example conformance -- --write`.

### Results

<!-- calibration:start (written by tools/scripts/tokens/calibrate.py) -->

Estimator 1, on held-out documents.

Each cell is the median and the 90th-percentile absolute error of the estimate
on documents of that class (chunks of up to 6,000 characters, and of the
Universal Declaration of Human Rights by paragraphs). The class's row gives the
number of documents; `chars / 4` is the median error of dividing characters by
four on o200k, for comparison.

| Class              | o200k         | cl100k        | claude        | gemini       | `chars / 4` |
| ------------------ | ------------- | ------------- | ------------- | ------------ | ----------- |
| prose (102)        | 1.4% · 3.2%   | 1.4% · 3.7%   | 3.3% · 9.9%   | 1.0% · 2.5%  | 8.7%        |
| markdown (68)      | 1.5% · 5.1%   | 1.6% · 4.0%   | 2.4% · 7.1%   | 1.0% · 2.9%  | 6.8%        |
| code (151)         | 1.9% · 7.2%   | 1.8% · 7.4%   | 3.0% · 9.4%   | 2.0% · 5.5%  | 10.1%       |
| json (92)          | 2.0% · 5.3%   | 1.6% · 4.8%   | 3.5% · 9.5%   | 1.6% · 3.9%  | 9.2%        |
| json-schema (19)   | 2.1% · 3.3%   | 2.5% · 3.9%   | 2.1% · 5.1%   | 0.7% · 2.8%  | 4.7%        |
| yaml (50)          | 1.2% · 2.7%   | 1.3% · 2.8%   | 2.1% · 6.9%   | 1.2% · 2.8%  | 4.3%        |
| latin-script (64)  | 7.8% · 16.3%  | 5.2% · 17.8%  | 5.3% · 13.9%  | 7.2% · 13.8% | 17.4%       |
| multilingual (133) | 3.7% · 13.8%  | 1.5% · 8.8%   | 3.0% · 8.2%   | 4.2% · 13.8% | 27.5%       |
| cjk (45)           | 5.9% · 10.2%  | 4.7% · 9.8%   | 4.7% · 12.3%  | 2.3% · 7.7%  | 61.3%       |
| emoji (35)         | 6.7% · 18.6%  | 3.4% · 5.4%   | 7.9% · 17.1%  | 7.4% · 14.6% | 36.0%       |
| runs (30)          | 11.4% · 34.0% | 11.9% · 33.3% | 24.8% · 84.1% | 0.0% · 4.9%  | 733.1%      |
| all (789)          | 2.2% · 10.2%  | 1.9% · 8.7%   | 3.5% · 11.0%  | 1.8% · 7.6%  |             |

Code, by language:

|                 | o200k        | cl100k       | claude       | gemini      |
| --------------- | ------------ | ------------ | ------------ | ----------- |
| csharp (17)     | 3.2% · 6.3%  | 2.7% · 8.1%  | 8.1% · 12.3% | 2.4% · 4.5% |
| css (15)        | 1.4% · 2.8%  | 0.9% · 2.0%  | 2.8% · 7.8%  | 2.6% · 3.2% |
| elixir (12)     | 1.8% · 2.6%  | 1.6% · 2.9%  | 4.1% · 8.4%  | 0.8% · 7.6% |
| go (7)          | 2.6% · 5.5%  | 2.1% · 5.5%  | 5.2% · 9.5%  | 2.9% · 5.0% |
| java (20)       | 5.0% · 12.5% | 6.7% · 11.9% | 3.6% · 7.1%  | 4.9% · 7.1% |
| javascript (22) | 1.2% · 3.2%  | 1.3% · 3.9%  | 1.8% · 5.9%  | 0.8% · 2.9% |
| python (15)     | 2.6% · 7.0%  | 1.1% · 8.5%  | 1.8% · 6.0%  | 2.2% · 5.0% |
| ruby (1)        | 0.0% · 0.0%  | 2.9% · 2.9%  | 9.5% · 9.5%  | 0.0% · 0.0% |
| rust (19)       | 0.8% · 2.9%  | 1.2% · 2.6%  | 2.8% · 4.4%  | 1.5% · 2.1% |
| swift (4)       | 1.6% · 3.4%  | 4.2% · 5.9%  | 8.2% · 11.0% | 1.2% · 3.1% |
| terraform (5)   | 1.6% · 5.7%  | 3.6% · 9.7%  | 5.3% · 11.1% | 5.1% · 6.0% |
| typescript (14) | 1.1% · 2.5%  | 1.4% · 5.1%  | 2.0% · 6.4%  | 1.5% · 3.4% |

Languages in other scripts, by script (`mixed` is synthetic text in several):

|                        | o200k         | cl100k       | claude       | gemini       |
| ---------------------- | ------------- | ------------ | ------------ | ------------ |
| arabic (10)            | 3.2% · 6.0%   | 9.1% · 11.0% | 8.7% · 11.1% | 4.5% · 7.9%  |
| bengali (3)            | 2.8% · 4.9%   | 2.1% · 2.1%  | 5.2% · 7.1%  | 1.8% · 3.5%  |
| canadian-syllabics (1) | 0.0% · 0.0%   | 0.4% · 0.4%  | 0.0% · 0.0%  | 0.1% · 0.1%  |
| cyrillic (11)          | 8.1% · 14.9%  | 4.5% · 8.3%  | 8.1% · 9.8%  | 6.0% · 14.8% |
| devanagari (6)         | 4.9% · 6.5%   | 1.9% · 3.4%  | 8.0% · 9.1%  | 2.1% · 6.9%  |
| ethiopic (2)           | 0.0% · 0.1%   | 0.3% · 0.3%  | 2.2% · 3.8%  | 0.6% · 0.8%  |
| georgian (4)           | 3.4% · 6.5%   | 0.1% · 0.2%  | 1.4% · 2.7%  | 1.5% · 5.3%  |
| greek (5)              | 3.0% · 5.6%   | 0.4% · 1.4%  | 3.2% · 6.7%  | 2.2% · 3.8%  |
| gujarati (3)           | 2.7% · 3.7%   | 0.1% · 0.1%  | 6.2% · 6.4%  | 4.7% · 5.9%  |
| gurmukhi (7)           | 3.1% · 4.8%   | 0.2% · 0.4%  | 4.8% · 5.0%  | 0.8% · 6.4%  |
| hebrew (5)             | 1.5% · 2.9%   | 0.7% · 1.9%  | 1.4% · 3.6%  | 0.3% · 3.2%  |
| kannada (3)            | 2.0% · 5.8%   | 0.1% · 0.2%  | 4.6% · 4.8%  | 2.0% · 5.3%  |
| khmer (5)              | 1.0% · 5.2%   | 0.7% · 1.2%  | 0.8% · 2.7%  | 2.3% · 9.7%  |
| lao (2)                | 0.3% · 0.3%   | 0.6% · 0.7%  | 3.7% · 5.0%  | 2.3% · 4.0%  |
| malayalam (5)          | 2.8% · 5.2%   | 1.4% · 2.0%  | 2.1% · 3.6%  | 6.1% · 6.9%  |
| mixed (35)             | 10.8% · 20.7% | 3.2% · 18.3% | 2.4% · 5.6%  | 6.8% · 20.4% |
| myanmar (2)            | 3.9% · 5.2%   | 0.3% · 0.4%  | 1.6% · 2.7%  | 2.0% · 3.3%  |
| sinhala (4)            | 3.7% · 6.6%   | 0.2% · 0.4%  | 0.9% · 5.7%  | 6.3% · 7.6%  |
| tamil (3)              | 2.2% · 3.4%   | 0.7% · 1.1%  | 1.7% · 2.1%  | 2.1% · 5.1%  |
| telugu (6)             | 3.4% · 4.9%   | 0.3% · 0.3%  | 1.5% · 3.1%  | 3.7% · 6.3%  |
| thaana (4)             | 0.2% · 0.4%   | 0.2% · 0.3%  | 1.2% · 1.4%  | 2.9% · 4.0%  |
| thai (3)               | 3.7% · 6.0%   | 2.1% · 3.1%  | 2.4% · 2.9%  | 0.9% · 5.0%  |
| tibetan (2)            | 0.6% · 0.7%   | 0.6% · 0.9%  | 2.9% · 3.0%  | 0.6% · 0.7%  |
| yi (2)                 | 0.4% · 0.5%   | 0.4% · 0.6%  | 0.2% · 0.2%  | 0.4% · 0.5%  |

Each measured family's range holds 90% of the training documents' counts. On the
held-out documents, real counts fell within it:

| Family | `low` | `high` | Held-out counts in range |
| ------ | ----- | ------ | ------------------------ |
| o200k  | 89.9% | 108.5% | 92%                      |
| cl100k | 92.0% | 109.1% | 91%                      |
| claude | 91.7% | 112.5% | 88%                      |
| gemini | 91.0% | 106.1% | 91%                      |

`typical` averages o200k, claude, gemini, and its range runs from the lowest to
the highest end of theirs. It held all three families' real counts for:

| Class        | Documents in range |
| ------------ | ------------------ |
| prose        | 100%               |
| markdown     | 100%               |
| code         | 94%                |
| json         | 97%                |
| json-schema  | 100%               |
| yaml         | 100%               |
| latin-script | 69%                |
| multilingual | 92%                |
| cjk          | 89%                |
| emoji        | 83%                |
| runs         | 47%                |
| all          | 91%                |

`claude` was counted with `claude-opus-5-5`.

<!-- calibration:end -->
