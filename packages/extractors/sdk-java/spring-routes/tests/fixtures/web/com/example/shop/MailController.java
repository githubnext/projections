package com.example.shop;

import java.util.concurrent.CompletableFuture;
import org.springframework.scheduling.annotation.Async;
import org.springframework.web.bind.annotation.PostMapping;
import org.springframework.web.bind.annotation.RestController;

/** Behind a CGLIB proxy. */
@RestController
class MailController {
    @Async
    @PostMapping("/mail")
    public CompletableFuture<String> mail() {
        return CompletableFuture.completedFuture("sent"); // mail
    }
}
