SET statement_timeout = 0;
CREATE FUNCTION public.touch() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN NEW.updated_at := now(); RETURN NEW; END; $$;
CREATE TABLE public.authors (id integer NOT NULL, name text NOT NULL);
CREATE SEQUENCE public.authors_id_seq AS integer START WITH 1;
ALTER SEQUENCE public.authors_id_seq OWNED BY public.authors.id;
ALTER TABLE ONLY public.authors ALTER COLUMN id SET DEFAULT nextval('public.authors_id_seq'::regclass);
CREATE TABLE public.books (
    id bigint NOT NULL,
    author_id integer,
    editor_id integer,
    isbn character varying(13),
    serial_number bigint NOT NULL,
    title text,
    published_on date DEFAULT ('now'::text)::date
);
ALTER TABLE ONLY public.books ALTER COLUMN serial_number SET DEFAULT nextval('public.books_serial_number_seq'::regclass);
ALTER TABLE ONLY public.authors ADD CONSTRAINT authors_pkey PRIMARY KEY (id);
ALTER TABLE ONLY public.books ADD CONSTRAINT books_pkey PRIMARY KEY (id);
ALTER TABLE ONLY public.books ADD CONSTRAINT books_isbn_unique UNIQUE (isbn);
CREATE INDEX index_books_on_title ON public.books USING btree (title text_pattern_ops) INCLUDE (isbn) WHERE (title IS NOT NULL);
CREATE TRIGGER books_touch BEFORE UPDATE ON public.books FOR EACH ROW EXECUTE FUNCTION public.touch();
ALTER TABLE public.books ENABLE ROW LEVEL SECURITY;
ALTER TABLE ONLY public.books
    ADD CONSTRAINT fk_rails_0a1b2c3d4e FOREIGN KEY (author_id) REFERENCES public.authors(id) ON DELETE SET NULL ON UPDATE CASCADE NOT VALID;
ALTER TABLE ONLY public.books
    ADD CONSTRAINT books_editor_fk FOREIGN KEY (editor_id) REFERENCES public.authors(id) DEFERRABLE INITIALLY DEFERRED;
COMMENT ON COLUMN public.books.isbn IS 'ISBN-13';
CREATE VIEW public.prolific_authors AS
 SELECT authors.id,
    count(*) AS books
   FROM (public.authors
     JOIN public.books ON ((books.author_id = authors.id)))
  GROUP BY authors.id;
CREATE MATERIALIZED VIEW public.titles AS
 SELECT books.title
   FROM public.books
  WITH NO DATA;
INSERT INTO "schema_migrations" (version) VALUES
('20240102000000'),
('20231231000000');
