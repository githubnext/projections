package com.example.shop;

import jakarta.servlet.http.HttpServletRequest;
import java.util.List;
import org.springframework.beans.factory.annotation.Qualifier;
import org.springframework.stereotype.Component;
import org.springframework.web.bind.annotation.RequestMethod;
import org.springframework.web.servlet.mvc.condition.CompositeRequestCondition;
import org.springframework.web.servlet.mvc.condition.RequestCondition;
import org.springframework.web.servlet.mvc.method.RequestMappingInfo;
import org.springframework.web.servlet.mvc.method.annotation.RequestMappingHandlerMapping;

/** Maps an object that isn't a bean, and inherits its method, under conditions that only this application knows. */
@Component
class TenantRoutes {
    TenantRoutes(@Qualifier("requestMappingHandlerMapping") RequestMappingHandlerMapping mapping)
            throws NoSuchMethodException {
        for (RequestCondition<?> condition : List.of(new Condition(),
                new CompositeRequestCondition(new Condition(), new Tenant("north")),
                new CompositeRequestCondition(new Condition(), new Tenant("south")))) {
            RequestMappingInfo info = RequestMappingInfo.paths("/tenant").methods(RequestMethod.GET)
                    .customCondition(condition).build();
            mapping.registerMapping(info, new Handler(), Inherited.class.getDeclaredMethod("tenant"));
        }
    }

    static class Inherited {
        String tenant() {
            return "tenant"; // tenant
        }
    }

    static class Handler extends Inherited {
    }

    /** Doesn't say what it asks for. */
    static class Condition implements RequestCondition<Condition> {
        @Override
        public Condition combine(Condition other) {
            return this;
        }

        @Override
        public Condition getMatchingCondition(HttpServletRequest request) {
            return this;
        }

        @Override
        public int compareTo(Condition other, HttpServletRequest request) {
            return 0;
        }
    }

    static class Tenant extends Condition {
        private final String name;

        Tenant(String name) {
            this.name = name;
        }

        @Override
        public String toString() {
            return "tenant " + name;
        }
    }
}
