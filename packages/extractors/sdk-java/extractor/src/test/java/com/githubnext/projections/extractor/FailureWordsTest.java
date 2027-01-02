package com.githubnext.projections.extractor;

import static com.githubnext.projections.extractor.TestRunner.assertEqual;
import static com.githubnext.projections.extractor.TestRunner.assertTrue;

import com.githubnext.projections.extractor.TestRunner.Test;
import com.githubnext.projections.extractor.json.JsonArray;

/** A failure's summary as the SDKs' catalog's messages, beside its English. */
final class FailureWordsTest {
    /** {@code error}'s summary, then its words as JSON writes them ({@code null} for none). */
    private static String worded(Throwable error, Summaries summaries) {
        FailureSummary.Worded worded = FailureSummary.worded(error, summaries);
        JsonArray words = worded.words();
        return worded.summary() + "\n" + (words == null ? "null" : words.toJson());
    }

    private static String worded(Throwable error) {
        return worded(error, Summaries.SDK);
    }

    /** {@code failed} as a command whose purpose is {@code purpose} throws it. */
    private static ToolException purposed(String purpose, ToolException failed) {
        try {
            new ToolCommand("make").purpose(purpose).purposed(() -> {
                throw failed;
            });
        } catch (ToolException thrown) {
            return thrown;
        }
        throw new AssertionError("the command didn't throw");
    }

    private static ToolFailedException exited(String tool, int code) {
        return new ToolFailedException(tool, code, new byte[0], new byte[0]);
    }

    @Test
    void aFailedToolsWordsAreItsPurposeThenHowItEnded() {
        ToolException failed = purposed(" Fetching\n the  packages ", exited("make", 3));
        assertEqual(
                "Fetching the packages failed: make exited with exit code 3\n"
                        + "[{\"id\":\"sdk.purpose-failed\",\"args\":{\"purpose\":\"Fetching the packages\"}},"
                        + "{\"id\":\"sdk.tool-exited\",\"args\":{\"tool\":\"make\",\"code\":3}}]",
                worded(failed));
        // Messages the extractor chose to share are its own words.
        assertTrue(worded(failed, Summaries.MESSAGES).endsWith("\nnull"), "no words with Summaries.MESSAGES");
        assertEqual(
                "The stage `restore` failed: Could not start projections-no-such-tool\n"
                        + "[{\"id\":\"sdk.composition-stage-failed\",\"args\":{\"stage\":\"`restore`\"}},"
                        + "{\"id\":\"sdk.tool-not-started\",\"args\":{\"tool\":\"projections-no-such-tool\"}}]",
                worded(new StageFailedException("restore", new ToolNotStartedException("projections-no-such-tool", null))));
        assertEqual(
                "make failed\n[{\"id\":\"sdk.tool-failed\",\"args\":{\"tool\":\"make\"}}]",
                worded(new ToolException("Extractor tool stdout is not UTF-8", "make", null)));
        // A summary without the tool's name has no message of the catalog's.
        assertEqual("A tool failed\nnull", worded(new ToolException("It broke")));
    }

    @Test
    void anErrorTheSdkHasNoOtherWordsForIsSaidWithItsType() {
        assertEqual(
                "The stage `tables` failed with java.lang.IllegalStateException\n"
                        + "[{\"id\":\"sdk.composition-stage-failed-with-type\","
                        + "\"args\":{\"stage\":\"`tables`\",\"type\":\"java.lang.IllegalStateException\"}}]",
                worded(new StageFailedException("tables", new IllegalStateException("token s3cr3t"))));
    }

    @Test
    void aToolOverALimitSaysWhichAndWhatRaisesIt() {
        assertEqual(
                "[{\"id\":\"sdk.tool-output-too-large\",\"args\":{\"tool\":\"make\",\"setting\":\"maxStdout\","
                        + "\"most\":" + Contract.MAX_STDOUT + ",\"written\":1500,\"limit\":1000,\"over\":\"command\","
                        + "\"extraction\":2000}}]",
                FailureSummary.worded(new ToolOutputTooLargeException("make", 1000, 1500L, 2000), Summaries.SDK).words().toJson());
        assertEqual(
                "[{\"id\":\"sdk.tool-output-too-large\",\"args\":{\"tool\":\"make\",\"setting\":\"maxStdout\","
                        + "\"most\":" + Contract.MAX_STDOUT + ",\"over\":\"most\"}}]",
                FailureSummary.worded(new ToolOutputTooLargeException("make", 1000, null, null), Summaries.SDK).words().toJson());
    }

    @Test
    void aSummaryCutToItsBoundHasNoWordsWhichWouldSayMore() {
        String purpose = "Building ".repeat(120);
        for (ToolException cut : new ToolException[] {purposed(purpose, exited("make", 3)), exited("x".repeat(1000), 3)}) {
            String said = worded(cut);
            assertTrue(said.endsWith("\u2026\nnull"), said);
        }
    }

    @Test
    void aSizeIsSaidInWholeTenthsWithAHalfRoundedUpAsTheCatalogSaysIt() {
        assertEqual("1.3 MiB", ToolRunner.size(1310720));
        assertEqual("1.1 MiB", ToolRunner.size(1153433));
        assertEqual("2.0 MiB", ToolRunner.size(2097151));
        assertEqual("3 MiB", ToolRunner.size(3 * Limits.MEBIBYTE));
    }
}
