package com.example.shop;

import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.RestController;

@RestController
class HomeController {
    @GetMapping
    String home() {
        return "home"; // home
    }

    @GetMapping("${shop.reports}/daily")
    String daily() {
        return "daily"; // daily
    }
}
