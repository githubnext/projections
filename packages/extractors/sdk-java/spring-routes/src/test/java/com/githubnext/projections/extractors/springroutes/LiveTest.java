package com.githubnext.projections.extractors.springroutes;

import static com.githubnext.projections.extractor.TestRunner.assertEqual;

import com.githubnext.projections.extractor.TestRunner.Test;
import com.githubnext.projections.extractor.json.Json;
import com.githubnext.projections.extractor.json.JsonBoolean;
import com.githubnext.projections.extractor.json.JsonObject;
import com.githubnext.projections.extractors.spring.LiveRuns;
import java.io.File;
import java.nio.file.Path;

/**
 * The built-in as a process, from the request to the extraction, with shell scripts in place of Maven and the JDK's
 * tools. {@code tests/Check.java} runs the helper itself, with Spring Boot.
 */
public final class LiveTest {
    /** The built-in's program. */
    public static final class Program {
        private Program() {}

        public static void main(String[] args) {
            SpringRoutes.run(SpringRoutes::defaults);
        }
    }

    private static JsonObject file(String content) {
        return new JsonObject().with("content", content);
    }

    private static JsonObject script(String content) {
        return file("#!/bin/sh\n" + content).with("executable", JsonBoolean.TRUE);
    }

    @Test
    void theRoutesOfTheStartedApplicationAreDrawnWithWhereTheRevisionDeclaresThem() throws Exception {
        if (File.separatorChar == '\\') {
            return;
        }
        String route = "{\"method\":\"GET\",\"path\":\"/orders\",\"consumes\":[],\"produces\":[],\"params\":[],"
                + "\"headers\":[],\"version\":null,\"customCondition\":null,\"handlerClass\":\"com.example.Orders\","
                + "\"handlerMethod\":\"list\",\"parameterTypes\":[],\"declaringClass\":\"com.example.Orders\","
                + "\"sourceFile\":\"Orders.java\",\"line\":7,\"inProject\":true,\"application\":true}";
        Path root = LiveRuns.directory("spring-routes-live");
        LiveRuns.write(new JsonObject()
                .with("shop/pom.xml", file("<project/>"))
                .with("shop/src/main/java/com/example/Orders.java", file("package com.example;"))
                .with("shop/target/com/example/README", file(""))
                .with("billing/src/main/java/com/example/Orders.java", file("package com.example;"))
                .with("shop/old/pom.xml", file("<project/>"))
                .with("shop/old/src/main/java/com/example/Orders.java", file("package com.example;"))
                // The build copies the source, as one that generates or filters sources does.
                .with("mvnw", script("""
                        for argument in "$@"; do
                          case "$argument" in
                            -Dmdep.outputFile=*) printf /deps/spring-webmvc.jar > "${argument#-Dmdep.outputFile=}" ;;
                          esac
                        done
                        printf 'package com.example;' > "${0%/*}/shop/target/com/example/Orders.java"
                        """))
                .with("bin/javac", script("exit 0"))
                // Its arguments are in a file.
                .with("bin/java", script("""
                        while read -r argument; do
                          case "$argument" in *projections.spring.routes.Extractor*) printf %s '[""" + route + """
                        ]' ;; esac
                        done < "${1#@}"
                        """)), root);
        JsonObject written = (JsonObject) Json.parse(
                LiveRuns.run(Program.class, new JsonObject().with("project", "shop"), root, root.resolve("bin"), null));
        assertEqual("present", written.string("presence"));
        assertEqual(1, written.array("entities").size());
        JsonObject drawn = (JsonObject) written.array("entities").get(0);
        assertEqual("route:/orders GET", drawn.string("id"));
        assertEqual(Json.parse("[{\"kind\":\"spring-routes\",\"source\":\"shop/src/main/java/com/example/Orders.java\","
                + "\"location\":{\"line\":7}}]"), drawn.get("evidence"));
        LiveRuns.remove(root);
    }
}
