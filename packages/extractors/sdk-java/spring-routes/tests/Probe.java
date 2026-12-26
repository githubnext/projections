import java.io.PrintStream;
import java.lang.reflect.Method;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import projections.spring.routes.Failure;
import projections.spring.routes.Route;
import projections.spring.routes.StartedApplication;

/**
 * What {@code Check.java} runs in a JVM of its own. Its arguments are a mode, properties ({@code name=value}) and main
 * classes. {@code routes} prints an application's routes, or why there are none, one to a line, with {@code other}
 * before one that isn't in the application's packages. {@code mains} does so for several, with the class before each
 * line, and then ends the JVM, as an extractor on the SDK does. {@code control} runs the main method as {@code java}
 * would.
 */
public final class Probe {
    public static void main(String[] args) throws Exception {
        // The applications print to standard output too; only the routes may.
        PrintStream output = System.out;
        System.setOut(System.err);
        Map<String, String> properties = new HashMap<>();
        for (String argument : List.of(args).subList(1, args.length)) {
            String[] property = argument.split("=", 2);
            if (property.length == 2) {
                properties.put(property[0], property[1]);
            } else if (args[0].equals("control")) {
                properties.forEach(System::setProperty);
                Method main = Class.forName(argument).getDeclaredMethod("main", String[].class);
                main.setAccessible(true);
                main.invoke(null, (Object) new String[0]);
                System.exit(0);
            } else {
                String prefix = args[0].equals("mains") ? argument + ": " : "";
                try {
                    Class<?> application = Class.forName(argument, false, Probe.class.getClassLoader());
                    for (Route route : StartedApplication.routes(application, properties)) {
                        output.println(prefix + (route.application() ? "" : "other ") + text(route));
                    }
                } catch (Failure failure) {
                    output.println(prefix + failure.getMessage());
                }
            }
        }
        if (args[0].equals("mains")) System.exit(0);
    }

    private static String text(Route route) {
        List<String> words = new ArrayList<>(List.of(route.method(), route.path()));
        if (!route.consumes().isEmpty()) words.add("consumes=" + route.consumes());
        if (!route.produces().isEmpty()) words.add("produces=" + route.produces());
        if (!route.params().isEmpty()) words.add("params=" + route.params());
        if (!route.headers().isEmpty()) words.add("headers=" + route.headers());
        if (route.version() != null) words.add("version=" + route.version());
        if (route.customCondition() != null) words.add("custom=" + route.customCondition());
        words.add("-> " + route.handlerClass() + "." + route.handlerMethod()
                + "(" + String.join(", ", route.parameterTypes()) + ")");
        if (!route.declaringClass().equals(route.handlerClass())) words.add("from " + route.declaringClass());
        words.add("at " + route.sourceFile() + ":" + route.line());
        return String.join(" ", words);
    }
}
