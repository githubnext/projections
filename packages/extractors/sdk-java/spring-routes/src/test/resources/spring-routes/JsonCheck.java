package projections.spring.routes;

import java.util.List;

/** Prints what the helper writes of three routes: one with every value, one with none it can do without, and one odd text. */
public final class JsonCheck {
    public static void main(String[] args) {
        System.out.print(Json.write(List.of(
                new Route("POST", "/orders/{id:[a-z]+}", List.of("!text/plain", "application/json"),
                        List.of("application/xml"), List.of("!debug", "mode=full"), List.of("X-Level!=1"), "1.2+",
                        "com.example.Shop$OrdersController", "place", List.of("long", "java.lang.String[]"),
                        "com.example.Orders", "Orders.java", 12, true, true, "com.example.Tenant [north]"),
                route("/"),
                route("\"\\\n\t\u007f \u00e9 \u8a02\u55ae \ud83d\ude00 \ud83d"))));
    }

    private static Route route(String path) {
        return new Route("ANY", path, List.of(), List.of(), List.of(), List.of(), null, "com.example.Home", "home",
                List.of(), "com.example.Home", null, null, false, false, null);
    }
}
