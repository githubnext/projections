package com.githubnext.projections.extractors.springroutes;

import java.util.List;

/**
 * A request that a method of a Spring MVC controller handles, as Spring registered it in the started application. A
 * mapping with several paths or methods is a route for each pair of them.
 *
 * <p>The four lists of conditions hold Spring's own text for each, sorted: {@code !text/plain}, {@code debug},
 * {@code mode=full}, {@code X-Level!=1}. Class names are binary ones: {@code com.example.Shop$OrdersController}.
 *
 * @param method the HTTP method, or {@code ANY} for a mapping that names none
 * @param path the path pattern, with its prefixes added and its placeholders resolved, but without
 *     {@code server.servlet.context-path} and {@code spring.mvc.servlet.path}. A mapping without a path, which Spring
 *     registers as both the empty path and {@code /}, is the one route {@code /}
 * @param consumes the media types it accepts
 * @param produces the media types it answers with
 * @param params the request parameters it asks for
 * @param headers the headers it asks for, but for {@code Content-Type}, which is in {@code consumes}, and
 *     {@code Accept}, which is in {@code produces}
 * @param version the API version it asks for, such as {@code 1.1} or {@code 1.2+}, or null. Spring Framework 7 only
 * @param customCondition the class of a condition of the application's own and that condition's text, such as
 *     {@code com.example.TenantCondition [north]}, or null. Of several it has the classes and then the texts, in order
 *     of class and joined with {@code &}
 * @param handlerClass the controller's class
 * @param handlerMethod the method's name
 * @param parameterTypes the method's parameter types, erased
 * @param declaringClass the class or interface that declares the method: the controller's, unless it inherits it
 * @param file the revision's file that declares {@code declaringClass}, relative to the definition's project, or null
 *     when none does, or more than one may
 * @param line the first line of the method's body that has code, or null when its class file doesn't say
 * @param application whether the controller's class is in one of the application's packages. It is false for Spring
 *     Boot's {@code /error}, Actuator's endpoints, a library's controllers and those that the application imports from
 *     other packages
 */
public record Route(String method, String path, List<String> consumes, List<String> produces, List<String> params,
        List<String> headers, String version, String customCondition, String handlerClass, String handlerMethod,
        List<String> parameterTypes, String declaringClass, String file, Long line, boolean application) {}
