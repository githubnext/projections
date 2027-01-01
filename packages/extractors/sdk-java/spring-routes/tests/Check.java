import java.io.File;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.Future;
import java.util.concurrent.TimeUnit;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import java.util.stream.Stream;
import javax.tools.ToolProvider;

/**
 * Checks the route reader on real Spring Boot applications, with the JDK and Maven alone:
 *
 * <pre>java packages/extractors/sdk-java/spring-routes/tests/Check.java [version...]</pre>
 *
 * <p>For each version of Spring Boot, {@link #VERSIONS} if none is named, at the same time, it compiles the reader and
 * the applications in {@code fixtures/} against that version's jars, which Maven downloads if its local repository
 * doesn't have them, and runs the applications in JVMs of their own ({@code Probe.java}), where {@code Ports.java}
 * reports every port they bind. It exits with 1 when a check fails, and then keeps the applications' output.
 */
public final class Check {
    /**
     * Two older ones, the first of which leaves it to the reader to stop the web server; the two that
     * {@code spring-di}'s fixture is built with; and one that says an application has started only if it is running.
     */
    private static final List<String> VERSIONS = List.of("3.1.12", "3.4.5", "3.5.16", "4.1.2", "4.2.1");

    /**
     * The routes of the application in {@code fixtures/web}, in order, without the {@code com.example.} of its classes.
     * {@code Some.java:word} stands for the line of Some.java that ends with {@code // word}.
     */
    private static final String ROUTES = """
            GET  -> shop.HomeController.home() at HomeController.java:home
            GET / -> shop.HomeController.home() at HomeController.java:home
            GET /api/orders -> shop.OrdersController.list() at OrdersController.java:list
            ANY /api/orders/any -> shop.OrdersController.any() at OrdersController.java:any
            GET /api/orders/find -> shop.OrdersController.search() at OrdersController.java:search
            POST /api/orders/find -> shop.OrdersController.search() at OrdersController.java:search
            GET /api/orders/search -> shop.OrdersController.search() at OrdersController.java:search
            POST /api/orders/search -> shop.OrdersController.search() at OrdersController.java:search
            GET /api/orders/{id} -> shop.OrdersController.read(long) at OrdersController.java:read
            GET /api/orders/{id} params=[expand] -> shop.OrdersController.read(long, java.lang.String) at OrdersController.java:expand
            GET /cart -> catalog.CartController.cart() at CartController.java:cart
            GET /catalog -> catalog.CatalogController.catalog() at CatalogController.java:catalog
            GET /clock -> shop.Declared$ClockController.clock() at Declared.java:clock
            ANY /clock/proxy -> shop.Declared$ClockController.clock() at Declared.java:clock
            GET /conditions params=[!debug, mode=full, size!=0] headers=[!X-Old, X-Client, X-Level!=1, X-Region=eu] -> shop.ConditionsController.narrow() at ConditionsController.java:narrow
            GET /conditions produces=[application/json] params=[!debug] -> shop.ConditionsController.json() at ConditionsController.java:json
            GET /conditions produces=[application/xml] params=[!debug] -> shop.ConditionsController.xml() at ConditionsController.java:xml
            GET /conditions consumes=[text/plain] produces=[text/csv] params=[!debug] -> shop.ConditionsController.mediaHeaders() at ConditionsController.java:headers
            POST /conditions consumes=[!text/plain] produces=[!text/csv] params=[!debug] -> shop.ConditionsController.negated() at ConditionsController.java:negated
            POST /conditions consumes=[application/json, application/xml] params=[!debug] -> shop.ConditionsController.typed() at ConditionsController.java:typed
            GET /echo -> shop.Declared$EchoApi.echo() at Declared.java:null
            GET /eu -> shop.Conditional$Eu.eu() at Conditional.java:eu
            GET /invoices -> shop.InvoicesController.invoices() at InvoicesController.java:invoices
            GET /invoices/count -> shop.InvoicesController.count() from shop.InvoicesApi at InvoicesApi.java:count
            POST /mail -> shop.MailController.mail() at MailController.java:mail
            GET /ping -> shop.App.ping() at App.java:ping
            GET /reports -> shop.ReportsController.reports() at ReportsController.java:reports
            GET /reports/daily -> shop.HomeController.daily() at HomeController.java:daily
            GET /tenant custom=shop.TenantRoutes$Tenant zone -> shop.TenantRoutes$Guest.tenant() from shop.TenantRoutes$Inherited at TenantRoutes.java:tenant
            GET /tenant custom=shop.TenantRoutes$Condition&shop.TenantRoutes$Tenant shop.TenantRoutes$Condition&tenant@123 -> shop.TenantRoutes$Handler.tenant() from shop.TenantRoutes$Inherited at TenantRoutes.java:tenant
            GET /tenant custom=shop.TenantRoutes$Condition&shop.TenantRoutes$Tenant shop.TenantRoutes$Condition&tenant@456 -> shop.TenantRoutes$Handler.tenant() from shop.TenantRoutes$Inherited at TenantRoutes.java:tenant
            GET /tenant custom=shop.TenantRoutes$Condition -> shop.TenantRoutes$Handler.tenant() from shop.TenantRoutes$Inherited at TenantRoutes.java:tenant
            GET /tenant custom=shop.TenantRoutes$Condition -> shop.TenantRoutes$Handler.tenant() from shop.TenantRoutes$Inherited at TenantRoutes.java:tenant
            GET /tenant custom=shop.TenantRoutes$Styled [TenantRoutes.Styled] -> shop.TenantRoutes$Handler.tenant() from shop.TenantRoutes$Inherited at TenantRoutes.java:tenant
            GET /tenant custom=shop.TenantRoutes$Tenant shop.TenantRoutes$$Lambda -> shop.TenantRoutes$Handler.tenant() from shop.TenantRoutes$Inherited at TenantRoutes.java:tenant
            GET /tenant custom=shop.TenantRoutes$Tenant tenant alice@abc.example -> shop.TenantRoutes$Handler.tenant() from shop.TenantRoutes$Inherited at TenantRoutes.java:tenant
            GET /tenant -> shop.TenantRoutes$Handler.tenant() from shop.TenantRoutes$Inherited at TenantRoutes.java:tenant
            DELETE /users/{key} -> shop.UsersController.delete(java.lang.Long) at UsersController.java:delete
            GET /users/{key} -> shop.UsersController.get(java.lang.Object) from shop.CrudController at CrudController.java:get
            """;

