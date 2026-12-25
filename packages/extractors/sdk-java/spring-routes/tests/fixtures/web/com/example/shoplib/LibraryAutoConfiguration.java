package com.example.shoplib;

import org.springframework.boot.autoconfigure.AutoConfiguration;
import org.springframework.context.annotation.Bean;

/**
 * A library's controller, which every application with the library gets. The name of this package begins with that of
 * the application's, and isn't below it.
 */
@AutoConfiguration
public class LibraryAutoConfiguration {
    @Bean
    StatusController statusController() {
        return new StatusController();
    }
}
