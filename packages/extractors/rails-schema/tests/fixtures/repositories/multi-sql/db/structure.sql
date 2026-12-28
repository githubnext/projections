CREATE TABLE public.users (
    id bigint NOT NULL,
    email character varying NOT NULL
);
ALTER TABLE ONLY public.users
    ADD CONSTRAINT users_pkey PRIMARY KEY (id);
INSERT INTO "schema_migrations" (version) VALUES
('20240101000000');
