package projections.spring;

import java.lang.reflect.Executable;
import java.lang.reflect.Parameter;

/**
 * What identifies a dependency among its bean's: a field by its name, and a constructor, factory-method or method
 * parameter by the type it requests and its occurrence among its executable's parameters requesting that type ("#2"
 * for the second), never its position. So inserting a parameter (into a base class's constructor many beans inherit,
 * say) adds one dependency rather than shifting every later one, and the position is no part of the dependency either.
 */
final class DependencyPoints {
    private DependencyPoints() {}

    /** The parameter at {@code index}'s requested type, with its occurrence after the first. */
    static String requested(Executable executable, int index) {
        Parameter[] parameters = executable.getParameters();
        String type = parameters[index].getParameterizedType().getTypeName();
        int occurrence = 1;
        for (int earlier = 0; earlier < index; earlier++) {
            if (parameters[earlier].getParameterizedType().getTypeName().equals(type)) occurrence++;
        }
        return occurrence == 1 ? type : type + "#" + occurrence;
    }
}
