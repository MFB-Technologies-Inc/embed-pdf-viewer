using System.Formats.Asn1;
using System.Net;
using System.Net.Http.Headers;
using System.Net.Sockets;

namespace DocsSamples;

#region revocation-route
/// <summary>Asks a certificate's issuer for the viewer. The address comes out of a PDF, so don't trust it.</summary>
public sealed class IssuerClient
{
    static readonly IPNetwork[] NotPublic =
    [
        .. new[]
        {
            "0.0.0.0/8", "10.0.0.0/8", "100.64.0.0/10", "127.0.0.0/8", "169.254.0.0/16", "172.16.0.0/12", "192.0.0.0/24",
            "192.0.2.0/24", "192.168.0.0/16", "198.18.0.0/15", "198.51.100.0/24", "203.0.113.0/24", "224.0.0.0/3",
            "2001::/23", "2001:db8::/32", "2002::/16",
        }.Select(range => IPNetwork.Parse(range)),
    ];
    static readonly IPNetwork PublicIPv6 = IPNetwork.Parse("2000::/3");

    readonly HttpClient http = new(new SocketsHttpHandler
    {
        UseProxy = false,
        MaxAutomaticRedirections = 3,
        // Runs for each host, a redirect's too, and connects to the very addresses it checked.
        ConnectCallback = async (context, stop) =>
        {
            var addresses = await Dns.GetHostAddressesAsync(context.DnsEndPoint.Host, stop);
            if (addresses.Length == 0 || !addresses.All(IsPublic)) throw new HttpRequestException("Not a public address.");
            var socket = new Socket(SocketType.Stream, ProtocolType.Tcp) { NoDelay = true };
            try
            {
                await socket.ConnectAsync(addresses, context.DnsEndPoint.Port, stop);
                return new NetworkStream(socket, ownsSocket: true);
            }
            catch
            {
                socket.Dispose();
                throw;
            }
        },
    })
    {
        Timeout = TimeSpan.FromSeconds(10),
        MaxResponseContentBufferSize = 2 * 1024 * 1024,
    };

    static bool IsPublic(IPAddress address)
    {
        if (address.IsIPv4MappedToIPv6) address = address.MapToIPv4();
        return !NotPublic.Any(range => range.Contains(address))
            && (address.AddressFamily == AddressFamily.InterNetwork || PublicIPv6.Contains(address));
    }

    /// <summary>The issuer's bytes, or null when it gave no usable answer. The arguments are the members of the viewer's JSON.</summary>
    public async Task<byte[]?> AskAsync(string kind, Uri url, byte[]? body, CancellationToken stop)
    {
        if (!url.IsAbsoluteUri || url.Scheme is not ("http" or "https")) return null;

        using var question = new HttpRequestMessage(kind == "ocsp" ? HttpMethod.Post : HttpMethod.Get, url);
        if (kind == "ocsp")
        {
            question.Content = new ByteArrayContent(body ?? []);
            question.Content.Headers.ContentType = new MediaTypeHeaderValue("application/ocsp-request");
        }

        try
        {
            using var response = await http.SendAsync(question, stop);
            if (response.StatusCode != HttpStatusCode.OK) return null;
            var answer = await response.Content.ReadAsByteArrayAsync(stop);

            // Pass on only what was asked for, so nobody can read a web page through this route.
            var reader = new AsnReader(answer, AsnEncodingRules.DER);
            var first = reader.ReadSequence().PeekTag();
            reader.ThrowIfNotEmpty();
            var fits = kind switch
            {
                "ocsp" => first == new Asn1Tag(UniversalTagNumber.Enumerated),
                "crl" => first == Asn1Tag.Sequence,
                "issuer" => first == Asn1Tag.Sequence || first == Asn1Tag.ObjectIdentifier,
                _ => false,
            };
            return fits ? answer : null;
        }
        catch (Exception error) when (error is HttpRequestException or AsnContentException or OperationCanceledException && !stop.IsCancellationRequested)
        {
            return null;
        }
    }
}
#endregion
