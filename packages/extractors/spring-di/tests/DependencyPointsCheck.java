package projections.spring;

import java.lang.reflect.Constructor;
import java.util.List;

/**
 * Prints, through {@link DependencyPoints}, what identifies each constructor parameter of a class before and after a
 * parameter is inserted before the others: src/tests.rs checks that the insertion is the only new one, and that a type
 * requested again is its second occurrence.
 */
public final class DependencyPointsCheck {
    static final class Repository {}
    static final class Gateway {}
    static final class Audit {}
    static final class Before {
        Before(Repository repository, Gateway payments, Repository archive, List<Gateway> all) {}
    }
    static final class After {
        After(Audit audit, Repository repository, Gateway payments, Repository archive, List<Gateway> all) {}
    }

    public static void main(String[] args) {
        for (Class<?> type : List.of(Before.class, After.class)) {
            Constructor<?> constructor = type.getDeclaredConstructors()[0];
            StringBuilder line = new StringBuilder();
            for (int index = 0; index < constructor.getParameterCount(); index++) {
                if (index > 0) line.append(' ');
                line.append(DependencyPoints.requested(constructor, index).replace("projections.spring.DependencyPointsCheck$", ""));
            }
            System.out.println(line);
        }
    }
}
