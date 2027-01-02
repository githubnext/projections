package projections.spring.routes;

import java.io.IOException;
import projections.spring.launch.Launch;
import projections.spring.launch.MissingService;

/** spring-routes' helper: writes the routes of the application that the launch's arguments name on stdout, as JSON. */
public final class Extractor {
    private Extractor() {}

    public static void main(String[] args) throws IOException {
        Launch.main(args, Extractor::extract);
    }

    private static String extract(Launch.Options options) throws Launch.Failure {
        try {
            return Json.write(StartedApplication.routes(options));
        } catch (Launch.ContextFailure failed) {
            Throwable cause = failed.getCause();
            String missing = MissingService.limitation("spring-routes", failed.application().getName(), cause);
            if (missing == null) throw failed;
            throw new Launch.Failure(missing + " Spring's failure: " + Launch.describe(cause), cause);
        }
    }
}