    /** What {@code fixtures/web-4} adds to the application, for Spring Boot 4 alone. */
    private static final String VERSIONED_ROUTES = """
            GET /versions version=1.1 -> shop.VersionsController.exact() at VersionsController.java:exact
            GET /versions version=1.2+ -> shop.VersionsController.baseline() at VersionsController.java:baseline
            GET /versions -> shop.VersionsController.unversioned() at VersionsController.java:unversioned
            """;

    /** The routes outside the application's packages, without handlers: Actuator's, Spring Boot's and a library's. */
    private static final String ACTUATOR_ROUTES = """
            GET /actuator produces=[application/json, application/vnd.spring-boot.actuator.v2+json, application/vnd.spring-boot.actuator.v3+json]
            GET /actuator/health produces=[application/json, application/vnd.spring-boot.actuator.v2+json, application/vnd.spring-boot.actuator.v3+json]
            GET /actuator/health/** produces=[application/json, application/vnd.spring-boot.actuator.v2+json, application/vnd.spring-boot.actuator.v3+json]
            """;
    private static final String OTHER_ROUTES = """
            ANY /error
            ANY /error produces=[text/html]
            GET /library/status
            """;

    private static final String NO_HANDLER_MAPPING = "The application has no Spring MVC handler mapping: it is"
            + " reactive, it isn't a web application, another framework serves its routes, or its main method starts"
            + " another application first";

    private static final String PAGE = "GET /page -> mains.Mains$PageController.page() at Mains.java:page";

