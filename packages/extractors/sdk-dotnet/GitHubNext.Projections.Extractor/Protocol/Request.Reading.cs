using System.Globalization;
using System.Text.Json;
using System.Text.Json.Nodes;

namespace GitHubNext.Projections.Extractor;

public sealed partial class Request
{
    /// <summary>
    /// The extractor request on stdin, checked: one this SDK speaks. Fails with the shared message when there is none
    /// (stdin is a terminal), it isn't JSON or a JSON object, or it speaks another protocol version.
    /// </summary>
    public static Request ReadStdin()
    {
        if (!Console.IsInputRedirected)
        {
            throw new InvalidOperationException(Messages.NoRequest);
        }

        using var stdin = Console.OpenStandardInput();
        return Read(stdin);
    }

    /// <summary>The extractor request in <paramref name="input"/>, checked as <see cref="ReadStdin"/> checks it.</summary>
    public static Request Read(Stream input)
    {
        ArgumentNullException.ThrowIfNull(input);
        return Read(Bounded(input));
    }

    /// <summary>The extractor request <paramref name="json"/>, checked as <see cref="ReadStdin"/> checks it.</summary>
    public static Request Read(string json) => Read(System.Text.Encoding.UTF8.GetBytes(json));

    private static Request Read(byte[] bytes)
    {
        JsonNode? value;
        try
        {
            value = JsonNode.Parse(bytes);
        }
        catch (JsonException error)
        {
            throw new FormatException(Messages.Say(Messages.RequestNotJson, ("error", error.Message)), error);
        }

        if (value is not JsonObject request)
        {
            throw new FormatException(Messages.RequestNotObject);
        }

        var protocolVersion = Contract.ProtocolVersion.ToString(CultureInfo.InvariantCulture);
        if (!request.TryGetPropertyValue("protocolVersion", out var version))
        {
            throw new FormatException(Messages.Say(Messages.RequestNoProtocolVersion, ("protocolVersion", protocolVersion)));
        }

        if (!SpeaksThisProtocol(version))
        {
            throw new FormatException(Messages.Say(
                Messages.RequestProtocolVersion,
                ("version", Words.Quoted(version)),
                ("protocolVersion", protocolVersion)));
        }

        // 0.0 and 0e0 are this protocol's too, which reading the version as an integer wouldn't accept.
        request["protocolVersion"] = Contract.ProtocolVersion;
        return request.Deserialize<Request>() ?? throw new FormatException(Messages.RequestNotObject);
    }

    /// <summary>Whether <paramref name="version"/> is this protocol's: the number 0, however JSON writes it.</summary>
    private static bool SpeaksThisProtocol(JsonNode? version) =>
        version is JsonValue number
        && number.GetValueKind() == JsonValueKind.Number
        && number.GetValue<double>() == Contract.ProtocolVersion;

    /// <summary>All of <paramref name="input"/>, failing past the most a request may hold with its upstream extractions.</summary>
    private static byte[] Bounded(Stream input)
    {
        const long most = (long)Contract.MaxRequestBytes + Contract.MaxUpstreamBytes;
        using var buffer = new MemoryStream();
        var chunk = new byte[Limits.ReadChunkBytes];
        int read;
        while ((read = input.Read(chunk)) > 0)
        {
            if (buffer.Length + read > most)
            {
                throw new InvalidDataException($"The extractor request on stdin is over {most} bytes, the most it holds with its upstream extractions");
            }

            buffer.Write(chunk, 0, read);
        }

        return buffer.ToArray();
    }
}
