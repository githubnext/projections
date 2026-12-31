package com.example.catalog;

import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.RestController;

/** Outside the main class's package: only the application's own component scan finds it. */
@RestController
class CatalogController {
    @GetMapping("/catalog")
    String catalog() {
        return "catalog"; // catalog
    }
}
