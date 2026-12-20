using System.Text.Json.Nodes;

namespace GitHubNext.Projections.Extractor.Tests;

public class CanonicalJsonTests
{
    [Fact]
    public void KeysAreInUtf16OrderWithoutWhitespace() =>
        Assert.Equal(
            """{"":6,"A":5,"a":{"b":[],"c":null},"😀":3,"～":4}""",
            CanonicalJson.Write(JsonNode.Parse("""{"～": 4, "a": {"c": null, "b": []}, "😀": 3, "A": 5, "": 6}""")));

    [Theory]
    [InlineData("0", "0")]
    [InlineData("-0", "0")]
    [InlineData("1.0", "1")]
    [InlineData("100.25", "100.25")]
    [InlineData("9007199254740991", "9007199254740991")]
    [InlineData("123456789012345680000", "123456789012345680000")]
    [InlineData("1e21", "1e+21")]
    [InlineData("0.000001", "0.000001")]
    [InlineData("1e-7", "1e-7")]
    [InlineData("-1.5e300", "-1.5e+300")]
    [InlineData("5e-324", "5e-324")]
    public void NumbersAreWrittenAsJavaScriptWritesThem(string json, string expected) =>
        Assert.Equal(expected, CanonicalJson.Write(JsonNode.Parse(json)));

    [Fact]
    public void ClrNumbersAreWrittenAsJsonReadsThem() =>
        Assert.Equal("[0.1,42,2.5,0.1]", CanonicalJson.Write(new JsonArray(0.1, 42, 2.5m, 0.1f)));

    [Fact]
    public void StringsEscapeOnlyWhatJsonMust() =>
        Assert.Equal(
            "\"q \\\" b \\\\ n \\n bell \\u0007 / é 😀 lone \\udc00\"",
            CanonicalJson.Write(JsonValue.Create("q \" b \\ n \n bell \u0007 / é 😀 lone \udc00")));

    [Theory]
    [InlineData(double.NaN, "NaN")]
    [InlineData(double.PositiveInfinity, "Infinity")]
    [InlineData(double.NegativeInfinity, "-Infinity")]
    public void ANonFiniteNumberIsAnError(double number, string name)
    {
        var error = Assert.Throws<ArgumentException>(() => CanonicalJson.Write(new JsonObject { ["a"] = new JsonArray(1, number) }));
        Assert.Equal($"JSON numbers are finite, not {name}", error.Message);
    }
}
