package com.example.shop;

import org.springframework.web.bind.annotation.RestController;

/** Every mapping of it is on its interface. */
@RestController
class InvoicesController implements InvoicesApi {
    @Override
    public String invoices() {
        return "invoices"; // invoices
    }
}
