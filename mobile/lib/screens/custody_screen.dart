import 'dart:async';

import 'package:material_ui/material_ui.dart';
import 'package:uuid/uuid.dart';

import '../services/api_service.dart';
import '../services/device_signer.dart';

class CustodyScreen extends StatefulWidget {
  const CustodyScreen({
    super.key,
    required this.api,
    required this.signer,
    required this.token,
    required this.lotId,
    required this.userId,
    required this.role,
  });

  final ApiService api;
  final DeviceSigner signer;
  final String token;
  final String lotId;
  final String userId;
  final String role;

  @override
  State<CustodyScreen> createState() => _CustodyScreenState();
}

class _CustodyScreenState extends State<CustodyScreen> {
  final _sample = TextEditingController();
  final _seal = TextEditingController();
  Map<String, dynamic>? _registry;
  Map<String, dynamic>? _route;
  bool _working = true;
  String _notice = '';

  @override
  void initState() {
    super.initState();
    unawaited(_load());
  }

  @override
  void dispose() {
    _sample.dispose();
    _seal.dispose();
    super.dispose();
  }

  Future<void> _load() async {
    try {
      final registry = await widget.api.getCustody(widget.token, widget.lotId);
      Map<String, dynamic>? route;
      try {
        route = await widget.api.getRoute(widget.token, widget.lotId);
      } on Object {
        // Route and custody permissions can change independently.
      }
      if (!mounted) return;
      setState(() {
        _registry = registry;
        _route = route;
      });
    } on Object {
      if (!mounted) return;
      setState(() {
        _registry = null;
        _route = null;
        _notice = 'Сервертэй холбогдож сорьцын бүртгэлийг уншина уу.';
      });
    } finally {
      if (mounted) setState(() => _working = false);
    }
  }

