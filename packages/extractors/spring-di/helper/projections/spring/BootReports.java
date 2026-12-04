package projections.spring;

import java.io.File;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.TreeMap;
import java.util.TreeSet;

/** What Spring Boot reports about the application, read reflectively: its auto-configuration packages and condition evaluation. */
final class BootReports {
    private static final String AUTO_CONFIGURATION_PACKAGES = "org.springframework.boot.autoconfigure.AutoConfigurationPackages";
    private static final String CONDITION_REPORT = "org.springframework.boot.autoconfigure.condition.ConditionEvaluationReport";

    private BootReports() {}

    @SuppressWarnings("unchecked")
    static List<String> autoConfigurationPackages(Class<?> application, RecordingBeanFactory factory) {
        try {
            Class<?> type = Class.forName(AUTO_CONFIGURATION_PACKAGES, false, application.getClassLoader());
            if ((boolean) type.getMethod("has", org.springframework.beans.factory.BeanFactory.class).invoke(null, factory)) {
                return (List<String>) type.getMethod("get", org.springframework.beans.factory.BeanFactory.class).invoke(null, factory);
            }
        } catch (ReflectiveOperationException ignored) {
            // Without Spring Boot's auto-configuration, the main class's package is the application.
        }
        return List.of(application.getPackageName());
    }

    /**
     * Spring Boot's condition evaluation report: why each configuration class and @Bean method was registered.
     * A message that names a file in a directory on the classpath (such as the bundle MessageSourceAutoConfiguration
     * found) names it relative to that directory, because where the build puts its class and resource directories
     * differs between machines and runs.
     */
    static Map<String, List<String>> conditions(Class<?> application, RecordingBeanFactory factory) {
        List<String> prefixes = directoryPrefixes(classpathDirectories());
        Map<String, List<String>> result = new TreeMap<>();
        try {
            Class<?> type = Class.forName(CONDITION_REPORT, false, application.getClassLoader());
            Object report = type.getMethod("get", org.springframework.beans.factory.config.ConfigurableListableBeanFactory.class).invoke(null, factory);
            Map<?, ?> sources = (Map<?, ?>) type.getMethod("getConditionAndOutcomesBySource").invoke(report);
            for (Map.Entry<?, ?> entry : sources.entrySet()) {
                List<String> messages = new ArrayList<>();
                for (Object conditionAndOutcome : (Iterable<?>) entry.getValue()) {
                    Object outcome = conditionAndOutcome.getClass().getMethod("getOutcome").invoke(conditionAndOutcome);
                    Object match = outcome.getClass().getMethod("isMatch").invoke(outcome);
                    Object message = outcome.getClass().getMethod("getMessage").invoke(outcome);
                    if (Boolean.TRUE.equals(match) && message != null) messages.add(withoutPrefixes(message.toString(), prefixes));
                }
                if (!messages.isEmpty()) result.put(String.valueOf(entry.getKey()), messages);
            }
        } catch (ReflectiveOperationException | RuntimeException ignored) {
            // Plain Spring applications have no condition report.
        }
        return result;
    }

    /** The directories on the runtime classpath: the application's class and resource directories, and its modules'. */
    static List<Path> classpathDirectories() {
        List<Path> directories = new ArrayList<>();
        for (String entry : System.getProperty("java.class.path", "").split(File.pathSeparator)) {
            try {
                Path path = Path.of(entry);
                if (!entry.isEmpty() && Files.isDirectory(path)) directories.add(path);
            } catch (RuntimeException ignored) {
                // An entry that is not a path names no directory.
            }
        }
        return directories;
    }

    /**
     * Each directory as a message can spell it, with the separator that follows it: as given and as resolved,
     * with native and URL separators. Longest first, so a nested directory is removed whole.
     */
    static List<String> directoryPrefixes(List<Path> directories) {
        Set<String> prefixes = new TreeSet<>(Comparator.comparingInt(String::length).reversed().thenComparing(Comparator.naturalOrder()));
        for (Path directory : directories) {
            List<Path> spellings = new ArrayList<>(List.of(directory.toAbsolutePath().normalize()));
            try {
                spellings.add(directory.toRealPath());
            } catch (IOException | RuntimeException ignored) {
                // A directory that cannot be resolved is only spelled as given.
            }
            for (Path spelling : spellings) {
                String text = spelling.toString();
                prefixes.add(text + File.separator);
                prefixes.add(text.replace(File.separatorChar, '/') + "/");
            }
        }
        return List.copyOf(prefixes);
    }

    static String withoutPrefixes(String message, List<String> prefixes) {
        String result = message;
        for (String prefix : prefixes) result = result.replace(prefix, "");
        return result;
    }
}
