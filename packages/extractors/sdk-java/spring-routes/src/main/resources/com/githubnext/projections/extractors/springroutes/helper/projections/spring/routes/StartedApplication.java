package projections.spring.routes;

import java.util.List;
import org.springframework.beans.BeanWrapper;
import org.springframework.beans.PropertyAccessorFactory;
import org.springframework.beans.factory.config.InstantiationAwareBeanPostProcessor;
import org.springframework.context.ConfigurableApplicationContext;
import org.springframework.context.Lifecycle;
import org.springframework.context.LifecycleProcessor;
import projections.spring.launch.Launch;
import projections.spring.launch.Start;

/**
 * Starts an application to read its routes, with the launch that spring-di uses ({@link Launch#run}). The run is held
 * once the context is started and before any runner is called, so a route that only a runner registers isn't read.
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
 * <p>All else that comes before the runners does happen, but for the migrations and scripts that the launch leaves out.
 * Beans are created, a lazy application's too, and one that opens a port itself, or writes to a database, still does;
 * listeners of the context's events are called; {@code @Scheduled} tasks begin.
 *
 * <p>Only the first {@code SpringApplication} to start is read, and not the web child of another. One that the main
 * method runs on another thread, inside the start of the first, or with {@code SpringApplication.from}, is out of
 * reach: it starts as usual, with its ports and its runners.
 */
public final class StartedApplication {
    private static final Start START = Start.defaults().keepingWebType().holding()
            .lifecycleProcessor(NothingStarts::new)
            .onContextLoaded(context -> context.getBeanFactory().addBeanPostProcessor(new PortsClosed(context)));

    private StartedApplication() {}

    /**
     * Starts the application, reads its routes and closes it.
     *
     * @throws Launch.Failure when the application doesn't start, or {@link RouteReader#read} can't read it
     */
    public static List<Route> routes(Launch.Options options) throws Launch.Failure {
        return Launch.run(options, START, launched -> RouteReader.read(launched.context(), options.classes()));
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

        /** Spring Boot, from 4.0.10 and 4.1.3 on, tells a run's listeners that it has started only if this is true. */
        @Override
        public boolean isRunning() {
            return true;
        }
    }
}
