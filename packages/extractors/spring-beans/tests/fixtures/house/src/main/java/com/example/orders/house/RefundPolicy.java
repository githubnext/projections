package com.example.orders.house;

import java.time.Clock;

@UseCase(context = "refunds")
public class RefundPolicy {
    private final Clock clock;
    private final FxRates rates;

    RefundPolicy(Clock clock, FxRates rates) {
        this.clock = clock;
        this.rates = rates;
    }
}
