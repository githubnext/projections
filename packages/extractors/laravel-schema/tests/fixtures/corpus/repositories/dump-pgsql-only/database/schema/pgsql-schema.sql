--
-- PostgreSQL database dump
--
SET statement_timeout = 0;
SET client_encoding = 'UTF8';
SELECT pg_catalog.set_config('search_path', '', false);
CREATE EXTENSION IF NOT EXISTS pgcrypto WITH SCHEMA public;
COMMENT ON EXTENSION pgcrypto IS 'x';
CREATE SCHEMA archive;
CREATE TABLE public.users (
    id bigint NOT NULL,
    name character varying(255) NOT NULL,
    email character varying(255) NOT NULL,
    status character varying(255) DEFAULT 'draft'::character varying NOT NULL,
    amount numeric(8,2) DEFAULT 0.00,
    score double precision DEFAULT '1.5'::double precision,
    flag boolean DEFAULT false NOT NULL,
    flag2 boolean DEFAULT true,
    created_at timestamp(0) without time zone,
    updated_at timestamp(6) with time zone DEFAULT now(),
    starts time without time zone,
    starts_tz time(3) with time zone,
    born date,
    data jsonb DEFAULT '{}'::jsonb,
    data2 json,
    token uuid DEFAULT gen_random_uuid(),
    ip inet,
    mac macaddr,
    big int8 DEFAULT '9007199254740993'::bigint,
    small int2 DEFAULT '-5'::smallint,
    f4 real DEFAULT '1e999',
    f8 float8 DEFAULT 'NaN'::double precision,
    f9 double precision DEFAULT 'inf',
    f10 double precision DEFAULT '-Infinity',
    f11 numeric DEFAULT '.5',
    f12 numeric DEFAULT '5.',
    f13 numeric DEFAULT '+7',
    f14 integer DEFAULT '0x10',
    f15 integer DEFAULT '1_000',
    f16 integer DEFAULT 'abc',
    f17 numeric DEFAULT '1e5',
    f18 numeric DEFAULT '-0',
    f19 numeric DEFAULT '-0.0',
    f20 numeric(10,0) DEFAULT 12345678901234567890,
    f21 integer DEFAULT 42,
    f22 integer DEFAULT -42,
    f23 boolean DEFAULT '1',
    f24 boolean DEFAULT 0,
    f25 text DEFAULT 'a''b',
    f26 text DEFAULT NULL,
    f27 bytea,
    f28 character(2),
    f29 bpchar,
    f30 smallserial,
    f31 serial NOT NULL,
    f32 bigserial,
    f33 text[] DEFAULT '{}'::text[],
    f34 public.geometry(Point,4326),
    f35 numeric DEFAULT 1.5,
    f36 numeric DEFAULT '1.5'::numeric,
    f37 timestamp without time zone DEFAULT CURRENT_TIMESTAMP,
    f38 interval,
    f39 character varying,
    f40 integer DEFAULT '9223372036854775808',
    f41 integer DEFAULT '-9223372036854775808',
    f42 double precision DEFAULT '1E+3',
    f43 double precision DEFAULT 'infinity',
    f44 double precision DEFAULT '+inf',
    f45 double precision DEFAULT 'nan',
    f46 double precision DEFAULT '1e',
    f47 double precision DEFAULT '1.5e-3',
    f48 double precision DEFAULT ' 5',
    f49 int DEFAULT 1.0,
    f50 numeric DEFAULT 0.1,
    f51 numeric DEFAULT '2.5e+20',
    f52 numeric DEFAULT '1e16',
    f53 numeric DEFAULT '100000000000000000000',
    f54 numeric DEFAULT '0.30000000000000004',
    f55 numeric DEFAULT '-.5',
    f56 numeric DEFAULT '5e-324',
    f57 numeric DEFAULT '1e-400',
    f58 numeric DEFAULT '٣',
    f59 boolean DEFAULT 'true',
    f60 boolean DEFAULT 2,
    f61 decimal DEFAULT 'x',
    f62 double DEFAULT '7',
    f63 float DEFAULT '-0',
    "Quoted ""Col"" X" integer,
    CONSTRAINT users_amount_check CHECK ((amount >= (0)::numeric)),
    EXCLUDE USING gist (id WITH =)
);
ALTER TABLE public.users OWNER TO postgres;
CREATE SEQUENCE public.users_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;
ALTER TABLE public.users_id_seq OWNER TO postgres;
ALTER SEQUENCE public.users_id_seq OWNED BY public.users.id;
CREATE TABLE public.posts (
    id bigint NOT NULL,
    user_id bigint NOT NULL,
    title character varying(255),
    key integer,
    index integer,
    fulltext integer,
    exclude integer
);
CREATE TABLE archive.posts (id bigint NOT NULL);
CREATE TABLE IF NOT EXISTS public.tags (id serial PRIMARY KEY, name text UNIQUE, CONSTRAINT tags_name_check CHECK (name <> ''));
CREATE TABLE public.migrations (id integer NOT NULL, migration character varying(255) NOT NULL, batch integer NOT NULL);
ALTER TABLE ONLY public.users ALTER COLUMN id SET DEFAULT nextval('public.users_id_seq'::regclass);
ALTER TABLE ONLY public.users ALTER COLUMN missing SET DEFAULT nextval('x');
ALTER TABLE ONLY public.posts ALTER COLUMN title SET DEFAULT 'x';
ALTER TABLE ONLY public.posts ALTER COLUMN title SET STATISTICS 100;
ALTER TABLE public.posts ALTER COLUMN id OWNER TO x;
ALTER TABLE ONLY public.users
    ADD CONSTRAINT users_pkey PRIMARY KEY (id);
