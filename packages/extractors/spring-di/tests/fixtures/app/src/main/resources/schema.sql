-- Spring Boot runs this script against the embedded database when the application starts. spring-di must not: the
-- table doesn't exist, so running it fails the application context.
INSERT INTO extraction_must_not_run_scripts VALUES (1);
