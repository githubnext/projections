package com.example.shop;

import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.PostMapping;
import org.springframework.web.bind.annotation.RequestMapping;
import org.springframework.web.bind.annotation.RestController;

@RestController
@RequestMapping(path = "/conditions", params = "!debug")
class ConditionsController {
    @PostMapping(consumes = {"application/xml", "application/json"})
    String typed() {
        return "typed"; // typed
    }

    @PostMapping(consumes = "!text/plain", produces = "!text/csv")
    String negated() {
        return "negated"; // negated
    }

    @GetMapping(params = {"size!=0", "mode=full"}, headers = {"X-Region=eu", "X-Level!=1", "X-Client", "!X-Old"})
    String narrow() {
        return "narrow"; // narrow
    }

    /** Spring holds these two headers as what the handler produces and consumes. */
    @GetMapping(headers = {"Accept=text/csv", "Content-Type=text/plain"})
    String mediaHeaders() {
        return "headers"; // headers
    }

    @GetMapping(produces = "application/json")
    String json() {
        return "{}"; // json
    }

    /** Only what it produces tells it from {@link #json}. */
    @GetMapping(produces = "application/xml")
    String xml() {
        return "<x/>"; // xml
    }
}