    /** What each of the other main classes shows: its routes, or why there are none. */
    private static final String MAINS = """
            mains.Mains$Bootstrapped: %1$s
            mains.Mains$NotWeb: %2$s
            mains.Mains$ParentAndChild: %2$s
            mains.Mains$ByHand: other ANY /lambda -> mains.Mains.getObject() from org.springframework.beans.factory.ObjectFactory at ObjectFactory.java:null
            mains.Mains$ByHand: other ANY /newer -> catalog.CartController.cart() at null:null
            mains.Mains$ByHand: other %1$s
            Unpackaged: other GET /unpackaged -> Unpackaged.unpackaged() at Unpackaged.java:unpackaged
            mains.Mains$Retrying: %1$s
            mains.Mains$Interrupted: %1$s
            mains.Mains$FallingBack: %1$s
            mains.Mains$Exiting: %1$s
            mains.Mains$Unclosable: %1$s
            mains.Mains$Locked: %1$s
            mains.Mains$Broken: Spring could not build mains.Mains$Broken's application context: %3$s
            mains.Mains$Lazy: Spring could not build mains.Mains$Lazy's application context: %3$s
            mains.Mains$Discreet: Spring could not build mains.Mains$Discreet's application context: %3$s
            mains.Mains$Unlucky: Spring could not build mains.Mains$Unlucky's application context: java.lang.ExceptionInInitializerError: For input string: "none"
            mains.Mains$Silent: mains.Mains$Silent.main %4$s
            mains.Mains$Threaded: mains.Mains$Threaded.main %4$s
            mains.Mains$Augmented: mains.Mains$Augmented.main %4$s
            shoplib.StatusController: shoplib.StatusController has no public static main(String[]) method
            """.formatted(PAGE, NO_HANDLER_MAPPING,
            "Error creating bean with name 'prices' defined in mains.Mains$Broken: Failed to instantiate"
                    + " [java.lang.Object]: Factory method 'prices' threw exception with message: The price list is"
                    + " missing: prices.csv",
            "ran no SpringApplication that can be read: it runs none, or runs one on another thread or with"
                    + " SpringApplication.from; set inputs.mainClass to the class whose main method runs the application");

    /** The sources of the launch that the reader runs an application with, which spring-di's library has. */
    private static final String LAUNCH =
            "../../spring/src/main/resources/com/githubnext/projections/extractors/spring/launch";

    private record Run(List<String> output, String log) {
        /** The routes in the application's packages. */
        List<String> application() {
            return output.stream().filter(line -> !line.startsWith("other ")).toList();
        }

        /** The other routes, without their handlers. */
        List<String> others() {
            return output.stream().filter(line -> line.startsWith("other "))
                    .map(line -> line.substring("other ".length(), line.indexOf(" -> "))).toList();
        }

        /** What the main classes show, without Spring's own routes and the library's. */
        List<String> mains() {
            return output.stream()
                    .filter(line -> !line.matches(".*: other .* -> (org\\.springframework|shoplib)\\..*")).toList();
        }

        long ports() {
            return log.lines().filter(line -> line.startsWith("PORT")).count();
        }
    }

    private final Path tests;
    private final Path work;
    private final String version;
    private final List<String> failures = new ArrayList<>();
    private int checks;

    private Check(Path tests, Path work, String version) {
        this.tests = tests;
        this.work = work;
        this.version = version;
    }

    public static void main(String[] args) throws Exception {
        Path tests = Path.of(Check.class.getProtectionDomain().getCodeSource().getLocation().toURI()).getParent();
        Path work = Files.createTempDirectory("spring-routes-check");
        List<String> versions = args.length == 0 ? VERSIONS : List.of(args);
        writeClasspaths(work, versions);
        ExecutorService threads = Executors.newFixedThreadPool(versions.size());
        List<Future<Check>> running = new ArrayList<>();
        for (String version : versions) {
            Check check = new Check(tests, work, version);
            running.add(threads.submit(() -> {
                check.run();
                return check;
            }));
        }
        threads.shutdown();
        boolean passed = true;
        for (Future<Check> each : running) {
            Check check = each.get();
            check.failures.forEach(System.out::println);
            System.out.printf("Spring Boot %s on Java %s: %d of %d checks passed%n", check.version,
                    System.getProperty("java.version"), check.checks - check.failures.size(), check.checks);
            passed &= check.failures.isEmpty();
        }
        if (passed) {
            try (Stream<Path> files = Files.walk(work)) {
                files.sorted(Comparator.reverseOrder()).map(Path::toFile).forEach(File::delete);
            }
        } else {
            System.out.println("What the applications wrote is in " + work);
        }
        System.exit(passed ? 0 : 1);
    }

