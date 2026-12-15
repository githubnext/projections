package com.example.orders.house;

import java.lang.annotation.ElementType;
import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;
import java.lang.annotation.Target;
import org.springframework.core.annotation.AliasFor;
import org.springframework.stereotype.Service;

/** The team's stereotype: a service that carries out one use case of a bounded context. */
@Target(ElementType.TYPE)
@Retention(RetentionPolicy.RUNTIME)
@Service
public @interface UseCase {
    /** The bounded context the use case belongs to. */
    String context();

    @AliasFor(annotation = Service.class, attribute = "value")
    String value() default "";
}
