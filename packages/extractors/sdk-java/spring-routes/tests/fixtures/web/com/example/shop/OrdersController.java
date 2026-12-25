package com.example.shop;

import java.time.Instant;
import java.util.Objects;
import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.PathVariable;
import org.springframework.web.bind.annotation.RequestMapping;
import org.springframework.web.bind.annotation.RequestMethod;
import org.springframework.web.bind.annotation.RequestParam;
import org.springframework.web.bind.annotation.RestController;

@RestController
@RequestMapping("/orders")
class OrdersController {
    @GetMapping
    String list() {
        return "orders"; // list
    }

    @GetMapping("/{id}")
    String read(@PathVariable long id) {
        return "order " + id; // read
    }

    @GetMapping(path = "/{id}", params = "expand")
    String read(@PathVariable long id, @RequestParam String expand) {
        return "order " + id + " with " + expand; // expand
    }

    /** The first line of its body is neither the first nor the last that the class file lists. */
    @RequestMapping(path = {"/search", "/find"}, method = {RequestMethod.POST, RequestMethod.GET})
    String search() {
        Objects.requireNonNull( // search
                Instant.now());
        return "found";
    }

    @RequestMapping("/any")
    void any() {
    } // any
}