    private void run() throws Exception {
        boolean actuator = !version.equals("3.4.5");
        boolean four = version.startsWith("4.");
        compile("web", four ? List.of("web", "web-4") : List.of("web"));
        compile("webflux", List.of("webflux"));
        compile("plain", List.of("plain"));
        List<String> routes = located(four ? ROUTES + VERSIONED_ROUTES : ROUTES);

        Run shop = probe("web", "routes", "spring.profiles.active=eu", "shop.reports=/reports", "server.port=0",
                "management.server.port=0", "com.example.shop.App");
        expect("the application's routes", routes, shop.application());
        expect("the others, without Actuator's on its own port", OTHER_ROUTES.lines().toList(), shop.others());
        expect("no port, though it and its management server are given theirs", 0L, shop.ports());
        expect("no runner", false, shop.log.contains("RUNNER"));
        expect("no change to a database", false, shop.log.contains("DATABASE"));

        Run control = probe("web", "control", "server.port=0", "management.server.port=0", "server.address=127.0.0.1",
                "management.server.address=127.0.0.1", "spring.devtools.restart.enabled=false", "com.example.shop.App");
        expect("control: the application alone opens its ports", actuator ? 2L : 1L, control.ports());
        expect("control: the application alone runs its runner", true, control.log.contains("RUNNER"));
        expect("control: the application alone starts its lifecycle beans", true, control.log.contains("LIFECYCLE"));
        expect("control: the application alone changes its database", true, control.log.contains("DATABASE"));

        // 8081 is the application's own port, too.
        Run reversed = probe("web", "routes", "spring.profiles.active=eu", "shop.reports=/reports",
                "shop.reversed=true", "management.server.port=8081", "com.example.shop.App");
        expect("controllers registered in reverse: the same routes, in the same order", routes, reversed.application());
        expect("the others, with Actuator's on the application's port", (actuator ? ACTUATOR_ROUTES + OTHER_ROUTES
                : OTHER_ROUTES).lines().toList(), reversed.others());
        expect("no port, though it is told which", 0L, reversed.ports());

        Run mains = probe("web", "mains", "server.port=0", "com.example.mains.Mains$Bootstrapped",
                "com.example.mains.Mains$NotWeb", "com.example.mains.Mains$ParentAndChild",
                "com.example.mains.Mains$ByHand", "Unpackaged", "com.example.mains.Mains$Retrying",
                "com.example.mains.Mains$Interrupted", "com.example.mains.Mains$FallingBack",
                "com.example.mains.Mains$Exiting", "com.example.mains.Mains$Unclosable",
                "com.example.mains.Mains$Locked", "com.example.mains.Mains$Broken",
                "com.example.mains.Mains$Lazy", "com.example.mains.Mains$Discreet",
                "com.example.mains.Mains$Unlucky", "com.example.mains.Mains$Silent",
                "com.example.mains.Mains$Threaded", "com.example.mains.Mains$Augmented",
                "com.example.shoplib.StatusController");
        expect("other main classes", located(MAINS), mains.mains());
        expect("other main classes: no port", 0L, mains.ports());
        expect("the application that needs its main method's lock closes", true, mains.log.contains("CLOSED"));

        expect("the caller's properties win", located(PAGE), probe("web", "routes",
                "spring.main.lazy-initialization=true", "com.example.mains.Mains$Broken").application());
        expect("an application that never closes", located("mains.Mains$Endless: " + PAGE),
                probe("web", "mains", "com.example.mains.Mains$Endless").mains());

        String written = java("web", 0, "projections.spring.routes.Extractor", "--main-class",
                "com.example.mains.Mains$Bootstrapped", "--classes", module(work, "web", version).resolve("classes")
                        .toString()).output.toString();
        expect("the helper writes the application's route, whose class its project compiled", true,
                written.matches(".*\"path\":\"/page\"[^{}]*\"inProject\":true.*"));
        expect("the helper writes Spring Boot's route, whose class it didn't", true,
                written.matches(".*\"path\":\"/error\"[^{}]*\"inProject\":false.*"));
        expect("an application that needs a service: what to set", true, java("web", 1,
                "projections.spring.routes.Extractor", "--main-class", "com.example.mains.Mains$Offline")
                .log.contains("spring-routes starts the application without its services"));

        expect("a WebFlux application", List.of(NO_HANDLER_MAPPING),
                probe("webflux", "routes", "com.example.reactive.App").output);
        expect("an application without the web", List.of(NO_HANDLER_MAPPING),
                probe("plain", "routes", "com.example.tool.App").output);
    }

