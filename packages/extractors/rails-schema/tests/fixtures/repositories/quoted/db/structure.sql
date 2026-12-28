-- A `backtick` in a comment isn't mysqldump's.
SELECT pg_catalog.set_config('search_path', '', false);
CREATE TYPE public."OrderStatus" AS ENUM ('open', 'closed');
CREATE UNLOGGED TABLE public.parents (
    code text NOT NULL,
    tags text[] DEFAULT '{NULL,"NULL",\NULL}'::text[],
    status public."OrderStatus",
    history public."OrderStatus"[]
);
ALTER TABLE ONLY public.parents ADD CONSTRAINT parents_pkey PRIMARY KEY (code);
COMMENT ON COLUMN public.parents.code IS 'The `code`';
CREATE TABLE public.children (id bigint NOT NULL, parent_code text REFERENCES public.parents);
INSERT INTO "schema_migrations" (version) VALUES ('20240102000000');
INSERT INTO "schema_migrations" (version) VALUES ('20231231000000');
