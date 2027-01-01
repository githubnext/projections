package projections.spring.routes;

import java.io.IOException;
import java.io.InputStream;
import java.lang.reflect.Method;
import java.lang.reflect.Proxy;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Collection;
import java.util.Comparator;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import java.util.stream.Collectors;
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
import org.springframework.util.ObjectUtils;
import projections.spring.launch.Launch;

/**
 * Reads the routes of a started application's Spring MVC controllers from the handler mappings in its context. It reads
 * neither functional routes ({@code RouterFunction}) nor WebFlux's, nor those in a context below the application's, as
 * a second {@code DispatcherServlet} may have.
 *
 * <p>It names Spring MVC's types and properties in text. It is compiled against the application's own classpath, and
 * there a reactive application, or one without the web, has no Spring MVC: a type's name would stop the compiler before
 * a {@link Launch.Failure} could say what is wrong. The version condition, new in Spring Framework 7, is read the same
 * way.
 */
public final class RouteReader {
    private static final String HANDLER_MAPPING = "org.springframework.web.servlet.HandlerMapping";
    private static final String CONTROLLER_MAPPING =
            "org.springframework.web.servlet.mvc.method.RequestMappingInfoHandlerMapping";
    private static final String COMPOSITE_CONDITION =
            "org.springframework.web.servlet.mvc.condition.CompositeRequestCondition";

    /**
     * What {@code Object.toString} says: the name of the object's class, which may be an array's, and its hash code.
     * The hash code is new in every run, and so are the number and the address in the name of a lambda's class.
     */
    private static final Pattern DEFAULT_TEXT = Pattern.compile("""
            ( \\[+ (?: L [^;]+ ; | [BCDFIJSZ] )
            | (?<! [\\p{javaJavaIdentifierPart}.] ) [\\p{javaJavaIdentifierPart}.]+? )
            ( (?: \\$ \\d+ )? /0x [0-9a-f]+ )?
            @ [0-9a-f]{1,8} \\b""", Pattern.COMMENTS);

    private RouteReader() {}

    /**
     * Every route in {@code context}, sorted by path, then by method, then by everything else in {@link Route}'s order.
     * Two are equal when they differ only in conditions of the application's own whose text is the same.
     *
     * @param context the application's context, started
     * @param classes the directories that the application's own project was compiled into
     * @throws Launch.Failure when the context has no handler mapping of Spring MVC's
     */
    public static List<Route> read(ConfigurableApplicationContext context, List<Path> classes) throws Launch.Failure {
        List<?> mappings = controllerMappings(context);
        if (mappings.isEmpty()) {
            throw new Launch.Failure("The application has no Spring MVC handler mapping: it is reactive, it isn't a web"
                    + " application, another framework serves its routes, or its main method starts another application"
                    + " first");
        }
        ConfigurableListableBeanFactory beans = context.getBeanFactory();
        Set<String> packages = applicationPackages(beans);
        List<Route> routes = new ArrayList<>();
        for (Object mapping : mappings) {
            List<Route> mapped = new ArrayList<>();
            ((Map<?, ?>) properties(mapping).getPropertyValue("handlerMethods")).forEach((info, handler) -> {
                Method method = (Method) properties(handler).getPropertyValue("method");
                Class<?> type = handlerClass(beans, properties(handler).getPropertyValue("bean"), method);
                Source source = new Source(AopUtils.getMostSpecificMethod(method, type), classes);
                addRoutes(mapped, properties(info), type, source,
                        packages.stream().anyMatch(name -> (type.getPackageName() + ".").startsWith(name + ".")));
            });
            mapped.removeAll(routes); // Two mappings may have the same route.
            routes.addAll(mapped);
        }
        return routes.stream().sorted(Comparator.comparing(Route::path).thenComparing(Route::toString)).toList();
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
        // Spring knows the class it made a proxy for. The type it mapped the handler with may be less than that: the
        // proxy, or the type a @Bean method declares.
        Class<?> type = handler instanceof String name
                ? AutoProxyUtils.determineTargetClass(beans, name) : AopUtils.getTargetClass(handler);
        // A lambda's class has another name in every run: the top-level class that it is in stands for it.
        if (type.isHidden()) type = type.getNestHost();
        // Behind a proxy that the application made itself there may be no class, only the interface.
        return Proxy.isProxyClass(type) ? method.getDeclaringClass() : ClassUtils.getUserClass(type);
    }