    private void expect(String name, Object expected, Object actual) {
        checks++;
        if (expected.equals(actual)) return;
        StringBuilder failure = new StringBuilder("Spring Boot " + version + " FAILED: " + name);
        if (expected instanceof List<?> before && actual instanceof List<?> after) {
            before.stream().filter(line -> !after.contains(line))
                    .forEach(line -> failure.append("\n  missing: " + line));
            after.stream().filter(line -> !before.contains(line))
                    .forEach(line -> failure.append("\n  unexpected: " + line));
            if (Set.copyOf(before).equals(Set.copyOf(after))) failure.append("\n  another order, or lines repeated");
        } else {
            failure.append("\n  expected " + expected + ", not " + actual);
        }
        failures.add(failure.toString());
    }

    /** The lines of {@code expected}, with the numbers of the lines they name. */
    private List<String> located(String expected) throws IOException {
        Pattern marker = Pattern.compile("// (\\w+)$");
        Map<String, String> locations = new HashMap<>();
        for (Path file : files(tests.resolve("fixtures"))) {
            String name = file.getFileName() + ":";
            List<String> lines = Files.readAllLines(file);
            for (int index = 0; index < lines.size(); index++) {
                Matcher marked = marker.matcher(lines.get(index));
                if (marked.find()) locations.put(name + marked.group(1), name + (index + 1));
            }
        }
        return expected.lines().map(line -> {
            String location = line.substring(line.lastIndexOf(' ') + 1);
            return line.replace(location, locations.getOrDefault(location, location));
        }).toList();
    }

    /** Compiles the launch, then the reader, the probe and {@code fixtures}, for a {@code kind} of application. */
    private void compile(String kind, List<String> fixtures) throws IOException {
        Path classes = Files.createDirectory(module(work, kind, version).resolve("classes"));
        compile(kind, classes, files(tests.resolve(LAUNCH)));
        List<Path> sources = new ArrayList<>(files(tests.resolveSibling("src/main/resources")));
        sources.add(tests.resolve("Probe.java"));
        sources.add(tests.resolve("Ports.java"));
        for (String fixture : fixtures) {
            Path root = tests.resolve("fixtures").resolve(fixture);
            for (Path file : files(root)) {
                if (file.toString().endsWith(".java")) {
                    sources.add(file);
                } else {
                    Path copy = classes.resolve(root.relativize(file));
                    Files.createDirectories(copy.getParent());
                    Files.copy(file, copy);
                }
            }
        }
        compile(kind, classes, sources, "-Xlint:all", "-Werror");
    }

    /** Compiles {@code sources} against the jars of a {@code kind} of application, and the classes before them. */
    private void compile(String kind, Path classes, List<Path> sources, String... options) throws IOException {
        List<String> arguments = new ArrayList<>(List.of("--release", "17", "-encoding", "UTF-8", "-proc:none",
                "-d", classes.toString(), "-cp", classes + File.pathSeparator + classpath(kind)));
        arguments.addAll(List.of(options));
        sources.forEach(source -> arguments.add(source.toString()));
        if (ToolProvider.getSystemJavaCompiler().run(null, null, null, arguments.toArray(String[]::new)) != 0) {
            throw new IllegalStateException("The " + kind + " application doesn't compile on Spring Boot " + version);
        }
    }

    /** Runs {@code Probe} with {@code arguments} on a {@code kind} of application. */
    private Run probe(String kind, String... arguments) throws Exception {
        return java(kind, 0, "Probe", arguments);
    }

