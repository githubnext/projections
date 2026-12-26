package com.example.shoplib;

import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.RestController;

@RestController
class StatusController {
    @GetMapping("/library/status")
    String status() {
        return "ok";
    }
}
