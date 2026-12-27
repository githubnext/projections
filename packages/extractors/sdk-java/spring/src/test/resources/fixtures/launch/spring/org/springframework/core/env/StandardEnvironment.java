package org.springframework.core.env;

/** Stand-in: the environment a run prepares. */
public class StandardEnvironment implements ConfigurableEnvironment {
    private final MutablePropertySources sources = new MutablePropertySources();

    @Override
    public MutablePropertySources getPropertySources() {
        return sources;
    }

    @Override
    public String getProperty(String name) {
        Object value = sources.get(name);
        return value == null ? null : String.valueOf(value);
    }
}
