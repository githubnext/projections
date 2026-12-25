package com.example.shop;

import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.RequestMapping;
import org.springframework.web.bind.annotation.RestController;

/** Handlers that share a method and path, and differ only in the API version Spring Framework 7 can map by. */
@RestController
@RequestMapping("/versions")
class VersionsController {
    @GetMapping
    String unversioned() {
        return "any"; // unversioned
    }

    @GetMapping(version = "1.1")
    String exact() {
        return "1.1"; // exact
    }

    @GetMapping(version = "1.2+")
    String baseline() {
        return "1.2 or newer"; // baseline
    }
}
