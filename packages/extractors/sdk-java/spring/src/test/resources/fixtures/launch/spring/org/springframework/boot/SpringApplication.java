package org.springframework.boot;

import java.time.Duration;
import java.util.List;
import org.springframework.context.ConfigurableApplicationContext;
import org.springframework.context.support.AbstractApplicationContext;
import org.springframework.core.env.StandardEnvironment;

/**
 * Stand-in: runs as Spring Boot does, in order: the hook's listener, the environment, the context for the web type the
 * environment binds (servlet unless spring.main.web-application-type says otherwise), its refresh, started, then the
 * runners.
 */
public class SpringApplication {
    private static final ThreadLocal<SpringApplicationHook> HOOK = new ThreadLocal<>();

    private final List<Class<?>> sources;
    private ApplicationContextFactory contextFactory = ApplicationContextFactory.DEFAULT;

    public SpringApplication(Class<?>... sources) {
        this.sources = List.of(sources);
    }

    public static ConfigurableApplicationContext run(Class<?> source, String... args) {
        return new SpringApplication(source).run(args);
    }

    public static void withHook(SpringApplicationHook hook, Runnable action) {
        HOOK.set(hook);
        try {
            action.run();
        } finally {
            HOOK.remove();
        }
    }

    public void setApplicationContextFactory(ApplicationContextFactory factory) {
        contextFactory = factory;
    }

    public ConfigurableApplicationContext run(String... args) {
        SpringApplicationHook hook = HOOK.get();
        SpringApplicationRunListener listener = hook == null ? null : hook.getRunListener(this);
        if (listener == null) listener = new SpringApplicationRunListener() {};
        StandardEnvironment environment = new StandardEnvironment();
        listener.environmentPrepared(null, environment);
        String type = environment.getProperty("spring.main.web-application-type");
        AbstractApplicationContext context = (AbstractApplicationContext) contextFactory.create(
                type == null ? WebApplicationType.SERVLET : WebApplicationType.valueOf(type.toUpperCase()));
        context.setEnvironment(environment);
        context.register(sources);
        listener.contextLoaded(context);
        try {
            context.refresh();
        } catch (RuntimeException error) {
            listener.failed(context, error);
            throw error;
        }
        listener.started(context, Duration.ZERO);
        for (String name : context.getBeanFactory().getBeanDefinitionNames()) {
            if (context.getBeanFactory().getSingleton(name) instanceof CommandLineRunner runner) runner.run(args);
        }
        return context;
    }

    /** Stand-in: ends a run a listener abandons. */
    public static class AbandonedRunException extends RuntimeException {
        public AbandonedRunException(ConfigurableApplicationContext context) {
            super("abandoned");
        }
    }
}
