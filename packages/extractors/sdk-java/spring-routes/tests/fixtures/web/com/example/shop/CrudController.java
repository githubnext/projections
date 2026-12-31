package com.example.shop;

import org.springframework.web.bind.annotation.DeleteMapping;
import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.PathVariable;

abstract class CrudController<K> {
    @GetMapping("/{key}")
    String get(@PathVariable K key) {
        return "got " + key; // get
    }

    @DeleteMapping("/{key}")
    String delete(@PathVariable K key) {
        return "deleted " + key;
    }
}