    /** Runs {@code main} on a {@code kind} of application, in a JVM that must end by itself, with {@code status}. */
    private Run java(String kind, int status, String main, String... arguments) throws Exception {
        Path directory = Files.createTempDirectory(module(work, kind, version), arguments[0]);
        Path output = directory.resolve("output");
        Path log = directory.resolve("log");
        String java = Path.of(System.getProperty("java.home"), "bin", "java").toString();
        List<String> command = new ArrayList<>(List.of(java, "-XX:TieredStopAtLevel=1", "-XX:+UseSerialGC",
                "--add-exports", "java.base/sun.nio.ch=ALL-UNNAMED", "-Djava.nio.channels.spi.SelectorProvider=Ports",
                "-cp", module(work, kind, version).resolve("classes") + File.pathSeparator + classpath(kind), main));
        command.addAll(List.of(arguments));
        Process process = new ProcessBuilder(command)
                .redirectOutput(output.toFile()).redirectError(log.toFile()).start();
        if (!process.waitFor(2, TimeUnit.MINUTES)) process.destroyForcibly().waitFor();
        expect(String.join(" ", arguments) + " ends by itself, with " + status, status, process.exitValue());
        return new Run(Files.readString(output).replace("com.example.", "").lines().toList(), Files.readString(log));
    }

    /** Has Maven write the classpath of each kind of application, on each version, next to its pom. */
    private static void writeClasspaths(Path work, List<String> versions) throws Exception {
        List<String> modules = new ArrayList<>();
        for (String version : versions) {
            // On 3.4.5 DevTools takes Actuator's place. It restarts an application on another thread.
            writePom(work, "web", version, modules, dependency("spring-boot-starter-web", ""), version.equals("3.4.5")
                    ? dependency("spring-boot-devtools", "<version>3.4.1</version>")
                    : dependency("spring-boot-starter-actuator", ""));
            writePom(work, "webflux", version, modules, dependency("spring-boot-starter-webflux", ""));
            writePom(work, "plain", version, modules, dependency("spring-boot-starter", ""));
        }
        Files.writeString(work.resolve("pom.xml"), """
                <project>
                  <modelVersion>4.0.0</modelVersion>
                  <groupId>com.example</groupId>
                  <artifactId>applications</artifactId>
                  <version>1</version>
                  <packaging>pom</packaging>
                  <modules>%s</modules>
                </project>
                """.formatted(String.join("", modules)));
        int status = new ProcessBuilder("mvn", "--quiet", "--threads", "4", "-Dmdep.outputFile=classpath",
                "org.apache.maven.plugins:maven-dependency-plugin:3.8.1:build-classpath")
                .directory(work.toFile()).inheritIO().start().waitFor();
        if (status != 0) throw new IllegalStateException("Maven can't resolve the applications' jars");
    }

    private static void writePom(Path work, String kind, String version, List<String> modules, String... dependencies)
            throws IOException {
        Path module = Files.createDirectory(module(work, kind, version));
        Files.writeString(module.resolve("pom.xml"), """
                <project>
                  <modelVersion>4.0.0</modelVersion>
                  <parent>
                    <groupId>org.springframework.boot</groupId>
                    <artifactId>spring-boot-starter-parent</artifactId>
                    <version>%s</version>
                    <relativePath/>
                  </parent>
                  <groupId>com.example</groupId>
                  <artifactId>%s</artifactId>
                  <version>1</version>
                  <dependencies>%s</dependencies>
                </project>
                """.formatted(version, module.getFileName(), String.join("", dependencies)));
        modules.add("<module>" + module.getFileName() + "</module>");
    }

    private static String dependency(String artifact, String version) {
        return "<dependency><groupId>org.springframework.boot</groupId><artifactId>" + artifact + "</artifactId>"
                + version + "</dependency>";
    }

    private static Path module(Path work, String kind, String version) {
        return work.resolve(kind + "-" + version);
    }

    private String classpath(String kind) throws IOException {
        return Files.readString(module(work, kind, version).resolve("classpath"));
    }

    private static List<Path> files(Path directory) throws IOException {
        try (Stream<Path> files = Files.walk(directory)) {
            return files.filter(Files::isRegularFile).toList();
        }
    }
}
