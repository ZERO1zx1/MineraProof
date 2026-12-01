import 'package:http/http.dart' as http;

/// A mobile installation talks to one configured API. Never forward a
/// signed request or access credential to a redirect target.
final class OriginHttpClient extends http.BaseClient {
  OriginHttpClient(Uri origin, [http.Client? delegate])
    : _origin = origin.origin,
      _delegate = delegate ?? http.Client();

  final String _origin;
  final http.Client _delegate;

  @override
  Future<http.StreamedResponse> send(http.BaseRequest request) {
    if (!request.url.hasAuthority || request.url.origin != _origin) {
      return Future.error(
        http.ClientException('API_ORIGIN_MISMATCH', request.url),
      );
    }
    request.followRedirects = false;
    return _delegate.send(request);
  }

  @override
  void close() => _delegate.close();
}
