import org.springframework.boot.SpringApplication;
import org.springframework.boot.autoconfigure.EnableAutoConfiguration;
import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.RestController;

/** In no package, so Spring Boot has none to call the application's. */
@EnableAutoConfiguration
@RestController
class Unpackaged {
    public static void main(String[] args) {
        SpringApplication.run(Unpackaged.class, args);
    }

    @GetMapping("/unpackaged")
    String unpackaged() {
        return "unpackaged"; // unpackaged
    }
}
