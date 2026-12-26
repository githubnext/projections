package com.example.shop;

import java.net.InetSocketAddress;
import java.util.Map;
import liquibase.integration.spring.SpringLiquibase;
import org.springframework.beans.PropertyAccessorFactory;
import org.springframework.beans.factory.ObjectProvider;
import org.springframework.beans.factory.annotation.Value;
import org.springframework.boot.CommandLineRunner;
import org.springframework.boot.SpringApplication;
import org.springframework.boot.autoconfigure.SpringBootApplication;
import org.springframework.boot.autoconfigure.condition.ConditionalOnClass;
import org.springframework.boot.context.event.ApplicationStartedEvent;
import org.springframework.context.ApplicationContext;
import org.springframework.context.annotation.Bean;
import org.springframework.context.annotation.Lazy;
import org.springframework.context.event.EventListener;
import org.springframework.context.support.DefaultLifecycleProcessor;
import org.springframework.core.env.MapPropertySource;
import org.springframework.scheduling.annotation.EnableAsync;
import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.RestController;

/** The application. Its main class isn't public, scans another package too, and is a controller itself. */
@SpringBootApplication(scanBasePackages = {"com.example.shop", "com.example.catalog"})
@EnableAsync
@RestController
class App {
    /** Sets properties with an argument and with an initializer. Spring prefers both to system properties. */
    public static void main(String[] args) {
        SpringApplication application = new SpringApplication(App.class);
        application.addInitializers(context -> context.getEnvironment().getPropertySources()
                .addFirst(new MapPropertySource("shop", Map.of("shop.reports", "/internal"))));
        application.run("--spring.profiles.active=us");
    }

    @GetMapping("/ping")
    String ping() {
        return "pong"; // ping
    }

    @Bean
    CommandLineRunner runner() {
        return arguments -> System.out.println("RUNNER ran");
    }

    /** Of a class that extends the one that is known to change a database. A lazy application creates it too. */
    @Bean
    @Lazy(false)
    SpringLiquibase changelog() {
        return new SpringLiquibase() {};
    }

    /**
     * Waits while a thread of its own gets another bean. From 6.2 on, the first version to have {@code Fallback},
     * Spring lets it, as long as this one is called main.
     */
    @Bean
    @ConditionalOnClass(name = "org.springframework.context.annotation.Fallback")
    Thread background(ObjectProvider<InetSocketAddress> self) throws InterruptedException {
        Thread thread = new Thread(self::getObject);
        thread.start();
        thread.join();
        return thread;
    }

    /** Where it calls itself, which takes a port that can be one. */
    @Bean
    InetSocketAddress self(@Value("${server.port}") int port) {
        return InetSocketAddress.createUnresolved("localhost", port);
    }

    /** Asks for the web server's port before the server would start. */
    @Bean
    Object port(ApplicationContext context) {
        return webServerPort(context);
    }

    /** Asks for it again once the server would have started. */
    @EventListener
    void started(ApplicationStartedEvent event) {
        webServerPort(event.getApplicationContext());
    }

    /** By name: Spring Boot 4 moved the type that has it. */
    private static Object webServerPort(ApplicationContext context) {
        return PropertyAccessorFactory.forBeanPropertyAccess(context).getPropertyValue("webServer.port");
    }

    /** The application's own processor, which starts the web server when nothing stands in for it. */
    @Bean
    static DefaultLifecycleProcessor lifecycleProcessor() {
        return new DefaultLifecycleProcessor();
    }
}
