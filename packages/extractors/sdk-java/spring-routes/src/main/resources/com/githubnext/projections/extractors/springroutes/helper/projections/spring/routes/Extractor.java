package projections.spring.routes;

import java.io.IOException;
import projections.spring.launch.Launch;

/** spring-routes' helper: writes the routes of the application that the launch's arguments name on stdout, as JSON. */
public final class Extractor {
    private Extractor() {}

    public static void main(String[] args) throws IOException {
        Launch.main(args, options -> Json.write(StartedApplication.routes(options)));
    }
}
