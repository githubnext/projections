package com.githubnext.projections.extractor;

import static com.githubnext.projections.extractor.TestRunner.assertEqual;
import static com.githubnext.projections.extractor.TestRunner.assertThrows;
import static com.githubnext.projections.extractor.TestRunner.assertTrue;

import com.githubnext.projections.extractor.TestRunner.Test;
import com.githubnext.projections.extractor.json.Json;
import com.githubnext.projections.extractor.schema.Entity;
import com.githubnext.projections.extractor.schema.Extraction;
import com.githubnext.projections.extractor.testing.Composition;
import com.githubnext.projections.extractor.testing.Preservation;
import com.githubnext.projections.extractor.testing.PreservationException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;

/** Reading the revision's files safely, drawing a graph, and the extension conformance harness. */
final class PathsTest {
    /** A request for a materialized copy of the revision in {@code root}, its project {@code project}. */
    private static Request request(Path root, String project, String scope) {
        String scoped = scope == null ? "" : ",\"scope\":[" + scope + "]";
        return Request.read("{\"protocolVersion\":0,\"projection\":{\"id\":\"p\",\"definition\":{\"id\":\"p\"}},"
                + "\"repository\":{\"mode\":\"materialized\",\"root\":" + Json.quote(root.toString())
                + ",\"project\":\"" + project + "\",\"revision\":{\"kind\":\"commit\",\"ref\":\"HEAD\","
                + "\"commit\":\"0123456789abcdef0123456789abcdef01234567\",\"dirty\":false}" + scoped + "},"
                + "\"capabilities\":{\"trusted\":true,\"network\":false}}");
    }

    @Test
    void readsTheRevisionsFilesInsideItAlone() throws Exception {
        Path root = Files.createTempDirectory("projections-java-paths");
        Files.createDirectories(root.resolve("app/src"));
        Files.writeString(root.resolve("app/src/a.txt"), "é");
        Files.writeString(root.resolve("shared.txt"), "shared");
        Files.createSymbolicLink(root.resolve("app/link.txt"), root.resolve("shared.txt"));
        Request request = request(root, "app", null);
        assertEqual("é", request.readText("src/a.txt"));
        assertEqual("shared", request.readText("../shared.txt"));
        assertEqual("app/src", request.repositoryPath("./src/"));
        assertThrows(ExtractorInputException.class, () -> request.readText("../../outside.txt"));
        ExtractorInputException linked = assertThrows(ExtractorInputException.class, () -> request.readText("link.txt"));
        assertEqual("Extractor input may not traverse symlinks: app/link.txt", linked.getMessage());
        assertThrows(ExtractorInputException.class, () -> request.readText("src/missing.txt"));
        Files.write(root.resolve("app/src/b.bin"), new byte[] {(byte) 0xff});
        assertThrows(java.io.IOException.class, () -> request(root, "app", null).readText("src/b.bin"));
        ExtractorInputException outside =
                assertThrows(ExtractorInputException.class, () -> request(root, "app", "\"app/src\"").readText("../shared.txt"));
        assertTrue(outside.getMessage().startsWith("The extractor read shared.txt, outside its declared scope (app/src)"), outside.getMessage());
        assertEqual("é", new String(request.readBytes("src/a.txt", 2), StandardCharsets.UTF_8));
        assertThrows(java.io.IOException.class, () -> request(root, "app", null).readBytes("src/a.txt", 1));
    }

    @Test
    void saysWhyWindowsCantWriteAName() {
        assertEqual(null, RepositoryPaths.windowsReason("src/a.txt"));
        assertEqual("Windows doesn't allow ':' in file names", RepositoryPaths.windowsReason("a:b"));
        assertEqual("Windows drops a trailing dot or space from file names", RepositoryPaths.windowsReason("dir./a"));
        assertEqual("COM1 is a reserved device name on Windows", RepositoryPaths.windowsReason("COM1.txt"));
    }

    @Test
    void drawsAGraphOnceByIdInOrder() {
        Graph graph = new Graph("spring");
        graph.add(new Entity().id("spring:b").kind("bean").label("B"));
        graph.add(new Entity().id("spring:a").kind("bean").label("A"));
        graph.add(new Entity().id("spring:a").kind("bean").label("ignored"));
        graph.connect("injects", "spring:a", "spring:b");
        assertThrows(IllegalArgumentException.class, () -> graph.draw(new Entity().id("spring:c").kind("bean").label("C")));
        assertEqual("team:owner", graph.draw(new Entity().id("team:owner").kind("owner").label("O")));
        Extraction extraction = graph.toExtraction("graph/v0");
        assertEqual(List.of("spring:a", "spring:b", "team:owner"), extraction.entities().stream().map(Entity::id).toList());
        assertEqual("A", extraction.entities().get(0).label());
        assertEqual("injects:spring:a->spring:b", extraction.relationships().get(0).id());
    }

    @Test
    void checksAnExtensionPreservesItsBuiltIn() {
        Extraction builtIn = new Extraction().schema("graph/v0");
        builtIn.entities().add(new Entity().id("a").kind("k").label("A"));
        Composition composition = Preservation.compose(() -> copy(builtIn), () -> {
            Extraction extended = copy(builtIn);
            extended.entities().add(new Entity().id("team:x").kind("k").label("X"));
            return extended;
        });
        assertEqual(List.of("team:x"), composition.added());
        PreservationException changed = assertThrows(PreservationException.class, () -> Preservation.compose(() -> copy(builtIn), () -> {
            Extraction extended = copy(builtIn);
            extended.entities().get(0).label("B");
            return extended;
        }));
        assertEqual("The extension changed built-in item a", changed.getMessage());
    }

    private static Extraction copy(Extraction extraction) {
        return Extraction.of(extraction.json().deepCopy());
    }
}
