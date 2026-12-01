import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart';
import 'package:mineraproof_mobile/core/app_config.dart';
import 'package:mineraproof_mobile/screens/custody_screen.dart';
import 'package:mineraproof_mobile/services/api_service.dart';
import 'package:mineraproof_mobile/services/device_signer.dart';

class RecordingSigner extends DeviceSigner {
  Map<String, dynamic>? payload;

  @override
  Future<String> signPassportPayload(Map<String, dynamic> payload) async {
    this.payload = payload;
    return 'test-signature';
  }
}

void main() {
  testWidgets('driver confirms the exact online custody offer before signing', (
    tester,
  ) async {
    const lotId = '00000000-0000-0000-0000-000000000001';
    const userId = '00000000-0000-0000-0000-000000000002';
    const offerId = '00000000-0000-0000-0000-000000000003';
    final signer = RecordingSigner();
    final requestBodies = <Map<String, dynamic>>[];
    final api = ApiService(
      AppConfig(
        apiBaseUrl: Uri.parse('https://api.example.test'),
        supabasePublishableKey: '',
      ),
      client: MockClient((request) async {
        if (request.method == 'POST') {
          expect(request.url.path, '/api/v1/lots/$lotId/samples/S-1/accept');
          requestBodies.add(jsonDecode(request.body) as Map<String, dynamic>);
          return http.Response('{}', 200);
        }
        if (request.url.path.endsWith('/gps/route')) {
          return http.Response('{"route": null}', 200);
        }
        return http.Response(
          jsonEncode({
            'items': [
              {
                'sample_code': 'S-1',
                'seal_code': 'SEAL-1',
                'holder_user_id': requestBodies.isEmpty
                    ? 'mine-account'
                    : userId,
                'pending': requestBodies.isEmpty
                    ? {'offer_id': offerId, 'to_user_id': userId}
                    : null,
              },
            ],
            'candidates': {},
          }),
          200,
        );
      }),
    );
    addTearDown(api.close);
    await tester.pumpWidget(
      MaterialApp(
        home: CustodyScreen(
          api: api,
          signer: signer,
          token: 'local-test-token',
          lotId: lotId,
          userId: userId,
          role: 'DRIVER',
        ),
      ),
    );
    await tester.pumpAndSettle();
    await tester.tap(find.text('Хүлээн авснаа батлах'));
    await tester.pumpAndSettle();
    expect(requestBodies, isEmpty);
    await tester.tap(find.text('Гарын үсэг зурах'));
    await tester.pumpAndSettle();
    expect(signer.payload, {
      'event': 'SAMPLE_TRANSFER_ACCEPTED',
      'lot_id': lotId,
      'sample_code': 'S-1',
      'offer_id': offerId,
    });
    expect(requestBodies.single, {
      'offer_id': offerId,
      'signature': 'test-signature',
    });
    expect(find.text('Та хүлээн авсан'), findsOneWidget);
  });
}
