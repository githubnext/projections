package projections.spring.routes;

import java.io.IOException;
import java.io.InputStream;
import java.lang.reflect.Method;
import java.lang.reflect.Proxy;
import java.util.ArrayList;
import java.util.Collection;
import java.util.Comparator;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.stream.Stream;
import java.util.stream.StreamSupport;
import org.springframework.aop.framework.autoproxy.AutoProxyUtils;
import org.springframework.aop.support.AopUtils;
import org.springframework.asm.ClassReader;
import org.springframework.asm.ClassVisitor;
import org.springframework.asm.Label;
import org.springframework.asm.MethodVisitor;
import org.springframework.asm.SpringAsmInfo;
import org.springframework.asm.Type;
import org.springframework.beans.BeanWrapper;
import org.springframework.beans.PropertyAccessorFactory;
import org.springframework.beans.factory.config.ConfigurableListableBeanFactory;
import org.springframework.boot.autoconfigure.AutoConfigurationPackages;
import org.springframework.context.ConfigurableApplicationContext;
import org.springframework.context.annotation.ScannedGenericBeanDefinition;
import org.springframework.util.ClassUtils;

/**
 * Reads the routes of a started application's Spring MVC controllers from the handler mappings in its context. It reads
 * neither functional routes ({@code RouterFunction}) nor WebFlux's, nor those in a context below the application's, as
 * a second {@code DispatcherServlet} may have.
 *
 * <p>It names Spring MVC's types and properties in text. It is compiled against the application's own classpath, and
 * there a reactive application, or one without the web, has no Spring MVC: a type's name would stop the compiler before
 * a {@link Failure} could say what is wrong. The version condition, new in Spring Framework 7, is read the same way.
 */
public final class RouteReader {
    private static final String HANDLER_MAPPING = "org.springframework.web.servlet.HandlerMapping";
    private static final String CONTROLLER_MAPPING =
            "org.springframework.web.servlet.mvc.method.RequestMappingInfoHandlerMapping";

    private RouteReader() {}

    /**
     * Every route in {@code context}, sorted by path, then by method, then by everything else.
     *
     * @param context the application's context, started
     * @throws Failure when the context has no handler mapping of Spring MVC's
     */
    public static List<Route> read(ConfigurableApplicationContext context) throws Failure {
        List<?> mappings = controllerMappings(context);
        if (mappings.isEmpty()) {
            throw new Failure("The application has no Spring MVC handler mapping: it is reactive, it isn't a web"
                    + " application, another framework serves its routes, or its main method starts another application"
                    + " first", null);
        }
        ConfigurableListableBeanFactory beans = context.getBeanFactory();
        Set<String> packages = applicationPackages(beans);
        List<Route> routes = new ArrayList<>();
        for (Object mapping : mappings) {
            ((Map<?, ?>) properties(mapping).getPropertyValue("handlerMethods")).forEach((info, handler) -> {
                Method method = (Method) properties(handler).getPropertyValue("method");
                Class<?> type = handlerClass(beans, properties(handler).getPropertyValue("bean"), method);
                addRoutes(routes, properties(info), type, AopUtils.getMostSpecificMethod(method, type),
                        packages.stream().anyMatch(name -> (type.getPackageName() + ".").startsWith(name + ".")));
            });
        }
        // Two mappings may have the same route.
        return routes.stream().distinct().sorted(Comparator.comparing(Route::path).thenComparing(Route::toString))
                .toList();
    }

    private static List<?> controllerMappings(ConfigurableApplicationContext context) {
        ClassLoader loader = context.getClassLoader();
        if (!ClassUtils.isPresent(HANDLER_MAPPING, loader)) return List.of();
        // A bean may hold mappings that aren't beans, as Spring Data REST's does. Actuator looks into it this way too.
        return context.getBeansOfType(ClassUtils.resolveClassName(HANDLER_MAPPING, loader)).values().stream()
                .flatMap(bean -> bean instanceof Iterable<?> held
                        ? StreamSupport.stream(held.spliterator(), false) : Stream.of(bean))
                .filter(ClassUtils.resolveClassName(CONTROLLER_MAPPING, loader)::isInstance).toList();
    }

