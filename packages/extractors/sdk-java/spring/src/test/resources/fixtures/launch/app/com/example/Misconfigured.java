package com.example;

import java.io.FileNotFoundException;

/** A main method that fails with its own exception, whose message says what went wrong, around the one it caught. */
public class Misconfigured {
    public static void main(String[] args) {
        throw new IllegalStateException("Cannot load the orders configuration", new FileNotFoundException("orders.yml"));
    }
}
