package com.example.shop;

import java.util.concurrent.CompletableFuture;
import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.RestController;

@RestController
interface ReportsApi {
    @GetMapping("/reports")
    CompletableFuture<String> reports();
}
