---
section: fixes
---

- **`spring-di` extracts applications that ship a `messages.properties`** (#300). Spring Boot's condition report names the message bundle it found by its absolute path, and the helper copied that message into the registration's `conditions`, so every such extraction was refused for naming a host directory. Condition messages now name a file in a directory on the application's classpath relative to it (`ResourceBundle found bundle file [messages.properties]`), for Maven's `target/classes` and Gradle's class and resource directories alike.
