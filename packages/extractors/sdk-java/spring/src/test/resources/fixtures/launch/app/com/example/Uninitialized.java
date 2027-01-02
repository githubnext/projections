package com.example;

/** A class that fails to initialize, before its main method is called. */
public class Uninitialized {
    static {
        if (true) throw new IllegalStateException("No port");
    }

    public static void main(String[] args) {}
}
