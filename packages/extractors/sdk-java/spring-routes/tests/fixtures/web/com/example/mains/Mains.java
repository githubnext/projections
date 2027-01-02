package com.example.mains;

import jakarta.annotation.PreDestroy;
import jakarta.servlet.http.HttpServletRequest;
import java.io.ByteArrayInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.net.ConnectException;
import java.util.HexFormat;
import java.util.Iterator;
import java.util.List;
import java.util.Map;
import org.springframework.beans.BeanUtils;
import org.springframework.beans.factory.ObjectFactory;
import org.springframework.boot.SpringApplication;
import org.springframework.boot.WebApplicationType;
import org.springframework.boot.autoconfigure.EnableAutoConfiguration;
import org.springframework.boot.availability.AvailabilityChangeEvent;
import org.springframework.boot.availability.ReadinessState;
import org.springframework.boot.builder.SpringApplicationBuilder;
import org.springframework.boot.context.event.ApplicationEnvironmentPreparedEvent;
import org.springframework.boot.context.event.ApplicationFailedEvent;
import org.springframework.boot.context.event.ApplicationStartingEvent;
import org.springframework.context.ApplicationContext;
import org.springframework.context.ApplicationListener;
import org.springframework.context.annotation.Bean;
import org.springframework.context.annotation.Configuration;
import org.springframework.context.annotation.Import;
import org.springframework.context.event.EventListener;
import org.springframework.core.env.MapPropertySource;
import org.springframework.core.io.ClassPathResource;
import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.RestController;
import org.springframework.web.servlet.HandlerExecutionChain;
import org.springframework.web.servlet.HandlerMapping;
import org.springframework.web.servlet.mvc.method.RequestMappingInfo;
import org.springframework.web.servlet.mvc.method.annotation.RequestMappingHandlerMapping;

/** Main classes that don't just run one Spring MVC application. */
class Mains {
    @RestController
    static class PageController {
        @GetMapping("/page")
        String page() {
            return "page"; // page
        }
    }

    /** Runs another application inside its own start, as Spring Cloud's bootstrap context does. */
    @EnableAutoConfiguration
    @Import(PageController.class)
    static class Bootstrapped {
        public static void main(String[] args) {
            SpringApplication application = new SpringApplication(Bootstrapped.class);
            ApplicationListener<ApplicationEnvironmentPreparedEvent> bootstrap =
                    event -> new SpringApplicationBuilder(Empty.class).web(WebApplicationType.NONE).run();
            application.addListeners(bootstrap);
            application.run(args);
        }
    }

    @Configuration
    static class Empty {
    }

    /** Has Spring MVC and a controller, and serves nothing. */
    @EnableAutoConfiguration
    @Import(PageController.class)
    static class NotWeb {
        public static void main(String[] args) {
            new SpringApplicationBuilder(NotWeb.class).web(WebApplicationType.NONE).run(args);
        }
    }

    /** Runs a parent that isn't a web application, then its web child. */
    static class ParentAndChild {
        public static void main(String[] args) {
            new SpringApplicationBuilder(Empty.class).child(Bootstrapped.class).run(args);
        }
    }

    /** Without auto-configuration or a component scan. Its one handler mapping holds two that aren't beans. */
    @Configuration
    @Import(PageController.class)
    static class ByHand {
        public static void main(String[] args) {
            new SpringApplicationBuilder(ByHand.class).web(WebApplicationType.NONE).run(args);
        }

        @Bean
        HandlerMappings mappings(ApplicationContext context) throws Exception {
            RequestMappingHandlerMapping first = mapping(context);
            ObjectFactory<String> lambda = () -> "lambda";
            first.registerMapping(RequestMappingInfo.paths("/lambda").build(), lambda,
                    ObjectFactory.class.getMethod("getObject"));
            Object newer = new NewerJava().controller();
            first.registerMapping(RequestMappingInfo.paths("/newer").build(), newer,
                    newer.getClass().getDeclaredMethod("cart"));
            return new HandlerMappings(List.of(first, mapping(context)));
        }

        private static RequestMappingHandlerMapping mapping(ApplicationContext context) {
            RequestMappingHandlerMapping mapping = new RequestMappingHandlerMapping();
            mapping.setApplicationContext(context);
            mapping.afterPropertiesSet();
            return mapping;
        }
    }

    /** Like the one that Spring Data REST has, whose jar isn't at hand. */
    record HandlerMappings(List<HandlerMapping> held) implements HandlerMapping, Iterable<HandlerMapping> {
        @Override
        public Iterator<HandlerMapping> iterator() {
            return held.iterator();
        }

        @Override
        public HandlerExecutionChain getHandler(HttpServletRequest request) {
            return null;
        }
    }

    /** Loads a controller again, with a class file that is for a Java that isn't out yet. */
    static class NewerJava extends ClassLoader {
        NewerJava() {
            super(NewerJava.class.getClassLoader());
        }

        Object controller() throws IOException {
            byte[] bytes = new ClassPathResource("com/example/catalog/CartController.class").getContentAsByteArray();
            return BeanUtils.instantiateClass(defineClass(null, bytes, 0, bytes.length));
        }

