package projections.spring.routes;

/**
 * Why an application's routes can't be read, in one sentence on one line. It may quote the application's own exception,
 * and so a value from its configuration.
 */
public final class Failure extends Exception {
    private static final long serialVersionUID = 1L;

    Failure(String sentence, Throwable cause) {
        super(sentence.replaceAll("\\s*\\R\\s*", " "), cause);
    }
}
