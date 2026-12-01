import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:mineraproof_mobile/services/origin_http_client.dart';

void main() {
  test(
    'API client accepts a single origin and leaves redirects disabled',
    () async {
      final origin = Uri.parse('https://api.example.test');
      var requests = 0;
      final client = OriginHttpClient(
        origin,
        MockClient((request) async {
          requests++;
          expect(request.followRedirects, isFalse);
          return http.Response(
            '',
            307,
            headers: {
              'location':
                  'https://api.example.test:8443/api/v1/redirect-target',
            },
          );
        }),
      );
      addTearDown(client.close);
      expect((await client.get(origin.resolve('/readyz'))).statusCode, 307);
      await expectLater(
        client.get(Uri.parse('https://api.example.test:8443/readyz')),
        throwsA(isA<http.ClientException>()),
      );
      expect(requests, 1);
    },
  );
}
