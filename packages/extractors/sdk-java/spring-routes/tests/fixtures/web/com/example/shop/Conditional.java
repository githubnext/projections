package com.example.shop;

import org.springframework.boot.autoconfigure.condition.ConditionalOnProperty;
import org.springframework.context.annotation.Profile;
import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.RestController;

/** Nested controllers, of which only {@link Eu}'s condition is met, when the profile {@code eu} is active. */
class Conditional {
    @RestController
    @Profile("eu")
    static class Eu {
        @GetMapping("/eu")
        String eu() {
            return "eu"; // eu
        }
    }

    @RestController
    @Profile("us")
    static class Us {
        @GetMapping("/us")
        String us() {
            return "us";
        }
    }

    @RestController
    @ConditionalOnProperty("shop.beta")
    static class Beta {
        @GetMapping("/beta")
        String beta() {
            return "beta";
        }
    }
}
