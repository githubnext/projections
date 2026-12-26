package projections.spring.routes;

import java.lang.reflect.Method;
import java.time.Duration;
import java.util.Arrays;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.CompletionException;
import java.util.concurrent.TimeUnit;
import org.springframework.beans.BeanWrapper;
import org.springframework.beans.PropertyAccessorFactory;
import org.springframework.beans.factory.config.InstantiationAwareBeanPostProcessor;
import org.springframework.beans.factory.support.MergedBeanDefinitionPostProcessor;
import org.springframework.beans.factory.support.RootBeanDefinition;
import org.springframework.boot.SpringApplication;
import org.springframework.boot.SpringApplicationHook;
import org.springframework.boot.SpringApplicationRunListener;
import org.springframework.boot.context.event.ApplicationEnvironmentPreparedEvent;
import org.springframework.context.ApplicationListener;
import org.springframework.context.ConfigurableApplicationContext;
import org.springframework.context.Lifecycle;
import org.springframework.context.LifecycleProcessor;
import org.springframework.context.support.AbstractApplicationContext;
import org.springframework.core.Ordered;
import org.springframework.core.env.MapPropertySource;

/**
 * Starts an application to read its routes, the way spring-di's helper does: its own main method runs under a
 * {@link SpringApplicationHook}, which holds the run once the context is started and before any runner is called. A
 * route that only a runner registers isn't read.
 *
 * <p>The application keeps its own {@code spring.main.web-application-type}, which with Spring MVC is {@code servlet}.
 * Forced to that, an application that isn't a web application would show routes that it never serves.
 *
 * <p>No port opens, not even for a moment. {@code server.port=-1} can't promise that: Tomcat still binds a random port
 * as it starts, a management server or a second connector binds its own, and an application that uses the port itself
 * may not start with that one. So a {@link LifecycleProcessor} that starts nothing takes the place of Spring's, or of
 * the application's own, and Spring starts no web server, no management server and no message listener. Two kinds of
 * route are lost with them:
 *
 * <ul>
 *   <li>those that a {@code Lifecycle} bean registers when it is started;
 *   <li>Actuator's endpoints, when {@code management.server.port} is set to another port than the application's.
 * </ul>
 *
 * <p>There are two exceptions. Tomcat opens 8080 when it is asked for its port before the next bean is created, as a
 * thread that waits for it may do. Spring Boot before 3.2.1 opens the port of a connector that the application adds.
 *
 * <p>Flyway's migrations, Liquibase's changelogs and Spring Boot's SQL scripts don't run either. As in spring-di, the
 * beans that run them are created, but not initialized.
 *
 * <p>All else that comes before the runners does happen. Beans are created, a lazy application's too, and one that
 * opens a port itself, or writes to a database, still does; listeners of the context's events are called;
 * {@code @Scheduled} tasks begin.
 *
 * <p>Only the first {@link SpringApplication} to start is read, and not the web child of another. One that the main
 * method runs on another thread, inside the start of the first, or with {@code SpringApplication.from}, is out of
 * reach: it starts as usual, with its ports and its runners.
 *
 * <p>The main method gets control back only when a start fails. It may then run the application again, and that run is
 * read. It may also call {@code System.exit}, which ends this JVM, and then only the application's log says why.
 */
public final class StartedApplication {
    /** How long the application may take to close, in seconds, before its routes are returned all the same. */
    private static final long CLOSE_SECONDS = 10;

    private StartedApplication() {}