        /** Ends after its version, 99, so that a Spring that accepts any version can't read it either. */
        @Override
        public InputStream getResourceAsStream(String name) {
            return new ByteArrayInputStream(HexFormat.of().parseHex("cafebabe00000063"));
        }
    }

    /** Starts at the second attempt. */
    @EnableAutoConfiguration
    @Import(PageController.class)
    static class Retrying {
        private static int attempts;

        Retrying() {
            if (++attempts == 1) throw new IllegalStateException("The database isn't up yet");
        }

        public static void main(String[] args) {
            for (int attempt = 1; attempt <= 3; attempt++) {
                try {
                    SpringApplication.run(Retrying.class, args);
                    return;
                } catch (RuntimeException failure) {
                    System.out.println("Attempt " + attempt + " failed");
                }
            }
        }
    }

    /** Is stopped by a listener as it starts, which Spring Boot doesn't report as a failure. Then it starts again. */
    static class Interrupted {
        public static void main(String[] args) {
            SpringApplication application = new SpringApplication(Bootstrapped.class);
            ApplicationListener<ApplicationStartingEvent> listener = event -> {
                throw new IllegalStateException("Not yet");
            };
            application.addListeners(listener);
            try {
                application.run(args);
            } catch (IllegalStateException failure) {
                SpringApplication.run(Bootstrapped.class, args);
            }
        }
    }

    /** Has a listener that runs another application when it fails. */
    static class FallingBack {
        public static void main(String[] args) {
            SpringApplication application = new SpringApplication(Broken.class);
            ApplicationListener<ApplicationFailedEvent> listener =
                    event -> SpringApplication.run(Bootstrapped.class, args);
            application.addListeners(listener);
            application.run(args);
        }
    }

    /** Answers any failure by ending the JVM. */
    static class Exiting {
        public static void main(String[] args) {
            try {
                SpringApplication.run(Bootstrapped.class, args);
            } catch (Throwable failure) {
                System.exit(1);
            }
        }
    }

    /** Has a listener that fails as the context closes. */
    @EnableAutoConfiguration
    @Import(PageController.class)
    static class Unclosable {
        public static void main(String[] args) {
            SpringApplication.run(Unclosable.class, args);
        }

        @EventListener
        void changed(AvailabilityChangeEvent<ReadinessState> change) {
            if (change.getState() == ReadinessState.REFUSING_TRAFFIC) throw new IllegalStateException("Not yet");
        }
    }

    /** Can't close without a lock that its main method holds. */
    @EnableAutoConfiguration
    @Import(PageController.class)
    static class Locked {
        public static synchronized void main(String[] args) {
            SpringApplication.run(Locked.class, args);
        }

        @PreDestroy
        void close() {
            synchronized (Locked.class) {
                System.out.println("CLOSED");
            }
        }
    }

    /** Never finishes closing. */
    @EnableAutoConfiguration
    @Import(PageController.class)
    static class Endless {
        public static void main(String[] args) {
            SpringApplication.run(Endless.class, args);
        }

        @PreDestroy
        void close() throws InterruptedException {
            Thread.sleep(Long.MAX_VALUE);
        }
    }

    /** Can't start, for a reason of two lines, which Spring quotes in its own. */
    @EnableAutoConfiguration
    @Import(PageController.class)
    static class Broken {
        public static void main(String[] args) {
            SpringApplication.run(Broken.class, args);
        }

        @Bean
        Object prices() {
            throw new IllegalStateException("The price list is missing:\n    prices.csv");
        }
    }

    /** Gets its prices from a server that isn't running. */
    @EnableAutoConfiguration
    static class Offline {
        public static void main(String[] args) {
            SpringApplication.run(Offline.class, args);
        }

        @Bean
        Object prices() throws ConnectException {
            throw new ConnectException("Connection refused");
        }
    }

    /** Has a listener that asks for lazy beans, with which it would start. */
    static class Lazy {
        public static void main(String[] args) {
            SpringApplication application = new SpringApplication(Broken.class);
            ApplicationListener<ApplicationEnvironmentPreparedEvent> listener =
                    event -> event.getEnvironment().getPropertySources().addFirst(
                            new MapPropertySource("lazy", Map.of("spring.main.lazy-initialization", "true")));
            application.addListeners(listener);
            application.run(args);
        }
    }

    /** Answers the failure with one that doesn't say why. */
    static class Discreet {
        public static void main(String[] args) {
            try {
                SpringApplication.run(Broken.class, args);
            } catch (RuntimeException failure) {
                throw new IllegalStateException("Not today");
            }
        }
    }

    /** Fails before its main method is called. */
    static class Unlucky {
        static final int PORT = Integer.parseInt("none");

        public static void main(String[] args) {
            SpringApplication.run(Bootstrapped.class, args);
        }
    }

    static class Silent {
        public static void main(String[] args) {
            System.out.println("Nothing to run");
        }
    }

    static class Threaded {
        public static void main(String[] args) throws InterruptedException {
            Thread thread = new Thread(() -> NotWeb.main(args));
            thread.start();
            thread.join();
        }
    }

    static class Augmented {
        public static void main(String[] args) {
            SpringApplication.from(NotWeb::main).run(args);
        }
    }
}