    private static Set<String> applicationPackages(ConfigurableListableBeanFactory beans) {
        Set<String> packages = new HashSet<>();
        if (AutoConfigurationPackages.has(beans)) packages.addAll(AutoConfigurationPackages.get(beans));
        for (String name : beans.getBeanDefinitionNames()) {
            if (beans.getBeanDefinition(name) instanceof ScannedGenericBeanDefinition scanned) {
                packages.add(ClassUtils.getPackageName(scanned.getBeanClassName()));
            }
        }
        return packages;
    }

    /** The class the application wrote for {@code handler}, which is a bean's name or an object. */
    private static Class<?> handlerClass(ConfigurableListableBeanFactory beans, Object handler, Method method) {
        // Spring knows the class it made a bean's proxy for. The type it mapped the handler with may be less than that:
        // the proxy, or the type a @Bean method declares.
        Class<?> type = handler instanceof String name
                ? AutoProxyUtils.determineTargetClass(beans, name) : handler.getClass();
        // A lambda's class has another name in every run: the top-level class that it is in stands for it.
        if (type.isHidden()) type = type.getNestHost();
        // Behind a proxy that the application made itself there may be no class, only the interface.
        return Proxy.isProxyClass(type) ? method.getDeclaringClass() : ClassUtils.getUserClass(type);
    }

    private static void addRoutes(List<Route> routes, BeanWrapper info, Class<?> type, Method method,
            boolean application) {
        List<String> verbs = texts(info, "methodsCondition.methods");
        String custom = custom(info.getPropertyValue("customCondition"));
        Source source = new Source(method);
        for (String path : texts(info, "patternValues")) {
            for (String verb : verbs.isEmpty() ? List.of("ANY") : verbs) {
                routes.add(new Route(verb, path, texts(info, "consumesCondition.expressions"),
                        texts(info, "producesCondition.expressions"), texts(info, "paramsCondition.expressions"),
                        texts(info, "headersCondition.expressions"), version(info), custom, type.getName(),
                        method.getName(), Stream.of(method.getParameterTypes()).map(Class::getTypeName).toList(),
                        method.getDeclaringClass().getName(), source.file, source.line, application));
            }
        }
    }

    private static List<String> texts(BeanWrapper info, String property) {
        return ((Collection<?>) info.getPropertyValue(property)).stream().map(String::valueOf).sorted().toList();
    }

    private static String version(BeanWrapper info) {
        if (!info.isReadableProperty("versionCondition")) return null;
        // "[1.2+]", or "[]" without a version. The condition's own getVersion() leaves out the "+".
        String text = info.getPropertyValue("versionCondition").toString();
        return text.equals("[]") ? null : text.substring(1, text.length() - 1);
    }

    /** The condition's class and its own text, without the hash codes in it, which are new in every run. */
    private static String custom(Object condition) {
        if (condition == null) return null;
        String name = condition.getClass().getName();
        String text = condition.toString().replaceAll("@[0-9a-f]+\\b", "");
        return text.equals(name) ? name : name + " " + text;
    }

    private static BeanWrapper properties(Object object) {
        return PropertyAccessorFactory.forBeanPropertyAccess(object);
    }

    /** Where a method's code is, as its class file says: the source file, and the smallest line in the line table. */
    private static final class Source extends ClassVisitor {
        private final Method method;
        private String file;
        private Integer line;

        Source(Method method) {
            super(SpringAsmInfo.ASM_VERSION);
            this.method = method;
            Class<?> type = method.getDeclaringClass();
            try (InputStream bytes = type.getResourceAsStream(ClassUtils.getClassFileName(type))) {
                new ClassReader(bytes).accept(this, ClassReader.SKIP_FRAMES);
            } catch (IOException absent) {
                // A class made at run time has no class file to say.
            }
        }

        @Override
        public void visitSource(String source, String debug) {
            file = source;
        }

        @Override
        public MethodVisitor visitMethod(int access, String name, String descriptor, String generic, String[] errors) {
            if (!name.equals(method.getName()) || !descriptor.equals(Type.getMethodDescriptor(method))) return null;
            return new MethodVisitor(api) {
                @Override
                public void visitLineNumber(int number, Label start) {
                    // Not in order: the arguments of a call come first, even when they are on the lines below it.
                    line = line == null ? number : Math.min(line, number);
                }
            };
        }
    }
}
