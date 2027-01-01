# Drizzle fixtures

We generated migrations from the same [synthetic schemas](schemas/) with
drizzle-kit 0.31.11 and 1.0.0-rc.6. The tests compare the models from
`library/<dialect>/0.x/` and `library/<dialect>/1.0/` after each migration.

Across all seven migrations, the 0.30.6 snapshots differed from 0.31.11 only
in `id` and `prevId`, so both versions share the `0.x/` fixtures.

## Regenerating

Use a separate empty directory outside the repository for each drizzle-kit
version. Copy the repository's `.npmrc` and the [`schemas/`](schemas/) directory
there. You don't need a database.

```sh
npm init -y
npm install --save-exact drizzle-kit@0.31.11 drizzle-orm@0.45.4
# In the other directories, use one of these instead.
# npm install --save-exact drizzle-kit@0.30.6 drizzle-orm@0.45.4
# npm install --save-exact drizzle-kit@1.0.0-rc.6 drizzle-orm@1.0.0-rc.6
```

Start with an empty `drizzle/` folder for each dialect. For MySQL and SQLite,
replace `postgresql` and the `pg` filename prefix below with `mysql` or `sqlite`
and run only steps 1 and 2.

```sh
cat > drizzle.config.ts <<'CONFIG'
import { defineConfig } from "drizzle-kit";
export default defineConfig({ dialect: "postgresql", schema: "./schema.ts", out: "./drizzle" });
CONFIG
for step in 1 2 3; do
  cp schemas/pg-$step.ts schema.ts
  npx drizzle-kit generate --name step_$step
done
```

The [rename test](../../../drizzle-typescript/test/parity.test.ts) checks that the primary key, index
and foreign key follow `books.id` to `titles.title_id`. Copy `rename/before.ts`
and `rename/after.ts` into a fresh directory with the RC packages installed.
The two hints answer drizzle-kit's rename prompts.

```sh
npx drizzle-kit generate --dialect postgresql --schema ./before.ts --name before
npx drizzle-kit generate --dialect postgresql --schema ./after.ts --name rename --hints '[
  {"type":"rename","kind":"table","from":["public","books"],"to":["public","titles"]},
  {"type":"rename","kind":"column","from":["public","titles","id"],"to":["public","titles","title_id"]}
]'
```

The [edge cases](edge-cases/) are one PostgreSQL schema, generated the same
way by drizzle-kit 0.31.11 into `edge-cases/0.x/` and by 1.0.0-rc.6 into
`edge-cases/1.0/`, with `--name edge_cases`. Some of its foreign key, unique,
index and check names are longer than PostgreSQL's 63 bytes (two foreign keys
share their first 63 characters), and a check and a partial index hold a
backslash in a plain string. The TypeScript
extractor's tests check that both read the same.

Each run creates new snapshot IDs and, for 1.0 RC, new folder timestamps.
After copying the migrations back into the fixtures, refresh the expected
extractions in [`expected/`](expected/) from the repository root, and review
each difference before committing it.

```sh
PROJECTIONS_UPDATE_GOLDEN=1 node --test packages/extractors/drizzle-typescript/test/parity.test.ts
```

[`discovery.json`](discovery.json) lists paths with the migrations folders and
configs found among them. The library's `locate.test.ts` and the
`drizzle-schema` crate's tests both read it, so what `projections explore` finds
and what the library reads agree.
