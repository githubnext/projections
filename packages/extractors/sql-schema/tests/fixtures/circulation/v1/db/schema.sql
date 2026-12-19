-- A branch library's catalog (public) and its circulation desk (circulation, a schema of its own), whose checkouts
-- reference the catalog's books and patrons across the schema boundary.
CREATE SCHEMA circulation;

CREATE TYPE public.book_format AS ENUM ('print', 'ebook', 'audio');
CREATE TYPE circulation.checkout_state AS ENUM ('out', 'returned', 'lost');

CREATE TABLE public.authors (
    id serial PRIMARY KEY,
    name text NOT NULL,
    born_on date
);

CREATE TABLE public.books (
    id uuid PRIMARY KEY,
    title character varying(200) NOT NULL,
    format public.book_format NOT NULL,
    list_price double precision,
    published_at timestamp with time zone
);

CREATE TABLE public.book_authors (
    book_id uuid NOT NULL REFERENCES public.books (id),
    author_id integer NOT NULL REFERENCES public.authors (id),
    PRIMARY KEY (book_id, author_id)
);

CREATE TABLE public.patrons (
    id serial PRIMARY KEY,
    email text NOT NULL UNIQUE,
    joined_at timestamp without time zone NOT NULL
);

CREATE TABLE circulation.checkouts (
    id serial PRIMARY KEY,
    book_id uuid NOT NULL REFERENCES public.books (id),
    patron_id integer REFERENCES public.patrons (id) ON DELETE SET NULL,
    state circulation.checkout_state NOT NULL DEFAULT 'out',
    due_at timestamp with time zone NOT NULL
);
