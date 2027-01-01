package com.example.shop;

import jakarta.servlet.http.HttpServletRequest;
import java.util.List;
import org.springframework.aop.framework.ProxyFactory;
import org.springframework.beans.factory.annotation.Qualifier;
import org.springframework.core.style.ToStringCreator;
import org.springframework.stereotype.Component;
import org.springframework.web.bind.annotation.RequestMethod;
import org.springframework.web.servlet.mvc.condition.CompositeRequestCondition;
import org.springframework.web.servlet.mvc.condition.RequestCondition;
import org.springframework.web.servlet.mvc.method.RequestMappingInfo;
import org.springframework.web.servlet.mvc.method.annotation.RequestMappingHandlerMapping;

/**
 * Maps objects that aren't beans: some that inherit their method, under conditions that only this application knows,
 * and one behind a proxy of Spring's.
 */
@Component
class TenantRoutes {
    TenantRoutes(@Qualifier("requestMappingHandlerMapping") RequestMappingHandlerMapping mapping)
            throws NoSuchMethodException {
        Runnable lambda = () -> {}; // Its text has an address and a hash code, which are new in every run.
        // The first two read the same, but are two routes.
        for (RequestCondition<?> condition : List.of(new Condition(), new Condition(), new Styled(),
                new CompositeRequestCondition(null,
                        new CompositeRequestCondition(new Condition(), new Tenant("tenant@123"))),
                new CompositeRequestCondition(new Tenant("tenant@456"), new Condition()),
                new CompositeRequestCondition(), // Asks for nothing.
                new Tenant("tenant alice@abc.example"), new Tenant(lambda))) {
            RequestMappingInfo info = RequestMappingInfo.paths("/tenant").methods(RequestMethod.GET)
                    .customCondition(condition).build();
            mapping.registerMapping(info, new Handler(), Inherited.class.getDeclaredMethod("tenant"));
        }
        // First for its handler, though what its condition says is after the others.
        mapping.registerMapping(RequestMappingInfo.paths("/tenant").methods(RequestMethod.GET)
                .customCondition(new Tenant("zone")).build(), new Guest(), Inherited.class.getDeclaredMethod("tenant"));
        Object proxy = new ProxyFactory(new Declared.ClockController()).getProxy();
        mapping.registerMapping(RequestMappingInfo.paths("/clock/proxy").build(), proxy,
                Declared.ClockApi.class.getMethod("clock"));
    }

    static class Inherited {
        String tenant() {
            return "tenant"; // tenant
        }
    }

    static class Handler extends Inherited {
    }

    static class Guest extends Inherited {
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

    /** Says only its name and hash code, in the way that Spring's own classes do. */
    static class Styled extends Condition {
        @Override
        public String toString() {
            return new ToStringCreator(this).toString();
        }
    }

    /** Says it in words of its own. */
    static class Tenant extends Condition {
        private final Object text;

        Tenant(Object text) {
            this.text = text;
        }

        @Override
        public String toString() {
            return text.toString();
        }
    }
}
