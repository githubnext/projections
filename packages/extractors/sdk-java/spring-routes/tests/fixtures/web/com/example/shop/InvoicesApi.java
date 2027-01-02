package com.example.shop;

import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.RequestMapping;

@RequestMapping("/invoices")
interface InvoicesApi {
    @GetMapping
    String invoices();

    @GetMapping("/count")
    default int count() {
        return 0; // count
    }
}