    /**
     * Starts the application, reads its routes and closes it. Nothing here limits how long the start may take, so the
     * caller must, by ending this JVM, as {@code execution.timeoutMs} does for an extractor. It must end the JVM
     * afterwards too: the application may leave threads that keep it alive.
     *
     * @param application the class whose main method runs the application
     * @param properties properties to start it with. They win over the application's own, the main method's arguments
     *     included, unless a bean puts others before them. They are system properties as well, so this JVM should run
     *     nothing else. Those that spring-di starts every application with belong here too: only they turn off Docker
     *     Compose, Hibernate's schema management and the creation of Kafka's topics
     * @return the routes, as {@link RouteReader#read} returns them
     * @throws Failure when the application doesn't start, or {@link RouteReader#read} can't read it
     */
    public static List<Route> routes(Class<?> application, Map<String, String> properties) throws Failure {
        Method main;
        try {
            main = application.getMethod("main", String[].class);
        } catch (NoSuchMethodException error) {
            throw new Failure(application.getName() + " has no public static main(String[]) method", error);
        }
        main.setAccessible(true); // Its class need not be public.
        System.setProperty("spring.devtools.restart.enabled", "false"); // A restart runs on another thread.
        properties.forEach(System::setProperty);
        Map<String, Object> settings = new HashMap<>(properties);
        settings.putIfAbsent("spring.main.lazy-initialization", "false"); // A bean may map a route as it is created.
        settings.putIfAbsent("spring.main.register-shutdown-hook", "false"); // It would wait for a close without end.
        FirstRun run = new FirstRun(settings);
        // Named as java names it: Spring blocks the application's own threads when their names are like this one's.
        Thread thread = new Thread(() -> {
            try {
                SpringApplication.withHook(run, () -> main.invoke(null, (Object) new String[0]));
            } catch (Throwable error) { // An Error too: the main method's class may fail to initialize.
                if (run.failure == null) run.failure = error;
            }
            run.routes.complete(null);
            run.closed.complete(null);
        }, "main");
        thread.setDaemon(true);
        thread.start();
        List<Route> routes;
        try {
            routes = run.routes.join();
        } catch (CompletionException error) {
            throw (Failure) error.getCause();
        } finally {
            run.closed.completeOnTimeout(null, CLOSE_SECONDS, TimeUnit.SECONDS).join();
        }
        if (routes != null) {
            return routes;
        } else if (run.failure != null) {
            throw new Failure("Spring could not start " + application.getName() + ": " + describe(run.failure),
                    run.failure);
        } else {
            throw new Failure(application.getName() + ".main ran no SpringApplication that can be read: it runs none,"
                    + " or runs one on another thread or with SpringApplication.from", null);
        }
    }

    /** The messages of a failure and its causes, each said once, with the last one's class. */
    private static String describe(Throwable failure) {
        StringBuilder text = new StringBuilder();
        for (Throwable cause = failure; cause != null; cause = cause.getCause()) {
            String type = cause.getCause() == null ? cause.getClass().getName() : null;
            for (String part : Arrays.asList(type, cause.getMessage())) {
                if (part != null && text.indexOf(part) < 0) text.append(text.isEmpty() ? "" : ": ").append(part);
            }
        }
        return text.toString();
    }

    /**
     * Listens to the first application that runs, or to the next one when that fails. An application that runs inside
     * its start, such as Spring Cloud's bootstrap context, is left alone.
     */
    private static final class FirstRun implements SpringApplicationHook, SpringApplicationRunListener {
        private final CompletableFuture<List<Route>> routes = new CompletableFuture<>();
        private final CompletableFuture<Void> closed = new CompletableFuture<>();
        private final MapPropertySource properties;
        private Throwable failure;

        private FirstRun(Map<String, Object> properties) {
            this.properties = new MapPropertySource("projections", properties);
        }

        @Override
        public SpringApplicationRunListener getRunListener(SpringApplication application) {
            if (insideAnotherRun()) return null;
            // Before Spring Boot reads the configuration files, as a property may name a profile. Then once more after
            // every other listener, as one may put its own first, and Spring Boot reads spring.main's right after. By
            // environmentPrepared the files are read, and its signature differs between Spring Boot 3 and 4.
            application.addListeners(new PropertiesFirst(properties, Ordered.HIGHEST_PRECEDENCE),
                    new PropertiesFirst(properties, Ordered.LOWEST_PRECEDENCE));
            return this;
        }

        /**
         * Counts the runs on the stack, as Spring Boot doesn't always say in time that one is over. It never calls
         * {@link #failed} for a run that a listener stops as it starts, and calls it only after the listeners of
         * {@code ApplicationFailedEvent}, one of which may run the application again.
         */
        private static boolean insideAnotherRun() {
            return StackWalker.getInstance(StackWalker.Option.RETAIN_CLASS_REFERENCE).walk(frames -> frames
                    .filter(frame -> frame.getDeclaringClass() == SpringApplication.class)
                    .mapToInt(frame -> switch (frame.getMethodName()) {
                        case "run" -> frame.getMethodType().parameterCount() == 1 ? 1 : 0; // Not the static ones.
                        case "handleRunFailure" -> -1; // The run that called it is over.
                        default -> 0;
                    }).sum()) > 1;
        }

