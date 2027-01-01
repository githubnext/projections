package com.example.shop;

import java.util.Arrays;
import java.util.Collections;
import java.util.List;
import org.springframework.beans.factory.config.BeanDefinition;
import org.springframework.beans.factory.config.ConfigurableListableBeanFactory;
import org.springframework.beans.factory.support.BeanDefinitionRegistry;
import org.springframework.beans.factory.support.BeanDefinitionRegistryPostProcessor;
import org.springframework.boot.autoconfigure.condition.ConditionalOnProperty;
import org.springframework.stereotype.Component;

/** Registers the application's controllers again, last one first. */
@Component
@ConditionalOnProperty("shop.reversed")
class Reversed implements BeanDefinitionRegistryPostProcessor {
    @Override
    public void postProcessBeanDefinitionRegistry(BeanDefinitionRegistry registry) {
        List<String> names = Arrays.asList(registry.getBeanDefinitionNames());
        Collections.reverse(names);
        for (String name : names) {
            if (name.endsWith("Controller") || name.endsWith("Api")) {
                BeanDefinition definition = registry.getBeanDefinition(name);
                registry.removeBeanDefinition(name);
                registry.registerBeanDefinition(name, definition);
            }
        }
    }

    /** Has no default before Spring 6.1. */
    @Override
    public void postProcessBeanFactory(ConfigurableListableBeanFactory beans) {}
}
