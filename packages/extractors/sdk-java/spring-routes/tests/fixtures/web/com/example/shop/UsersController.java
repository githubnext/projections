package com.example.shop;

import org.springframework.web.bind.annotation.PathVariable;
import org.springframework.web.bind.annotation.RequestMapping;
import org.springframework.web.bind.annotation.RestController;

/** Inherits {@code get} and overrides {@code delete}, whose mapping it inherits. */
@RestController
@RequestMapping("/users")
class UsersController extends CrudController<Long> {
    @Override
    String delete(@PathVariable Long key) {
        return "kept " + key; // delete
    }
}
