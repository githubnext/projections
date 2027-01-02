package com.example.shop;

import java.lang.reflect.Proxy;
import org.springframework.context.annotation.Bean;
import org.springframework.context.annotation.Configuration;
import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.RestController;

/** Controllers registered with {@code @Bean} methods that name only an interface. */
@Configuration
class Declared {
    @RestController
    interface ClockApi {
        @GetMapping("/clock")
        String clock();
    }

    @RestController
    interface EchoApi {
        @GetMapping("/echo")
        String echo();
    }

    static class ClockController implements ClockApi {
        @Override
        public String clock() {
            return "noon"; // clock
        }
    }

    @Bean
    ClockApi clockApi() {
        return new ClockController();
    }

    /** A proxy with no class behind it: its interface is all the application wrote. */
    @Bean
    EchoApi echoApi() {
        return (EchoApi) Proxy.newProxyInstance(EchoApi.class.getClassLoader(), new Class<?>[] {EchoApi.class},
                (proxy, method, arguments) -> switch (method.getName()) {
                    case "hashCode" -> 1;
                    case "equals" -> proxy == arguments[0];
                    default -> "echo";
                });
    }
}