    private static void addRoutes(List<Route> routes, BeanWrapper info, Class<?> type, Source source,
            boolean application) {
        List<String> verbs = texts(info, "methodsCondition.methods");
        String custom = custom(info.getPropertyValue("customCondition"));
        Method method = source.method;
        for (String path : texts(info, "patternValues")) {
            for (String verb : verbs.isEmpty() ? List.of("ANY") : verbs) {
                routes.add(new Route(verb, path, texts(info, "consumesCondition.expressions"),
                        texts(info, "producesCondition.expressions"), texts(info, "paramsCondition.expressions"),
                        texts(info, "headersCondition.expressions"), version(info), type.getName(), method.getName(),
                        Stream.of(method.getParameterTypes()).map(Class::getTypeName).toList(),
                        method.getDeclaringClass().getName(), source.file, source.line, source.inProject, application,
                        custom));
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

    /**
     * The condition's class and its own text. Of several, it is their classes and then their texts, in order of class
     * and joined with {@code &}.
     */
    private static String custom(Object condition) {
        List<Object> conditions = conditions(condition)
                .sorted(Comparator.comparing(each -> each.getClass().getName())).toList();
        if (conditions.isEmpty()) return null;
        String name = conditions.stream().map(each -> each.getClass().getName()).collect(Collectors.joining("&"));
        String text = conditions.stream().map(RouteReader::text).collect(Collectors.joining("&"));
        return text.equals(name) ? name : name + " " + text;
    }

    /** {@code condition}, or those that one of Spring's holds. Any of them may be null. */
    private static Stream<Object> conditions(Object condition) {
        if (condition == null) return Stream.empty();
        if (!condition.getClass().getName().equals(COMPOSITE_CONDITION)) return Stream.of(condition);
        return ((Collection<?>) properties(condition).getPropertyValue("conditions")).stream()
                .flatMap(RouteReader::conditions);
    }

    /** What a condition says, without the hash codes in it, which are new in every run. */
    private static String text(Object condition) {
        ClassLoader loader = condition.getClass().getClassLoader();
        String text = condition.toString().replace("@" + ObjectUtils.getIdentityHexString(condition), "");
        // The rest may be the application's own, such as "tenant@123": only after a class's name is it a hash code.
        return DEFAULT_TEXT.matcher(text).replaceAll(found -> Matcher.quoteReplacement(
                found.group(2) != null || ClassUtils.isPresent(found.group(1), loader)
                        ? found.group(1) : found.group()));
    }

    private static BeanWrapper properties(Object object) {
        return PropertyAccessorFactory.forBeanPropertyAccess(object);
    }

    /**
     * Where a method's code is, as its class file says: the source file, and the smallest line in the line table. Also
     * whether that class file is one of the application's own project.
     */
    private static final class Source extends ClassVisitor {
        private final Method method;
        private final boolean inProject;
        private String file;
        private Integer line;

        Source(Method method, List<Path> classes) {
            super(SpringAsmInfo.ASM_VERSION);
            this.method = method;
            Class<?> type = method.getDeclaringClass();
            String path = ClassUtils.convertClassNameToResourcePath(type.getName()) + ClassUtils.CLASS_FILE_SUFFIX;
            inProject = classes.stream().anyMatch(directory -> Files.exists(directory.resolve(path)));
            try (InputStream bytes = type.getResourceAsStream(ClassUtils.getClassFileName(type))) {
                new ClassReader(bytes).accept(this, ClassReader.SKIP_FRAMES);
            } catch (IOException | RuntimeException unreadable) {
                // A class made at run time has no class file, and Spring can't read that of a Java newer than it knows.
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
