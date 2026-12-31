package com.githubnext.projections.extractors.springroutes;

import com.githubnext.projections.extractor.Diagnostic;
import com.githubnext.projections.extractor.Extractor;
import com.githubnext.projections.extractor.ExtractorFailedException;
import com.githubnext.projections.extractor.Request;
import com.githubnext.projections.extractor.json.JsonNull;
import com.githubnext.projections.extractor.json.JsonString;
import com.githubnext.projections.extractor.json.JsonValue;
import com.githubnext.projections.extractors.spring.Include;
import com.githubnext.projections.extractors.spring.LaunchOptions;
import java.util.Objects;

/**
 * The definition's inputs. Only this class reads them.
 *
 * @param snapshot {@code inputs.snapshot}: the path of a saved extraction to read, relative to the project, in place of
 *     starting the application; or null
 * @param include {@code inputs.include}: whether to keep only the routes of controllers in the application's packages
 *     ({@link Include#APPLICATION}), or also those of Spring Boot and of libraries ({@link Include#ALL})
 * @param launch {@code inputs.project}, {@code build}, {@code mainClass}, {@code properties} and {@code profiles}: the
 *     application to start, and how
 */
public record SpringRoutesOptions(String snapshot, Include include, LaunchOptions launch) {
    private static final String SNAPSHOT =
            "inputs.snapshot isn't a file: set it to the path of a saved extraction, relative to the project";
    private static final String INCLUDE = "inputs.include isn't a selection of routes: set it to application or all";

    /**
     * The options as given.
     *
     * @param snapshot {@code inputs.snapshot}, or null
     * @param include {@code inputs.include}
     * @param launch the launch's inputs
     */
    public SpringRoutesOptions {
        Objects.requireNonNull(include, "include");
        Objects.requireNonNull(launch, "launch");
    }

    /**
     * The options of a definition without inputs.
     *
     * @return the options
     */
    public static SpringRoutesOptions defaults() {
        return new SpringRoutesOptions(null, Include.APPLICATION, LaunchOptions.defaults());
    }

    /**
     * The options of the definition that {@code request} runs. With a snapshot, the other inputs aren't read.
     *
     * @param request the request
     * @return the options
     * @throws ExtractorFailedException an input is invalid, saying which and how
     */
    public static SpringRoutesOptions read(Request request) {
        if (!request.inputs().containsKey("snapshot")) {
            return new SpringRoutesOptions(null, include(request.inputs().get("include")),
                    LaunchOptions.read(request, SpringRoutes.EXTRACTOR));
        } else if (request.inputs().get("snapshot") instanceof JsonString snapshot && !snapshot.value().isBlank()) {
            return new SpringRoutesOptions(snapshot.value(), Include.APPLICATION, LaunchOptions.defaults());
        }
        throw Extractor.fail(SNAPSHOT, Diagnostic.of("inputs.snapshot must be a nonempty string"));
    }

    private static Include include(JsonValue given) {
        if (given == null || given == JsonNull.NULL || given.equals(JsonString.of(Include.APPLICATION.value()))) {
            return Include.APPLICATION;
        } else if (given.equals(JsonString.of(Include.ALL.value()))) {
            return Include.ALL;
        }
        throw Extractor.fail(INCLUDE, Diagnostic.of("inputs.include must be application or all"));
    }

    /**
     * Fails when the run isn't trusted, unless a snapshot is read: starting the application runs the repository's code.
     */
    static void requireTrust(Request request) {
        if (!request.inputs().containsKey("snapshot")) {
            request.requireTrust();
        }
    }
}
