```text
Examples:
  projections explore                       the candidates, and where to try them
  projections explore --list --json         the candidates, for tools and agents
  projections explore --sweep --last 30     try each on the last 30 merged changes
  projections explore --sweep --since 30d   try each on 20 changes spread across the last 30 days
  projections explore --sweep --all         try every candidate, not 5 per extractor
  projections explore --sweep -p prisma-schema --json
  projections explore --sweep --json-lines  a JSON line per projection and change as each finishes, for agents
```