  Future<void> _change(
    String event,
    String action,
    String code,
    Map<String, String> fields,
  ) async {
    if (_working) return;
    final confirm = await showDialog<bool>(
      context: context,
      builder: (context) => AlertDialog(
        title: const Text('Сорьцын үйлдлийг батлах'),
        content: Text(
          '$code · ${_actionLabel(action)}\n'
          'Биет сорьц, лацны дугаарыг тулгаад гарын үсэг зурна уу.',
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(context, false),
            child: const Text('Болих'),
          ),
          FilledButton(
            onPressed: () => Navigator.pop(context, true),
            child: const Text('Гарын үсэг зурах'),
          ),
        ],
      ),
    );
    if (confirm != true || !mounted || _working) return;
    setState(() {
      _working = true;
      _notice = '';
    });
    try {
      final signature = await widget.signer.signPassportPayload({
        'event': event,
        'lot_id': widget.lotId,
        'sample_code': code,
        ...fields,
      });
      await widget.api.changeCustody(
        widget.token,
        widget.lotId,
        code,
        action,
        fields,
        signature,
      );
      if (!mounted) return;
      setState(() => _notice = 'Үйлдлийг сервер бүртгэлээ.');
      if (action == 'register') {
        _sample.clear();
        _seal.clear();
      }
    } on Object {
      if (!mounted) return;
      setState(
        () => _notice = 'Бүртгэсэн эсэх тодорхойгүй. Дахин үйлдэхээс өмнө жагсаалтаа шалгана уу.',
      );
    } finally {
      if (mounted) await _load();
    }
  }

  void _register() {
    final code = _sample.text.trim().toUpperCase();
    final seal = _seal.text.trim().toUpperCase();
    final valid = RegExp(r'^[A-Z0-9._-]{1,80}$');
    if (!valid.hasMatch(code) || !valid.hasMatch(seal)) {
      setState(
        () => _notice = 'Сорьц, лацанд том латин үсэг, тоо, . _ - хэрэглэнэ.',
      );
      return;
    }
    unawaited(
      _change('SAMPLE_REGISTERED', 'register', code, {'seal_code': seal}),
    );
  }

  static String _actionLabel(String action) => switch (action) {
    'register' => 'Сорьц бүртгэх',
    'offer' => 'Шилжүүлэх хүсэлт өгөх',
    'accept' => 'Хүлээн авснаа батлах',
    _ => 'Хүсэлт цуцлах',
  };

  @override
  Widget build(BuildContext context) {
    final items = _registry?['items'];
    final candidates = _registry?['candidates'];
    final next = candidates is Map
        ? (widget.role == 'MINE_OPERATOR'
              ? candidates['driver_user_id']
              : candidates['lab_user_id'])
        : null;
    final route = _route?['route'];
    return Scaffold(
      appBar: AppBar(title: const Text('Сорьц ба маршрут')),
      body: ListView(
        padding: const EdgeInsets.all(20),
        children: [
          if (_working) const LinearProgressIndicator(),
          if (_notice.isNotEmpty) Text(_notice),
          OutlinedButton.icon(
            onPressed: _working
                ? null
                : () {
                    setState(() {
                      _working = true;
                      _notice = '';
                    });
                    unawaited(_load());
                  },
            icon: const Icon(Icons.refresh),
            label: const Text('Серверээс шинэчлэх'),
          ),
          if (route is Map) ...[
            const Text('Төлөвлөсөн маршрутын цаг (UTC)'),
            Text('${route['starts_at_utc']} → ${route['ends_at_utc']}'),
          ],
          const SizedBox(height: 12),
          if (_registry != null && widget.role == 'MINE_OPERATOR') ...[
            TextField(
              controller: _sample,
              maxLength: 80,
              decoration: const InputDecoration(labelText: 'Сорьцын дугаар'),
            ),
            TextField(
              controller: _seal,
              maxLength: 80,
              decoration: const InputDecoration(labelText: 'Лацны дугаар'),
            ),
            FilledButton(
              onPressed: _working ? null : _register,
              child: const Text('Шинэ сорьц бүртгэх'),
            ),
          ],
          if (items is List && items.isEmpty)
            const Text('Сорьц бүртгэгдээгүй.'),
          if (items is List)
            for (final item in items)
              if (item is Map && item['sample_code'] is String)
                _sampleCard(item, next is String ? next : null),
        ],
      ),
    );
  }

  Widget _sampleCard(Map<dynamic, dynamic> item, String? next) {
    final code = item['sample_code'] as String;
    final holderIsMe = item['holder_user_id'] == widget.userId;
    final pending = item['pending'];
    final offer = pending is Map ? pending['offer_id'] : null;
    final isForMe = pending is Map && pending['to_user_id'] == widget.userId;
    return Card(
      child: Padding(
        padding: const EdgeInsets.all(16),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text('$code · лац: ${item['seal_code'] ?? '—'}'),
            Text(
              holderIsMe ? 'Та хүлээн авсан' : 'Өөр эрх бүхий хэрэглэгч дээр',
            ),
            if (offer is String && isForMe)
              FilledButton(
                onPressed: _working
                    ? null
                    : () => _change(
                        'SAMPLE_TRANSFER_ACCEPTED',
                        'accept',
                        code,
                        {'offer_id': offer},
                      ),
                child: const Text('Хүлээн авснаа батлах'),
              ),
            if (offer is String && holderIsMe)
              OutlinedButton(
                onPressed: _working
                    ? null
                    : () => _change(
                        'SAMPLE_TRANSFER_CANCELLED',
                        'cancel',
                        code,
                        {'offer_id': offer},
                      ),
                child: const Text('Хүсэлт цуцлах'),
              ),
            if (offer == null && holderIsMe && next != null)
              OutlinedButton(
                onPressed: _working
                    ? null
                    : () => _change('SAMPLE_TRANSFER_OFFERED', 'offer', code, {
                        'offer_id': const Uuid().v7(),
                        'to_user_id': next,
                      }),
                child: Text(
                  widget.role == 'MINE_OPERATOR'
                      ? 'Жолоочид хүлээлгэх'
                      : 'Лабораторид хүлээлгэх',
                ),
              ),
          ],
        ),
      ),
    );
  }
}