        @Override
        public void contextLoaded(ConfigurableApplicationContext loaded) {
            // Again: an initializer of the application's, or a listener, may have put its own first since.
            loaded.getEnvironment().getPropertySources().addFirst(properties);
            loaded.getBeanFactory().addBeanPostProcessor(new DatabasesUntouched());
            loaded.getBeanFactory().addBeanPostProcessor(new PortsClosed(loaded));
            // Registered right away, it would give way to a bean definition of that name. Once this post-processor is
            // called, every bean is defined.
            loaded.addBeanFactoryPostProcessor(beans -> beans.registerSingleton(
                    AbstractApplicationContext.LIFECYCLE_PROCESSOR_BEAN_NAME, new NothingStarts(loaded)));
        }

        /**
         * Reads the routes and closes the application, on the thread that started it: another could wait forever for a
         * lock that the main method holds. Never returns. An exception could make the main method run the application
         * again, or end this JVM.
         */
        @Override
        public void started(ConfigurableApplicationContext started, Duration time) {
            try {
                routes.complete(RouteReader.read(started));
            } catch (Failure unreadable) {
                routes.completeExceptionally(unreadable);
            } catch (Throwable error) {
                routes.completeExceptionally(
                        new Failure("The application's routes can't be read: " + describe(error), error));
            }
            try {
                started.close();
            } catch (Throwable ignored) {
                // What goes wrong as the application closes doesn't change its routes.
            }
            closed.complete(null);
            new CompletableFuture<>().join();
        }

        /** Keeps the reason, as the main method may not let it out. */
        @Override
        public void failed(ConfigurableApplicationContext failed, Throwable error) {
            failure = error;
        }
    }

    private record PropertiesFirst(MapPropertySource properties, int order)
            implements ApplicationListener<ApplicationEnvironmentPreparedEvent>, Ordered {
        @Override
        public void onApplicationEvent(ApplicationEnvironmentPreparedEvent event) {
            event.getEnvironment().getPropertySources().addFirst(properties);
        }

        @Override
        public int getOrder() {
            return order;
        }
    }

    /** Tells Spring that a bean that changes a database as it is initialized has been, so that it is only created. */
    private static final class DatabasesUntouched implements MergedBeanDefinitionPostProcessor {
        /** The classes that such a bean is of, or extends: the ones that spring-di's bean factory looks for. */
        private static final Set<String> INITIALIZERS = Set.of(
                "org.springframework.boot.sql.init.AbstractScriptDatabaseInitializer",
                "org.springframework.boot.autoconfigure.flyway.FlywayMigrationInitializer",
                "org.springframework.boot.flyway.autoconfigure.FlywayMigrationInitializer",
                "liquibase.integration.spring.SpringLiquibase");

        @Override
        public void postProcessMergedBeanDefinition(RootBeanDefinition definition, Class<?> type, String name) {
            for (Class<?> each = type; each != null; each = each.getSuperclass()) {
                if (INITIALIZERS.contains(each.getName())) {
                    definition.registerExternallyManagedInitMethod("afterPropertiesSet");
                }
            }
        }
    }

    /** Keeps Tomcat from opening a port when it is asked which one it has. */
    private record PortsClosed(ConfigurableApplicationContext context) implements InstantiationAwareBeanPostProcessor {
        /**
         * A Tomcat that isn't started makes a connector when it is asked for its port, on 8080 unless it is told
         * otherwise, and starts it. On -1 that fails, which Tomcat logs, and the answer is -1. A bean may ask as it is
         * created, so Tomcat is told before each.
         */
        @Override
        public Object postProcessBeforeInstantiation(Class<?> type, String name) {
            BeanWrapper properties = PropertyAccessorFactory.forBeanPropertyAccess(context);
            if (properties.isWritableProperty("webServer.tomcat.port")) {
                properties.setPropertyValue("webServer.tomcat.port", -1);
            }
            return null;
        }
    }

    private record NothingStarts(ConfigurableApplicationContext context) implements LifecycleProcessor {
        @Override
        public void onRefresh() {}

        /**
         * Stops the web server, as nothing else does on Spring Boot 3.0 and 3.1. A Tomcat that isn't stopped keeps this
         * JVM from ending.
         */
        @Override
        public void onClose() {
            if (context.getBeanFactory().getSingleton("webServerStartStop") instanceof Lifecycle server) server.stop();
        }

        @Override
        public void start() {}

        @Override
        public void stop() {}

        @Override
        public boolean isRunning() {
            return false;
        }
    }
}
