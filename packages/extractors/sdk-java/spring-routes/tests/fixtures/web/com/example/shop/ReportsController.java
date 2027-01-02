package com.example.shop;

import java.util.concurrent.CompletableFuture;
import org.springframework.scheduling.annotation.Async;
import org.springframework.stereotype.Component;

/** Behind a JDK proxy. */
@Component
class ReportsController implements ReportsApi {
    @Async
    @Override
    public CompletableFuture<String> reports() {
        return CompletableFuture.completedFuture("reports"); // reports
    }
}
