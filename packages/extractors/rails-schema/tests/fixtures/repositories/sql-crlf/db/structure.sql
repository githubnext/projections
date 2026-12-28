SET statement_timeout = 0;
CREATE TABLE public.items (
    id bigint NOT NULL,
    name text DEFAULT 'x'::text
);
ALTER TABLE ONLY public.items
    ADD CONSTRAINT items_pkey PRIMARY KEY (id);
INSERT INTO "schema_migrations" (version) VALUES
('20240101000000');
