package com.example.orders.house;

import org.springframework.context.annotation.Bean;
import org.springframework.context.annotation.Configuration;

@Configuration
public class ClientsConfiguration {
    @Bean
    @RemoteClient(service = "fx-rates")
    FxRates fxRates() {
        return new FixedRates();
    }
}
