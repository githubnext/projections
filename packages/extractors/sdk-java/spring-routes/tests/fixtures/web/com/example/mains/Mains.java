package com.example.mains;

import jakarta.servlet.http.HttpServletRequest;
import java.util.Iterator;
import java.util.List;
import java.util.function.Supplier;
import org.springframework.boot.SpringApplication;
import org.springframework.boot.WebApplicationType;
import org.springframework.boot.autoconfigure.EnableAutoConfiguration;
import org.springframework.boot.availability.AvailabilityChangeEvent;
import org.springframework.boot.availability.ReadinessState;
import org.springframework.boot.builder.SpringApplicationBuilder;
import org.springframework.boot.context.event.ApplicationEnvironmentPreparedEvent;
import org.springframework.context.ApplicationContext;
import org.springframework.context.ApplicationListener;
import org.springframework.context.annotation.Bean;
import org.springframework.context.annotation.Configuration;
import org.springframework.context.annotation.Import;
import org.springframework.context.event.EventListener;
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
        HandlerMappings mappings(ApplicationContext context) throws NoSuchMethodException {
            RequestMappingHandlerMapping first = mapping(context);
            Supplier<String> lambda = () -> "lambda";
            first.registerMapping(RequestMappingInfo.paths("/lambda").build(), lambda, Supplier.class.getMethod("get"));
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
