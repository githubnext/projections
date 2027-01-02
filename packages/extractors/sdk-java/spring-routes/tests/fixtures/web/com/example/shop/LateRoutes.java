package com.example.shop;

import org.springframework.beans.factory.annotation.Qualifier;
import org.springframework.context.SmartLifecycle;
import org.springframework.stereotype.Component;
import org.springframework.web.servlet.mvc.method.RequestMappingInfo;
import org.springframework.web.servlet.mvc.method.annotation.RequestMappingHandlerMapping;

/** Registers a route only when Spring starts its lifecycle beans. */
@Component
class LateRoutes implements SmartLifecycle {
    private final RequestMappingHandlerMapping mapping;
    private boolean running;

    LateRoutes(@Qualifier("requestMappingHandlerMapping") RequestMappingHandlerMapping mapping) {
        this.mapping = mapping;
    }

    String late() {
        return "late";
    }

    @Override
    public void start() {
        try {
            mapping.registerMapping(RequestMappingInfo.paths("/late").build(), this,
                    LateRoutes.class.getDeclaredMethod("late"));
        } catch (NoSuchMethodException impossible) {
            throw new IllegalStateException(impossible);
        }
        running = true;
        System.out.println("LIFECYCLE started");
    }

    @Override
    public void stop() {
        running = false;
    }

    @Override
    public boolean isRunning() {
        return running;
    }
}
