package projections.spring.routes;

import java.util.List;

/**
 * A request that a method of a Spring MVC controller handles, as Spring registered it. A mapping with several paths or
 * methods is a route for each pair of them.
 *
 * <p>The four lists of conditions hold Spring's own text for each, such as {@code !text/plain}, {@code debug},
 * {@code !debug}, {@code mode=full} or {@code X-Level!=1}, and are sorted. The order a mapping gives them in isn't
 * kept, though for {@code produces} it says which type to prefer.
 *
 * @param method the HTTP method, or {@code ANY} for a mapping that names none
 * @param path the path pattern, with its prefixes added and its placeholders resolved. It has neither
 *     {@code server.servlet.context-path} nor {@code spring.mvc.servlet.path}. A mapping without a path has two: Spring
 *     registers it as both the empty path and {@code /}
 * @param consumes the media types it accepts, a {@code Content-Type} among its {@code headers} included
 * @param produces the media types it answers with, an {@code Accept} among its {@code headers} included
 * @param params the request parameters it asks for
 * @param headers the other headers it asks for
 * @param version the API version it asks for, such as {@code 1.1} or {@code 1.2+}, or null. Spring Framework 7 only
 * @param handlerClass the controller's class as the application wrote it, never a proxy's, or the top-level class that
 *     a lambda is in. This name, like the others, is the binary one: {@code com.example.Shop$OrdersController}
 * @param handlerMethod the method's name
 * @param parameterTypes the method's parameter types, erased, which tell it from its overloads
 * @param declaringClass the class or interface that declares the method: the controller's, unless it inherits it
 * @param sourceFile the name of the file that declares {@code declaringClass}, without its directory, or null when the
 *     class file doesn't say or can't be read
 * @param line the first line of the method's body that has code, which is usually below its annotations and signature,
 *     or null when the class file doesn't say or can't be read, or the method has no body
 * @param inProject whether the application's own project compiled {@code declaringClass}, rather than another module of
 *     its build or a library
 * @param application whether the controller's class is in or below a package that Spring Boot auto-configures the
 *     application from, or that a component scan found a class in. Spring doesn't say whose a controller is, so its
 *     package does. It is false for Spring Boot's {@code /error}, Actuator's endpoints and a library's controllers, and
 *     also for a controller that the application imports from elsewhere
 * @param customCondition the class of a condition that the application itself added and the condition's own text, such
 *     as {@code com.example.TenantCondition [north]}, or null. Of several it has the classes and then the texts, in
 *     order of class and joined with {@code &}. What it asks for is known only as far as that text says it, and there
 *     may be none. It comes last because routes are sorted in this order, and the text may be new in every run
 */
public record Route(String method, String path, List<String> consumes, List<String> produces, List<String> params,
        List<String> headers, String version, String handlerClass, String handlerMethod, List<String> parameterTypes,
        String declaringClass, String sourceFile, Integer line, boolean inProject, boolean application,
        String customCondition) {}