ALTER TABLE ONLY public.users
    ADD CONSTRAINT users_email_unique UNIQUE (email);
ALTER TABLE ONLY public.posts
    ADD CONSTRAINT posts_user_id_foreign FOREIGN KEY (user_id) REFERENCES public.users(id) ON DELETE CASCADE ON UPDATE SET NULL;
ALTER TABLE ONLY public.posts
    ADD CONSTRAINT posts_x_foreign FOREIGN KEY (user_id) REFERENCES public.users ON DELETE NO ACTION;
ALTER TABLE ONLY public.posts
    ADD CONSTRAINT posts_arch_foreign FOREIGN KEY (user_id) REFERENCES archive.posts(id);
ALTER TABLE ONLY public.posts
    ADD CONSTRAINT posts_bad FOREIGN KEY user_id REFERENCES;
ALTER TABLE ONLY public.posts
    ADD COLUMN extra integer;
ALTER TABLE ONLY public.posts
    DROP COLUMN title;
ALTER TABLE ONLY public.nonexistent
    ADD CONSTRAINT x PRIMARY KEY (id);
ALTER TABLE ONLY public.migrations
    ADD CONSTRAINT migrations_pkey PRIMARY KEY (id);
ALTER TABLE IF EXISTS ONLY public.posts ADD CONSTRAINT posts_title_unique UNIQUE (title);
ALTER TABLE ONLY public.posts ADD CONSTRAINT posts_ex EXCLUDE USING gist (id WITH =);
ALTER TABLE ONLY public.posts ADD CONSTRAINT;
ALTER TABLE ONLY public.posts ADD;
ALTER TABLE ONLY public.posts ADD FOREIGN KEY (user_id) REFERENCES users (id) ON UPDATE NO;
CREATE INDEX users_status_index ON public.users USING btree (status);
CREATE INDEX users_data_index ON public.users USING gin (data);
CREATE UNIQUE INDEX users_lower_email ON public.users USING btree (lower((email)::text));
CREATE INDEX IF NOT EXISTS posts_title_index ON ONLY public.posts (title DESC NULLS LAST, id);
CREATE INDEX archived ON archive.posts USING btree (id);
CREATE INDEX missing_table_idx ON public.nope USING btree (id);
CREATE INDEX bad_idx ON;
CREATE INDEX "Quoted Idx" ON public.posts USING BTREE (user_id);
CREATE INDEX users_hash ON public.users USING HASH (email);
CREATE VIEW public.v AS SELECT 1;
CREATE FUNCTION public.f() RETURNS trigger AS $$ BEGIN RETURN NEW; END; $$ LANGUAGE plpgsql;
COPY public.migrations (id, migration, batch) FROM stdin;
1	0001_01_01_000000_create_users_table	1
2	2024_01_01_000000_m0	1
3
\.
copy public.other (id) from STDIN;
x	y
\.
