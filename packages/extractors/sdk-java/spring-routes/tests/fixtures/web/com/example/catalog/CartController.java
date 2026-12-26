package com.example.catalog;

import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.RestController;
import org.springframework.web.context.annotation.RequestScope;

/** Behind a scoped proxy: without a request there is no instance. */
@RestController
@RequestScope
class CartController {
    @GetMapping("/cart")
    String cart() {
        return "cart"; // cart
    }
}
