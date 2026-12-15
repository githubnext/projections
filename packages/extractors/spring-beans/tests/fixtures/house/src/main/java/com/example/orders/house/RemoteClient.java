package com.example.orders.house;

import java.lang.annotation.ElementType;
import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;
import java.lang.annotation.Target;

/** The company's convention for a @Bean method that builds a client of another team's service. */
@Target(ElementType.METHOD)
@Retention(RetentionPolicy.RUNTIME)
public @interface RemoteClient {
    /** The service the client calls. */
    String service();
}
